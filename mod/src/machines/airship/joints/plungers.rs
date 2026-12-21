//! Simulated's Plunger Launcher (`simulated:plunger_launcher`; the rules and the evidence are
//! `create_kinetics::rules::plunger`).
//!
//! - **A click** fires a plunger along the player's look, up to 64 blocks (`config`). `adapted`: there is no plunger
//!   entity in flight; the shot is a ray (the world's blocks through the level's own clip, a ship's blocks by a walk
//!   through its cells in its own frame, each a whole cube) and the plunger sticks at once where the nearer one hits,
//!   at that very point of the block.
//! - **Two shots connect** ("Two fired Plungers will connect and pull attached blocks together"): the player's first
//!   plunger waits, the second is tied to it by a rope as long as they are apart, which then reels in (`assumed`: 2
//!   blocks a second, down to a block) and pulls what the ends are on together as a Rope Connector's rope does
//!   (`rules::airship_joints::rope_pull`): a ship to the world, or two ships to each other. Two world ends pull nothing.
//!   A rope stretched 25 blocks past its length snaps, and one whose ship is gone goes.
//! - **A sneaking click** removes all of the player's plungers ("Cleared launched plungers!").
//! - **Wear:** a shot drains a worn Backtank's air (`diving::owe_air`), or else wears the launcher, 100 shots
//!   (`config`).
//!
//! Not ported: the plungers and their ropes aren't drawn (no entity, and the ropes aren't drawn either); they are kept
//! in memory only, so a restart drops them; a plunger on a world block stays when that block is broken.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use cogtopia_physics_api::{BodyId, BodyKind, ForceSink};
use create_kinetics::rules::airship_joints as joint_rules;
use create_kinetics::rules::plunger::{self as rules, Hit, PLUNGER_LAUNCHER, Shot, Wear};
use create_kinetics::rules::sandpaper::view_vector;
use glam::DVec3;
use sable_core::SableWorld;

use crate::compat::{ClipBlock, ClipFluid, Flow, Host, InventoryTickEvent, ItemStack};
use create_kinetics::rules::backtank as tank;
use crate::machines::diving;
use crate::util;

use super::super::{LEVELS, SHIPS, Ship, lock};
use super::Parent;
use super::springs::{first_this_tick, say, world_point};

/// A plunger stuck on a block: the block (in the world or on a ship) and the point hit, from the block's centre in the
/// block's own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plunger {
    at: Parent,
    offset: DVec3,
}

/// Two connected plungers and their rope.
struct Pair {
    owner: u128,
    dimension: String,
    a: Plunger,
    b: Plunger,
    length: f64,
    distance: f64,
}

#[derive(Default)]
struct Table {
    /// Each player's plunger waiting for its partner, with its dimension.
    waiting: HashMap<u128, (String, Plunger)>,
    pairs: Vec<Pair>,
}

static PLUNGERS: LazyLock<Mutex<Table>> = LazyLock::new(Mutex::default);
/// Shots waiting to be written to the held launcher, by player.
static WEAR: LazyLock<Mutex<HashMap<u128, u32>>> = LazyLock::new(Mutex::default);
static WEAR_COUNT: AtomicUsize = AtomicUsize::new(0);

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The world's block the ray from `eye` along `look` hits first, within range: the plunger and how far.
fn world_hit(host: &mut dyn Host, eye: [f64; 3], look: [f64; 3]) -> Option<(Plunger, f64)> {
    let dimension = host.dimension().to_owned();
    let to = [0, 1, 2].map(|i| eye[i] + look[i] * rules::RANGE);
    let server = host.new_server();
    let level = server.level(&dimension)?;
    let hit = level.clip(&*server, eye, to, ClipBlock::Collider, ClipFluid::None)?;
    if hit.miss {
        return None;
    }
    let d = [0, 1, 2].map(|i| hit.location[i] - eye[i]);
    let centre = util::centre(hit.block);
    let offset = DVec3::new(hit.location[0] - centre[0], hit.location[1] - centre[1], hit.location[2] - centre[2]);
    Some((Plunger { at: Parent::World(hit.block), offset }, dot(d, d).sqrt()))
}

/// The flying ship's block the ray hits first, within range: the plunger and how far. Each ship's cells are walked
/// in its own frame (`rules::first_cell`), as whole cubes: the physics world's ray cast didn't report ship bodies
/// in the game (the first test's shot at a raft passed through it to the floor behind).
fn ship_hit(dimension: &str, eye: [f64; 3], look: [f64; 3]) -> Option<(Plunger, f64)> {
    let levels = lock(&LEVELS);
    let ships = lock(&SHIPS);
    let world = levels.get(dimension).and_then(|l| l.world.as_ref());
    let (eye, look) = (DVec3::from_array(eye), DVec3::from_array(look).normalize_or_zero());
    let mut best: Option<(Plunger, f64)> = None;
    for (id, ship) in ships.iter() {
        if ship.dimension != dimension || ship.cells.is_empty() {
            continue;
        }
        let Some((p, q)) = world.and_then(|w| w.body_world_transform(ship.body)).or(ship.prev) else { continue };
        let inverse = q.inverse();
        let origin = inverse * (eye - p);
        let dir = inverse * look;
        let solid = |c: [i32; 3]| ship.cells.get(&c).is_some_and(|name| !name.ends_with(":air"));
        let Some((cell, t)) = rules::first_cell(origin.to_array(), dir.to_array(), rules::RANGE, &solid) else { continue };
        if best.as_ref().is_some_and(|(_, d)| *d <= t) {
            continue;
        }
        let local = origin + dir * t;
        let centre = DVec3::new(f64::from(cell[0]), f64::from(cell[1]), f64::from(cell[2])) + DVec3::splat(0.5);
        best = Some((Plunger { at: Parent::Ship(*id, cell), offset: local - centre }, t));
    }
    best
}

/// How far apart two plungers are now (infinite when either is lost).
fn apart(dimension: &str, a: Plunger, b: Plunger) -> f64 {
    let levels = lock(&LEVELS);
    let ships = lock(&SHIPS);
    let world = levels.get(dimension).and_then(|l| l.world.as_ref());
    match (world_point(a.at, a.offset, &ships, world), world_point(b.at, b.offset, &ships, world)) {
        (Some((pa, _)), Some((pb, _))) => (pb - pa).length(),
        _ => f64::INFINITY,
    }
}

/// Removes all of `who`'s plungers.
fn clear(who: u128) {
    let mut table = lock(&PLUNGERS);
    table.waiting.remove(&who);
    table.pairs.retain(|p| p.owner != who);
}

/// `use_item` with a launcher in hand: a shot, or with sneaking the plungers cleared.
pub(super) fn use_item(host: &mut dyn Host, stack: &ItemStack) -> Flow {
    if &*stack.item != PLUNGER_LAUNCHER || host.window() {
        return Flow::Continue;
    }
    let Some(player) = host.acting_player() else { return Flow::Continue };
    if player.game_mode == util::SPECTATOR {
        return Flow::Continue;
    }
    let who = player.uuid;
    let now = util::game_time(&*host);
    if !first_this_tick(who, now) {
        return Flow::Cancel;
    }
    if player.sneaking {
        clear(who);
        say(host, who, "simulated.plunger_launcher.clear_plungers", "Cleared launched plungers!", vec![]);
        return Flow::Cancel;
    }
    let dimension = host.dimension().to_owned();
    let look = view_vector(player.yaw, player.pitch);
    let eye = [player.position[0], player.position[1] + f64::from(player.eye_height), player.position[2]];
    let world = world_hit(host, eye, look);
    let ship = ship_hit(&dimension, eye, look);
    let plunger = match rules::nearer(world.as_ref().map(|w| w.1), ship.as_ref().map(|s| s.1)) {
        Some(Hit::World) => world.map(|w| w.0),
        Some(Hit::Ship) => ship.map(|s| s.0),
        None => None,
    };
    let Some(plunger) = plunger else { return Flow::Cancel };
    let waiting = lock(&PLUNGERS).waiting.remove(&who).filter(|(d, _)| *d == dimension).map(|(_, p)| p);
    match rules::shoot(waiting, plunger) {
        Shot::Waiting(p) => {
            lock(&PLUNGERS).waiting.insert(who, (dimension, p));
        }
        Shot::Connected(a, b) => {
            let distance = apart(&dimension, a, b);
            if distance.is_finite() {
                let length = distance.max(joint_rules::ROPE_MIN);
                lock(&PLUNGERS).pairs.push(Pair { owner: who, dimension, a, b, length, distance });
            }
        }
    }
    if player.game_mode != util::CREATIVE && !diving::owe_air(who, rules::backtank_cost(tank::AIR_IN_BACKTANK)) {
        let mut wear = lock(&WEAR);
        *wear.entry(who).or_insert(0) += 1;
        WEAR_COUNT.store(wear.len(), Ordering::Relaxed);
    }
    Flow::Cancel
}

/// The shots are written to the held launcher.
pub(super) fn inventory_tick(host: &mut dyn Host, event: &mut InventoryTickEvent) {
    if !event.selected || WEAR_COUNT.load(Ordering::Relaxed) == 0 {
        return;
    }
    let Some(player) = host.acting_player() else { return };
    let Some(shots) = lock(&WEAR).get(&player.uuid).copied() else { return };
    let Some(stack) = host.carried_stack(event.slot) else { return };
    if &*stack.item != PLUNGER_LAUNCHER {
        return;
    }
    match rules::wear(stack.damage, shots) {
        Wear::Damaged(damage) => stack.damage = damage,
        Wear::Broken => stack.count = 0,
    }
    let mut wear = lock(&WEAR);
    wear.remove(&player.uuid);
    WEAR_COUNT.store(wear.len(), Ordering::Relaxed);
}

// --- the physics (from `joints::step`, LEVELS and SHIPS held) --------------------------------------------------------

pub(super) fn step(world: &mut SableWorld, ships: &HashMap<u64, Ship>, dimension: &str, _now: i64) {
    let mut table = lock(&PLUNGERS);
    if table.pairs.is_empty() {
        return;
    }
    let mut gone = Vec::new();
    for (index, pair) in table.pairs.iter_mut().enumerate() {
        if pair.dimension != dimension {
            continue;
        }
        let (Some((pa, va)), Some((pb, vb))) =
            (world_point(pair.a.at, pair.a.offset, ships, Some(&*world)), world_point(pair.b.at, pair.b.offset, ships, Some(&*world)))
        else {
            gone.push(index);
            continue;
        };
        let line = pb - pa;
        let distance = line.length();
        pair.distance = distance;
        if joint_rules::rope_snaps(pair.length, distance) {
            gone.push(index);
            continue;
        }
        pair.length = rules::reel(pair.length, distance);
        if distance < 1e-6 {
            continue;
        }
        let body = |at: Parent| match at {
            Parent::Ship(ship, _) => ships.get(&ship).map(|s| s.body).filter(|b| world.body_kind(*b) == Some(BodyKind::Dynamic)),
            Parent::World(_) => None,
        };
        let (ba, bb) = (body(pair.a.at), body(pair.b.at));
        if ba.is_none() && bb.is_none() || ba == bb {
            continue;
        }
        let inverse = |b: Option<BodyId>| b.and_then(|b| world.state(b)).map_or(0.0, |s| if s.mass > 0.0 { 1.0 / s.mass } else { 0.0 });
        let reduced = 1.0 / (inverse(ba) + inverse(bb)).max(1e-9);
        let n = line / distance;
        let pull = joint_rules::rope_pull(pair.length, distance, (vb - va).dot(n), reduced, create_kinetics::rules::airship::TICK);
        if pull == 0.0 {
            continue;
        }
        if let Some(ba) = ba {
            world.apply_force_at(ba, n * pull, pa);
            world.wake_body(ba, false);
        }
        if let Some(bb) = bb {
            world.apply_force_at(bb, -n * pull, pb);
            world.wake_body(bb, false);
        }
    }
    for index in gone.into_iter().rev() {
        table.pairs.remove(index);
    }
}

/// The plungers, for `/shipjoints`.
pub(super) fn describe(dimension: &str) -> Vec<String> {
    let table = lock(&PLUNGERS);
    let place = |p: &Plunger| match p.at {
        Parent::World(c) => format!("world {c:?}"),
        Parent::Ship(id, c) => format!("ship {id} at {c:?}"),
    };
    let mut out: Vec<String> = table
        .waiting
        .values()
        .filter(|(d, _)| d == dimension)
        .map(|(_, p)| format!("  plunger waiting on {}", place(p)))
        .collect();
    for pair in table.pairs.iter().filter(|p| p.dimension == dimension) {
        out.push(format!(
            "  plunger rope: {} to {}, length {:.2}, distance {:.2}",
            place(&pair.a),
            place(&pair.b),
            pair.length,
            pair.distance
        ));
    }
    out
}
