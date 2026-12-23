//! Simulated's Creative Physics Staff (`simulated:creative_physics_staff`): "_Creative mode_ tool for moving
//! _Simulated Contraptions_" (`docs`, its tooltip).
//!
//! - A click at a ship starts dragging it, another lets go ("_Toggle dragging_ the _Targeted Contraption_"): the point
//!   clicked is held where the player looks, as far away as it was clicked, and the ship keeps the turn it had.
//! - A sneaking click locks the ship in place, or unlocks it ("The _Targeted Contraption_ will become _locked in
//!   place_", `adapted`: the original does this with a left click, which this port can't aim at a ship yet).
//! - Both are a fixed joint to the world in the soft solver: the place is held at the staff's configured stiffness
//!   2650 s⁻² and damping 125 s⁻¹, the turn at 10000 s⁻² and 850 s⁻¹ (`config`).
//! - Not ported: turning the ship with Tab and changing the distance with the scroll wheel (client input this port
//!   doesn't read yet). Dragging ends when the player stops holding the staff or leaves.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use create_kinetics::Pos;
use create_kinetics::rules::airship_joints::{self as rules, STAFF};
use glam::{DQuat, DVec3};
use sable_core::SableWorld;
use simulated_core::ConstraintSolver;

use crate::compat::{Host, Text};
use crate::util;

use super::super::{LEVELS, SHIPS, Ship, lock};
use super::{dvec, ground_body, hold_with};

/// A ship held by the staff: dragged by a player, or locked where it was.
struct Held {
    dimension: String,
    ship: u64,
    /// The point held, in the ship's frame.
    local: DVec3,
    /// The ship's turn to keep.
    turn: DQuat,
    /// Dragged: by whom and how far away; locked: where.
    by: Option<(u128, f64)>,
    target: DVec3,
    solver: ConstraintSolver,
}

/// Where each player dragging something looks from: eye, yaw, pitch, game time, still holding the staff.
struct Look {
    eye: [f64; 3],
    yaw: f64,
    pitch: f64,
    seen: i64,
    holding: bool,
}

#[derive(Default)]
struct Staff {
    held: Vec<Held>,
    looks: HashMap<u128, Look>,
}

static STAFF_TABLE: LazyLock<Mutex<Staff>> = LazyLock::new(Mutex::default);

fn say(host: &mut dyn Host, who: u128, key: &str, english: &str) {
    host.action_bar(who, Text::translate_with_fallback(key, english, vec![]));
}

/// A click with the staff on block `local` of ship `id`. True when taken.
pub(super) fn clicked(host: &mut dyn Host, id: u64, local: Pos, who: u128) -> bool {
    let now = util::game_time(&*host);
    if !super::springs::first_this_tick(who, now) || super::springs::repeat_on(who, super::Parent::Ship(id, local), now) {
        return true;
    }
    let dimension = host.dimension().to_owned();
    let Some(player) = host.server_players().into_iter().find(|p| p.uuid == who) else { return true };
    let eye = [player.position[0], player.position[1] + f64::from(player.eye_height), player.position[2]];
    let point_local = dvec(local) + DVec3::splat(0.5);
    let (point, turn) = {
        let levels = lock(&LEVELS);
        let ships = lock(&SHIPS);
        let Some(world) = levels.get(&dimension).and_then(|l| l.world.as_ref()) else { return true };
        let Some((p, q)) = ships.get(&id).and_then(|s| world.body_world_transform(s.body)) else { return true };
        (p + q * point_local, q)
    };
    let mut staff = lock(&STAFF_TABLE);
    let existing = staff.held.iter().position(|h| h.ship == id && (h.by.is_none() == player.sneaking));
    if let Some(i) = existing {
        staff.held.remove(i);
        drop(staff);
        say(host, who, "simulated.physics_staff.released", "Released");
        return true;
    }
    // A ship is held one way at a time; a player drags one ship at a time.
    staff.held.retain(|h| h.ship != id && h.by.is_none_or(|(p, _)| p != who || player.sneaking));
    let distance = (point - DVec3::from_array(eye)).length().clamp(rules::STAFF_MIN, rules::STAFF_MAX);
    let by = (!player.sneaking).then_some((who, distance));
    staff.held.push(Held { dimension, ship: id, local: point_local, turn, by, target: point, solver: ConstraintSolver::new() });
    staff.looks.insert(who, Look { eye, yaw: f64::from(player.yaw), pitch: f64::from(player.pitch), seen: now, holding: true });
    drop(staff);
    if player.sneaking {
        say(host, who, "simulated.physics_staff.locked", "Locked in place");
    } else {
        say(host, who, "simulated.physics_staff.dragging", "Dragging");
    }
    true
}

/// Each player's look, for those dragging.
pub(super) fn player_tick(host: &mut dyn Host) {
    if host.window() {
        return;
    }
    let Some(player) = host.acting_player() else { return };
    {
        let staff = lock(&STAFF_TABLE);
        if !staff.held.iter().any(|h| h.by.is_some_and(|(p, _)| p == player.uuid)) {
            return;
        }
    }
    let holding = host.held_stack(player.uuid).is_some_and(|s| &*s.item == STAFF);
    let now = util::game_time(&*host);
    let eye = [player.position[0], player.position[1] + f64::from(player.eye_height), player.position[2]];
    let mut staff = lock(&STAFF_TABLE);
    staff.looks.insert(player.uuid, Look { eye, yaw: f64::from(player.yaw), pitch: f64::from(player.pitch), seen: now, holding });
}

pub(super) fn step(world: &mut SableWorld, ships: &HashMap<u64, Ship>, dimension: &str, now: i64) {
    let mut staff = lock(&STAFF_TABLE);
    if staff.held.is_empty() {
        return;
    }
    // Drags whose player let go of the staff or went away end; holds of ships that are gone end.
    let looks = std::mem::take(&mut staff.looks);
    staff.held.retain(|h| {
        h.dimension != dimension
            || (ships.contains_key(&h.ship)
                && h.by.is_none_or(|(p, _)| looks.get(&p).is_some_and(|l| l.holding && now - l.seen <= 20)))
    });
    let Some(ground) = ground_body(world, dimension) else {
        staff.looks = looks;
        return;
    };
    for h in staff.held.iter_mut().filter(|h| h.dimension == dimension) {
        if let Some((p, distance)) = h.by
            && let Some(l) = looks.get(&p)
        {
            h.target = DVec3::from_array(rules::staff_point(l.eye, l.yaw, l.pitch, distance));
        }
        let Some(ship) = ships.get(&h.ship) else { continue };
        let config = create_kinetics::rules::airship_config::current();
        let (place, turn) = (config.staff_hold(), config.staff_angular_hold());
        hold_with(world, &mut h.solver, ground, h.target, ship.body, h.local, h.turn, place, turn);
    }
    staff.looks = looks;
}

pub(super) fn describe(dimension: &str) -> Vec<String> {
    let staff = lock(&STAFF_TABLE);
    staff
        .held
        .iter()
        .filter(|h| h.dimension == dimension)
        .map(|h| {
            format!(
                "  staff: ship {} {} at {:.2} {:.2} {:.2}",
                h.ship,
                if h.by.is_some() { "dragged" } else { "locked" },
                h.target.x,
                h.target.y,
                h.target.z
            )
        })
        .collect()
}
