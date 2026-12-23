//! Simulated's ropes: the Rope Connector, the Rope Winch and the Rope Coupling that ties them (`docs`: "Right-Clicking
//! a Rope Winch and Connector with a Rope Coupling will attach them together", "A pair of Rope Connectors can be
//! attached with Rope", "A pair of Rope Winches cannot connect", "When given Rotational Force, Rope Winches reel in and
//! out the attached rope", "Shears can be used to remove the Rope").
//!
//! A rope holds its two ends (in the world or on ships) no further apart than its length, and pulls nothing while
//! slack ([`rules::rope_pull`]). Its length is the ends' distance when tied (at most 40 blocks, `config`); a winch
//! reels a block of it per turn of its shaft (`assumed`). Stretched 25 blocks past its length (`config`), it snaps
//! (`assumed`: what the stretch limit does). Each end's block entity keeps the rope's id, which end it is, and the
//! length, and where the other end is; ends report where they are each tick, as springs do. An end whose partner
//! doesn't report keeps the rope while the partner's chunk is only unloaded, and lets go once it is gone.
//!
//! The client draws each rope from what [`lines`] tells it (`airship/draw.rs`): a strand hanging by its slack, a
//! knot on a tied connector and a coil on a tied winch's spool.
//!
//! A Wrench slides along it (`zipline.rs`, over [`spans`]). A winch on a ship reports its speed ([`winches`]), for the
//! client to draw it turning.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use cogtopia_physics_api::{BodyId, BodyKind, ForceSink};
use create_kinetics::rules::airship_joints::{self as rules, ROPE_CONNECTOR, ROPE_COUPLING, ROPE_WINCH};
use create_kinetics::rules::airship_plot as plots;
use create_kinetics::rules::fluid_valve::shaft_faces;
use create_kinetics::{Kind, Node, Pos};
use glam::DVec3;
use sable_core::SableWorld;

use crate::compat::{BlockEntityEvent, BlockEntityTickEvent, Compound, Flow, Host, RightClickBlockEvent, Tag};
use crate::{kinetic, util};

use super::super::{SHIPS, Ship, lock};
use super::springs::{double, first_this_tick, level_cell, repeat_on, say, world_point};
use super::{Parent, locate};

pub const SHEARS: &str = "minecraft:shears";

const ID: &str = "Rope";
const END: &str = "RopeEnd";
const LENGTH: &str = "RopeLength";
/// Where the other end is ([`place_tag`]), so an end can tell a partner that is gone from one that isn't loaded.
const OTHER: &str = "RopeOther";

#[derive(Clone, Debug)]
struct End {
    dimension: String,
    at: Parent,
    winch: bool,
    length: f64,
    seen: i64,
}

#[derive(Default)]
struct Ropes {
    ends: HashMap<u64, [Option<End>; 2]>,
    /// Ropes that snapped: their ends forget them on their next tick.
    snapped: HashSet<u64>,
    /// The last distance between each rope's ends, for `/shipjoints`.
    seen_distance: HashMap<u64, f64>,
}

static ROPES: LazyLock<Mutex<Ropes>> = LazyLock::new(Mutex::default);

struct Pick {
    dimension: String,
    at: Parent,
    name: String,
    time: i64,
}

static PICKS: LazyLock<Mutex<HashMap<u128, Pick>>> = LazyLock::new(Mutex::default);

/// The Rope Winches on ships, by dimension and cell of the plot: their speed (RPM) and when they last ticked.
static WINCHES: LazyLock<Mutex<HashMap<(String, Pos), (f32, i64)>>> = LazyLock::new(Mutex::default);

/// Ticks after which a rope neither of whose ends reports is dropped from the table.
const FORGET: i64 = 200;

fn is_end(name: &str) -> bool {
    name == ROPE_CONNECTOR || name == ROPE_WINCH
}

/// The length a rope has now: its winch's (it reels), else its first end's.
fn length_of(ends: &[Option<End>; 2]) -> Option<f64> {
    let a = ends[0].as_ref()?;
    let b = ends[1].as_ref()?;
    Some(if b.winch && !a.winch { b.length } else { a.length })
}

// --- the physics (from `joints::step`) ------------------------------------------------------------------------------

pub(super) fn step(world: &mut SableWorld, ships: &HashMap<u64, Ship>, dimension: &str, now: i64) {
    let mut ropes = lock(&ROPES);
    if ropes.ends.is_empty() {
        return;
    }
    let mut snapped = Vec::new();
    let mut distances = Vec::new();
    for (id, ends) in &ropes.ends {
        let (Some(a), Some(b)) = (&ends[0], &ends[1]) else { continue };
        if a.dimension != dimension || b.dimension != dimension || now - a.seen > 2 || now - b.seen > 2 {
            continue;
        }
        let Some(length) = length_of(ends) else { continue };
        let (Some((pa, va)), Some((pb, vb))) =
            (world_point(a.at, DVec3::ZERO, ships, Some(&*world)), world_point(b.at, DVec3::ZERO, ships, Some(&*world)))
        else {
            continue;
        };
        let line = pb - pa;
        let distance = line.length();
        distances.push((*id, distance));
        if rules::rope_snaps(length, distance) {
            snapped.push(*id);
            continue;
        }
        if distance < 1e-6 {
            continue;
        }
        let body = |at: Parent| match at {
            Parent::Ship(ship, _) => ships.get(&ship).map(|s| s.body).filter(|b| world.body_kind(*b) == Some(BodyKind::Dynamic)),
            Parent::World(_) => None,
        };
        let (ba, bb) = (body(a.at), body(b.at));
        if ba.is_none() && bb.is_none() || ba == bb {
            continue;
        }
        let inverse = |b: Option<BodyId>| b.and_then(|b| world.state(b)).map_or(0.0, |s| if s.mass > 0.0 { 1.0 / s.mass } else { 0.0 });
        let reduced = 1.0 / (inverse(ba) + inverse(bb)).max(1e-9);
        let n = line / distance;
        let pull = rules::rope_pull(length, distance, (vb - va).dot(n), reduced, create_kinetics::rules::airship::TICK);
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
    for (id, d) in distances {
        ropes.seen_distance.insert(id, d);
    }
    for id in snapped {
        ropes.ends.remove(&id);
        ropes.seen_distance.remove(&id);
        ropes.snapped.insert(id);
    }
}

/// The ropes of `dimension` whose two ends ticked lately, as its clients draw them (`airship/draw.rs`): an end on a
/// ship is told by the ship's anchor, which the client draws the ship from. A ship with no anchor yet hides its ropes.
pub(in crate::machines::airship) fn lines(dimension: &str, now: i64) -> Vec<create_kinetics::rules::airship_draw::RopeLine> {
    use create_kinetics::rules::airship_draw::{RopeEnd, RopeLine};
    let live: Vec<(u64, f64, [Parent; 2])> = {
        let mut ropes = lock(&ROPES);
        if ropes.ends.is_empty() {
            return Vec::new();
        }
        // Ropes both of whose ends were broken or unloaded: an end that loads again reports itself.
        if now % FORGET == 0 {
            ropes.ends.retain(|_, ends| ends.iter().flatten().any(|e| e.dimension != dimension || now - e.seen <= FORGET));
            let Ropes { ends, seen_distance, .. } = &mut *ropes;
            seen_distance.retain(|id, _| ends.contains_key(id));
        }
        ropes
            .ends
            .iter()
            .filter_map(|(id, ends)| {
                let (Some(a), Some(b)) = (&ends[0], &ends[1]) else { return None };
                let fresh = |e: &End| e.dimension == dimension && now - e.seen <= 2;
                (fresh(a) && fresh(b)).then(|| (*id, length_of(ends).unwrap_or(a.length), [a.at, b.at]))
            })
            .collect()
    };
    if live.is_empty() {
        return Vec::new();
    }
    let ships = lock(&SHIPS);
    let end = |at: Parent| match at {
        Parent::World(p) => Some(RopeEnd::World(p)),
        Parent::Ship(id, local) => ships.get(&id).and_then(|s| s.anchor).map(|anchor| RopeEnd::Ship { anchor, local }),
    };
    let mut out: Vec<RopeLine> = live
        .into_iter()
        .filter_map(|(id, length, [a, b])| Some(RopeLine { id, length, ends: [end(a)?, end(b)?] }))
        .collect();
    out.sort_by_key(|r| r.id);
    out
}

/// A rope as it hangs now: where each end is and how fast it moves (blocks a second), and its length.
pub(super) struct Span {
    pub id: u64,
    pub ends: [(DVec3, DVec3); 2],
    pub length: f64,
}

/// The ropes of `dimension` whose two ends ticked lately, or only rope `id`.
pub(super) fn spans(dimension: &str, now: i64, id: Option<u64>) -> Vec<Span> {
    let live: Vec<(u64, f64, [Parent; 2])> = {
        let ropes = lock(&ROPES);
        let fresh = |e: &End| e.dimension == dimension && now - e.seen <= 2;
        ropes
            .ends
            .iter()
            .filter(|(rope, _)| id.is_none_or(|id| id == **rope))
            .filter_map(|(rope, ends)| {
                let (Some(a), Some(b)) = (&ends[0], &ends[1]) else { return None };
                (fresh(a) && fresh(b)).then(|| (*rope, length_of(ends).unwrap_or(a.length), [a.at, b.at]))
            })
            .collect()
    };
    if live.is_empty() {
        return Vec::new();
    }
    let levels = lock(&super::super::LEVELS);
    let ships = lock(&SHIPS);
    let world = levels.get(dimension).and_then(|l| l.world.as_ref());
    let point = |at| world_point(at, DVec3::ZERO, &ships, world);
    live.into_iter().filter_map(|(id, length, [a, b])| Some(Span { id, ends: [point(a)?, point(b)?], length })).collect()
}

/// A ship's winch at `pos` turned at `rpm` this tick (0 for one standing still, which the client has to hear of too).
fn note_winch(dimension: &str, pos: Pos, rpm: f32, now: i64) {
    lock(&WINCHES).insert((dimension.to_owned(), pos), (rpm, now));
}

/// The winches of the ship whose plot is at `origin`, by their cell of it, with their speed: for the client's drawing
/// (`airship/draw.rs`).
pub(in crate::machines::airship) fn winches(dimension: &str, origin: Pos, now: i64) -> Vec<(Pos, f32)> {
    let mut winches = lock(&WINCHES);
    if winches.is_empty() {
        return Vec::new();
    }
    // One that is gone, or not loaded, no longer ticks.
    winches.retain(|(d, _), (_, seen)| d != dimension || now - *seen <= 2);
    let mut out: Vec<(Pos, f32)> = winches
        .iter()
        .filter(|((d, _), _)| d == dimension)
        .filter_map(|((_, pos), (rpm, _))| Some((plots::from_plot(origin, *pos)?, *rpm)))
        .collect();
    out.sort_by_key(|(local, _)| *local);
    out
}

/// For `/shipjoints`: the ropes with an end that reports, and whether the other one does.
pub(super) fn describe(dimension: &str, now: i64) -> Vec<String> {
    let ropes = lock(&ROPES);
    let mut ids: Vec<&u64> = ropes.ends.keys().collect();
    ids.sort();
    let mut out = Vec::new();
    for id in ids {
        let ends = &ropes.ends[id];
        let (Some(a), Some(b)) = (&ends[0], &ends[1]) else { continue };
        let silent = [a, b].iter().filter(|e| now - e.seen > 2).count();
        if a.dimension != dimension || silent == 2 {
            continue;
        }
        out.push(format!(
            "  rope {id}: {} to {}, length {:.2}, distance {:.2}{}",
            if a.winch { "winch" } else { "connector" },
            if b.winch { "winch" } else { "connector" },
            length_of(ends).unwrap_or(0.0),
            ropes.seen_distance.get(id).copied().unwrap_or(f64::NAN),
            if silent == 1 { ", one end not heard from" } else { "" }
        ));
    }
    out
}

// --- an end's block entity ------------------------------------------------------------------------------------------------

pub(super) fn block_entity(event: &BlockEntityEvent<'_>) -> Option<(String, Compound)> {
    if !is_end(event.block) {
        return None;
    }
    let mut nbt = if event.block == ROPE_WINCH { kinetic::new_entity() } else { Compound::new() };
    nbt.insert(ID.into(), Tag::Long(0));
    Some((event.block.to_owned(), nbt))
}

fn clear(nbt: &mut Compound) {
    nbt.insert(ID.into(), Tag::Long(0));
}

/// An end's place as saved: a world block's three coordinates, or a ship's id (two halves) and the cell of it.
fn place_tag(at: Parent) -> Tag {
    Tag::IntArray(match at {
        Parent::World(p) => p.to_vec(),
        Parent::Ship(id, [x, y, z]) => vec![(id >> 32) as i32, id as i32, x, y, z],
    })
}

fn place_of(nbt: &Compound) -> Option<Parent> {
    match util::get(nbt, OTHER) {
        Some(Tag::IntArray(v)) => match v[..] {
            [x, y, z] => Some(Parent::World([x, y, z])),
            [high, low, x, y, z] => Some(Parent::Ship(u64::from(high as u32) << 32 | u64::from(low as u32), [x, y, z])),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the end of rope `id` that was at `at` is gone for good: its block is loaded and holds the rope no more. A
/// chunk or ship that isn't loaded tells nothing.
fn gone(host: &dyn Host, dimension: &str, at: Parent, id: u64) -> bool {
    let Some(cell) = level_cell(at) else { return false };
    if !host.chunk_is_loaded(dimension, [cell[0] >> 4, cell[2] >> 4]) {
        return false;
    }
    host.mod_block_entity(cell).is_none_or(|e| util::long(&e.nbt, ID) as u64 != id)
}

pub(super) fn tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    let winch = event.entity.id == ROPE_WINCH;
    let mut rpm = 0.0f32;
    if winch {
        let Some(facing) = util::facing(&*host, pos, "facing") else { return };
        let along_first = host.block_property(pos, "axis_along_first").as_deref() == Some("true");
        let node = Node { impact: create_kinetics::rules::airship_config::current().rope_winch_impact as f32, ..Node::passive(Kind::shafts(&shaft_faces(facing, along_first))) };
        let Some((speed, changed)) = kinetic::tick(host, pos, event.entity, node) else { return };
        rpm = speed;
        if changed {
            host.block_entity_sync(pos);
        }
    }
    if host.window() {
        return;
    }
    let dimension = host.dimension().to_owned();
    let now = util::game_time(&*host);
    let id = util::long(&event.entity.nbt, ID) as u64;
    if id == 0 && !winch {
        return;
    }
    let Some(at) = locate(&dimension, pos) else { return };
    if winch && matches!(at, Parent::Ship(..)) {
        note_winch(&dimension, pos, rpm, now);
    }
    if id == 0 {
        return;
    }
    let end = usize::from(matches!(util::get(&event.entity.nbt, END), Some(Tag::Int(1))));
    let mut length = double(&event.entity.nbt, LENGTH).clamp(rules::ROPE_MIN, rules::rope_range());
    if winch && rpm != 0.0 {
        length = rules::winch_reel(length, f64::from(rpm));
        event.entity.nbt.insert(LENGTH.into(), Tag::Double(length.to_bits()));
    }
    let (lonely, other) = {
        let mut ropes = lock(&ROPES);
        if ropes.snapped.remove(&id) {
            drop(ropes);
            clear(&mut event.entity.nbt);
            return;
        }
        let ends = ropes.ends.entry(id).or_insert([None, None]);
        ends[end] = Some(End { dimension: dimension.clone(), at, winch, length, seen: now });
        let lonely = ends[1 - end].as_ref().is_none_or(|other| now - other.seen > 2);
        let other = ends[1 - end].as_ref().map(|other| other.at);
        // Between two world blocks no ship's step looks at the rope, so the second end does.
        if let (false, 1, Parent::World(a), Some(Parent::World(b)), Some(length)) = (lonely, end, at, other, length_of(ends)) {
            let distance = (0..3).map(|i| f64::from(a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
            ropes.seen_distance.insert(id, distance);
            if rules::rope_snaps(length, distance) {
                ropes.ends.remove(&id);
                ropes.seen_distance.remove(&id);
                drop(ropes);
                clear(&mut event.entity.nbt);
                if let Some(cell) = level_cell(Parent::World(b)) {
                    host.change_mod_block_entity(cell, &mut |e| clear(&mut e.nbt));
                }
                return;
            }
        }
        (lonely, other)
    };
    if let (false, Some(other)) = (lonely, other) {
        let place = place_tag(other);
        if util::get(&event.entity.nbt, OTHER) != Some(&place) {
            event.entity.nbt.insert(OTHER.into(), place);
        }
    }
    // An end whose partner is gone (broken, or the rope cut) lets go after a while; one whose partner is only unloaded
    // keeps the rope (it used to let go of it 5 s after a player flew off).
    let missing = match util::get(&event.entity.nbt, "RopeLonely") {
        Some(Tag::Int(m)) => *m,
        _ => 0,
    };
    let next = if lonely { (missing + 1).min(rules::SPRING_PATIENCE as i32 + 1) } else { 0 };
    let overdue = i64::from(next) > rules::SPRING_PATIENCE && (next != missing || now % 20 == 0);
    if overdue && other.or_else(|| place_of(&event.entity.nbt)).is_none_or(|at| gone(&*host, &dimension, at, id)) {
        lock(&ROPES).ends.remove(&id);
        clear(&mut event.entity.nbt);
        event.entity.nbt.insert("RopeLonely".into(), Tag::Int(0));
    } else if next != missing {
        event.entity.nbt.insert("RopeLonely".into(), Tag::Int(next));
    }
}

// --- clicks -------------------------------------------------------------------------------------------------------------

/// A click with a Rope Coupling or shears on a rope end `name` at `at`. True when taken.
pub(super) fn clicked(host: &mut dyn Host, at: Parent, name: &str, item: &str, who: u128) -> bool {
    if !is_end(name) || (item != ROPE_COUPLING && item != SHEARS) {
        return false;
    }
    let now = util::game_time(&*host);
    if !first_this_tick(who, now) || repeat_on(who, at, now) {
        return true;
    }
    let dimension = host.dimension().to_owned();
    if item == SHEARS {
        cut(host, at);
        return true;
    }
    let first = lock(&PICKS).remove(&who).filter(|p| p.dimension == dimension && now - p.time <= rules::MERGE_PATIENCE);
    let Some(first) = first else {
        lock(&PICKS).insert(who, Pick { dimension, at, name: name.to_owned(), time: now });
        say(host, who, "simulated.rope.first", "First end selected", vec![]);
        return true;
    };
    let distance = {
        let levels = lock(&super::super::LEVELS);
        let ships = lock(&SHIPS);
        let world = levels.get(&dimension).and_then(|l| l.world.as_ref());
        match (world_point(first.at, DVec3::ZERO, &ships, world), world_point(at, DVec3::ZERO, &ships, world)) {
            (Some((a, _)), Some((b, _))) => (b - a).length(),
            _ => f64::INFINITY,
        }
    };
    let length = match rules::rope_length(&first.name, name, first.at == at, distance) {
        Ok(l) => l,
        Err(r) => {
            say(host, who, r.key(), r.english(), vec![]);
            // The first end stays chosen when the same block is clicked again: that is most often the same click heard
            // late (past `repeat_on`'s window), and losing the first end made the next click a new first end.
            if first.at == at {
                lock(&PICKS).insert(who, first);
            }
            return true;
        }
    };
    // One rope an end: a new one replaces the old.
    cut(host, first.at);
    cut(host, at);
    let id = super::new_id();
    for (i, end) in [first.at, at].into_iter().enumerate() {
        let Some(cell) = level_cell(end) else { continue };
        host.change_mod_block_entity(cell, &mut |e| {
            e.nbt.insert(ID.into(), Tag::Long(id as i64));
            e.nbt.insert(END.into(), Tag::Int(i as i32));
            e.nbt.insert(LENGTH.into(), Tag::Double(length.to_bits()));
        });
    }
    let creative = host.server_players().iter().any(|p| p.uuid == who && p.game_mode == util::CREATIVE);
    if !creative {
        host.take_items(ROPE_COUPLING, 1);
    }
    say(host, who, "simulated.rope.tied", "Rope tied (%sm)", vec![crate::compat::Text::literal(format!("{length:.1}"))]);
    true
}

/// The rope at end `at` goes, at both ends.
fn cut(host: &mut dyn Host, at: Parent) {
    let Some(cell) = level_cell(at) else { return };
    let Some(entity) = host.mod_block_entity(cell) else { return };
    let id = util::long(&entity.nbt, ID) as u64;
    if id == 0 {
        return;
    }
    let others: Vec<Parent> = {
        let mut ropes = lock(&ROPES);
        let ends = ropes.ends.remove(&id);
        ropes.snapped.insert(id);
        ends.map(|e| e.iter().flatten().map(|e| e.at).collect()).unwrap_or_default()
    };
    for end in std::iter::once(at).chain(others) {
        if let Some(c) = level_cell(end) {
            host.change_mod_block_entity(c, &mut |e| clear(&mut e.nbt));
        }
    }
}

/// A click on a world block with a Rope Coupling or shears.
pub(super) fn right_click_block(host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
    if host.window() {
        return Flow::Continue;
    }
    let Some(player) = host.acting_player() else { return Flow::Continue };
    let Some(held) = host.held_stack(player.uuid) else { return Flow::Continue };
    let item = held.item.to_string();
    if item != ROPE_COUPLING && item != SHEARS {
        return Flow::Continue;
    }
    let name = host.block(event.pos);
    if !is_end(&name) {
        return Flow::Continue;
    }
    // The off hand's turn of a click already taken here comes a tick or two later: it is no second click (which would
    // be refused as "Same block position!" and drop the first end).
    if util::click_repeated(&*host, player.uuid, event.pos) {
        return Flow::Cancel;
    }
    let dimension = host.dimension().to_owned();
    let Some(at) = locate(&dimension, event.pos) else { return Flow::Continue };
    if clicked(host, at, &name, &item, player.uuid) {
        util::click_taken(&*host, player.uuid, event.pos);
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ships_winches_are_told_by_their_cell_with_their_speed() {
        let (dimension, origin) = ("test:winches", [30_000_000, 100, 0]);
        let cell = |x: i32| [origin[0] + x, origin[1] + 1, origin[2]];
        note_winch(dimension, cell(2), 32.0, 10);
        note_winch(dimension, cell(1), -16.0, 10);
        note_winch(dimension, [0, 64, 0], 8.0, 10);
        assert_eq!(winches(dimension, origin, 11), vec![([1, 1, 0], -16.0), ([2, 1, 0], 32.0)]);
        note_winch(dimension, cell(2), 0.0, 12);
        note_winch(dimension, cell(1), -16.0, 12);
        assert_eq!(winches(dimension, origin, 12), vec![([1, 1, 0], -16.0), ([2, 1, 0], 0.0)]);
        assert!(winches(dimension, origin, 20).is_empty(), "not heard from since");
    }

    #[test]
    fn an_ends_place_is_saved_and_read_back() {
        for at in [Parent::World([-3, 64, 29_000_000]), Parent::Ship(0xF000_0001_8000_0003, [-1, 2, -300])] {
            let mut nbt = Compound::new();
            assert_eq!(place_of(&nbt), None);
            nbt.insert(OTHER.into(), place_tag(at));
            assert_eq!(place_of(&nbt), Some(at));
        }
    }
}
