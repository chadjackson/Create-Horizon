//! What the client draws of the airship parts that move on their own: the rope between a rope's two ends, the Laser
//! Pointer's beam, the sails a Propeller Bearing turns on a ship and the tires on a ship's Wheel Mounts (a Wheel Mount
//! in the world draws its own tire, `machines/wheel_mount.rs`). The shapes are `rules::airship_draw`'s placeholders.
//!
//! The client can't read either of the first two kinds of facts itself, so the server tells it:
//! - **Ropes** ([`ROPES_CHANNEL`]): each rope of the player's dimension with both ends, a world block or a ship's cell
//!   told by the ship's anchor. The rope is drawn by one block only (its first world end, else its first end's
//!   anchor), as a parabola hanging by its slack, between where its ends are drawn this frame (a ship's end moves
//!   with the ship's pose as the client draws the ship).
//! - **A ship's turning parts** ([`PARTS_CHANNEL`]): the speed of each Propeller Bearing, Wheel Mount and Rope Winch on
//!   it, and each mount's tire and steering, which live in the ship's plot. A ship's structure, which the client draws
//!   it from, carries no block entity data.
//!
//! Each is sent to a player when it changes, and again every 5 s. The Laser Pointer's beam needs nothing more: the
//! client sees its `powered` state and casts the beam against its own copy of the world, once a tick.
//!
//! A tied Rope Connector has a knot and a tied Rope Winch its coil of rope ([`fitting`]): the mods' own models from the
//! player's art pack, else the port's placeholders. The client knows an end is tied from the ropes it was told of.
//!
//! Differences, for the README: a Propeller Bearing's sails turn as drawn only (they collide and weigh where they are);
//! a bearing in the world doesn't turn its sails (it doesn't assemble them); a laser on a flying ship isn't drawn (its
//! block is in the ship's plot); a tire is drawn at its mount's front, not at the suspension's travel.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};

use create_kinetics::rules::airship as ship_rules;
use create_kinetics::rules::airship_draw::{self as rules, RopeEnd, RopeLine, ShipPart};
use create_kinetics::rules::contraption::State;
use create_kinetics::rules::fluid_valve::shaft_faces;
use create_kinetics::rules::offroad;
use create_kinetics::rules::sensors as sensor_rules;
use create_kinetics::rules::value_box_blocks as value_boxes;
use create_kinetics::{Axis, Dir, Pos};
use glam::DVec3;

use crate::compat::{
    BlockEntityDraw, BlockEntityRenderBoundingBoxEvent, BlockEntitySubmitEvent, Compound, CubeFace, Hooks, Host,
    NetFromServerEvent, PlayerTickEvent, StandaloneModelsEvent,
};
use crate::machines::contraption::{self as engine, Parsed};
use crate::machines::wheel_mount;
use crate::{kinetic, util};

use super::{ANCHOR, NEWS_RANGE, RECEIVED, Ship, latest, lock, to_dquat};

/// The ropes of the player's dimension.
pub const ROPES_CHANNEL: &str = "simulated:ropes";
/// One ship's turning parts.
pub const PARTS_CHANNEL: &str = "simulated:ship_parts";
/// How often an unchanged message is sent again, in ticks.
const RESEND: i64 = 100;
/// `assumed`: the rope's placeholder texture.
const ROPE_SPRITE: &str = "block/brown_wool";
const BEAM_SPRITE: &str = "block/white_concrete";

struct Draw;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Draw)
}

fn hash_of(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

// --- the server's news ----------------------------------------------------------------------------------------------

struct PartsNews {
    dimension: String,
    time: i64,
    bytes: Vec<u8>,
    hash: u64,
}

/// Each ship's turning parts, by its anchor.
static PARTS: LazyLock<Mutex<HashMap<Pos, PartsNews>>> = LazyLock::new(Mutex::default);
/// Each dimension's ropes as a message, and the tick they were read at.
static ROPE_NEWS: LazyLock<Mutex<HashMap<String, (i64, Vec<u8>, u64)>>> = LazyLock::new(Mutex::default);
/// What each player was sent last: the ropes' hash and when, and each anchor's.
static SENT_ROPES: LazyLock<Mutex<HashMap<u128, (u64, i64)>>> = LazyLock::new(Mutex::default);
static SENT_PARTS: LazyLock<Mutex<HashMap<u128, HashMap<Pos, (u64, i64)>>>> = LazyLock::new(Mutex::default);

/// A live ship's turning parts this tick (from the plot step, after its propellers and wheels were read).
pub(super) fn note_parts(ship: &Ship, dimension: &str, origin: Pos, now: i64) {
    let Some(anchor) = ship.anchor else { return };
    let mut parts: Vec<ShipPart> = ship
        .propellers
        .iter()
        .filter(|p| ship.cells.get(&p.local).is_some_and(|name| ship_rules::is_sail_bearing(name)))
        .map(|p| ShipPart { local: p.local, rpm: p.rpm as f32, tire: 0, steer: 0.0 })
        .collect();
    for r in super::wheels::peek(dimension, origin) {
        parts.push(ShipPart { local: r.local, rpm: r.rpm as f32, tire: super::wheels::tyre_code(r.tyre), steer: r.steer as f32 });
    }
    for (local, rpm) in super::joints::winches(dimension, origin, now) {
        parts.push(ShipPart { local, rpm, tire: 0, steer: 0.0 });
    }
    let mut table = lock(&PARTS);
    if parts.is_empty() {
        if !table.is_empty() {
            table.remove(&anchor);
        }
        return;
    }
    let bytes = rules::encode_parts(anchor, &parts);
    let hash = hash_of(&bytes);
    table.insert(anchor, PartsNews { dimension: dimension.to_owned(), time: now, bytes, hash });
}

/// The ropes of `dimension` as a message, read once a tick.
fn rope_news(dimension: &str, now: i64) -> (Vec<u8>, u64) {
    if let Some((at, bytes, hash)) = lock(&ROPE_NEWS).get(dimension)
        && *at == now
    {
        return (bytes.clone(), *hash);
    }
    let bytes = rules::encode_ropes(&super::joints::rope_lines(dimension, now));
    let hash = hash_of(&bytes);
    lock(&ROPE_NEWS).insert(dimension.to_owned(), (now, bytes.clone(), hash));
    (bytes, hash)
}

/// Sends the acting player what changed (or is due again): its dimension's ropes, the parts of the ships near it.
fn send_news(host: &mut dyn Host) {
    if host.window() {
        return;
    }
    let Some(player) = host.acting_player() else { return };
    let dimension = host.dimension().to_owned();
    let now = util::game_time(&*host);
    let mut out: Vec<(&'static str, Vec<u8>)> = Vec::new();
    let (bytes, hash) = rope_news(&dimension, now);
    {
        let mut sent = lock(&SENT_ROPES);
        let empty = hash_of(&rules::encode_ropes(&[]));
        let last = sent.get(&player.uuid).copied().unwrap_or((empty, now));
        if last.0 != hash || (hash != empty && now - last.1 >= RESEND) {
            sent.insert(player.uuid, (hash, now));
            out.push((ROPES_CHANNEL, bytes));
        }
    }
    {
        let mut parts = lock(&PARTS);
        if !parts.is_empty() {
            parts.retain(|_, p| now - p.time <= 40);
        }
        let mut sent = lock(&SENT_PARTS);
        let seen = sent.entry(player.uuid).or_default();
        seen.retain(|anchor, _| parts.contains_key(anchor));
        for (anchor, p) in parts.iter() {
            if p.dimension != dimension {
                continue;
            }
            let d = [0, 1, 2].map(|i| f64::from(anchor[i]) + 0.5 - player.position[i]);
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > NEWS_RANGE * NEWS_RANGE {
                continue;
            }
            if seen.get(anchor).is_some_and(|&(h, at)| h == p.hash && now - at < RESEND) {
                continue;
            }
            seen.insert(*anchor, (p.hash, now));
            out.push((PARTS_CHANNEL, p.bytes.clone()));
        }
    }
    for (channel, bytes) in out {
        let _ = host.net_send_to_player(player.uuid, channel, &bytes);
    }
}

// --- the client's copy ------------------------------------------------------------------------------------------------

static CLIENT_ROPES: LazyLock<Mutex<Vec<RopeLine>>> = LazyLock::new(Mutex::default);
static CLIENT_PARTS: LazyLock<Mutex<HashMap<Pos, Vec<ShipPart>>>> = LazyLock::new(Mutex::default);

fn received(event: &NetFromServerEvent<'_>) {
    if event.channel == ROPES_CHANNEL {
        if let Some(lines) = rules::decode_ropes(event.data) {
            *lock(&CLIENT_ROPES) = lines;
        }
    } else if event.channel == PARTS_CHANNEL
        && let Some((anchor, parts)) = rules::decode_parts(event.data)
    {
        let mut table = lock(&CLIENT_PARTS);
        if table.len() > 1024 {
            table.clear();
        }
        table.insert(anchor, parts);
    }
}

/// Where a rope end is drawn at game time `t`: a world block's middle, or its ship's cell's middle as the ship is
/// drawn (its anchor's pose).
fn end_point(host: &dyn Host, end: RopeEnd, t: Option<f64>) -> Option<DVec3> {
    match end {
        RopeEnd::World(p) => Some(DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])) + DVec3::splat(0.5)),
        RopeEnd::Ship { anchor, local } => {
            // The news first: the anchor's data holds the whole structure, too much to copy every frame.
            let news = lock(&RECEIVED).get(&anchor).copied();
            let pose = match news {
                Some(pose) => pose,
                None => latest(anchor, &host.mod_block_entity(anchor)?.nbt)?,
            };
            let (position, rotation) = pose.at(t.unwrap_or(pose.time as f64));
            let l = DVec3::new(f64::from(local[0]), f64::from(local[1]), f64::from(local[2])) + DVec3::splat(0.5);
            Some(DVec3::from_array(position) + to_dquat(rotation) * l)
        }
    }
}

/// The ropes the block at `pos` draws.
fn ropes_of(pos: Pos) -> Vec<RopeLine> {
    let all = lock(&CLIENT_ROPES);
    if all.is_empty() {
        return Vec::new();
    }
    all.iter().filter(|l| l.drawer() == pos).copied().collect()
}

/// Draws the ropes the block at `pos` draws, in its block's frame.
pub(super) fn ropes(host: &dyn Host, draw: &mut BlockEntityDraw, pos: Pos) {
    let lines = ropes_of(pos);
    if lines.is_empty() {
        return;
    }
    let t = draw.game_time as f64 + f64::from(draw.partial);
    let base = DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]));
    for line in lines {
        let (Some(a), Some(b)) = (end_point(host, line.ends[0], Some(t)), end_point(host, line.ends[1], Some(t))) else {
            continue;
        };
        let points = rules::rope_points((a - base).to_array(), (b - base).to_array(), line.length);
        for pair in points.windows(2) {
            if rope_segment(host, draw, pair[0], pair[1]) {
                continue;
            }
            let Some(quads) = rules::strip_quads(pair[0], pair[1], rules::ROPE_RADIUS) else { continue };
            let along = ((DVec3::from_array(pair[1]) - DVec3::from_array(pair[0])).length() * 16.0).min(16.0) as f32;
            let uv = [7.0, 0.0, 9.0, along];
            for q in quads {
                host.draw_quad(draw, ROPE_SPRITE, q, uv, 0xFF_FFFF);
                host.draw_quad(draw, ROPE_SPRITE, [q[3], q[2], q[1], q[0]], uv, 0xFF_FFFF);
            }
        }
    }
}

/// One segment of a rope as the rope's model, laid along it and as long. False when the model isn't there.
fn rope_segment(host: &dyn Host, draw: &mut BlockEntityDraw, from: rules::V3, to: rules::V3) -> bool {
    let Some((axis, degrees, length)) = rules::lay_along(from, to) else { return true };
    draw.push();
    draw.translate(from.map(|v| v as f32));
    draw.rotate_about(axis, degrees, [0.0; 3]);
    draw.scale([1.0, length, 1.0]);
    draw.translate([-0.5, 0.0, -0.5]);
    let drawn = host.draw_model(draw, rules::ROPE_MODEL, 0xFF_FFFF);
    draw.pop();
    drawn
}

/// A Rope Connector or Rope Winch as it stands.
#[derive(Clone, Copy)]
struct Fitting {
    winch: bool,
    facing: Dir,
    along_first: bool,
}

/// Where a winch turns.
enum Turning {
    /// In the world: its speed and its block.
    World(f32, Pos),
    /// On a ship: its speed and its cell as the ship is drawn.
    Ship(f32, wheel_mount::CellFrame),
}

/// What a Rope Connector or Rope Winch shows besides its block, in its cell's frame: a tied connector's knot, a
/// winch's shaft and, tied, the rope on its spool, both turning at the winch's speed.
fn fitting(host: &dyn Host, draw: &mut BlockEntityDraw, f: Fitting, tied: bool, turning: Turning) {
    let model = |draw: &mut BlockEntityDraw, name: &str, from: Axis, to: Axis| {
        draw.push();
        if let Some((axis, degrees)) = rules::turn_onto(from, to) {
            draw.rotate_about(axis, degrees, [0.5; 3]);
        }
        host.draw_model(draw, name, 0xFF_FFFF);
        draw.pop();
    };
    if !f.winch {
        if tied {
            model(draw, rules::KNOT_MODEL, Axis::Z, f.facing.axis());
        }
        return;
    }
    let shaft = shaft_faces(f.facing, f.along_first)[0].axis();
    match turning {
        Turning::World(rpm, pos) => {
            kinetic::draw_shaft(host, draw, shaft, rpm, pos);
            if tied {
                draw.spin(shaft.unit(), [0.5; 3], rpm * 0.3, 0.0);
                model(draw, rules::COIL_MODEL, Axis::X, shaft);
                draw.still();
            }
        }
        Turning::Ship(rpm, frame) => {
            if rpm != 0.0 {
                let (axis, centre) = frame.turning(shaft.unit(), [0.5; 3]);
                draw.spin(axis, centre, rules::degrees_per_tick(rpm), 0.0);
            }
            host.draw_block(draw, "create:shaft", &[("axis", shaft.name())]);
            if tied {
                model(draw, rules::COIL_MODEL, Axis::X, shaft);
            }
            draw.still();
        }
    }
}

/// Whether a rope the client was told of ends at `end`.
fn tied(end: RopeEnd) -> bool {
    lock(&CLIENT_ROPES).iter().any(|l| l.ends.contains(&end))
}

/// Widens a drawer's box to its ropes (with their sag).
fn rope_bounds(host: &dyn Host, pos: Pos, bounds: &mut [f32; 6]) {
    let lines = ropes_of(pos);
    let base = DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]));
    for line in lines {
        for end in line.ends {
            let Some(p) = end_point(host, end, None) else { continue };
            let p = p - base;
            let sag = line.length.min(rules::MAX_SAG) as f32;
            for i in 0..3 {
                let below = if i == 1 { sag } else { 1.0 };
                bounds[i] = bounds[i].min(p[i] as f32 - below - 1.0);
                bounds[i + 3] = bounds[i + 3].max(p[i] as f32 + 1.0);
            }
        }
    }
}

// --- a ship's turning parts -------------------------------------------------------------------------------------------

struct Bearing {
    local: Pos,
    facing: Dir,
    parts: Vec<(Pos, State)>,
}

#[derive(Default)]
struct Groups {
    skip: HashSet<Pos>,
    bearings: Vec<Bearing>,
    mounts: Vec<(Pos, Dir)>,
    rope_ends: Vec<(Pos, Fitting)>,
    /// The blocks with a filter slot, whose items are drawn on them (`panels.rs`).
    filtered: Vec<(Pos, State)>,
    /// `perf`: the cells walled in by still opaque cubes (`rules::hidden_cells`), not drawn.
    hidden: HashSet<Pos>,
}

/// Whether a block is an opaque whole cube (`BlockState.isSolidRender`), each state asked once.
fn opaque_cells(host: &dyn Host, blocks: &[engine::MovedBlock]) -> HashMap<Pos, bool> {
    use mod_api::HostBlockStates as _;
    let base = host.new_host();
    let facts = base.block_states();
    let mut by_state: HashMap<&State, bool> = HashMap::new();
    blocks
        .iter()
        .map(|b| {
            let opaque = *by_state.entry(&b.state).or_insert_with(|| {
                base.block_state_id(&crate::solid::shapes::text(&b.state))
                    .and_then(|id| facts.is_solid_render(id))
                    .unwrap_or(false)
            });
            (b.local, opaque)
        })
        .collect()
}

/// The bearings' and mounts' groups of each ship, by its anchor, for the structure they were found in.
static GROUPS: LazyLock<Mutex<HashMap<Pos, (usize, Arc<Groups>)>>> = LazyLock::new(Mutex::default);

fn groups_of(host: &dyn Host, anchor: Pos, parsed: &Arc<Parsed>) -> Arc<Groups> {
    let key = Arc::as_ptr(parsed) as usize;
    if let Some((k, g)) = lock(&GROUPS).get(&anchor)
        && *k == key
    {
        return g.clone();
    }
    let blocks = &parsed.moving.blocks;
    let mut groups = Groups::default();
    if blocks.iter().any(|b| ship_rules::is_sail_bearing(&b.state.name) || b.state.name == offroad::WHEEL_MOUNT) {
        let cells: HashMap<Pos, String> = blocks.iter().map(|b| (b.local, b.state.name.clone())).collect();
        let states: HashMap<Pos, &State> = blocks.iter().map(|b| (b.local, &b.state)).collect();
        for b in blocks {
            if ship_rules::is_sail_bearing(&b.state.name) {
                let Some(facing) = b.state.get("facing").and_then(Dir::from_name) else { continue };
                let parts: Vec<(Pos, State)> = rules::propeller_parts(&cells, b.local, facing)
                    .into_iter()
                    .filter(|p| groups.skip.insert(*p))
                    .filter_map(|p| Some((p, (*states.get(&p)?).clone())))
                    .collect();
                groups.bearings.push(Bearing { local: b.local, facing, parts });
            } else if b.state.name == offroad::WHEEL_MOUNT {
                groups.mounts.push((b.local, offroad::mount_facing(b.state.get("facing"))));
            }
        }
    }
    for b in blocks.iter().filter(|b| is_rope_end(&b.state.name)) {
        let Some(facing) = b.state.get("facing").and_then(Dir::from_name) else { continue };
        let along_first = b.state.get("axis_along_first") == Some("true");
        groups.rope_ends.push((b.local, Fitting { winch: b.state.name == super::joints::ROPE_WINCH, facing, along_first }));
    }
    let filtered = |b: &&engine::MovedBlock| value_boxes::boxes(&b.state.name).iter().any(value_boxes::BoxDef::is_filter);
    groups.filtered = blocks.iter().filter(filtered).map(|b| (b.local, b.state.clone())).collect();
    groups.hidden = rules::hidden_cells(&opaque_cells(host, blocks), &groups.skip);
    let groups = Arc::new(groups);
    let mut table = lock(&GROUPS);
    if table.len() > 256 {
        table.clear();
    }
    table.insert(anchor, (key, groups.clone()));
    groups
}

/// Draws a ship's blocks in its own frame: the sails its Propeller Bearings turn, turning at the bearings' speed
/// about their axes, the shafts and coils of its Rope Winches, and a tire on each Wheel Mount the server says has one.
/// `origin` and `rotation` are the ship's pose from the anchor block's corner: the game turns a spinning part about an
/// axis and pivot given in that block's frame whatever the pose (`BlockEntityDrawContext::spin`), so they are carried
/// there.
pub(super) fn ship_blocks(
    host: &dyn Host,
    draw: &mut BlockEntityDraw,
    anchor: Pos,
    parsed: &Arc<Parsed>,
    origin: [f32; 3],
    rotation: glam::Quat,
) {
    let groups = groups_of(host, anchor, parsed);
    let (skip, hidden) = (&groups.skip, &groups.hidden);
    engine::draw_blocks_but(host, draw, parsed, [0.0; 3], None, &|local| skip.contains(&local) || hidden.contains(&local));
    if !groups.filtered.is_empty() {
        super::panels::draw_filters(host, draw, anchor, &groups.filtered);
    }
    if groups.bearings.is_empty() && groups.mounts.is_empty() && groups.rope_ends.is_empty() {
        return;
    }
    let parts = lock(&CLIENT_PARTS).get(&anchor).cloned().unwrap_or_default();
    let speed = |local: Pos| parts.iter().find(|p| p.local == local);
    for &(local, f) in &groups.rope_ends {
        let frame = wheel_mount::CellFrame { origin, rotation, local: local.map(|v| v as f32) };
        let turning = Turning::Ship(speed(local).map_or(0.0, |p| p.rpm), frame);
        draw.push();
        draw.translate(local.map(|v| v as f32));
        fitting(host, draw, f, tied(RopeEnd::Ship { anchor, local }), turning);
        draw.pop();
    }
    for b in &groups.bearings {
        let rpm = speed(b.local).map_or(0.0, |p| p.rpm);
        draw.push();
        if rpm != 0.0 {
            let frame = wheel_mount::CellFrame { origin, rotation, local: b.local.map(|v| v as f32) };
            let (axis, centre) = frame.turning(b.facing.axis().unit(), [0.5; 3]);
            draw.spin(axis, centre, rules::degrees_per_tick(rpm), 0.0);
        }
        for (local, state) in &b.parts {
            draw.push();
            draw.translate(local.map(|v| v as f32));
            engine::draw_state(host, draw, state);
            draw.pop();
        }
        draw.pop();
        draw.still();
    }
    for &(local, facing) in &groups.mounts {
        let Some(p) = speed(local) else { continue };
        let Some(radius) = rules::tire_of_code(p.tire).and_then(rules::tire_radius) else { continue };
        draw.push();
        draw.translate(local.map(|v| v as f32));
        let frame = wheel_mount::CellFrame { origin, rotation, local: local.map(|v| v as f32) };
        wheel_mount::draw_tire(host, draw, facing, radius, p.rpm, p.steer, frame);
        draw.pop();
    }
}

// --- the Laser Pointer's beam -----------------------------------------------------------------------------------------

/// The longest a Laser Pointer at `nbt` casts its beam: its value panel's setting (`ScrollValue`, 32 to start).
pub fn laser_max_length(nbt: &Compound) -> f64 {
    crate::machines::sensors::laser_range(nbt)
}

/// Each pointer's beam length and the tick it was cast at, on the client.
static BEAMS: LazyLock<Mutex<HashMap<Pos, (i64, f64)>>> = LazyLock::new(Mutex::default);

/// Whether a cell stops a beam: anything with a collision shape (as `machines/sensors.rs` casts it).
fn blocks_beam(host: &dyn Host, at: Pos) -> bool {
    let name = host.block(at);
    !(name.is_empty() || name == "minecraft:air" || name == "minecraft:cave_air" || name == "minecraft:void_air")
        && !host.block_collision(at).is_empty()
}

/// How far the beam of the pointer at `pos` reaches from its face, cast against the client's world once a tick.
fn beam_length(host: &dyn Host, pos: Pos, facing: Dir, range: f64, now: i64) -> f64 {
    if let Some(&(at, length)) = lock(&BEAMS).get(&pos)
        && at == now
    {
        return length;
    }
    let length = sensor_rules::beam_cells(pos, facing, range).find(|(at, _)| blocks_beam(host, *at)).map_or(range, |(_, d)| d);
    let mut table = lock(&BEAMS);
    if table.len() > 512 {
        table.clear();
    }
    table.insert(pos, (now, length));
    length
}

fn laser(host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
    if host.block_state_property(event.state, "powered") != Some("true") {
        return;
    }
    let Some(facing) = host.block_state_property(event.state, "facing").and_then(Dir::from_name) else { return };
    let range = laser_max_length(&event.entity.nbt);
    let length = beam_length(host, event.pos, facing, range, event.draw.game_time);
    let Some((from, to)) = rules::beam_box(facing, length) else { return };
    let draw = &mut *event.draw;
    let face = Some(CubeFace { sprite: BEAM_SPRITE, uv: None });
    draw.ctx().unlit(true);
    host.draw_cube(draw, from, to, [face; 6], rules::BEAM_COLOUR);
    draw.ctx().unlit(false);
}

fn laser_bounds(host: &dyn Host, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
    let Some(facing) = host.block_state_property(event.state, "facing").and_then(Dir::from_name) else { return };
    let range = laser_max_length(&event.entity.nbt) as f32;
    let i = facing.axis().index();
    if facing.sign() > 0 {
        event.bounds[i + 3] = event.bounds[i + 3].max(1.0 + range);
    } else {
        event.bounds[i] = event.bounds[i].min(-range);
    }
}

// --- the hooks ----------------------------------------------------------------------------------------------------------

fn is_rope_end(block: &str) -> bool {
    block == super::joints::ROPE_CONNECTOR || block == super::joints::ROPE_WINCH
}

impl Hooks for Draw {
    fn standalone_models(&self, event: &mut StandaloneModelsEvent<'_>) {
        event.models.extend([rules::ROPE_MODEL, rules::KNOT_MODEL, rules::COIL_MODEL].map(str::to_owned));
    }

    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        send_news(host);
    }

    fn net_from_server(&self, _: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel == ROPES_CHANNEL || event.channel == PARTS_CHANNEL {
            received(event);
        }
    }

    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        if is_rope_end(event.block) {
            let property = |key| host.block_state_property(event.state, key);
            if let Some(facing) = property("facing").and_then(Dir::from_name) {
                let winch = event.block == super::joints::ROPE_WINCH;
                let f = Fitting { winch, facing, along_first: property("axis_along_first") == Some("true") };
                let turning = Turning::World(kinetic::speed(event.entity), event.pos);
                fitting(host, &mut *event.draw, f, tied(RopeEnd::World(event.pos)), turning);
            }
            ropes(host, &mut *event.draw, event.pos);
        } else if event.block == sensor_rules::LASER_POINTER {
            laser(host, event);
        }
    }

    fn block_entity_render_bounding_box(&self, host: &dyn Host, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
        if is_rope_end(event.block) || event.block == ANCHOR {
            rope_bounds(host, event.pos, event.bounds);
        } else if event.block == sensor_rules::LASER_POINTER {
            laser_bounds(host, event);
        } else if event.block == offroad::WHEEL_MOUNT {
            // The tire, in front of the mount, up to 2 blocks round its axle.
            for i in 0..3 {
                event.bounds[i] = event.bounds[i].min(-3.0);
                event.bounds[i + 3] = event.bounds[i + 3].max(4.0);
            }
        }
    }
}
