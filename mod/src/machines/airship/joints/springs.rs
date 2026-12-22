//! Simulated's Spring (`simulated:spring`, the block and its item): "Connects two blocks with a spring" (`docs`).
//!
//! A click with a spring on a block's face, then on another's (in the world or on a ship), puts a spring block in
//! front of each face and joins them: the two ends pull together when stretched past the spring's length and push
//! apart when squeezed (Hooke's law, [`rules::spring_pull_capped`]), on whichever ships they are on. Its length is the
//! ends' distance when made; a click with a spring on an end lengthens it, sneaking shortens it, and a wrench steps
//! its strength through the block's three sizes (`docs`, its tooltip; `data`, its `size` states).
//!
//! Each end's block entity keeps the spring's id, which end it is, and the length; ends report where they are each
//! tick (as a swivel bearing does), and an end whose partner stops reporting for 5 s breaks off (`assumed`).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use cogtopia_physics_api::{BodyKind, ForceSink};
use create_kinetics::rules::airship_joints::{self as rules, SpringRefusal};
use create_kinetics::rules::airship_plot as plots;
use create_kinetics::rules::contraption::State;
use create_kinetics::{Dir, Pos};
use glam::DVec3;
use sable_core::SableWorld;

use crate::compat::{BlockEntityEvent, BlockEntityTickEvent, Compound, Flow, Host, RightClickBlockEvent, Tag, Text};
use crate::machines::contraption as engine;
use crate::util;

use super::super::{LEVELS, SHIPS, Ship, lock};
use super::{Parent, add, dvec, locate};

pub use rules::SPRING;

const ID: &str = "Spring";
const END: &str = "End";
const REST: &str = "Rest";

/// One end, as it last reported.
#[derive(Clone, Debug)]
struct End {
    dimension: String,
    at: Parent,
    size: String,
    rest: f64,
    seen: i64,
}

static SPRINGS: LazyLock<Mutex<HashMap<u64, [Option<End>; 2]>>> = LazyLock::new(Mutex::default);

/// A first click waiting for its second, by player: where the face is, and when.
struct Pick {
    dimension: String,
    at: Parent,
    face: Dir,
    time: i64,
}

static PICKS: LazyLock<Mutex<HashMap<u128, Pick>>> = LazyLock::new(Mutex::default);
/// The game time of each player's last spring click: a click both the ship's and the world's hook see counts once.
static LAST: LazyLock<Mutex<HashMap<u128, i64>>> = LazyLock::new(Mutex::default);

pub(super) fn say(host: &mut dyn Host, who: u128, key: &str, english: &str, args: Vec<Text>) {
    host.action_bar(who, Text::translate_with_fallback(key, english, args));
}

pub(super) fn double(nbt: &Compound, key: &str) -> f64 {
    match util::get(nbt, key) {
        Some(Tag::Double(bits)) => f64::from_bits(*bits),
        _ => 0.0,
    }
}

/// Where a place is in the level now: a world cell, or a ship's cell in its plot. `None` for a ship without a live plot.
pub(super) fn level_cell(at: Parent) -> Option<Pos> {
    match at {
        Parent::World(p) => Some(p),
        Parent::Ship(id, local) => {
            let ships = lock(&SHIPS);
            let origin = ships.get(&id)?.plot.as_ref().filter(|p| p.live)?.origin;
            Some(plots::to_plot(origin, local))
        }
    }
}

/// A point of a cell (its centre plus `offset`) in the world now, with its speed.
pub(super) fn world_point(at: Parent, offset: DVec3, ships: &HashMap<u64, Ship>, world: Option<&SableWorld>) -> Option<(DVec3, DVec3)> {
    match at {
        Parent::World(p) => Some((dvec(p) + DVec3::splat(0.5) + offset, DVec3::ZERO)),
        Parent::Ship(id, local) => {
            let world = world?;
            let body = ships.get(&id)?.body;
            let (position, rotation) = world.body_world_transform(body)?;
            let point = position + rotation * (dvec(local) + DVec3::splat(0.5) + offset);
            let s = world.state(body)?;
            let com = world.centre_of_mass(body).unwrap_or(position);
            Some((point, s.linear_velocity + s.angular_velocity.cross(point - com)))
        }
    }
}

// --- the physics (from `joints::step`, LEVELS and SHIPS held) --------------------------------------------------------

pub(super) fn step(world: &mut SableWorld, ships: &HashMap<u64, Ship>, dimension: &str, now: i64) {
    let springs = lock(&SPRINGS);
    if springs.is_empty() {
        return;
    }
    for ends in springs.values() {
        let (Some(a), Some(b)) = (&ends[0], &ends[1]) else { continue };
        if a.dimension != dimension || b.dimension != dimension || now - a.seen > 2 || now - b.seen > 2 {
            continue;
        }
        let (Some((pa, va)), Some((pb, vb))) = (world_point(a.at, DVec3::ZERO, ships, Some(&*world)), world_point(b.at, DVec3::ZERO, ships, Some(&*world)))
        else {
            continue;
        };
        let body = |at: Parent| match at {
            Parent::Ship(id, _) => ships.get(&id).map(|s| s.body).filter(|b| world.body_kind(*b) == Some(BodyKind::Dynamic)),
            Parent::World(_) => None,
        };
        let (ba, bb) = (body(a.at), body(b.at));
        if ba.is_none() && bb.is_none() || ba == bb {
            continue;
        }
        let inverse = |b: Option<cogtopia_physics_api::BodyId>| b.and_then(|b| world.state(b)).map_or(0.0, |s| if s.mass > 0.0 { 1.0 / s.mass } else { 0.0 });
        let reduced = 1.0 / (inverse(ba) + inverse(bb)).max(1e-9);
        let line = pb - pa;
        let distance = line.length();
        if distance < 1e-6 {
            continue;
        }
        let n = line / distance;
        let stiffness = rules::spring_stiffness(&a.size).max(rules::spring_stiffness(&b.size));
        let pull = rules::spring_pull_capped(stiffness, a.rest, distance, (vb - va).dot(n), reduced, create_kinetics::rules::airship::TICK);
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
}

// --- an end's block entity -----------------------------------------------------------------------------------------

pub(super) fn new_entity() -> Compound {
    let mut nbt = Compound::new();
    nbt.insert(ID.into(), Tag::Long(0));
    nbt.insert(END.into(), Tag::Int(0));
    nbt.insert(REST.into(), Tag::Double(rules::SPRING_MIN.to_bits()));
    nbt
}

pub(super) fn tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    if host.window() {
        return;
    }
    let pos = event.pos;
    let id = util::long(&event.entity.nbt, ID) as u64;
    if id == 0 {
        return;
    }
    let end = usize::from(matches!(util::get(&event.entity.nbt, END), Some(Tag::Int(1))));
    let dimension = host.dimension().to_owned();
    let Some(at) = locate(&dimension, pos) else { return };
    let now = util::game_time(&*host);
    let size = host.block_property(pos, "size").unwrap_or_else(|| "small".into());
    let rest = double(&event.entity.nbt, REST).clamp(rules::SPRING_MIN, rules::SPRING_MAX);
    let lonely = {
        let mut springs = lock(&SPRINGS);
        let ends = springs.entry(id).or_insert([None, None]);
        ends[end] = Some(End { dimension, at, size, rest, seen: now });
        ends[1 - end].as_ref().is_none_or(|other| now - other.seen > 2)
    };
    if lonely {
        let missing = match util::get(&event.entity.nbt, "Lonely") {
            Some(Tag::Int(m)) => *m + 1,
            _ => 1,
        };
        if i64::from(missing) > rules::SPRING_PATIENCE {
            lock(&SPRINGS).remove(&id);
            // Dropped where the block is seen: on a ship that is where the ship is, not its plot.
            let at = crate::machines::airship::ship_frame(host.dimension(), pos).map_or(util::centre(pos), |f| f.position);
            for stack in host.destroy_block(pos, None, true).unwrap_or_default() {
                let _ = util::spawn_item(host, at, &stack, [0.0; 3], 10);
            }
        } else {
            event.entity.nbt.insert("Lonely".into(), Tag::Int(missing));
        }
    } else if !matches!(util::get(&event.entity.nbt, "Lonely"), None | Some(Tag::Int(0))) {
        event.entity.nbt.insert("Lonely".into(), Tag::Int(0));
    }
}

// --- clicks ------------------------------------------------------------------------------------------------------------

/// `assumed`: ticks in which a click on the same block is the same click heard again: the off hand's turn of it (a
/// tick or more late on a busy server, past `util::click_repeated`'s window) or the button held down.
const SAME_CLICK: i64 = 10;

/// The last block each player's spring, rope, glue or staff click acted on, and when.
static LAST_TARGET: LazyLock<Mutex<HashMap<u128, (Parent, i64)>>> = LazyLock::new(Mutex::default);

/// Whether a click by `who` on `at` is the one before it heard again (see [`SAME_CLICK`]); records it either way, so a
/// held button stays one click. A second end clicked on the same block as the first is this, not "Same block
/// position!": that refusal is for a second click made on purpose, after the window.
pub(super) fn repeat_on(who: u128, at: Parent, now: i64) -> bool {
    let mut last = lock(&LAST_TARGET);
    let repeat = last.get(&who).is_some_and(|(p, t)| *p == at && (0..=SAME_CLICK).contains(&(now - *t)));
    last.insert(who, (at, now));
    repeat
}

/// Counts a player's spring click once a tick (the ship's hook and the world's may both see it).
pub(super) fn first_this_tick(who: u128, now: i64) -> bool {
    let mut last = lock(&LAST);
    if last.get(&who) == Some(&now) {
        return false;
    }
    last.insert(who, now);
    true
}

/// A click with a spring or a wrench on block `cell` (in the world or on a ship, `at`), face `face`; `name` is the
/// block. True when taken.
pub(super) fn clicked(host: &mut dyn Host, at: Parent, name: &str, face: Dir, item: &str, who: u128) -> bool {
    let wrench = item == util::WRENCH;
    if item != SPRING && !(wrench && name == SPRING) {
        return false;
    }
    let now = util::game_time(&*host);
    if !first_this_tick(who, now) || repeat_on(who, at, now) {
        return true;
    }
    let dimension = host.dimension().to_owned();
    if name == SPRING {
        let sneaking = host.server_players().iter().any(|p| p.uuid == who && p.sneaking);
        adjust(host, at, wrench, sneaking, who);
        return true;
    }
    let Some(cell) = level_cell(at) else { return true };
    let front = add(cell, face.normal());
    // `assumed`: a face has support when its block is solid; the cell in front must be free for the spring block.
    if !engine::solid(&State::parse(name)) {
        say(host, who, SpringRefusal::NoSupport.key(), SpringRefusal::NoSupport.english(), vec![]);
        return true;
    }
    if !matches!(host.block(front).as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air") {
        say(host, who, SpringRefusal::BlockExists.key(), SpringRefusal::BlockExists.english(), vec![]);
        return true;
    }
    let first = lock(&PICKS).remove(&who).filter(|p| p.dimension == dimension && now - p.time <= rules::MERGE_PATIENCE);
    let Some(first) = first else {
        lock(&PICKS).insert(who, Pick { dimension, at, face, time: now });
        say(host, who, "simulated.spring.first", "First end selected", vec![]);
        return true;
    };
    if first.at == at {
        // The first end stays chosen: a click heard again late (past `repeat_on`'s window) mustn't lose it.
        say(host, who, SpringRefusal::SameBlock.key(), SpringRefusal::SameBlock.english(), vec![]);
        lock(&PICKS).insert(who, first);
        return true;
    }
    let ends = [(first.at, first.face), (at, face)];
    // The two spring blocks' places and their centres in the world now.
    let fronts: Vec<Parent> = ends
        .iter()
        .map(|(p, f)| match *p {
            Parent::World(c) => Parent::World(add(c, f.normal())),
            Parent::Ship(id, local) => Parent::Ship(id, add(local, f.normal())),
        })
        .collect();
    let distance = {
        let levels = lock(&LEVELS);
        let ships = lock(&SHIPS);
        let world = levels.get(&dimension).and_then(|l| l.world.as_ref());
        match (world_point(fronts[0], DVec3::ZERO, &ships, world), world_point(fronts[1], DVec3::ZERO, &ships, world)) {
            (Some((a, _)), Some((b, _))) => (b - a).length(),
            _ => f64::INFINITY,
        }
    };
    let rest = match rules::spring_rest(distance) {
        Ok(r) => r,
        Err(r) => {
            say(host, who, r.key(), r.english(), vec![]);
            return true;
        }
    };
    let id = super::new_id();
    for (i, (front, (_, f))) in fronts.iter().zip(ends).enumerate() {
        let Some(cell) = level_cell(*front) else { continue };
        let state = State::parse(&format!("{SPRING}[facing={},size=small]", f.name()));
        if !engine::place_state(host, cell, &state) {
            continue;
        }
        let mut nbt = new_entity();
        nbt.insert(ID.into(), Tag::Long(id as i64));
        nbt.insert(END.into(), Tag::Int(i as i32));
        nbt.insert(REST.into(), Tag::Double(rest.to_bits()));
        let dim = host.dimension().to_owned();
        host.set_block_tag(&dim, cell, Tag::Compound(nbt));
        host.block_entity_sync(cell);
    }
    let creative = host.server_players().iter().any(|p| p.uuid == who && p.game_mode == util::CREATIVE);
    if !creative {
        host.take_items(SPRING, 1);
    }
    say(host, who, "simulated.spring.attached", "Spring attached (%sm)", vec![Text::literal(format!("{rest:.1}"))]);
    true
}

/// A wrench (the next size) or a spring (longer; sneaking, shorter) on an end: both ends change.
fn adjust(host: &mut dyn Host, at: Parent, wrench: bool, sneaking: bool, who: u128) {
    let Some(cell) = level_cell(at) else { return };
    let Some(entity) = host.mod_block_entity(cell) else { return };
    let id = util::long(&entity.nbt, ID) as u64;
    let rest = double(&entity.nbt, REST);
    let partner = lock(&SPRINGS).get(&id).map(|ends| ends.iter().flatten().map(|e| e.at).collect::<Vec<_>>()).unwrap_or_default();
    let mut cells = vec![cell];
    cells.extend(partner.into_iter().filter(|p| *p != at).filter_map(level_cell));
    if wrench {
        let size = host.block_property(cell, "size").unwrap_or_else(|| "small".into());
        let next = rules::next_size(&size);
        for c in cells {
            if host.block(c) == SPRING {
                host.set_block_property(c, "size", next);
            }
        }
        return;
    }
    let (length, limit) = rules::spring_adjust(rest, sneaking);
    for c in cells {
        host.change_mod_block_entity(c, &mut |e| {
            e.nbt.insert(REST.into(), Tag::Double(length.to_bits()));
        });
    }
    let shown = Text::literal(format!("{length:.1}"));
    match (limit, sneaking) {
        (true, true) => say(host, who, "simulated.spring.min_length", "Length at minimum (%sm)", vec![shown]),
        (true, false) => say(host, who, "simulated.spring.max_length", "Length at maximum (%sm)", vec![shown]),
        _ => say(host, who, "simulated.spring.new_length", "Length set to %sm", vec![shown]),
    }
}

/// A click on a world block: a spring or a wrench on a spring.
pub(super) fn right_click_block(host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
    if host.window() {
        return Flow::Continue;
    }
    let Some(player) = host.acting_player() else { return Flow::Continue };
    let Some(held) = host.held_stack(player.uuid) else { return Flow::Continue };
    let item = held.item.to_string();
    if item != SPRING && item != util::WRENCH {
        return Flow::Continue;
    }
    let name = host.block(event.pos);
    let Some(face) = Dir::from_normal(event.face) else { return Flow::Continue };
    // The off hand's turn of a click already taken here comes a tick or two later: it is no second click (which would
    // be refused as "Same block position!" and drop the first end).
    if util::click_repeated(&*host, player.uuid, event.pos) {
        return Flow::Cancel;
    }
    let dimension = host.dimension().to_owned();
    let Some(at) = locate(&dimension, event.pos) else { return Flow::Continue };
    if clicked(host, at, &name, face, &item, player.uuid) {
        util::click_taken(&*host, player.uuid, event.pos);
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

pub(super) fn block_entity(event: &BlockEntityEvent<'_>) -> Option<(String, Compound)> {
    (event.block == SPRING).then(|| (SPRING.to_owned(), new_entity()))
}

/// For `/shipjoints`: the springs whose two ends report, and the first clicks waiting.
pub(super) fn describe() -> Vec<String> {
    let springs = lock(&SPRINGS);
    let whole = springs.values().filter(|e| e[0].is_some() && e[1].is_some()).count();
    let picks = lock(&PICKS).len();
    let mut out = Vec::new();
    if whole > 0 || picks > 0 {
        out.push(format!("  {whole} spring(s), {picks} spring end(s) waiting for their second"));
    }
    out
}
