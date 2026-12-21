//! Simulated's ropes: the Rope Connector, the Rope Winch and the Rope Coupling that ties them (`docs`: "Right-Clicking
//! a Rope Winch and Connector with a Rope Coupling will attach them together", "A pair of Rope Connectors can be
//! attached with Rope", "A pair of Rope Winches cannot connect", "When given Rotational Force, Rope Winches reel in and
//! out the attached rope", "Shears can be used to remove the Rope").
//!
//! A rope holds its two ends (in the world or on ships) no further apart than its length, and pulls nothing while
//! slack ([`rules::rope_pull`]). Its length is the ends' distance when tied (at most 40 blocks, `config`); a winch
//! reels a block of it per turn of its shaft (`assumed`). Stretched 25 blocks past its length (`config`), it snaps
//! (`assumed`: what the stretch limit does). Each end's block entity keeps the rope's id, which end it is, and the
//! length; ends report where they are each tick, as springs do.
//!
//! The client draws each rope from what [`lines`] tells it (`airship/draw.rs`): a placeholder strand hanging by its slack.
//!
//! Not ported: sliding down it with a wrench (the zipline).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use cogtopia_physics_api::{BodyId, BodyKind, ForceSink};
use create_kinetics::rules::airship_joints::{self as rules, ROPE_CONNECTOR, ROPE_COUPLING, ROPE_WINCH};
use create_kinetics::rules::fluid_valve::shaft_faces;
use create_kinetics::{Kind, Node};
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
        let ropes = lock(&ROPES);
        if ropes.ends.is_empty() {
            return Vec::new();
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

pub(super) fn describe(dimension: &str) -> Vec<String> {
    let ropes = lock(&ROPES);
    let mut ids: Vec<&u64> = ropes.ends.keys().collect();
    ids.sort();
    let mut out = Vec::new();
    for id in ids {
        let ends = &ropes.ends[id];
        let (Some(a), Some(b)) = (&ends[0], &ends[1]) else { continue };
        if a.dimension != dimension {
            continue;
        }
        out.push(format!(
            "  rope {id}: {} to {}, length {:.2}, distance {:.2}",
            if a.winch { "winch" } else { "connector" },
            if b.winch { "winch" } else { "connector" },
            length_of(ends).unwrap_or(0.0),
            ropes.seen_distance.get(id).copied().unwrap_or(f64::NAN)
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
    let id = util::long(&event.entity.nbt, ID) as u64;
    if id == 0 {
        return;
    }
    let end = usize::from(matches!(util::get(&event.entity.nbt, END), Some(Tag::Int(1))));
    let dimension = host.dimension().to_owned();
    let Some(at) = locate(&dimension, pos) else { return };
    let now = util::game_time(&*host);
    let mut length = double(&event.entity.nbt, LENGTH).clamp(rules::ROPE_MIN, rules::rope_range());
    if winch && rpm != 0.0 {
        length = rules::winch_reel(length, f64::from(rpm));
        event.entity.nbt.insert(LENGTH.into(), Tag::Double(length.to_bits()));
    }
    let lonely = {
        let mut ropes = lock(&ROPES);
        if ropes.snapped.remove(&id) {
            drop(ropes);
            clear(&mut event.entity.nbt);
            return;
        }
        let ends = ropes.ends.entry(id).or_insert([None, None]);
        ends[end] = Some(End { dimension, at, winch, length, seen: now });
        ends[1 - end].as_ref().is_none_or(|other| now - other.seen > 2)
    };
    // An end whose partner is gone (broken, or the rope cut) lets go after a while.
    let missing = match util::get(&event.entity.nbt, "RopeLonely") {
        Some(Tag::Int(m)) => *m,
        _ => 0,
    };
    let next = if lonely { missing + 1 } else { 0 };
    if i64::from(next) > rules::SPRING_PATIENCE {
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
