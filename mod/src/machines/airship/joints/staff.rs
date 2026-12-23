//! Simulated's Creative Physics Staff (`simulated:creative_physics_staff`): "_Creative mode_ tool for moving
//! _Simulated Contraptions_" (`docs`, its tooltip).
//!
//! - A right click at a ship starts dragging it, another, wherever it is aimed, lets go ("_Toggle dragging_ the
//!   _Targeted Contraption_"): the point clicked is held where the player looks, as far away as it was clicked, and the
//!   ship keeps the turn it had.
//! - A left click locks the ship looked at (or dragged) in place where it is, or unlocks it ("The _Targeted
//!   Contraption_ will become _locked in place_").
//! - The wheel "Adjusts _how far away_ you are _dragging_ the _Targeted Contraption_", and the mouse with Tab held turns
//!   it about the point held ("Rotate the _Targeted Contraption_ with the staff").
//! - It reaches as far as it can hold a ship ([`rules::STAFF_MAX`], `assumed`): one let go far away can be taken again.
//! - Both are a fixed joint to the world in the soft solver: the place is held at the staff's configured stiffness
//!   2650 s⁻² and damping 125 s⁻¹, the turn at 10000 s⁻² and 850 s⁻¹ (`config`).
//! - Dragging ends when the player stops holding the staff or leaves.
//!
//! The client (`staff_client.rs`) hears the buttons, the wheel and the mouse and says what they ask
//! ([`rules::StaffMessage`]); everything is decided here, in the player's tick.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use create_kinetics::rules::airship_joints::{self as rules, STAFF, StaffMessage};
use create_kinetics::rules::nixie_tube::look_vector;
use glam::{DQuat, DVec3};
use sable_core::SableWorld;
use simulated_core::ConstraintSolver;

use crate::compat::{Host, Text};
use crate::util;

use super::super::{LEVELS, SHIPS, Ship, lock};
use super::{ground_body, hold_with};

/// The most a player's messages may wait for their tick.
const MAX_WAITING: usize = 16;
/// Ticks between two tellings of a player that they are still dragging.
const RETELL: i64 = 20;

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
    /// The players told they are dragging, and when.
    told: HashMap<u128, i64>,
}

/// What players' clients said, waiting for their tick (`net_from_client` has no player's state swapped in).
static INBOX: LazyLock<Mutex<HashMap<u128, Vec<StaffMessage>>>> = LazyLock::new(Mutex::default);

/// `net_from_client` on [`rules::STAFF_CHANNEL`].
pub(super) fn heard(who: u128, data: &[u8]) {
    let Some(message) = StaffMessage::decode(data) else { return };
    let mut inbox = lock(&INBOX);
    let queue = inbox.entry(who).or_default();
    if queue.len() < MAX_WAITING {
        queue.push(message);
    }
}

static STAFF_TABLE: LazyLock<Mutex<Staff>> = LazyLock::new(Mutex::default);

fn say(host: &mut dyn Host, who: u128, key: &str, english: &str) {
    host.action_bar(who, Text::translate_with_fallback(key, english, vec![]));
}

/// The ship a player looks at within the staff's reach: its id, and the point looked at in its frame.
fn aimed(host: &mut dyn Host, look: &Look) -> Option<(u64, DVec3)> {
    let toward = look_vector(look.yaw as f32, look.pitch as f32);
    let (anchor, point, _) =
        crate::machines::structure_click::ray_structures(host.new_server(), look.eye, toward, rules::STAFF_MAX)?;
    let id = super::super::ship_of_anchor(&*host, anchor)?;
    let (p, q) = pose_of(host.dimension(), id)?;
    Some((id, q.inverse() * (DVec3::from_array(point) - p)))
}

/// Where a ship is and how it is turned.
fn pose_of(dimension: &str, id: u64) -> Option<(DVec3, DQuat)> {
    let levels = lock(&LEVELS);
    let ships = lock(&SHIPS);
    levels.get(dimension)?.world.as_ref()?.body_world_transform(ships.get(&id)?.body)
}

/// A right click: lets go of what the player drags, else drags the ship they look at (one locked in place comes loose).
fn drag(host: &mut dyn Host, who: u128, look: &Look) {
    let dropped = {
        let mut staff = lock(&STAFF_TABLE);
        let before = staff.held.len();
        staff.held.retain(|h| h.by.is_none_or(|(p, _)| p != who));
        staff.held.len() != before
    };
    if dropped {
        say(host, who, "simulated.physics_staff.released", "Released");
        return;
    }
    let Some((ship, local)) = aimed(host, look) else { return };
    let dimension = host.dimension().to_owned();
    let Some((p, turn)) = pose_of(&dimension, ship) else { return };
    let target = p + turn * local;
    let distance = (target - DVec3::from_array(look.eye)).length().clamp(rules::STAFF_MIN, rules::STAFF_MAX);
    {
        let mut staff = lock(&STAFF_TABLE);
        // A ship is held one way at a time.
        staff.held.retain(|h| h.ship != ship);
        staff.held.push(Held { dimension, ship, local, turn, by: Some((who, distance)), target, solver: ConstraintSolver::new() });
    }
    say(host, who, "simulated.physics_staff.dragging", "Dragging");
}

/// A left click: the ship the player drags, else the one they look at, is locked where it is, or unlocked.
fn lock_in_place(host: &mut dyn Host, who: u128, look: &Look) {
    let dragged = lock(&STAFF_TABLE).held.iter().find(|h| h.by.is_some_and(|(p, _)| p == who)).map(|h| (h.ship, h.local));
    let Some((ship, local)) = dragged.or_else(|| aimed(host, look)) else { return };
    let dimension = host.dimension().to_owned();
    let Some((p, turn)) = pose_of(&dimension, ship) else { return };
    let unlocked = {
        let mut staff = lock(&STAFF_TABLE);
        let locked = staff.held.iter().any(|h| h.ship == ship && h.by.is_none());
        staff.held.retain(|h| h.ship != ship);
        if !locked {
            let target = p + turn * local;
            staff.held.push(Held { dimension, ship, local, turn, by: None, target, solver: ConstraintSolver::new() });
        }
        locked
    };
    if unlocked {
        say(host, who, "simulated.physics_staff.released", "Released");
    } else {
        say(host, who, "simulated.physics_staff.locked", "Locked in place");
    }
}

/// The wheel and the mouse on what the player drags.
fn adjust(who: u128, look: &Look, message: StaffMessage) {
    let mut staff = lock(&STAFF_TABLE);
    let Some(h) = staff.held.iter_mut().find(|h| h.by.is_some_and(|(p, _)| p == who)) else { return };
    match message {
        StaffMessage::Scroll(steps) => h.by = h.by.map(|(p, d)| (p, rules::staff_scrolled(d, f64::from(steps)))),
        StaffMessage::Turn(xo, yo) => {
            let (right, pitch, yaw) = rules::staff_turning(look.yaw, f64::from(xo), f64::from(yo));
            let by = DQuat::from_rotation_y(yaw) * DQuat::from_axis_angle(DVec3::from_array(right), pitch);
            h.turn = (by * h.turn).normalize();
        }
        StaffMessage::Drag | StaffMessage::Lock => {}
    }
}

/// A player's tick: what their client asked, their look while they drag, and telling their client whether they do.
pub(super) fn player_tick(host: &mut dyn Host) {
    if host.window() {
        return;
    }
    let Some(player) = host.acting_player() else { return };
    let who = player.uuid;
    let messages = {
        let mut inbox = lock(&INBOX);
        if inbox.is_empty() { Vec::new() } else { inbox.remove(&who).unwrap_or_default() }
    };
    let drags = |staff: &Staff| staff.held.iter().any(|h| h.by.is_some_and(|(p, _)| p == who));
    if messages.is_empty() {
        let staff = lock(&STAFF_TABLE);
        if !drags(&staff) && !staff.told.contains_key(&who) {
            return;
        }
    }
    let holding = host.held_stack(who).is_some_and(|s| &*s.item == STAFF) && player.game_mode != util::SPECTATOR;
    let now = util::game_time(&*host);
    let eye = [player.position[0], player.position[1] + f64::from(player.eye_height), player.position[2]];
    let look = Look { eye, yaw: f64::from(player.yaw), pitch: f64::from(player.pitch), seen: now, holding };
    if holding {
        for message in messages {
            match message {
                StaffMessage::Drag => drag(host, who, &look),
                StaffMessage::Lock => lock_in_place(host, who, &look),
                StaffMessage::Scroll(_) | StaffMessage::Turn(..) => adjust(who, &look, message),
            }
        }
    }
    let tell = {
        let mut staff = lock(&STAFF_TABLE);
        let dragging = holding && drags(&staff);
        if drags(&staff) {
            staff.looks.insert(who, look);
        }
        match (dragging, staff.told.get(&who).copied()) {
            (true, Some(at)) if (0..RETELL).contains(&(now - at)) => None,
            (true, _) => {
                staff.told.insert(who, now);
                Some(1u8)
            }
            (false, Some(_)) => {
                staff.told.remove(&who);
                Some(0)
            }
            (false, None) => None,
        }
    };
    if let Some(on) = tell {
        let _ = host.net_send_to_player(who, rules::STAFF_NEWS, &[on]);
    }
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
                "  staff: ship {} {} at {:.2} {:.2} {:.2}{}",
                h.ship,
                if h.by.is_some() { "dragged" } else { "locked" },
                h.target.x,
                h.target.y,
                h.target.z,
                h.by.map_or_else(String::new, |(_, distance)| format!(", {distance:.2} away"))
            )
        })
        .collect()
}
