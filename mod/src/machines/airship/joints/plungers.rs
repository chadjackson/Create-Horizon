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
use glam::{DQuat, DVec3};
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
/// What the last shot found, for `/shipjoints` (tests).
static LAST_SHOT: LazyLock<Mutex<String>> = LazyLock::new(Mutex::default);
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

/// A ray from `eye` along `look` (of length 1) through a ship whose body is at `p`, turned `q`: the first of its
/// cells (`solid`, in the ship's frame, each a whole cube) it meets within range, how far, and the point hit from
/// that cell's centre (`rules::first_cell`).
fn hit_in_frame(eye: DVec3, look: DVec3, p: DVec3, q: DQuat, solid: &dyn Fn([i32; 3]) -> bool) -> Option<([i32; 3], f64, DVec3)> {
    let inverse = q.inverse();
    let origin = inverse * (eye - p);
    let dir = inverse * look;
    let (cell, t) = rules::first_cell(origin.to_array(), dir.to_array(), rules::RANGE, solid)?;
    let centre = DVec3::new(f64::from(cell[0]), f64::from(cell[1]), f64::from(cell[2])) + DVec3::splat(0.5);
    Some((cell, t, origin + dir * t - centre))
}

/// The ship cell of `ship` a world point on its surface is on, nudged a little back along the ray into the block, and
/// the point from that cell's centre (in the ship's frame, as `world_point` reads it back).
fn cell_at(ship: &Ship, world: Option<&SableWorld>, point: DVec3, look: DVec3) -> Option<([i32; 3], DVec3)> {
    let (p, q) = world.and_then(|w| w.body_world_transform(ship.body)).or(ship.prev)?;
    let local = q.inverse() * (point - p);
    let inside = q.inverse() * (point + look * 1e-3 - p);
    let c = inside.floor();
    let cell = [c.x as i32, c.y as i32, c.z as i32];
    let centre = DVec3::new(f64::from(cell[0]), f64::from(cell[1]), f64::from(cell[2])) + DVec3::splat(0.5);
    Some((cell, local - centre))
}

/// The flying ship's block the ray hits first, within range: the plunger and how far, and a line for `/shipjoints`
/// (what each way of looking found). Two ways: each ship's cells walked in its own frame ([`hit_in_frame`]), and the
/// structures' click ray past reach (`structure_click::ray_structures`, the outlines a click meets); the nearer wins.
/// The physics world's ray cast isn't used: in the game it never reported a ship's body.
fn ship_hit(host: &mut dyn Host, eye: [f64; 3], look: [f64; 3]) -> (Option<(Plunger, f64)>, String) {
    let dimension = host.dimension().to_owned();
    let (eye_v, look_v) = (DVec3::from_array(eye), DVec3::from_array(look).normalize_or_zero());
    let structure = crate::machines::structure_click::ray_structures(host.new_server(), eye, look_v.to_array(), rules::RANGE);
    let anchored = structure.and_then(|(controller, point, d)| {
        super::super::ship_of_anchor(&*host, controller).map(|id| (id, DVec3::from_array(point), d))
    });
    let levels = lock(&LEVELS);
    let ships = lock(&SHIPS);
    let world = levels.get(&dimension).and_then(|l| l.world.as_ref());
    let mut best: Option<(Plunger, f64)> = None;
    let mut seen = 0;
    for (id, ship) in ships.iter() {
        if ship.dimension != dimension || ship.cells.is_empty() {
            continue;
        }
        seen += 1;
        let Some((p, q)) = world.and_then(|w| w.body_world_transform(ship.body)).or(ship.prev) else { continue };
        let solid = |c: [i32; 3]| ship.cells.get(&c).is_some_and(|name| !name.ends_with(":air"));
        let Some((cell, t, offset)) = hit_in_frame(eye_v, look_v, p, q, &solid) else { continue };
        if best.as_ref().is_none_or(|(_, d)| t < *d) {
            best = Some((Plunger { at: Parent::Ship(*id, cell), offset }, t));
        }
    }
    let walked = best.as_ref().map(|(_, d)| *d);
    if let Some((id, point, d)) = anchored
        && best.as_ref().is_none_or(|(_, b)| d < *b)
        && let Some(ship) = ships.get(&id)
        && let Some((cell, offset)) = cell_at(ship, world, point, look_v)
    {
        best = Some((Plunger { at: Parent::Ship(id, cell), offset }, d));
    }
    let line = format!(
        "last shot: eye ({:.2}, {:.2}, {:.2}) look ({:.3}, {:.3}, {:.3}); {seen} ship(s) walked, hit {}; structure ray {}",
        eye[0], eye[1], eye[2], look_v.x, look_v.y, look_v.z,
        walked.map_or("none".to_owned(), |d| format!("at {d:.2}")),
        structure.map_or("none".to_owned(), |(c, _, d)| format!("{c:?} at {d:.2}{}", if anchored.is_some() { " (a ship)" } else { "" })),
    );
    (best, line)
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
    let (ship, line) = ship_hit(host, eye, look);
    *lock(&LAST_SHOT) = format!("{line}; world {}", world.as_ref().map_or("none".to_owned(), |(p, d)| format!("{:?} at {d:.2}", p.at)));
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
    let last = lock(&LAST_SHOT).clone();
    if !last.is_empty() {
        out.push(format!("  plunger {last}"));
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machines::contraption::{MovedBlock, Moving};
    use create_kinetics::rules::contraption::State;

    /// The in-game scene's raft: the assembler at the ship's origin and planks east of it, a body spawned as an
    /// assembly spawns it (`body_desc` at the assembler's cell).
    fn raft() -> (SableWorld, BodyId, HashMap<[i32; 3], String>) {
        let mut blocks = vec![MovedBlock { local: [0, 0, 0], state: State::new("simulated:physics_assembler"), data: None }];
        for x in 1..=3 {
            for z in -1..=1 {
                blocks.push(MovedBlock { local: [x, 0, z], state: State::new("minecraft:oak_planks"), data: None });
            }
        }
        let moving = Moving { blocks, ..Moving::default() };
        let cells = moving.blocks.iter().map(|b| (b.local, b.state.name.clone())).collect();
        let mut world = super::super::super::new_world();
        let desc = super::super::super::body_desc(&moving, DVec3::new(839.0, 100.0, 4401.0), DQuat::IDENTITY);
        let body = world.spawn_body(desc).expect("a body");
        (world, body, cells)
    }

    #[test]
    fn a_shot_from_outside_a_ship_meets_its_nearest_block() {
        let (world, body, cells) = raft();
        let (p, q) = world.body_world_transform(body).expect("its pose");
        assert!((p - DVec3::new(839.0, 100.0, 4401.0)).length() < 1e-9, "{p}");
        let solid = |c: [i32; 3]| cells.contains_key(&c);
        // As in the scene: 7.5 blocks west of the assembler, aimed at the plank east of it.
        let eye = DVec3::new(831.5, 101.62, 4401.5);
        let look = (DVec3::new(840.5, 100.5, 4401.5) - eye).normalize();
        let (cell, t, offset) = hit_in_frame(eye, look, p, q, &solid).expect("the raft is hit");
        assert_eq!(cell, [0, 0, 0]);
        // The point hit is on the assembler's west face, where `world_point` puts it back.
        let back = p + q * (DVec3::new(0.5, 0.5, 0.5) + offset);
        assert!((back - (eye + look * t)).length() < 1e-9);
        assert!((back.x - 839.0).abs() < 1e-9 && back.y > 100.0 && back.y < 101.0, "{back}");
        // Turned a quarter about the vertical, the same raft is met from the north instead.
        let turned = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2);
        let from_north = DVec3::new(840.5, 100.5, 4392.5);
        assert!(hit_in_frame(from_north, DVec3::Z, p, turned, &solid).is_some());
        // Aimed past it, nothing.
        assert!(hit_in_frame(eye, DVec3::new(0.0, 1.0, 0.0), p, q, &solid).is_none());
    }
}
