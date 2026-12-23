//! Simulated's Plunger Launcher (`simulated:plunger_launcher`; the rules and the evidence are
//! `create_kinetics::rules::plunger`).
//!
//! - **A click** fires a plunger: a `simulated:launched_plunger` entity (a thrown type of this port's, a copy of the
//!   snowball, drawn as its placeholder item), launched from the eye along the look (`spawn_projectile_from_rotation`)
//!   at 3 blocks a tick (`assumed`). It flies with gravity. Where it first hits a block it sticks, at that very point:
//!   a world block through the game's own impact (`projectile_impact`, cancelled, the entity removed), a flying ship's
//!   block by a ray along its last tick's move, since a ship is drawn where its anchor is and its real blocks are far
//!   off in its plot (each ship's cells walked in its own frame, and the structures' click ray; the nearer wins). It
//!   misses: one that flies past the range (64 blocks from where it was fired, `config`) or longer than 10 s, or hits a
//!   mob, is lost (`assumed`); one that hits its owner flies on.
//! - **Two plungers connect** ("Two fired Plungers will connect and pull attached blocks together"): the player's first
//!   plunger to stick waits, the second is tied to it by a rope as long as they are apart, which then reels in
//!   (`assumed`: 2 blocks a second, down to a block) and pulls what the ends are on together as a Rope Connector's rope
//!   does (`rules::airship_joints::rope_pull`): a ship to the world, or two ships to each other. Two world ends pull
//!   nothing. A rope stretched 25 blocks past its length snaps.
//! - **A sneaking click** removes all of the player's plungers, flying ones too ("Cleared launched plungers!").
//! - **Wear:** a shot drains a worn Backtank's air (`diving::owe_air`), or else wears the launcher, 100 shots
//!   (`config`).
//! - **Saved:** the stuck plungers and their ropes are a level attachment (`simulated:plungers`), with a token naming
//!   the world as the track graph's (`machines/track.rs`). A plunger on a ship keeps the ship's id, which the ship
//!   keeps across a restart. A ship set down or removed takes its plungers with it ([`forget`]); a rope whose ship is
//!   missing for 10 s (not brought back after a restart) goes too.
//! - **A broken block** lets its plunger go: a plunger on a world block that is gone (air, a fluid, or anything a block
//!   can be put in place of) is dropped, with its rope.
//!
//! Not ported: a stuck plunger and its rope aren't drawn (the entity is removed when it sticks, and a rope is drawn by
//! a block entity at one end, which a plain block hasn't); one still flying when the game stops is not tracked after
//! the restart (its impact is cancelled and it is removed).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use cogtopia_physics_api::{BodyId, BodyKind, ForceSink};
use create_kinetics::rules::airship_joints as joint_rules;
use create_kinetics::rules::plunger::{self as rules, Hit, LAUNCHED_PLUNGER, PLUNGER_LAUNCHER, Shot, Wear};
use create_kinetics::rules::trains::discovery::{self, Sync};
use glam::{DQuat, DVec3};
use sable_core::SableWorld;

use crate::compat::{
    AttachmentCodec, AttachmentType, Compound, Flow, HearsProjectileImpactsEvent, Holder, Host, Identifier,
    InventoryTickEvent, ItemStack, ProjectileImpactEvent, Tag,
};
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
#[derive(Clone, Debug, PartialEq)]
struct Pair {
    owner: u128,
    dimension: String,
    a: Plunger,
    b: Plunger,
    length: f64,
    distance: f64,
    /// Ticks an end's ship has been missing in a row (after a restart, until it is brought back).
    missing: u32,
}

/// What a dimension's saved attachment knows: the world's token, when it was last read, whether it is to be written.
#[derive(Default)]
struct Saved {
    token: i64,
    time: i64,
    dirty: bool,
}

#[derive(Default)]
struct Table {
    /// Each player's plunger waiting for its partner, with its dimension.
    waiting: HashMap<u128, (String, Plunger)>,
    pairs: Vec<Pair>,
    saved: HashMap<String, Saved>,
}

/// A plunger in flight: whose, where it was fired, where it was at the end of the last tick, and when.
#[derive(Clone, Debug)]
struct Flight {
    owner: u128,
    dimension: String,
    from: DVec3,
    last: DVec3,
    fired: i64,
}

static PLUNGERS: LazyLock<Mutex<Table>> = LazyLock::new(Mutex::default);
/// The plungers in flight, by entity id.
static FLYING: LazyLock<Mutex<HashMap<u32, Flight>>> = LazyLock::new(Mutex::default);
static FLYING_COUNT: AtomicUsize = AtomicUsize::new(0);
/// How many plungers are stuck (waiting or in pairs), for the idle tick's first check.
static STUCK_COUNT: AtomicUsize = AtomicUsize::new(0);
/// What the last shot did, for `/shipjoints` (tests).
static LAST_SHOT: LazyLock<Mutex<String>> = LazyLock::new(Mutex::default);
/// Shots waiting to be written to the held launcher, by player.
static WEAR: LazyLock<Mutex<HashMap<u128, u32>>> = LazyLock::new(Mutex::default);
static WEAR_COUNT: AtomicUsize = AtomicUsize::new(0);

/// `assumed`: a rope whose ship has been missing this long (not brought back after a restart) goes (10 s).
const MISSING_TICKS: u32 = 200;

const MAX_DAMAGE: &str = "minecraft:max_damage";

/// The level's plungers (`simulated:plungers`), saved with the level.
static SAVED: AttachmentType<Compound> = AttachmentType {
    namespace: "simulated",
    name: "plungers",
    default: Compound::new,
    codec: Some(AttachmentCodec { encode: |data| Ok(data.clone()), decode: |data| Ok(data.clone()) }),
    copy_on_death: false,
    sync: false,
};

fn counted(table: &Table) {
    STUCK_COUNT.store(table.waiting.len() + table.pairs.len(), Ordering::Relaxed);
}

fn set_dirty(table: &mut Table, dimension: &str) {
    table.saved.entry(dimension.to_owned()).or_default().dirty = true;
}

/// A ray from `eye` along `look` (of length 1) through a ship whose body is at `p`, turned `q`: the first of its
/// cells (`solid`, in the ship's frame, each a whole cube) it meets within `max`, how far, and the point hit from
/// that cell's centre (`rules::first_cell`).
fn hit_in_frame(eye: DVec3, look: DVec3, max: f64, p: DVec3, q: DQuat, solid: &dyn Fn([i32; 3]) -> bool) -> Option<([i32; 3], f64, DVec3)> {
    let inverse = q.inverse();
    let origin = inverse * (eye - p);
    let dir = inverse * look;
    let (cell, t) = rules::first_cell(origin.to_array(), dir.to_array(), max, solid)?;
    let centre = DVec3::new(f64::from(cell[0]), f64::from(cell[1]), f64::from(cell[2])) + DVec3::splat(0.5);
    Some((cell, t, origin + dir * t - centre))
}

/// The ship cell of `ship` a world point on its surface is on, nudged a little along the ray into the block, and the
/// point from that cell's centre (in the ship's frame, as `world_point` reads it back).
fn cell_at(ship: &Ship, world: Option<&SableWorld>, point: DVec3, look: DVec3) -> Option<([i32; 3], DVec3)> {
    let (p, q) = world.and_then(|w| w.body_world_transform(ship.body)).or(ship.prev)?;
    let local = q.inverse() * (point - p);
    let inside = q.inverse() * (point + look * 1e-3 - p);
    let c = inside.floor();
    let cell = [c.x as i32, c.y as i32, c.z as i32];
    let centre = DVec3::new(f64::from(cell[0]), f64::from(cell[1]), f64::from(cell[2])) + DVec3::splat(0.5);
    Some((cell, local - centre))
}

/// The flying ship's block a ray from `from` along `look` (of length 1) hits first within `max` (a plunger's move in a
/// tick): the plunger and how far, and a line for `/shipjoints` (what each way of looking found). Two ways: each ship's
/// cells walked in its own frame ([`hit_in_frame`]), and the structures' click ray (`structure_click::ray_structures`,
/// the outlines a click meets); the nearer wins. The physics world's ray cast isn't used: in the game it never
/// reported a ship's body.
fn ship_hit(host: &mut dyn Host, from: DVec3, look: DVec3, max: f64) -> (Option<(Plunger, f64)>, String) {
    let dimension = host.dimension().to_owned();
    let look = look.normalize_or_zero();
    let structure = crate::machines::structure_click::ray_structures(host.new_server(), from.to_array(), look.to_array(), max);
    let anchored = structure.and_then(|(controller, point, d)| {
        super::super::ship_of_anchor(&*host, controller).map(|id| (id, DVec3::from_array(point), d))
    });
    let levels = lock(&LEVELS);
    let ships = lock(&SHIPS);
    let world = levels.get(&dimension).and_then(|l| l.world.as_ref());
    let mut best: Option<(Plunger, f64)> = None;
    for (id, ship) in ships.iter() {
        if ship.dimension != dimension || ship.cells.is_empty() {
            continue;
        }
        let Some((p, q)) = world.and_then(|w| w.body_world_transform(ship.body)).or(ship.prev) else { continue };
        let solid = |c: [i32; 3]| ship.cells.get(&c).is_some_and(|name| !name.ends_with(":air"));
        let Some((cell, t, offset)) = hit_in_frame(from, look, max, p, q, &solid) else { continue };
        if best.as_ref().is_none_or(|(_, d)| t < *d) {
            best = Some((Plunger { at: Parent::Ship(*id, cell), offset }, t));
        }
    }
    let walked = best.as_ref().map(|(_, d)| *d);
    if let Some((id, point, d)) = anchored
        && d <= max
        && best.as_ref().is_none_or(|(_, b)| d < *b)
        && let Some(ship) = ships.get(&id)
        && let Some((cell, offset)) = cell_at(ship, world, point, look)
    {
        best = Some((Plunger { at: Parent::Ship(id, cell), offset }, d));
    }
    let line = format!(
        "ship walk {}, structure ray {}",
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

/// Where a plunger is in the world now.
fn world_point_now(dimension: &str, p: Plunger) -> Option<DVec3> {
    let levels = lock(&LEVELS);
    let ships = lock(&SHIPS);
    let world = levels.get(dimension).and_then(|l| l.world.as_ref());
    world_point(p.at, p.offset, &ships, world).map(|(p, _)| p)
}

fn place(p: &Plunger) -> String {
    match p.at {
        Parent::World(c) => format!("world {c:?}"),
        Parent::Ship(id, c) => format!("ship {id} at {c:?}"),
    }
}

/// Removes all of `who`'s plungers, the flying ones (their entities too) and the stuck ones.
fn clear(host: &mut dyn Host, who: u128) {
    let flying: Vec<(u32, String)> = {
        let mut flying = lock(&FLYING);
        let ids: Vec<(u32, String)> =
            flying.iter().filter(|(_, f)| f.owner == who).map(|(id, f)| (*id, f.dimension.clone())).collect();
        for (id, _) in &ids {
            flying.remove(id);
        }
        FLYING_COUNT.store(flying.len(), Ordering::Relaxed);
        ids
    };
    for (id, dimension) in flying {
        host.remove_entity(&dimension, id);
    }
    let mut table = lock(&PLUNGERS);
    let mut touched: HashSet<String> = HashSet::new();
    if let Some((d, _)) = table.waiting.remove(&who) {
        touched.insert(d);
    }
    for pair in table.pairs.iter().filter(|p| p.owner == who) {
        touched.insert(pair.dimension.clone());
    }
    table.pairs.retain(|p| p.owner != who);
    for d in touched {
        set_dirty(&mut table, &d);
    }
    counted(&table);
}

/// A ship was set down, lost or cleared: the plungers on it go.
pub(super) fn forget(ship: u64) {
    if STUCK_COUNT.load(Ordering::Relaxed) == 0 {
        return;
    }
    let on = |p: &Plunger| matches!(p.at, Parent::Ship(id, _) if id == ship);
    let mut table = lock(&PLUNGERS);
    let mut touched: HashSet<String> = HashSet::new();
    table.waiting.retain(|_, (d, p)| {
        let keep = !on(p);
        if !keep {
            touched.insert(d.clone());
        }
        keep
    });
    table.pairs.retain(|pair| {
        let keep = !on(&pair.a) && !on(&pair.b);
        if !keep {
            touched.insert(pair.dimension.clone());
        }
        keep
    });
    for d in touched {
        set_dirty(&mut table, &d);
    }
    counted(&table);
}

/// Fires a plunger from `who`'s eyes along their look: the entity's id and where it starts.
fn launch(host: &mut dyn Host, who: u128) -> Option<(u32, DVec3)> {
    let old = ItemStack { item: LAUNCHED_PLUNGER.into(), count: 1, damage: 0, extra: None };
    let stack = crate::compat::events::stack_new(host.new_host(), &old)?;
    let kind = Identifier::parse(LAUNCHED_PLUNGER).ok()?;
    let id = {
        let server = host.new_server();
        let entity = crate::compat::player_or_stand_in(&*server, who)?.entity();
        let living = server.living(entity)?;
        let shot = server.spawn_projectile_from_rotation(living, &kind, &stack, 0.0, rules::LAUNCH_SPEED, rules::SPREAD)?;
        shot.entity().id()
    };
    let start = host.entity(id).and_then(|e| host.entity_position(e))?;
    Some((id, DVec3::from_array(start)))
}

/// `use_item` with a launcher in hand: a shot, or with sneaking the plungers cleared. The placeholder plunger item
/// throws nothing by itself.
pub(super) fn use_item(host: &mut dyn Host, stack: &ItemStack) -> Flow {
    if &*stack.item == LAUNCHED_PLUNGER {
        return Flow::Cancel;
    }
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
        clear(host, who);
        say(host, who, "simulated.plunger_launcher.clear_plungers", "Cleared launched plungers!", vec![]);
        return Flow::Cancel;
    }
    let dimension = host.dimension().to_owned();
    let Some((id, start)) = launch(host, who) else {
        *lock(&LAST_SHOT) = format!("last shot: not launched (no {LAUNCHED_PLUNGER} entity) at {now}");
        return Flow::Cancel;
    };
    {
        let mut flying = lock(&FLYING);
        flying.insert(id, Flight { owner: who, dimension, from: start, last: start, fired: now });
        FLYING_COUNT.store(flying.len(), Ordering::Relaxed);
    }
    *lock(&LAST_SHOT) = format!("last shot: fired at {now} from ({:.2}, {:.2}, {:.2}), flying", start.x, start.y, start.z);
    if player.game_mode != util::CREATIVE && !diving::owe_air(who, rules::backtank_cost(tank::AIR_IN_BACKTANK, rules::max_shots())) {
        let mut wear = lock(&WEAR);
        *wear.entry(who).or_insert(0) += 1;
        WEAR_COUNT.store(wear.len(), Ordering::Relaxed);
    }
    Flow::Cancel
}

/// A flying plunger stuck: it waits for its partner or connects to the one waiting.
fn stick(flight: &Flight, plunger: Plunger, now: i64, how: &str) {
    let dimension = flight.dimension.clone();
    let who = flight.owner;
    let waiting = lock(&PLUNGERS).waiting.remove(&who).filter(|(d, _)| *d == dimension).map(|(_, p)| p);
    let pair = match rules::shoot(waiting, plunger) {
        Shot::Waiting(p) => {
            lock(&PLUNGERS).waiting.insert(who, (dimension.clone(), p));
            None
        }
        Shot::Connected(a, b) => {
            let distance = apart(&dimension, a, b);
            distance.is_finite().then(|| Pair {
                owner: who,
                dimension: dimension.clone(),
                a,
                b,
                length: distance.max(joint_rules::ROPE_MIN),
                distance,
                missing: 0,
            })
        }
    };
    {
        let mut table = lock(&PLUNGERS);
        if let Some(pair) = pair {
            table.pairs.push(pair);
        }
        set_dirty(&mut table, &dimension);
        counted(&table);
    }
    let point = world_point_now(&dimension, plunger).unwrap_or(flight.last);
    *lock(&LAST_SHOT) = format!(
        "last shot: stuck on {} after {} tick(s), {:.2} blocks from where it was fired ({how})",
        place(&plunger),
        now - flight.fired,
        (point - flight.from).length()
    );
}

fn lose(host: &mut dyn Host, id: u32, flight: &Flight, now: i64, why: &str) {
    host.remove_entity(&flight.dimension, id);
    *lock(&LAST_SHOT) = format!("last shot: lost after {} tick(s) ({why})", now - flight.fired);
}

/// Asked once a tick: only a game with plungers in the air hears impacts.
pub(super) fn hears(event: &mut HearsProjectileImpactsEvent) {
    if FLYING_COUNT.load(Ordering::Relaxed) > 0 {
        event.hears = true;
    }
}

/// A plunger hit something: on a block it sticks (or on a ship's block it passed first in the move), on a mob it is
/// lost, on its owner it flies on. The game's own impact never happens.
pub(super) fn impact(host: &mut dyn Host, event: &mut ProjectileImpactEvent<'_>) -> Flow {
    if event.kind != LAUNCHED_PLUNGER {
        return Flow::Continue;
    }
    let now = util::game_time(&*host);
    let flight = {
        let mut flying = lock(&FLYING);
        let f = flying.remove(&event.projectile);
        FLYING_COUNT.store(flying.len(), Ordering::Relaxed);
        f
    };
    let Some(flight) = flight else {
        // One nobody fired here (it flew on through a restart): it goes.
        host.remove_entity(event.dimension, event.projectile);
        return Flow::Cancel;
    };
    if let Some(target) = event.entity {
        if target == event.owner && event.owner != 0 {
            let mut flying = lock(&FLYING);
            flying.insert(event.projectile, flight);
            FLYING_COUNT.store(flying.len(), Ordering::Relaxed);
            return Flow::Cancel;
        }
        lose(host, event.projectile, &flight, now, &format!("it hit a {}", event.entity_kind));
        return Flow::Cancel;
    }
    let at = DVec3::from_array(event.at);
    let step = at - flight.last;
    let length = step.length();
    let (ship, line) = if length > 1e-6 { ship_hit(host, flight.last, step / length, length) } else { (None, String::new()) };
    let world = Plunger { at: Parent::World(event.block), offset: at - DVec3::from_array(util::centre(event.block)) };
    let plunger = match rules::nearer(Some(length), ship.as_ref().map(|s| s.1), rules::range()) {
        Some(Hit::Ship) => ship.map_or(world, |s| s.0),
        _ => world,
    };
    host.remove_entity(event.dimension, event.projectile);
    stick(&flight, plunger, now, &format!("an impact; {line}"));
    Flow::Cancel
}

/// Each tick of a level: the plungers in flight (a ship's block in their move, or lost), the world blocks under the
/// stuck ones, and the saved attachment.
pub(super) fn level_tick(host: &mut dyn Host, dimension: &str) {
    if host.window() {
        return;
    }
    let now = util::game_time(&*host);
    sync(host, dimension, now);
    if FLYING_COUNT.load(Ordering::Relaxed) > 0 {
        fly(host, dimension, now);
    }
    if STUCK_COUNT.load(Ordering::Relaxed) > 0 {
        broken_blocks(host, dimension);
    }
}

fn fly(host: &mut dyn Host, dimension: &str, now: i64) {
    let flights: Vec<(u32, Flight)> =
        lock(&FLYING).iter().filter(|(_, f)| f.dimension == dimension).map(|(id, f)| (*id, f.clone())).collect();
    for (id, flight) in flights {
        let at = host.entity(id).and_then(|e| host.entity_position(e)).map(DVec3::from_array);
        let Some(at) = at else {
            // Removed, or out of the loaded world: forgotten.
            lock(&FLYING).remove(&id);
            continue;
        };
        let step = at - flight.last;
        let length = step.length();
        if length > 1e-6 {
            let (ship, line) = ship_hit(host, flight.last, step / length, length);
            if let Some((plunger, _)) = ship {
                lock(&FLYING).remove(&id);
                host.remove_entity(dimension, id);
                stick(&flight, plunger, now, &format!("its move; {line}"));
                continue;
            }
        }
        if rules::lost(flight.from.to_array(), at.to_array(), now - flight.fired, rules::range()) {
            lock(&FLYING).remove(&id);
            lose(host, id, &flight, now, "out of range");
            continue;
        }
        if let Some(f) = lock(&FLYING).get_mut(&id) {
            f.last = at;
        }
    }
    FLYING_COUNT.store(lock(&FLYING).len(), Ordering::Relaxed);
}

/// The world cells of `dimension` that stuck plungers are on.
fn world_cells(table: &Table, dimension: &str) -> Vec<[i32; 3]> {
    let mut cells: Vec<[i32; 3]> = Vec::new();
    let ends = table
        .waiting
        .values()
        .filter(|(d, _)| d == dimension)
        .map(|(_, p)| *p)
        .chain(table.pairs.iter().filter(|p| p.dimension == dimension).flat_map(|p| [p.a, p.b]));
    for p in ends {
        if let Parent::World(c) = p.at
            && !cells.contains(&c)
        {
            cells.push(c);
        }
    }
    cells
}

/// Drops the plungers of `dimension` on the world cells `gone`, with their ropes.
fn drop_on(table: &mut Table, dimension: &str, gone: &[[i32; 3]]) {
    let on = |p: &Plunger| matches!(p.at, Parent::World(c) if gone.contains(&c));
    table.waiting.retain(|_, (d, p)| d != dimension || !on(p));
    table.pairs.retain(|pair| pair.dimension != dimension || (!on(&pair.a) && !on(&pair.b)));
    set_dirty(table, dimension);
    counted(table);
}

/// Plungers on world blocks that are gone let go (only where the world is loaded).
fn broken_blocks(host: &mut dyn Host, dimension: &str) {
    let cells = world_cells(&lock(&PLUNGERS), dimension);
    if cells.is_empty() {
        return;
    }
    let Some(level) = host.level(dimension) else { return };
    let gone: Vec<[i32; 3]> =
        cells.into_iter().filter(|c| host.level_is_loaded(level, *c) && !rules::holds(&host.block(*c))).collect();
    if !gone.is_empty() {
        drop_on(&mut lock(&PLUNGERS), dimension, &gone);
    }
}

// --- saving ------------------------------------------------------------------------------------------------------------

const TOKEN: &str = "Token";
const WAITING: &str = "Waiting";
const PAIRS: &str = "Pairs";

fn uuid_tag(uuid: u128) -> Tag {
    Tag::IntArray(vec![(uuid >> 96) as i32, (uuid >> 64) as i32, (uuid >> 32) as i32, uuid as i32])
}

fn uuid_of(tag: Option<&Tag>) -> Option<u128> {
    match tag {
        Some(Tag::IntArray(v)) if v.len() == 4 => Some(v.iter().fold(0u128, |acc, i| acc << 32 | u128::from(*i as u32))),
        _ => None,
    }
}

fn double_tag(v: f64) -> Tag {
    Tag::Double(v.to_bits())
}

fn double_of(tag: Option<&Tag>) -> Option<f64> {
    match tag {
        Some(Tag::Double(bits)) => Some(f64::from_bits(*bits)).filter(|v| v.is_finite()),
        _ => None,
    }
}

fn plunger_tag(p: &Plunger) -> Tag {
    let mut c = Compound::new();
    let (ship, cell) = match p.at {
        Parent::World(cell) => (0, cell),
        Parent::Ship(id, cell) => (id as i64, cell),
    };
    c.insert("Ship".into(), Tag::Long(ship));
    c.insert("Cell".into(), Tag::IntArray(cell.to_vec()));
    c.insert("Offset".into(), Tag::List(p.offset.to_array().into_iter().map(double_tag).collect()));
    Tag::Compound(c)
}

fn plunger_of(tag: Option<&Tag>) -> Option<Plunger> {
    let Some(Tag::Compound(c)) = tag else { return None };
    let cell = match util::get(c, "Cell") {
        Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
        _ => return None,
    };
    let offset = match util::get(c, "Offset") {
        Some(Tag::List(v)) if v.len() == 3 => {
            let d: Vec<f64> = v.iter().filter_map(|t| double_of(Some(t))).collect();
            if d.len() != 3 {
                return None;
            }
            DVec3::new(d[0], d[1], d[2])
        }
        _ => return None,
    };
    // A ship's id is never 0 (`joints::new_id` and the ships' ids set their low bit).
    let ship = util::long(c, "Ship");
    let at = if ship == 0 { Parent::World(cell) } else { Parent::Ship(ship as u64, cell) };
    Some(Plunger { at, offset })
}

/// The dimension's plungers as the attachment holds them.
fn save(table: &Table, dimension: &str, token: i64) -> Compound {
    let mut c = Compound::new();
    c.insert(TOKEN.into(), Tag::Long(token));
    let mut waiting: Vec<(u128, Plunger)> =
        table.waiting.iter().filter(|(_, (d, _))| d == dimension).map(|(who, (_, p))| (*who, *p)).collect();
    waiting.sort_by_key(|(who, _)| *who);
    let waiting = waiting
        .into_iter()
        .map(|(who, p)| {
            let mut w = Compound::new();
            w.insert("Owner".into(), uuid_tag(who));
            w.insert("At".into(), plunger_tag(&p));
            Tag::Compound(w)
        })
        .collect();
    c.insert(WAITING.into(), Tag::List(waiting));
    let pairs = table
        .pairs
        .iter()
        .filter(|p| p.dimension == dimension)
        .map(|pair| {
            let mut w = Compound::new();
            w.insert("Owner".into(), uuid_tag(pair.owner));
            w.insert("A".into(), plunger_tag(&pair.a));
            w.insert("B".into(), plunger_tag(&pair.b));
            w.insert("Length".into(), double_tag(pair.length));
            Tag::Compound(w)
        })
        .collect();
    c.insert(PAIRS.into(), Tag::List(pairs));
    c
}

/// Puts the saved plungers of `dimension` in place of those in memory.
fn load(table: &mut Table, dimension: &str, saved: &Compound) {
    table.waiting.retain(|_, (d, _)| d != dimension);
    table.pairs.retain(|p| p.dimension != dimension);
    if let Some(Tag::List(list)) = util::get(saved, WAITING) {
        for tag in list {
            let Tag::Compound(w) = tag else { continue };
            if let (Some(who), Some(p)) = (uuid_of(util::get(w, "Owner")), plunger_of(util::get(w, "At"))) {
                table.waiting.insert(who, (dimension.to_owned(), p));
            }
        }
    }
    if let Some(Tag::List(list)) = util::get(saved, PAIRS) {
        for tag in list {
            let Tag::Compound(w) = tag else { continue };
            let (Some(owner), Some(a), Some(b), Some(length)) = (
                uuid_of(util::get(w, "Owner")),
                plunger_of(util::get(w, "A")),
                plunger_of(util::get(w, "B")),
                double_of(util::get(w, "Length")),
            ) else {
                continue;
            };
            table.pairs.push(Pair { owner, dimension: dimension.to_owned(), a, b, length, distance: length, missing: 0 });
        }
    }
    counted(table);
}

/// Reads the level's attachment once a second (and on a world's first tick): another world's (or a saved one's)
/// plungers replace those in memory. Then writes what changed, and the ropes' lengths once a second.
fn sync(host: &mut dyn Host, dimension: &str, now: i64) {
    let (due, mut write) = {
        let table = lock(&PLUNGERS);
        let st = table.saved.get(dimension);
        let due = st.is_none_or(|s| s.token == 0 || now < s.time || now % 20 == 0);
        let ropes = table.pairs.iter().any(|p| p.dimension == dimension);
        (due, st.is_some_and(|s| s.dirty) || (due && ropes))
    };
    if !due && !write {
        return;
    }
    if due {
        let stored = SAVED.get_existing(host.new_server(), Holder::Level).ok().flatten();
        let stored_token = stored.as_ref().map_or(0, |c| util::long(c, TOKEN));
        let mut table = lock(&PLUNGERS);
        let (kept, time) = table.saved.get(dimension).map_or((0, i64::MIN), |s| (s.token, s.time));
        match discovery::sync(stored_token, kept, now < time) {
            Sync::Keep => {}
            Sync::Resave => write = true,
            Sync::Adopt(token) => {
                if let Some(stored) = &stored {
                    load(&mut table, dimension, stored);
                }
                table.saved.entry(dimension.to_owned()).or_default().token = token;
            }
            Sync::Fresh => {
                table.waiting.retain(|_, (d, _)| d != dimension);
                table.pairs.retain(|p| p.dimension != dimension);
                counted(&table);
                table.saved.entry(dimension.to_owned()).or_default().token = (util::random() as i64) | 1;
                write = true;
            }
        }
        table.saved.entry(dimension.to_owned()).or_default().time = now;
    }
    if write {
        let data = {
            let mut table = lock(&PLUNGERS);
            let st = table.saved.entry(dimension.to_owned()).or_default();
            st.dirty = false;
            let token = st.token;
            save(&table, dimension, token)
        };
        let _ = SAVED.set(host.new_server(), Holder::Level, data);
    }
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
    let max = rules::max_shots();
    // The item is made for `ITEM_SHOTS`; another number goes on the launcher itself, so its bar and its wear agree.
    let own = (max != rules::ITEM_SHOTS).then_some(Tag::Int(max as i32));
    if own.is_some() || stack.data().is_some_and(|data| data.other(MAX_DAMAGE).is_some()) {
        stack.data_mut().set_other(MAX_DAMAGE, own);
        stack.tidy();
    }
    match rules::wear(stack.damage, shots, max) {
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
            // A ship not brought back yet (after a restart): it waits a while.
            pair.missing += 1;
            if pair.missing > MISSING_TICKS {
                gone.push(index);
            }
            continue;
        };
        pair.missing = 0;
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
    if !gone.is_empty() {
        for index in gone.into_iter().rev() {
            table.pairs.remove(index);
        }
        set_dirty(&mut table, dimension);
        counted(&table);
    }
}

/// The plungers, for `/shipjoints`.
pub(super) fn describe(dimension: &str) -> Vec<String> {
    let flying = lock(&FLYING).values().filter(|f| f.dimension == dimension).count();
    let table = lock(&PLUNGERS);
    let mut out: Vec<String> = table
        .waiting
        .values()
        .filter(|(d, _)| d == dimension)
        .map(|(_, p)| format!("  plunger waiting on {}", place(p)))
        .collect();
    if flying > 0 {
        out.push(format!("  {flying} plunger(s) flying"));
    }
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
        let (cell, t, offset) = hit_in_frame(eye, look, 64.0, p, q, &solid).expect("the raft is hit");
        assert_eq!(cell, [0, 0, 0]);
        // The point hit is on the assembler's west face, where `world_point` puts it back.
        let back = p + q * (DVec3::new(0.5, 0.5, 0.5) + offset);
        assert!((back - (eye + look * t)).length() < 1e-9);
        assert!((back.x - 839.0).abs() < 1e-9 && back.y > 100.0 && back.y < 101.0, "{back}");
        // Turned a quarter about the vertical, the same raft is met from the north instead.
        let turned = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2);
        let from_north = DVec3::new(840.5, 100.5, 4392.5);
        assert!(hit_in_frame(from_north, DVec3::Z, 64.0, p, turned, &solid).is_some());
        // Aimed past it, nothing.
        assert!(hit_in_frame(eye, DVec3::new(0.0, 1.0, 0.0), 64.0, p, q, &solid).is_none());
    }

    #[test]
    fn a_plunger_in_flight_meets_a_ship_only_within_its_move() {
        // A flying plunger is tested one tick's move at a time: 3 blocks a tick from 7.5 blocks west of the raft, the
        // move that reaches its west face finds it, the ones before don't.
        let (world, body, cells) = raft();
        let (p, q) = world.body_world_transform(body).expect("its pose");
        let solid = |c: [i32; 3]| cells.contains_key(&c);
        let speed = f64::from(rules::LAUNCH_SPEED);
        let start = DVec3::new(831.5, 100.5, 4401.5);
        let hits: Vec<bool> = (0..4)
            .map(|tick| hit_in_frame(start + DVec3::X * speed * f64::from(tick), DVec3::X, speed, p, q, &solid).is_some())
            .collect();
        assert_eq!(hits, [false, false, true, true], "the move from x 837.5 to 840.5 crosses x 839");
        let (cell, t, _) = hit_in_frame(start + DVec3::X * speed * 2.0, DVec3::X, speed, p, q, &solid).expect("hit");
        assert_eq!(cell, [0, 0, 0]);
        assert!((t - 1.5).abs() < 1e-9, "{t}");
    }

    #[test]
    fn the_saved_plungers_read_back_as_they_were() {
        let mut table = Table::default();
        let world = Plunger { at: Parent::World([10, 64, -3]), offset: DVec3::new(-0.5, 0.125, 0.25) };
        let on_ship = Plunger { at: Parent::Ship(0xDEAD_BEEF_0000_0001, [2, 0, -1]), offset: DVec3::new(0.0, 0.5, -0.3) };
        let who = 0x0123_4567_89AB_CDEF_FEDC_BA98_7654_3210u128;
        table.waiting.insert(who, ("minecraft:overworld".into(), world));
        table.pairs.push(Pair {
            owner: who ^ 1,
            dimension: "minecraft:overworld".into(),
            a: on_ship,
            b: world,
            length: 7.25,
            distance: 7.5,
            missing: 0,
        });
        table.waiting.insert(7, ("minecraft:the_nether".into(), world));
        let saved = save(&table, "minecraft:overworld", 99);
        assert_eq!(util::long(&saved, TOKEN), 99);
        let mut back = Table::default();
        back.waiting.insert(7, ("minecraft:the_nether".into(), world));
        back.waiting.insert(8, ("minecraft:overworld".into(), on_ship));
        load(&mut back, "minecraft:overworld", &saved);
        // This dimension's are the saved ones (the one in memory replaced), another dimension's stay.
        assert_eq!(back.waiting.get(&who), Some(&("minecraft:overworld".to_owned(), world)));
        assert_eq!(back.waiting.get(&8), None);
        assert_eq!(back.waiting.get(&7), Some(&("minecraft:the_nether".to_owned(), world)));
        assert_eq!(back.pairs.len(), 1);
        let pair = &back.pairs[0];
        assert_eq!((pair.owner, pair.a, pair.b, pair.length), (who ^ 1, on_ship, world, 7.25));
    }

    #[test]
    fn a_broken_world_block_drops_its_plungers_and_their_ropes() {
        let mut table = Table::default();
        let stone = Plunger { at: Parent::World([0, 64, 0]), offset: DVec3::ZERO };
        let wall = Plunger { at: Parent::World([12, 64, 0]), offset: DVec3::ZERO };
        let ship = Plunger { at: Parent::Ship(5, [0, 0, 0]), offset: DVec3::ZERO };
        table.waiting.insert(1, ("d".into(), stone));
        table.waiting.insert(2, ("d".into(), ship));
        let pair = |a, b| Pair { owner: 3, dimension: "d".into(), a, b, length: 5.0, distance: 5.0, missing: 0 };
        table.pairs.push(pair(ship, wall));
        table.pairs.push(pair(ship, stone));
        let mut cells = world_cells(&table, "d");
        cells.sort();
        assert_eq!(cells, vec![[0, 64, 0], [12, 64, 0]]);
        assert_eq!(world_cells(&table, "other"), Vec::<[i32; 3]>::new());
        drop_on(&mut table, "d", &[[0, 64, 0]]);
        assert_eq!(table.waiting.len(), 1, "the ship's waiting plunger stays");
        assert_eq!(table.pairs, vec![pair(ship, wall)], "the rope to the stone goes with it");
        assert!(table.saved["d"].dirty);
    }
}
