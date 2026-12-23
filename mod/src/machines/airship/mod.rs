//! Simulated contraptions: Create Simulated's Physics Assembler and Create Aeronautics' Hot Air Burner, envelopes and
//! propellers, as one physics body per ship. The rules are `create_kinetics::rules::airship`; the physics step is
//! Rapier through `sable-core` (vendored from the Cogtopia port, `mod/src/vendor/`). This is the first stage of the
//! port: see `docs/airships.md` for what is in it and what differs.
//!
//! # How a ship lives
//!
//! - **Assembly** (`simulated:physics_assembler`, right-click): the Super Glue boxes that hold the assembler, or a
//!   block next to it, and every glue box touching those, give the blocks of the ship (`docs`, "Use Super Glue or
//!   Honey Glue to select a group of blocks"). They leave the world as one structure (Create's `Contraption`
//!   layout, `contraption::capture`), local to the assembler's cell, and become one Rapier body whose blocks each
//!   weigh, slide and bounce as the data says (`rules::airship_physics`).
//! - **The server owns it.** Each level tick, every ship of the level: the world blocks round it are made static
//!   colliders, its burners' balloons and its propellers push it (`apply_force_at`), and the level's physics world
//!   takes one step of one tick (sable-core drops the forces after each step).
//! - **An anchor block draws and saves it**, as a train's carriage is (`train_draw.rs`): `simulated:ship_anchor`, no
//!   shape and no item, kept in an air cell within [`ANCHOR_RADIUS`] blocks of the ship and moved when the ship gets
//!   further. Its block entity holds the structure and the pose: rewritten every [`DATA_EVERY`] ticks (and saved with
//!   the chunk), while the pose alone goes to the players near it every tick as a message ([`CHANNEL`]).
//! - **It is solid** through the shared solid registry (`solid/`), with a free turn (`Rotation::Free`): players stand
//!   on it and are carried, by the client's collision patch as on Create's own structures.
//! - **Set down** by a click on any Physics Assembler on it, when slow, level and near the ground (`rules::may_set_down`).

pub mod draw;
pub mod joints;
pub mod diagram;
mod fragile;
pub mod build;
pub mod leaving;
pub mod panels;
pub mod plot;
pub mod use_block;
mod water;
#[cfg(test)]
mod bench;
mod wheels;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use cogtopia_physics_api::{BlockCollider, BodyDesc, BodyId, ForceSink, PhysicsWorld, StepConfig};
use create_kinetics::rules::airship::{self as rules, Balloon};
use create_kinetics::rules::airship_physics as physics;
use create_kinetics::rules::airship_plot as plots;
use create_kinetics::rules::collider::Quat;
use create_kinetics::rules::contraption::{State, Transform};
use create_kinetics::{Axis, Dir, Pos};
use glam::{DQuat, DVec3, IVec3};
use sable_core::SableWorld;

use crate::compat::{
    BlockEntityEvent, BlockEntityRenderBoundingBoxEvent, BlockEntitySubmitEvent, BlockEntityTickEvent,
    BlockEntityTicksEvent, BlockEntityUpdateTagEvent, Compound, Flow, Hooks, Host, LevelTickPostEvent, ModBlockEntity,
    NetFromServerEvent, PlayerTickEvent, RightClickBlockEvent, Tag, Text,
};
use crate::util;

use super::contraption::{self as engine, Moving};

pub const ANCHOR: &str = "simulated:ship_anchor";
/// The pose news of a ship, server to the players near its anchor.
pub const CHANNEL: &str = "simulated:ship_pose";
/// How far a ship may get from its anchor block before the anchor is moved (blocks).
pub const ANCHOR_RADIUS: f64 = 6.0;
/// Ticks between rewrites of a ship's anchor data (structure and pose).
pub const DATA_EVERY: i64 = 40;
/// How far from a ship its news reaches (blocks).
const NEWS_RANGE: f64 = 128.0;
/// `Block.UPDATE_CLIENTS | UPDATE_KNOWN_SHAPE | UPDATE_SUPPRESS_DROPS`, as the carriage anchor is moved.
const ANCHOR_FLAGS: i32 = 2 | 16 | 32;
/// How far round a ship the world's blocks are made colliders (blocks).
const TERRAIN_MARGIN: i32 = 2;
/// The most world cells looked at for colliders in one tick.
const TERRAIN_CELLS: usize = 40_000;
/// Ticks between rebuilds of a level's colliders from scratch (a block broken since is dropped then).
const TERRAIN_REFRESH: i64 = 200;
/// A ship this far under the world's floor is lost (blocks).
const VOID: f64 = -128.0;

const SHIP_ID: &str = "ShipId";
const POSITION: &str = "Position";
const ROTATION: &str = "Rotation";
const VELOCITY: &str = "Velocity";
const SPIN: &str = "Spin";
const TIME: &str = "Time";
const BURNERS: &str = "Burners";
const PROPELLERS: &str = "Propellers";
/// The anchor's saved Honey Glue boxes.
const HONEY: &str = "Honey";
const HOT_AIR: &str = "HotAir";
const PLOT_INDEX: &str = "PlotIndex";
const PLOT_ORIGIN: &str = "PlotOrigin";
const PLOT_LIVE: &str = "PlotLive";
/// Ticks between reads of a live ship's blocks even when nothing reported a change (block entities that change
/// without a block change: a furnace's progress, a machine's speed).
const RESYNC_EVERY: i64 = 40;
/// Ticks between looks at the anchor's copy for what clicks changed (a lever, a door) to put into the plot.
const ADOPT_EVERY: i64 = 10;
/// The most chunks held under one flying ship.
const HELD_CHUNKS: usize = 25;

struct Airships;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Airships)
}

/// The blocks this module registers, outside Create's namespace (their Parts are attached in `lib.rs`).
pub const BLOCKS: &[&str] = &[
    "simulated:physics_assembler",
    "simulated:ship_anchor",
    "aeronautics:adjustable_burner",
    "aeronautics:wooden_propeller",
    "aeronautics:andesite_propeller",
    "aeronautics:propeller_bearing",
    "aeronautics:gyroscopic_propeller_bearing",
    "aeronautics:smart_propeller",
    "aeronautics:steam_vent",
    "aeronautics:levitite",
    "aeronautics:pearlescent_levitite",
    "simulated:throttle_lever",
    "simulated:steering_wheel",
    "aeronautics:mounted_potato_cannon",
    crate::machines::sim_diodes::ACCUMULATOR,
    crate::machines::sim_diodes::INDUCTOR,
    crate::machines::sim_gearshift::DIRECTIONAL_GEARSHIFT,
    crate::machines::sim_gearshift::ANALOG_TRANSMISSION,
    crate::machines::sim_receivers::DIRECTIONAL,
    crate::machines::sim_receivers::MODULATING,
    "simulated:altitude_sensor",
    "simulated:velocity_sensor",
    "simulated:gimbal_sensor",
    "simulated:optical_sensor",
    "simulated:laser_sensor",
    "simulated:laser_pointer",
    joints::SWIVEL,
    joints::LINK,
    joints::MERGING_GLUE,
    joints::SPRING,
    "simulated:auger_shaft",
    "simulated:auger_cog",
    "simulated:navigation_table",
    "simulated:white_nameplate",
    "simulated:orange_nameplate",
    "simulated:magenta_nameplate",
    "simulated:light_blue_nameplate",
    "simulated:yellow_nameplate",
    "simulated:lime_nameplate",
    "simulated:pink_nameplate",
    "simulated:gray_nameplate",
    "simulated:light_gray_nameplate",
    "simulated:cyan_nameplate",
    "simulated:purple_nameplate",
    "simulated:blue_nameplate",
    "simulated:brown_nameplate",
    "simulated:green_nameplate",
    "simulated:red_nameplate",
    "simulated:black_nameplate",
    "simulated:iron_handle",
    "simulated:copper_handle",
    "simulated:white_handle",
    "simulated:orange_handle",
    "simulated:magenta_handle",
    "simulated:light_blue_handle",
    "simulated:yellow_handle",
    "simulated:lime_handle",
    "simulated:pink_handle",
    "simulated:gray_handle",
    "simulated:light_gray_handle",
    "simulated:cyan_handle",
    "simulated:purple_handle",
    "simulated:blue_handle",
    "simulated:brown_handle",
    "simulated:green_handle",
    "simulated:red_handle",
    "simulated:black_handle",
    crate::machines::wheel_mount::ID,
    crate::machines::borehead::BEARING,
    crate::machines::borehead::WHEEL,
    joints::ROPE_CONNECTOR,
    joints::ROPE_WINCH,
    joints::DOCKING,
    joints::MAGNET,
    crate::machines::torsion_spring::ID,
    crate::machines::linked_typewriter::ID,
    "simulated:white_portable_engine",
    "simulated:orange_portable_engine",
    "simulated:magenta_portable_engine",
    "simulated:light_blue_portable_engine",
    "simulated:yellow_portable_engine",
    "simulated:lime_portable_engine",
    "simulated:pink_portable_engine",
    "simulated:gray_portable_engine",
    "simulated:light_gray_portable_engine",
    "simulated:cyan_portable_engine",
    "simulated:purple_portable_engine",
    "simulated:blue_portable_engine",
    "simulated:brown_portable_engine",
    "simulated:green_portable_engine",
    "simulated:red_portable_engine",
    "simulated:black_portable_engine",
    "aeronautics:white_envelope_encased_shaft",
    "aeronautics:orange_envelope_encased_shaft",
    "aeronautics:magenta_envelope_encased_shaft",
    "aeronautics:light_blue_envelope_encased_shaft",
    "aeronautics:yellow_envelope_encased_shaft",
    "aeronautics:lime_envelope_encased_shaft",
    "aeronautics:pink_envelope_encased_shaft",
    "aeronautics:gray_envelope_encased_shaft",
    "aeronautics:light_gray_envelope_encased_shaft",
    "aeronautics:cyan_envelope_encased_shaft",
    "aeronautics:purple_envelope_encased_shaft",
    "aeronautics:blue_envelope_encased_shaft",
    "aeronautics:brown_envelope_encased_shaft",
    "aeronautics:green_envelope_encased_shaft",
    "aeronautics:red_envelope_encased_shaft",
    "aeronautics:black_envelope_encased_shaft",
    "simulated:white_symmetric_sail",
    "simulated:orange_symmetric_sail",
    "simulated:magenta_symmetric_sail",
    "simulated:light_blue_symmetric_sail",
    "simulated:yellow_symmetric_sail",
    "simulated:lime_symmetric_sail",
    "simulated:pink_symmetric_sail",
    "simulated:gray_symmetric_sail",
    "simulated:light_gray_symmetric_sail",
    "simulated:cyan_symmetric_sail",
    "simulated:purple_symmetric_sail",
    "simulated:blue_symmetric_sail",
    "simulated:brown_symmetric_sail",
    "simulated:green_symmetric_sail",
    "simulated:red_symmetric_sail",
    "simulated:black_symmetric_sail",
    "aeronautics:white_envelope",
    "aeronautics:orange_envelope",
    "aeronautics:magenta_envelope",
    "aeronautics:light_blue_envelope",
    "aeronautics:yellow_envelope",
    "aeronautics:lime_envelope",
    "aeronautics:pink_envelope",
    "aeronautics:gray_envelope",
    "aeronautics:light_gray_envelope",
    "aeronautics:cyan_envelope",
    "aeronautics:purple_envelope",
    "aeronautics:blue_envelope",
    "aeronautics:brown_envelope",
    "aeronautics:green_envelope",
    "aeronautics:red_envelope",
    "aeronautics:black_envelope",
];
/// Of [`BLOCKS`], the ones with a block entity: the anchor, and the propellers (kinetic blocks: `config`, their stress
/// impact is 4).
pub const BLOCK_ENTITIES: &[&str] =
    &[ANCHOR, "aeronautics:wooden_propeller", "aeronautics:andesite_propeller", rules::SMART_PROPELLER, rules::PROPELLER_BEARING, rules::GYRO_BEARING,
      crate::machines::analog_lever::THROTTLE, crate::machines::fluid_valve_handle::WHEEL, crate::machines::mounted_cannon::ID,
      crate::machines::sim_diodes::ACCUMULATOR, crate::machines::sim_diodes::INDUCTOR,
      crate::machines::sim_gearshift::DIRECTIONAL_GEARSHIFT, crate::machines::sim_gearshift::ANALOG_TRANSMISSION,
      crate::machines::sim_receivers::DIRECTIONAL, crate::machines::sim_receivers::MODULATING,
      "simulated:altitude_sensor", "simulated:velocity_sensor", "simulated:gimbal_sensor", "simulated:optical_sensor",
      "simulated:laser_sensor", "simulated:laser_pointer",
      joints::SWIVEL, joints::SPRING,
      // The burner and the vent keep their value panel's setting (`ScrollValue`).
      rules::BURNER, rules::STEAM_VENT,
      "simulated:auger_shaft", "simulated:auger_cog", "simulated:navigation_table", "simulated:white_nameplate", "simulated:orange_nameplate", "simulated:magenta_nameplate", "simulated:light_blue_nameplate", "simulated:yellow_nameplate", "simulated:lime_nameplate", "simulated:pink_nameplate", "simulated:gray_nameplate", "simulated:light_gray_nameplate", "simulated:cyan_nameplate", "simulated:purple_nameplate", "simulated:blue_nameplate", "simulated:brown_nameplate", "simulated:green_nameplate", "simulated:red_nameplate", "simulated:black_nameplate",
      crate::machines::wheel_mount::ID, crate::machines::borehead::BEARING,
      joints::ROPE_CONNECTOR, joints::ROPE_WINCH, joints::DOCKING, joints::MAGNET, crate::machines::torsion_spring::ID,
      crate::machines::linked_typewriter::ID,
      "simulated:white_portable_engine", "simulated:orange_portable_engine", "simulated:magenta_portable_engine", "simulated:light_blue_portable_engine", "simulated:yellow_portable_engine", "simulated:lime_portable_engine", "simulated:pink_portable_engine", "simulated:gray_portable_engine", "simulated:light_gray_portable_engine", "simulated:cyan_portable_engine", "simulated:purple_portable_engine", "simulated:blue_portable_engine", "simulated:brown_portable_engine", "simulated:green_portable_engine", "simulated:red_portable_engine", "simulated:black_portable_engine",
      "aeronautics:white_envelope_encased_shaft",
      "aeronautics:orange_envelope_encased_shaft",
      "aeronautics:magenta_envelope_encased_shaft",
      "aeronautics:light_blue_envelope_encased_shaft",
      "aeronautics:yellow_envelope_encased_shaft",
      "aeronautics:lime_envelope_encased_shaft",
      "aeronautics:pink_envelope_encased_shaft",
      "aeronautics:gray_envelope_encased_shaft",
      "aeronautics:light_gray_envelope_encased_shaft",
      "aeronautics:cyan_envelope_encased_shaft",
      "aeronautics:purple_envelope_encased_shaft",
      "aeronautics:blue_envelope_encased_shaft",
      "aeronautics:brown_envelope_encased_shaft",
      "aeronautics:green_envelope_encased_shaft",
      "aeronautics:red_envelope_encased_shaft",
      "aeronautics:black_envelope_encased_shaft",
    ];

/// `config`: each propeller's stress impact (`kinetics.stressValues.v2.impact`): 4 for the Wooden, Andesite and Smart
/// Propellers, 2 for the Propeller Bearing and its Gyroscopic sibling.
pub fn propeller_impact(block: &str) -> f32 {
    let c = create_kinetics::rules::airship_config::current();
    let impact = match block {
        "aeronautics:andesite_propeller" => c.andesite_propeller_impact,
        rules::SMART_PROPELLER => c.smart_propeller_impact,
        rules::PROPELLER_BEARING => c.propeller_bearing_impact,
        rules::GYRO_BEARING => c.gyro_bearing_impact,
        _ => c.wooden_propeller_impact,
    };
    impact as f32
}

// --- the ship at run time (server) -----------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct Burner {
    local: Pos,
    output: f64,
    on: bool,
    /// Its redstone level, 0 to 15: a Steam Vent scales its output by it; a burner is full (15) when on.
    power: u8,
}

#[derive(Clone, Debug, PartialEq)]
struct Propeller {
    local: Pos,
    facing: Dir,
    rpm: f64,
    on: bool,
    /// A redstone signal on it (in its plot): a Gyroscopic Propeller Bearing then pushes along its facing.
    powered: bool,
}

/// One balloon and the burners that fill it.
struct Lifting {
    balloon: Balloon,
    burners: Vec<usize>,
    hot_air: f64,
}

struct Ship {
    dimension: String,
    body: BodyId,
    moving: Moving,
    /// What a local cell holds, and the cells' bounds: for the balloons and the ground check.
    cells: HashMap<Pos, String>,
    min: Pos,
    max: Pos,
    burners: Vec<Burner>,
    propellers: Vec<Propeller>,
    lifting: Vec<Lifting>,
    anchor: Option<Pos>,
    data_at: i64,
    /// The shape table's version the body was built with ([`crate::solid::shapes::version`]).
    shapes_at: u64,
    /// Its Honey Glue (relative to its anchor), taken from the level at assembly and put back at set-down.
    honey: Vec<create_kinetics::rules::super_glue::GlueBox>,
    /// The pose a tick ago, for the solid registry's carry.
    prev: Option<(DVec3, DQuat)>,
    /// The game time the anchor's data was saved at when this ship was read from it.
    born_from: i64,
    /// Where its real blocks are kept and run (`plot.rs`); `None` for a ship too wide for a plot.
    plot: Option<plot::Plot>,
    /// The chunks held under it while it flies.
    held: plot::Held,
    /// What the tick's forces read of its blocks, counted once after they change (`None`: count again).
    tally: Option<Tally>,
}

/// `perf`: what [`apply_forces`] reads of a ship's blocks each tick, counted when they change instead: its lifting
/// floating materials (each with its blocks' count, times their `floating_scale`) and their blocks' middle (local),
/// its airtight blocks, and for each propeller its block, whether it is reversed and the sails a bearing turns.
struct Tally {
    floats: Vec<(&'static physics::Floating, f64)>,
    float_middle: DVec3,
    airtight: usize,
    propellers: HashMap<Pos, PropellerTally>,
}

struct PropellerTally {
    block: String,
    reversed: bool,
    sails: u32,
}

impl Tally {
    fn of(cells: &HashMap<Pos, String>, moving: &Moving, propellers: &[Propeller]) -> Self {
        let mut floats: Vec<(&'static physics::Floating, f64)> = Vec::new();
        let (mut mid, mut n) = (DVec3::ZERO, 0.0);
        let mut airtight = 0;
        // In a fixed order (the cells' table has none), so a ship's forces add up alike every time.
        let mut order: Vec<(&Pos, &String)> = cells.iter().collect();
        order.sort_unstable_by_key(|(p, _)| **p);
        for (p, name) in order {
            if rules::is_airtight(name) {
                airtight += 1;
            }
            let Some((f, scale)) = physics::lift_of(name) else { continue };
            match floats.iter_mut().find(|(m, _)| m.id == f.id) {
                Some((_, count)) => *count += scale,
                None => floats.push((f, scale)),
            }
            mid += DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
            n += 1.0;
        }
        let propellers = propellers
            .iter()
            .filter_map(|p| {
                let block = cells.get(&p.local)?.clone();
                let reversed = moving.blocks.iter().any(|b| b.local == p.local && b.state.name == block && b.state.get("reversed") == Some("true"));
                let sails = if rules::is_sail_bearing(&block) { rules::propeller_sails(cells, p.local, p.facing) } else { 0 };
                Some((p.local, PropellerTally { block, reversed, sails }))
            })
            .collect();
        Tally { floats, float_middle: if n > 0.0 { mid / n } else { DVec3::ZERO }, airtight, propellers }
    }
}

#[derive(Default)]
struct Level {
    world: Option<SableWorld>,
    /// The world box each ship's colliders were last read for.
    read: HashMap<u64, [i32; 6]>,
    refreshed_at: i64,
}

static SHIPS: LazyLock<Mutex<HashMap<u64, Ship>>> = LazyLock::new(Mutex::default);
static LEVELS: LazyLock<Mutex<HashMap<String, Level>>> = LazyLock::new(Mutex::default);

/// Where a block kept in a live ship's plot really is: the world position of its middle, the ship's turn, the
/// velocity of that point and the ship's spin (radians a second, world axes), and its cell in the ship's own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipFrame {
    pub position: [f64; 3],
    pub rotation: Quat,
    pub velocity: [f64; 3],
    pub spin: [f64; 3],
    pub local: Pos,
}

/// Each live plot's ship pose after the last step, by level (`0` overworld, `1` nether, `2` end) and plot index:
/// its origin, pose and centre of mass (ship-local). Its own table, filled after the step, so a block ticking in a
/// plot reads it without the ships' locks.
static FRAMES: LazyLock<Mutex<HashMap<(u8, u32), (Pos, Pose, DVec3)>>> = LazyLock::new(Mutex::default);

fn level_key(dimension: &str) -> u8 {
    match dimension {
        "minecraft:the_nether" => 1,
        "minecraft:the_end" => 2,
        _ => 0,
    }
}

/// The ship a block of a live plot belongs to, seen from that block at `plot_pos` (sensors read their ship's real
/// pose through this). `None` for a block that isn't on a flying ship.
pub fn ship_frame(dimension: &str, plot_pos: Pos) -> Option<ShipFrame> {
    frame_at(dimension, plot_pos.map(|c| f64::from(c) + 0.5))
}

/// [`ship_frame`] of any point of a live plot.
pub fn frame_at(dimension: &str, point: [f64; 3]) -> Option<ShipFrame> {
    let cell = point.map(|c| c.floor() as i32);
    if !plots::in_plot_strip(cell) {
        return None;
    }
    let index = plots::plot_of(cell)?;
    let (origin, pose, com) = *lock(&FRAMES).get(&(level_key(dimension), index))?;
    let local = plots::from_plot(origin, cell)?;
    let rotation = to_dquat(pose.rotation);
    let base = DVec3::from_array(pose.position);
    let at = base + rotation * (DVec3::from_array(point) - DVec3::from_array(origin.map(f64::from)));
    let spin = DVec3::from_array(pose.spin);
    let velocity = DVec3::from_array(pose.velocity) + spin.cross(at - (base + rotation * com));
    Some(ShipFrame { position: at.to_array(), rotation: pose.rotation, velocity: velocity.to_array(), spin: pose.spin, local })
}

/// The plot cells of a level's flying ships whose block `pick` picks. Empty while the ships' table is busy.
pub fn cells_where(dimension: &str, pick: fn(&str) -> bool) -> Vec<Pos> {
    let Ok(ships) = SHIPS.try_lock() else { return Vec::new() };
    ships
        .values()
        .filter(|ship| ship.dimension == dimension)
        .filter_map(|ship| Some((ship, ship.plot.as_ref().filter(|p| p.live)?.origin)))
        .flat_map(|(ship, origin)| {
            ship.cells.iter().filter(|(_, name)| pick(name)).map(move |(local, _)| plots::to_plot(origin, *local))
        })
        .collect()
}

/// Breaks the block at `pos`, which drops where it is seen: on a flying ship that is where the ship is, not its plot.
pub fn break_dropping(host: &mut dyn Host, pos: Pos) {
    let at = ship_frame(host.dimension(), pos).map_or(util::centre(pos), |f| f.position);
    for stack in host.destroy_block(pos, None, true).unwrap_or_default() {
        let _ = util::spawn_item(host, at, &stack, [0.0; 3], 10);
    }
}

fn lock<T>(m: &'static LazyLock<Mutex<T>>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn new_world() -> SableWorld {
    SableWorld::new(StepConfig { dt: rules::TICK, max_substeps: 1, gravity: DVec3::new(0.0, -rules::GRAVITY, 0.0) })
}

fn cells_of(moving: &Moving) -> (HashMap<Pos, String>, Pos, Pos) {
    let mut cells = HashMap::new();
    let (mut min, mut max) = ([i32::MAX; 3], [i32::MIN; 3]);
    for b in &moving.blocks {
        cells.insert(b.local, b.state.name.clone());
        for i in 0..3 {
            min[i] = min[i].min(b.local[i]);
            max[i] = max[i].max(b.local[i]);
        }
    }
    (cells, min, max)
}

/// The balloons above the burners: burners under the same balloon share it.
fn liftings(cells: &HashMap<Pos, String>, min: Pos, max: Pos, burners: &[Burner], old: &[Lifting]) -> Vec<Lifting> {
    let mut out: Vec<Lifting> = Vec::new();
    for (i, burner) in burners.iter().enumerate() {
        let cell = |c: [i32; 3]| cells.get(&c).cloned();
        let range = rules::balloon_range(cells.get(&burner.local).map_or(rules::BURNER, String::as_str));
        let Some(balloon) = rules::balloon_within(burner.local, min, max, range, &cell) else { continue };
        if let Some(shared) = out.iter_mut().find(|l| l.balloon.cells.first() == balloon.cells.first()) {
            shared.burners.push(i);
            continue;
        }
        let hot_air = old.iter().find(|l| l.balloon.cells.first() == balloon.cells.first()).map_or(0.0, |l| l.hot_air);
        out.push(Lifting { balloon, burners: vec![i], hot_air });
    }
    out
}

fn body_desc(moving: &Moving, translation: DVec3, rotation: DQuat) -> BodyDesc {
    body_desc_merged(moving, translation, rotation, true)
}

/// [`body_desc`], with the whole cubes of one material merged into few boxes (`merge`) or each block on its own.
fn body_desc_merged(moving: &Moving, translation: DVec3, rotation: DQuat, merge: bool) -> BodyDesc {
    let mut desc = BodyDesc::from_blocks(None, translation, rotation, IVec3::ZERO, std::iter::empty());
    // Each block collides with its own shape (the game's, once the solid registry has asked for it; a full cube or
    // nothing until then), and weighs its mass however small the shape.
    // Whole cubes by cell, by material (friction, restitution and density, as bits): merged below.
    let mut cubes: HashMap<Pos, usize> = HashMap::new();
    let mut materials: Vec<[u64; 3]> = Vec::new();
    // `perf`: each state's shape and physics worked out once (a hull is a few states many times over).
    let mut by_state: HashMap<&State, (Vec<rules::ColliderBox>, physics::Physics)> = HashMap::new();
    for block in &moving.blocks {
        let (colliders, physics) = by_state.entry(&block.state).or_insert_with(|| {
            let shape = crate::solid::shapes::boxes_of(&block.state);
            let boxes: Vec<([f64; 3], [f64; 3])> = shape.iter().map(|b| (b.min, b.max)).collect();
            // Mass, friction and restitution from the data (`rules::airship_physics`), for the block's state.
            let physics = physics::physics_of(&block.state.name, &|k| block.state.get(k).map(str::to_owned));
            (rules::collider_boxes(&boxes, physics.mass), physics)
        });
        let cell = IVec3::new(block.local[0], block.local[1], block.local[2]);
        let at = cell.as_dvec3();
        if merge && rules::is_whole_cube(&colliders) && !cubes.contains_key(&block.local) {
            let key = [physics.friction.to_bits(), physics.restitution.to_bits(), colliders[0].density.to_bits()];
            let m = materials.iter().position(|k| *k == key).unwrap_or_else(|| {
                materials.push(key);
                materials.len() - 1
            });
            cubes.insert(block.local, m);
            continue;
        }
        for c in colliders.iter() {
            desc.blocks.push(BlockCollider {
                block: cell,
                min: at + DVec3::from_array(c.min),
                max: at + DVec3::from_array(c.max),
                friction: physics.friction,
                restitution: physics.restitution,
                density: c.density,
            });
        }
    }
    // `perf`: the merged boxes weigh, turn and touch as their cubes do, in far fewer colliders.
    for (min, max, m) in rules::merge_cubes(&cubes) {
        let [friction, restitution, density] = materials[m].map(f64::from_bits);
        let min = IVec3::from_array(min);
        desc.blocks.push(BlockCollider {
            block: min,
            min: min.as_dvec3(),
            max: IVec3::from_array(max).as_dvec3() + DVec3::ONE,
            friction,
            restitution,
            density,
        });
    }
    desc.linear_damping = rules::DAMPING_PER_S;
    desc.angular_damping = rules::DAMPING_PER_S;
    desc.gravity_scale = 1.0;
    desc.ccd = true;
    desc
}

// --- the saved form ----------------------------------------------------------------------------------------------

fn doubles(v: &[f64]) -> Tag {
    Tag::List(v.iter().map(|d| Tag::Double(d.to_bits())).collect())
}

fn doubles_of<const N: usize>(nbt: &Compound, key: &str) -> Option<[f64; N]> {
    match util::get(nbt, key) {
        Some(Tag::List(list)) if list.len() == N => {
            let mut out = [0.0; N];
            for (i, t) in list.iter().enumerate() {
                let Tag::Double(bits) = t else { return None };
                out[i] = f64::from_bits(*bits);
                if !out[i].is_finite() {
                    return None;
                }
            }
            Some(out)
        }
        _ => None,
    }
}

fn double_of(nbt: &Compound, key: &str) -> f64 {
    match util::get(nbt, key) {
        Some(Tag::Double(bits)) => f64::from_bits(*bits),
        _ => 0.0,
    }
}

fn long_of(nbt: &Compound, key: &str) -> Option<i64> {
    match util::get(nbt, key) {
        Some(Tag::Long(v)) => Some(*v),
        _ => None,
    }
}

fn pos_tag(p: Pos) -> Tag {
    Tag::IntArray(p.to_vec())
}

fn pos_of(tag: Option<&Tag>) -> Option<Pos> {
    match tag {
        Some(Tag::IntArray(v)) if v.len() == 3 => Some([v[0], v[1], v[2]]),
        _ => None,
    }
}

/// The pose of a ship as it is saved and sent: where its local origin is, its turn, and how both change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: [f64; 3],
    pub rotation: Quat,
    pub velocity: [f64; 3],
    /// Angular velocity, radians a second, world axes.
    pub spin: [f64; 3],
    pub time: i64,
}

impl Pose {
    /// The pose `dt` ticks on, by its velocities (at most three ticks: the next news comes before).
    pub fn at(&self, t: f64) -> ([f64; 3], Quat) {
        let dt = ((t - self.time as f64).clamp(0.0, 3.0)) * rules::TICK;
        let position = [0, 1, 2].map(|i| self.position[i] + self.velocity[i] * dt);
        let q = to_dquat(self.rotation);
        let w = DVec3::from_array(self.spin);
        let turned = if w.length_squared() > 1e-12 { DQuat::from_scaled_axis(w * dt) * q } else { q };
        (position, from_dquat(turned.normalize()))
    }

    fn write(&self, nbt: &mut Compound) {
        nbt.insert(POSITION.into(), doubles(&self.position));
        nbt.insert(ROTATION.into(), doubles(&self.rotation));
        nbt.insert(VELOCITY.into(), doubles(&self.velocity));
        nbt.insert(SPIN.into(), doubles(&self.spin));
        nbt.insert(TIME.into(), Tag::Long(self.time));
    }

    fn read(nbt: &Compound) -> Option<Self> {
        let rotation: [f64; 4] = doubles_of(nbt, ROTATION)?;
        let len = rotation.iter().map(|c| c * c).sum::<f64>().sqrt();
        if !(0.5..1.5).contains(&len) {
            return None;
        }
        Some(Pose {
            position: doubles_of(nbt, POSITION)?,
            rotation: rotation.map(|c| c / len),
            velocity: doubles_of(nbt, VELOCITY).unwrap_or([0.0; 3]),
            spin: doubles_of(nbt, SPIN).unwrap_or([0.0; 3]),
            time: long_of(nbt, TIME).unwrap_or(0),
        })
    }

    fn encode(&self, anchor: Pos) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + 8 + 13 * 8);
        for v in anchor {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.time.to_le_bytes());
        for v in self.position.iter().chain(&self.rotation).chain(&self.velocity).chain(&self.spin) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    fn decode(data: &[u8]) -> Option<(Pos, Pose)> {
        if data.len() != 12 + 8 + 13 * 8 {
            return None;
        }
        let int = |i: usize| i32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        let anchor = [int(0), int(4), int(8)];
        let time = i64::from_le_bytes(data[12..20].try_into().unwrap());
        let f = |k: usize| f64::from_le_bytes(data[20 + 8 * k..28 + 8 * k].try_into().unwrap());
        let all: Vec<f64> = (0..13).map(f).collect();
        if all.iter().any(|v| !v.is_finite()) {
            return None;
        }
        Some((anchor, Pose {
            position: [all[0], all[1], all[2]],
            rotation: [all[3], all[4], all[5], all[6]],
            velocity: [all[7], all[8], all[9]],
            spin: [all[10], all[11], all[12]],
            time,
        }))
    }
}

fn to_dquat(q: Quat) -> DQuat {
    DQuat::from_xyzw(q[0], q[1], q[2], q[3])
}

fn from_dquat(q: DQuat) -> Quat {
    [q.x, q.y, q.z, q.w]
}

fn write_parts(nbt: &mut Compound, ship: &Ship) {
    let burners = ship
        .burners
        .iter()
        .map(|b| {
            let mut c = Compound::new();
            c.insert("Local".into(), pos_tag(b.local));
            c.insert("Output".into(), Tag::Double(b.output.to_bits()));
            c.insert("On".into(), Tag::Byte(i8::from(b.on)));
            Tag::Compound(c)
        })
        .collect();
    nbt.insert(BURNERS.into(), Tag::List(burners));
    let propellers = ship
        .propellers
        .iter()
        .map(|p| {
            let mut c = Compound::new();
            c.insert("Local".into(), pos_tag(p.local));
            c.insert("Facing".into(), Tag::String(p.facing.name().into()));
            c.insert("Rpm".into(), Tag::Double(p.rpm.to_bits()));
            c.insert("On".into(), Tag::Byte(i8::from(p.on)));
            Tag::Compound(c)
        })
        .collect();
    nbt.insert(PROPELLERS.into(), Tag::List(propellers));
    let air: Vec<f64> = ship.lifting.iter().map(|l| l.hot_air).collect();
    nbt.insert(HOT_AIR.into(), doubles(&air));
}

fn read_parts(nbt: &Compound) -> (Vec<Burner>, Vec<Propeller>, Vec<f64>) {
    let list = |key: &str| match util::get(nbt, key) {
        Some(Tag::List(list)) => list.iter().filter_map(|t| if let Tag::Compound(c) = t { Some(c.clone()) } else { None }).collect(),
        _ => Vec::new(),
    };
    let burners = list(BURNERS)
        .iter()
        .filter_map(|c| {
            Some(Burner {
                local: pos_of(util::get(c, "Local"))?,
                output: double_of(c, "Output").clamp(0.0, rules::panel_max(rules::STEAM_VENT).max(rules::panel_max(rules::BURNER))),
                on: util::boolean(c, "On"),
                power: 15,
            })
        })
        .collect();
    let propellers = list(PROPELLERS)
        .iter()
        .filter_map(|c| {
            let facing = match util::get(c, "Facing") {
                Some(Tag::String(s)) => Dir::from_name(&s.to_string_lossy())?,
                _ => return None,
            };
            let rpm = double_of(c, "Rpm");
            Some(Propeller { local: pos_of(util::get(c, "Local"))?, facing, rpm: if rpm.is_finite() { rpm.clamp(-256.0, 256.0) } else { 0.0 }, on: util::boolean(c, "On"), powered: false })
        })
        .collect();
    let air = match util::get(nbt, HOT_AIR) {
        Some(Tag::List(list)) => list.iter().filter_map(|t| if let Tag::Double(b) = t { Some(f64::from_bits(*b)) } else { None }).collect(),
        _ => Vec::new(),
    };
    (burners, propellers, air)
}

/// The anchor's whole data: the structure (for the client and the solid registry), the ship's id, parts and pose.
fn anchor_data(id: u64, ship: &Ship, pose: &Pose) -> Compound {
    let mut c = Compound::new();
    c.insert(engine::RUNNING.into(), Tag::Byte(1));
    c.insert(engine::CONTRAPTION.into(), Tag::Compound(ship.moving.to_nbt(false)));
    c.insert(SHIP_ID.into(), Tag::Long(id as i64));
    if !ship.honey.is_empty() {
        c.insert(HONEY.into(), super::super_glue::boxes_tag(&ship.honey));
    }
    if let Some(p) = &ship.plot {
        c.insert(PLOT_INDEX.into(), Tag::Int(p.index as i32));
        c.insert(PLOT_ORIGIN.into(), pos_tag(p.origin));
        c.insert(PLOT_LIVE.into(), Tag::Byte(i8::from(p.live)));
    }
    write_parts(&mut c, ship);
    pose.write(&mut c);
    c
}

// --- assembly ----------------------------------------------------------------------------------------------------

fn is_air(name: &str) -> bool {
    matches!(name, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

fn add(a: Pos, b: Pos) -> Pos {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Pos, b: Pos) -> Pos {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The glued cells of a ship assembled at `assembler`: the glue boxes holding it or a block next to it, and the
/// glue boxes touching those (as Create's glue holds a structure together).
fn glued_cells(host: &mut dyn Host, assembler: Pos) -> Vec<Pos> {
    // Super Glue and Honey Glue alike (`docs`: Honey Glue "exclusively attaches to Simulated Contraptions"; overlapping
    // boxes of either join).
    let mut boxes = super::super_glue::load(host).boxes;
    boxes.extend(super::super_glue::load_kind(host, super::super_glue::Kind::Honey).boxes);
    let set = create_kinetics::rules::super_glue::GlueSet::new(boxes);
    let touches = |b: &create_kinetics::rules::super_glue::GlueBox, p: Pos| (0..3).all(|i| p[i] >= b.min[i] - 1 && p[i] <= b.max[i] + 1);
    let mut chosen: Vec<usize> = set.boxes.iter().enumerate().filter(|(_, b)| touches(b, assembler)).map(|(i, _)| i).collect();
    let mut grew = true;
    while grew {
        grew = false;
        for (i, b) in set.boxes.iter().enumerate() {
            if chosen.contains(&i) {
                continue;
            }
            let overlaps = chosen.iter().any(|&j| {
                let c = &set.boxes[j];
                (0..3).all(|k| b.min[k] <= c.max[k] + 1 && c.min[k] <= b.max[k] + 1)
            });
            if overlaps {
                chosen.push(i);
                grew = true;
            }
        }
    }
    let mut cells = HashSet::from([assembler]);
    for &i in &chosen {
        let b = &set.boxes[i];
        let volume = (0..3).map(|k| i64::from(b.max[k] - b.min[k] + 1)).product::<i64>();
        if volume > 64 * 64 * 64 {
            continue;
        }
        for x in b.min[0]..=b.max[0] {
            for y in b.min[1]..=b.max[1] {
                for z in b.min[2]..=b.max[2] {
                    cells.insert([x, y, z]);
                }
            }
        }
    }
    let mut out: Vec<Pos> = cells.into_iter().collect();
    out.sort();
    out
}

fn say(host: &mut dyn Host, who: u128, key: &str, english: &str) {
    host.action_bar(who, Text::translate_with_fallback(key, english, vec![]));
}

/// A propeller's speed: its own, as the kinetic network gave it (it is a kinetic block on its shaft, so clutches and
/// gearboxes on the way count).
fn drive_speed(host: &dyn Host, at: Pos, _facing: Dir) -> f64 {
    host.mod_block_entity(at).map_or(0.0, |e| f64::from(crate::kinetic::speed(&e)))
}

/// `PhysicsAssemblerBlock`'s use: the glued blocks become a ship.
fn assemble(host: &mut dyn Host, assembler: Pos, who: u128) -> bool {
    let dimension = host.dimension();
    let Some(level) = host.level(dimension) else { return false };
    let mut found: Vec<(Pos, State)> = Vec::new();
    for cell in glued_cells(host, assembler) {
        // The whole state, properties and all (`Host::block` gives the name only).
        let Some(text) = crate::compat::state_text(&*host, level, cell) else { continue };
        if is_air(text.split('[').next().unwrap_or("")) {
            continue;
        }
        let state = State::parse(&text);
        if matches!(state.name.as_str(), "minecraft:bedrock" | "minecraft:barrier" | "minecraft:end_portal_frame" | ANCHOR) {
            continue;
        }
        found.push((cell, state));
    }
    if found.len() <= 1 {
        say(host, who, "simulated.gui.assembly.exception.nothing_glued", "Glue the blocks to assemble with Super Glue first");
        return true;
    }
    if found.len() > rules::max_blocks() {
        say(host, who, "simulated.gui.assembly.exception.too_large", "Too many blocks to assemble");
        return true;
    }
    let local_of = |p: Pos| sub(p, assembler);
    // Burners and propellers keep what they were doing in the world.
    let mut burners = Vec::new();
    let mut propellers = Vec::new();
    for (pos, state) in &found {
        if state.name == rules::BURNER {
            let on = host.neighbor_signal(dimension, *pos) > 0 || state.get("powered") == Some("true");
            let output = panel_at(&*host, *pos, rules::BURNER);
            burners.push(Burner { local: local_of(*pos), output, on, power: 15 });
        } else if state.name == rules::STEAM_VENT {
            let power = host.neighbor_signal(dimension, *pos).clamp(0, 15) as u8;
            let output = vent_output(&*host, *pos, None);
            burners.push(Burner { local: local_of(*pos), output, on: power > 0, power });
        } else if rules::is_propeller(state.name.as_str()) {
            let facing = pivot_or_facing(state);
            let rpm = drive_speed(&*host, *pos, facing);
            let powered = host.neighbor_signal(dimension, *pos) > 0;
            propellers.push(Propeller { local: local_of(*pos), facing, rpm, on: rpm != 0.0, powered });
        }
    }
    let moving = engine::capture(host, assembler, &found, &[], &local_of);
    // Its Honey Glue leaves the level with it, as Super Glue does (`engine::capture`).
    let cells: Vec<Pos> = found.iter().map(|(p, _)| *p).collect();
    let honey: Vec<create_kinetics::rules::super_glue::GlueBox> = super::super_glue::capture_honey(host, &cells, &cells, [0; 3])
        .into_iter()
        .map(|g| create_kinetics::rules::super_glue::GlueBox::span(local_of(g.min), local_of(g.max)))
        .collect();
    engine::remove_from_world(host, &moving, &|local| add(local, assembler), &mut |_, _, _| false);
    let translation = DVec3::new(f64::from(assembler[0]), f64::from(assembler[1]), f64::from(assembler[2]));
    let desc = body_desc(&moving, translation, DQuat::IDENTITY);
    let body = {
        let mut levels = lock(&LEVELS);
        let level = levels.entry(dimension.to_owned()).or_default();
        let world = level.world.get_or_insert_with(new_world);
        match world.spawn_body(desc) {
            Ok(body) => body,
            Err(e) => {
                drop(levels);
                // Put the blocks back: nothing is lost to a refusal.
                engine::place_in_world(host, &moving, &Transform::from_angle(assembler, Axis::Y, 0.0), &mut |_, _, _| false);
                eprintln!("create: a ship could not be made: {e}");
                return true;
            }
        }
    };
    let (cells, min, max) = cells_of(&moving);
    let lifting = liftings(&cells, min, max, &burners, &[]);
    let id = (util::random() as u64) << 32 | u64::from(util::random() as u32) | 1;
    let now = util::game_time(&*host);
    let ship = Ship {
        dimension: dimension.to_owned(),
        body,
        moving,
        cells,
        min,
        max,
        burners,
        propellers,
        lifting,
        anchor: None,
        data_at: i64::MIN,
        shapes_at: 0,
        honey,
        prev: None,
        born_from: now,
        plot: None,
        held: plot::Held::new(),
        tally: None,
    };
    let mut ships = lock(&SHIPS);
    let mut ship = ship;
    ship.plot = new_plot(host, &ships, &ship, assembler[1]);
    ships.insert(id, ship);
    drop(ships);
    // The world's colliders round it are read again: they held its blocks, and a ship next to it stood on them.
    refresh_terrain(dimension);
    util::create_sound_at(host, "contraption_assemble", assembler, 1.0, 1.0);
    true
}

// --- the level tick (server) -------------------------------------------------------------------------------------

/// The world box (inclusive) round a ship's blocks at a pose, `margin` blocks wider.
fn world_box(min: Pos, max: Pos, position: DVec3, rotation: DQuat, margin: i32) -> [i32; 6] {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for corner in 0..8 {
        let local = DVec3::new(
            f64::from(if corner & 1 == 0 { min[0] } else { max[0] + 1 }),
            f64::from(if corner & 2 == 0 { min[1] } else { max[1] + 1 }),
            f64::from(if corner & 4 == 0 { min[2] } else { max[2] + 1 }),
        );
        let w = position + rotation * local;
        for i in 0..3 {
            lo[i] = lo[i].min(w[i]);
            hi[i] = hi[i].max(w[i]);
        }
    }
    [
        lo[0].floor() as i32 - margin,
        lo[1].floor() as i32 - margin,
        lo[2].floor() as i32 - margin,
        hi[0].ceil() as i32 + margin,
        hi[1].ceil() as i32 + margin,
        hi[2].ceil() as i32 + margin,
    ]
}

/// Whether cell `p` was read with box `b`: inside it, and among the first [`TERRAIN_CELLS`] [`solid_cells`] looks at.
fn read_with(b: [i32; 6], p: Pos) -> bool {
    if (0..3).any(|i| p[i] < b[i] || p[i] > b[i + 3]) {
        return false;
    }
    let (dz, dy) = (i64::from(b[5] - b[2] + 1), i64::from(b[4] - b[1] + 1));
    let index = (i64::from(p[0] - b[0]) * dz + i64::from(p[2] - b[2])) * dy + i64::from(p[1] - b[1]);
    index < TERRAIN_CELLS as i64
}

/// A world block's friction if the physics stands on it (Create's `solid`: a block with a collision shape), from its
/// name.
fn terrain_friction(name: &str) -> Option<f64> {
    // Anchors (a ship's own among them) have no shape: one inside a ship would hold it up.
    if is_air(name) || name == ANCHOR || name == super::train_draw::ANCHOR || joints::not_terrain(name) {
        return None;
    }
    engine::solid(&State::parse(name)).then(|| physics::physics_of_name(name).friction)
}

/// The world's solid cells in box `b`, each with its friction (`rules::airship_physics`), for colliders. `perf`: the
/// cells read with `old` (the box read before for this ship since the terrain was last cleared, whose colliders are
/// still there) are skipped, so a ship that moves a block reads only the slab it moved into; each block name is
/// judged once.
fn solid_cells(host: &dyn Host, b: [i32; 6], old: Option<[i32; 6]>) -> Vec<(IVec3, f64)> {
    let mut out = Vec::new();
    let mut looked = 0usize;
    let mut kinds: HashMap<String, Option<f64>> = HashMap::new();
    for x in b[0]..=b[3] {
        for z in b[2]..=b[5] {
            for y in b[1]..=b[4] {
                looked += 1;
                if looked > TERRAIN_CELLS {
                    return out;
                }
                if old.is_some_and(|o| read_with(o, [x, y, z])) {
                    continue;
                }
                let name = host.block([x, y, z]);
                let friction = match kinds.get(&name) {
                    Some(f) => *f,
                    None => {
                        let f = terrain_friction(&name);
                        kinds.insert(name, f);
                        f
                    }
                };
                if let Some(friction) = friction {
                    out.push((IVec3::new(x, y, z), friction));
                }
            }
        }
    }
    out
}

/// Adds the world's blocks in `b` (those not read with `old`) to the level's terrain, each sliding as the data says
/// (ice is slippery, honey and soul sand sticky).
fn read_terrain(world: &mut SableWorld, host: &dyn Host, b: [i32; 6], old: Option<[i32; 6]>) {
    add_terrain(world, solid_cells(host, b, old));
}

fn add_terrain(world: &mut SableWorld, cells: Vec<(IVec3, f64)>) {
    let mut by_friction: Vec<(f64, Vec<IVec3>)> = Vec::new();
    for (cell, friction) in cells {
        match by_friction.iter_mut().find(|(f, _)| *f == friction) {
            Some((_, cells)) => cells.push(cell),
            None => by_friction.push((friction, vec![cell])),
        }
    }
    for (friction, cells) in by_friction {
        world.add_static_blocks_with_friction(cells, friction);
    }
}

/// `perf`: world blocks that changed while ships fly, by level (`level_key`), for the terrain read round them: a block
/// placed where a ship's box was read becomes terrain on the next tick. More than [`TERRAIN_NEWS_MAX`] in a tick reads
/// the boxes again whole.
static TERRAIN_NEWS: LazyLock<Mutex<[(Vec<Pos>, bool); 3]>> = LazyLock::new(Mutex::default);
const TERRAIN_NEWS_MAX: usize = 4096;
/// Whether any ship flies (in any level): the `block_changed` hook notes nothing otherwise.
static FLYING: AtomicBool = AtomicBool::new(false);

/// The `block_changed` hook: a world block changed (a plot's are the plot's business).
pub fn terrain_changed(dimension: &str, pos: Pos) {
    if !FLYING.load(Ordering::Relaxed) || plots::in_plot_strip(pos) {
        return;
    }
    let mut news = lock(&TERRAIN_NEWS);
    let (cells, overflow) = &mut news[usize::from(level_key(dimension))];
    if cells.len() < TERRAIN_NEWS_MAX {
        cells.push(pos);
    } else {
        *overflow = true;
    }
}

/// The blocks noted for level `key` since its last tick, and whether there were too many to note.
fn take_terrain_news(key: u8) -> (Vec<Pos>, bool) {
    let mut news = lock(&TERRAIN_NEWS);
    let (cells, overflow) = &mut news[usize::from(key)];
    (std::mem::take(cells), std::mem::take(overflow))
}

fn level_tick(host: &mut dyn Host, dimension: &str) {
    let now = util::game_time(&*host);
    joints::waiting_merges(host, dimension);
    let ids: Vec<u64> = {
        let ships = lock(&SHIPS);
        FLYING.store(!ships.is_empty(), Ordering::Relaxed);
        ships.iter().filter(|(_, s)| s.dimension == dimension).map(|(id, _)| *id).collect()
    };
    let key = level_key(dimension);
    if ids.is_empty() {
        take_terrain_news(key);
        let mut frames = lock(&FRAMES);
        if !frames.is_empty() {
            frames.retain(|(level, _), _| *level != key);
        }
        return;
    }
    // Fragile blocks a crash broke last tick, before any ship table is locked.
    fragile::flush(host, dimension);
    // Colliders of the world round each ship, then forces, then one step for the level.
    let mut levels = lock(&LEVELS);
    let level = levels.entry(dimension.to_owned()).or_default();
    let world = level.world.get_or_insert_with(new_world);
    let (news, overflow) = take_terrain_news(key);
    // A block taken away from where the ships' colliders were read: they are all read again now (and every ship woken),
    // so a ship resting on it falls at once instead of at the next refresh.
    let removed = news.iter().any(|p| level.read.values().any(|b| read_with(*b, *p)) && terrain_friction(&host.block(*p)).is_none());
    let refreshed = removed || now - level.refreshed_at >= TERRAIN_REFRESH;
    if refreshed {
        world.clear_terrain();
        level.read.clear();
        level.refreshed_at = now;
    } else if overflow {
        // Too much changed to follow: every box is read again (what is there stays until the refresh).
        level.read.clear();
    } else if !news.is_empty() {
        // Blocks placed where the ships' boxes were read (one taken away reads them all again, above).
        let cells: Vec<(IVec3, f64)> = news
            .into_iter()
            .filter(|p| level.read.values().any(|b| read_with(*b, *p)))
            .filter_map(|p| terrain_friction(&host.block(p)).map(|f| (IVec3::from_array(p), f)))
            .collect();
        add_terrain(world, cells);
    }
    let mut ships = lock(&SHIPS);
    let mut born: Vec<Ship> = Vec::new();
    for id in &ids {
        let Some(ship) = ships.get_mut(id) else { continue };
        // Colliders read again: a ship asleep on ground that went must fall.
        if refreshed {
            // Strongly: a body asleep a while is put back to sleep before gravity moves it when only woken weakly.
            world.wake_body(ship.body, true);
        }
        let Some((position, rotation)) = world.body_world_transform(ship.body) else { continue };
        // The chunks under it stay loaded wherever it flies.
        let wanted = plot::chunks_of_box(world_box(ship.min, ship.max, position, rotation, 16), HELD_CHUNKS);
        plot::hold(host, &mut ship.held, &wanted);
        plot_step(host, ship, now);
        if ship.plot.as_ref().is_some_and(|p| p.live && p.covers(ship.min, ship.max)) {
            if now % ADOPT_EVERY == 0 {
                adopt_clicks(host, ship);
            }
            let index = ship.plot.as_ref().map(|p| p.index).unwrap_or(0);
            if plot::take_dirty(dimension, index) || now % RESYNC_EVERY == 0 {
                born.extend(resync(host, ship, world));
            }
        }
        // The game answered for more block shapes (the solid registry asks for a ship's): its colliders follow.
        if ship.shapes_at != crate::solid::shapes::version() {
            let moving = ship.moving.clone();
            rebuild_body(world, ship, &moving);
        }
        let Some((position, rotation)) = world.body_world_transform(ship.body) else { continue };
        let b = world_box(ship.min, ship.max, position, rotation, TERRAIN_MARGIN);
        let old = level.read.get(id).copied();
        if old != Some(b) {
            read_terrain(world, &*host, b, old);
            level.read.insert(*id, b);
        }
        apply_forces(world, ship, position, rotation);
        water::apply(&*host, world, ship, position, rotation, now);
    }
    // The joints between ships (`joints.rs`): their forces, before the step.
    joints::step(world, &ships, dimension, now);
    world.advance(rules::TICK);
    // After the step: the poses, the lost ships, the anchors.
    let mut lost = Vec::new();
    let mut frames: Vec<(u32, (Pos, Pose, DVec3))> = Vec::new();
    for id in &ids {
        let Some(ship) = ships.get_mut(id) else { continue };
        let Some((position, rotation)) = world.body_world_transform(ship.body) else { continue };
        if position.y < VOID {
            lost.push(*id);
            continue;
        }
        let state = world.state(ship.body);
        let pose = Pose {
            position: position.to_array(),
            rotation: from_dquat(rotation),
            velocity: state.map_or([0.0; 3], |s| s.linear_velocity.to_array()),
            spin: state.map_or([0.0; 3], |s| s.angular_velocity.to_array()),
            time: now,
        };
        ship.prev = Some((position, rotation));
        if let Some(p) = ship.plot.as_ref().filter(|p| p.live) {
            let com = world.body_mass_properties(ship.body).map_or(DVec3::ZERO, |m| m.centre_of_mass);
            frames.push((p.index, (p.origin, pose, com)));
        }
        follow(host, *id, ship, &pose, now);
        fragile::after_step(*id, ship, Some(pose.velocity), position, rotation);
    }
    {
        let mut table = lock(&FRAMES);
        table.retain(|(level, _), _| *level != key);
        table.extend(frames.into_iter().map(|(index, frame)| ((key, index), frame)));
    }
    for id in lost {
        if let Some(mut ship) = ships.remove(&id) {
            joints::forget(id);
            world.despawn(ship.body);
            if let Some(a) = ship.anchor {
                remove_anchor(host, a);
            }
            clear_plot(host, &mut ship);
        }
    }
    // Parts that broke off: ships of their own, each with a plot.
    for mut ship in born {
        let y = ship.plot.as_ref().map_or(64, |p| p.origin[1]);
        ship.plot = new_plot(host, &ships, &ship, y);
        let id = (util::random() as u64) << 32 | u64::from(util::random() as u32) | 1;
        ships.insert(id, ship);
    }
}

/// The level's world colliders are read again from scratch on its next tick (blocks came or went: an assembly, a
/// set-down), and its ships are woken.
pub(crate) fn refresh_terrain(dimension: &str) {
    if let Some(level) = lock(&LEVELS).get_mut(dimension) {
        level.refreshed_at = i64::MIN / 2;
    }
}

fn apply_forces(world: &mut SableWorld, ship: &mut Ship, position: DVec3, rotation: DQuat) {
    let body = ship.body;
    let mut pushed = false;
    for lifting in &mut ship.lifting {
        let outputs: Vec<(f64, u8)> =
            lifting.burners.iter().filter_map(|&i| ship.burners.get(i)).map(|b| (b.output, if b.on { b.power } else { 0 })).collect();
        let target = rules::hot_air_target(&outputs, lifting.balloon.cells.len());
        lifting.hot_air = rules::fill(lifting.hot_air, target);
        let Some(point) = rules::lift_point(&lifting.balloon, lifting.hot_air) else { continue };
        let at = position + rotation * DVec3::from_array(point);
        let force = rules::lift(lifting.hot_air, at.y);
        if force > 0.0 {
            world.apply_force_at(body, DVec3::new(0.0, force, 0.0), at);
            pushed = true;
        }
    }
    let velocity = world.state(body).map_or(DVec3::ZERO, |s| s.linear_velocity);
    if ship.tally.is_none() {
        ship.tally = Some(Tally::of(&ship.cells, &ship.moving, &ship.propellers));
    }
    let Some(tally) = ship.tally.as_ref() else { return };
    // Floating materials that lift (levitite, end stone: the data's `floating_materials`): they hold the ship up (never
    // more than its weight) and resist slow motion, at their blocks' centre.
    if !tally.floats.is_empty() {
        let mass = world.state(body).map_or(0.0, |s| s.mass);
        let force = DVec3::from_array(physics::floating_force(&tally.floats, mass, velocity.to_array()));
        if force.length_squared() > 0.0 {
            world.apply_force_at(body, force, position + rotation * (tally.float_middle + DVec3::splat(0.5)));
            pushed = true;
        }
    }
    // The envelopes' and wool's air drag (`aeronautics:simple_drag`), through the centre of mass.
    let drag = DVec3::from_array(rules::drag(tally.airtight, velocity.to_array()));
    if drag.length_squared() > 0.0 {
        world.apply_force(body, drag);
    }
    for p in &ship.propellers {
        if !p.on || p.rpm == 0.0 {
            continue;
        }
        let n = p.facing.normal();
        let mut axis = rotation * DVec3::new(f64::from(n[0]), f64::from(n[1]), f64::from(n[2]));
        let found = tally.propellers.get(&p.local);
        let block = found.map_or("", |t| t.block.as_str());
        if block == rules::SMART_PROPELLER {
            // It pitches about its pivot to face as near up as it can (`p.facing` holds the pivot, as east or south).
            match rules::smart_thrust_direction(axis.to_array()) {
                Some(d) => axis = DVec3::from_array(d),
                None => continue,
            }
        }
        let reversed = found.is_some_and(|t| t.reversed);
        let centre = position + rotation * (DVec3::new(f64::from(p.local[0]), f64::from(p.local[1]), f64::from(p.local[2])) + DVec3::splat(0.5));
        let gyro = block == rules::GYRO_BEARING;
        let thrust = if rules::is_sail_bearing(block) {
            // The sail plane is the block in front of the bearing.
            let front = centre + axis;
            let push = if gyro {
                match rules::gyro_thrust_direction(axis.to_array(), p.powered) {
                    Some(d) => DVec3::from_array(d),
                    None => continue,
                }
            } else {
                axis
            };
            let sails = found.map_or(0, |t| t.sails);
            let force = rules::bearing_thrust(p.rpm, sails, reversed, velocity.dot(push), front.y);
            if force != 0.0 {
                world.apply_force_at(body, push * force, front);
                pushed = true;
            }
            continue;
        } else {
            rules::propeller_thrust(block, p.rpm, reversed, velocity.dot(axis), centre.y)
        };
        if thrust != 0.0 {
            world.apply_force_at(body, axis * thrust, centre);
            pushed = true;
        }
    }
    // Offroad's wheels: suspension, tyres, drive, brakes and steering (`wheels.rs`).
    let plot = ship.plot.as_ref().filter(|p| p.live).map(|p| p.origin);
    pushed |= wheels::apply(world, body, &ship.dimension, plot, position, rotation);
    if pushed {
        world.wake_body(body, false);
    }
}

// --- the anchors (server) ------------------------------------------------------------------------------------------

fn centre_of(ship: &Ship, pose: &Pose) -> [f64; 3] {
    let mid = DVec3::new(
        f64::from(ship.min[0] + ship.max[0] + 1) / 2.0,
        f64::from(ship.min[1] + ship.max[1] + 1) / 2.0,
        f64::from(ship.min[2] + ship.max[2] + 1) / 2.0,
    );
    (DVec3::from_array(pose.position) + to_dquat(pose.rotation) * mid).to_array()
}

fn far_from(anchor: Pos, position: [f64; 3]) -> bool {
    let d = [0, 1, 2].map(|i| f64::from(anchor[i]) + 0.5 - position[i]);
    d[0] * d[0] + d[2] * d[2] > ANCHOR_RADIUS * ANCHOR_RADIUS || d[1].abs() > ANCHOR_RADIUS
}

/// The lowest and highest cells an anchor may be put in: a ship further up or down is still followed from there, so
/// players keep seeing it and standing on it.
const ANCHOR_MIN_Y: i32 = -62;
const ANCHOR_MAX_Y: i32 = 317;

/// An air cell near `position` for the anchor, that no ship block covers there, inside the build space.
fn choose_cell(host: &dyn Host, position: [f64; 3]) -> Option<Pos> {
    let y = (position[1].floor() as i32).clamp(ANCHOR_MIN_Y, ANCHOR_MAX_Y);
    let base = [position[0].floor() as i32, y, position[2].floor() as i32];
    for (dx, dy, dz) in [(0, 0, 0), (0, 1, 0), (0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 2, 0), (0, -2, 0)] {
        let c = [base[0] + dx, base[1] + dy, base[2] + dz];
        if is_air(&host.block(c)) {
            return Some(c);
        }
    }
    None
}

fn remove_anchor(host: &mut dyn Host, pos: Pos) {
    if host.block(pos) != ANCHOR {
        return;
    }
    let dimension = host.dimension();
    engine::forget_live(dimension, pos);
    lock(&PUBLISHED).remove(&pos);
    if let Some(air) = host.default_state("minecraft:air") {
        host.set_block(dimension, pos, air, ANCHOR_FLAGS);
    }
}

/// The ship's anchor follows it, and the players near it are told the pose.
fn follow(host: &mut dyn Host, id: u64, ship: &mut Ship, pose: &Pose, now: i64) {
    let mut centre = centre_of(ship, pose);
    // Near the top or bottom of the world the anchor stays at the limit: judge its distance from there.
    centre[1] = centre[1].clamp(f64::from(ANCHOR_MIN_Y), f64::from(ANCHOR_MAX_Y) + 0.5);
    let valid = ship.anchor.is_some_and(|a| host.block(a) == ANCHOR && !far_from(a, centre));
    if !valid {
        let Some(cell) = choose_cell(&*host, centre) else { return };
        let dimension = host.dimension();
        let loaded = host.level(dimension).is_some_and(|l| host.level_is_loaded(l, cell));
        let Some(state) = host.default_state(ANCHOR) else { return };
        if !loaded {
            return;
        }
        engine::forget_live(dimension, cell);
        host.set_block(dimension, cell, state, ANCHOR_FLAGS);
        host.set_block_tag(dimension, cell, Tag::Compound(anchor_data(id, ship, pose)));
        host.block_entity_sync(cell);
        engine::set_live(dimension, cell, ship.moving.clone());
        if let Some(old) = ship.anchor.replace(cell) {
            if old != cell {
                remove_anchor(host, old);
            }
        }
        ship.data_at = now;
        publish(dimension, cell, pose);
        return;
    }
    let Some(anchor) = ship.anchor else { return };
    publish(host.dimension(), anchor, pose);
    if plots::data_due(now, ship.data_at, DATA_EVERY) {
        let data = anchor_data(id, ship, pose);
        if host.change_mod_block_entity(anchor, &mut |e| e.nbt = data.clone()) {
            host.block_entity_sync(anchor);
        }
        ship.data_at = now;
    }
}

/// A ship read back from its anchor (after a restart, or a chunk loaded again).
fn revive(host: &mut dyn Host, pos: Pos, entity: &ModBlockEntity) {
    let Some(id) = long_of(&entity.nbt, SHIP_ID).map(|v| v as u64) else { return };
    let saved = Pose::read(&entity.nbt);
    {
        let ships = lock(&SHIPS);
        if let Some(ship) = ships.get(&id) {
            // A second anchor of one ship: the one the ship keeps stays; another saved later than the ship was read
            // replaces it (its chunk was saved last), any other goes.
            let newer = saved.is_some_and(|p| p.time > ship.born_from);
            if ship.anchor == Some(pos) || (ship.anchor.is_none() && !newer) {
                return;
            }
            if !newer {
                drop(ships);
                remove_anchor(host, pos);
                return;
            }
        }
    }
    let Some(pose) = saved else { return };
    let Some(Tag::Compound(structure)) = util::get(&entity.nbt, engine::CONTRAPTION) else { return };
    let Some(moving) = Moving::from_nbt(structure) else { return };
    if moving.blocks.is_empty() || moving.blocks.len() > rules::max_blocks() {
        return;
    }
    let dimension = host.dimension();
    let (burners, propellers, air) = read_parts(&entity.nbt);
    let mut desc = body_desc(&moving, DVec3::from_array(pose.position), to_dquat(pose.rotation));
    desc.linear_velocity = DVec3::from_array(pose.velocity);
    desc.angular_velocity = DVec3::from_array(pose.spin);
    let mut levels = lock(&LEVELS);
    let level = levels.entry(dimension.to_owned()).or_default();
    let world = level.world.get_or_insert_with(new_world);
    let mut ships = lock(&SHIPS);
    if let Some(old) = ships.remove(&id) {
        world.despawn(old.body);
    }
    let Ok(body) = world.spawn_body(desc) else { return };
    let (cells, min, max) = cells_of(&moving);
    let old: Vec<Lifting> = Vec::new();
    let mut lifting = liftings(&cells, min, max, &burners, &old);
    for (l, a) in lifting.iter_mut().zip(air) {
        l.hot_air = if a.is_finite() { a.max(0.0) } else { 0.0 };
    }
    engine::set_live(dimension, pos, moving.clone());
    let mut ship = Ship {
        dimension: dimension.to_owned(),
        body,
        moving,
        cells,
        min,
        max,
        burners,
        propellers,
        lifting,
        anchor: Some(pos),
        data_at: util::game_time(&*host),
        shapes_at: 0,
        honey: super::super_glue::boxes_of_tag(util::get(&entity.nbt, HONEY)),
        prev: None,
        born_from: pose.time,
        plot: saved_plot(&entity.nbt),
        held: plot::Held::new(),
        tally: None,
    };
    // Two ships never share a plot. One whose plot another was given (worlds saved before `plot::taken`, or a save cut
    // short) gets a plot of its own, filled from the anchor's copy.
    if let Some(p) = &ship.plot
        && ships.values().any(|s| s.dimension == ship.dimension && s.plot.as_ref().is_some_and(|q| q.index == p.index))
    {
        eprintln!("create: the ship at {pos:?} had its plot {} taken by another ship: it gets a new one", p.index);
        let y = p.origin[1];
        ship.plot = new_plot(host, &ships, &ship, y);
    }
    ships.insert(id, ship);
}

/// The plot an anchor's data names: a live one is held by the world's saved tickets and read again; one that never
/// went live is asked for again.
fn saved_plot(nbt: &Compound) -> Option<plot::Plot> {
    let index = match util::get(nbt, PLOT_INDEX) {
        Some(Tag::Int(i)) if *i >= 0 => *i as u32,
        _ => return None,
    };
    let origin = pos_of(util::get(nbt, PLOT_ORIGIN))?;
    if plots::plot_of(origin) != Some(index) {
        return None;
    }
    let live = util::boolean(nbt, PLOT_LIVE);
    if live {
        plot::changed_index(index);
    }
    Some(plot::Plot { index, origin, live, read_back: true, ..plot::Plot::default() })
}

/// A plot for a new ship built at height `y`, over the land ([`plots::plot_height`]), that no ship of its dimension holds, loaded or not; `None` when
/// the ship is too wide for one, or the game doesn't say which are taken (another ship's blocks would be overwritten).
fn new_plot(host: &mut dyn Host, ships: &HashMap<u64, Ship>, ship: &Ship, y: i32) -> Option<plot::Plot> {
    if !plots::fits(ship.min, ship.max) {
        return None;
    }
    let Some(mut used) = plot::taken(host) else {
        eprintln!("create: a ship gets no plot: the chunks held for ships can't be read");
        return None;
    };
    // A ship just made holds no chunks until its plot has loaded.
    used.extend(ships.values().filter(|s| s.dimension == ship.dimension).filter_map(|s| s.plot.as_ref().map(|p| p.index)));
    let index = plots::free_plot(&used);
    let y = plots::plot_height(y, ship.min[1], ship.max[1], plots::top_of(&ship.dimension));
    Some(plot::Plot { index, origin: plots::plot_origin(index, y), ..plot::Plot::default() })
}

/// A ship's box grew from `old` to `new` in its live plot: the room round it is cleared of the land's blocks, which it
/// would take for its own the next time it reads its plot. What somebody put there stays, for the ship to grow into.
fn make_room(host: &mut dyn Host, p: &plot::Plot, old: (Pos, Pos), new: (Pos, Pos)) {
    let dimension = host.dimension();
    let room: Vec<Pos> = plots::new_room(old, new).into_iter().map(|c| plots::to_plot(p.origin, c)).collect();
    if let Some(air) = air_state(&*host) {
        for w in plot::untouched(dimension, p.index, room) {
            if !is_air(&host.block(w)) {
                host.set_block(dimension, w, air, ANCHOR_FLAGS);
            }
        }
    }
    let near = |w: Pos| plots::from_plot(p.origin, w).is_some_and(|c| (0..3).all(|i| new.0[i] - 1 <= c[i] && c[i] <= new.1[i] + 1));
    plot::forget_touched(dimension, p.index, &near);
}

fn air_state(host: &dyn Host) -> Option<crate::compat::BlockStateId> {
    host.default_state("minecraft:air")
}

/// Moves a plot along: asks for its chunks, and once they are loaded holds them, clears the room and puts the
/// ship's blocks there; then, every tick, reads what the plot says for the burners and propellers.
fn plot_step(host: &mut dyn Host, ship: &mut Ship, now: i64) {
    let dimension = host.dimension();
    let (min, max) = (ship.min, ship.max);
    let Some(p) = ship.plot.as_mut() else { return };
    let origin = p.origin;
    if !p.live {
        if !p.cover(host, min, max) {
            return;
        }
        // A ship read back whose plot still holds its blocks goes on with them: they are newer than the anchor's copy
        // (worlds saved before `data_due` kept the copy taken at assembly, and "not live", for a ship standing still).
        let held = ship.moving.blocks.iter().filter(|b| host.block(plots::to_plot(origin, b.local)) == b.state.name).count();
        if p.read_back && plots::holds_its_ship(held, ship.moving.blocks.len()) {
            plot::changed_index(p.index);
            p.live = true;
            ship.data_at = i64::MIN;
            return;
        }
        if let Some(air) = air_state(&*host) {
            for x in min[0] - 1..=max[0] + 1 {
                for y in min[1] - 1..=max[1] + 1 {
                    for z in min[2] - 1..=max[2] + 1 {
                        let w = plots::to_plot(origin, [x, y, z]);
                        if !is_air(&host.block(w)) {
                            host.set_block(dimension, w, air, ANCHOR_FLAGS);
                        }
                    }
                }
            }
        }
        engine::place_in_world(host, &ship.moving, &Transform::from_angle(origin, Axis::Y, 0.0), &mut |_, _, _| false);
        p.live = true;
        ship.data_at = i64::MIN;
        let _ = now;
        return;
    }
    // A ship that grew, or was read back: until all its plot is loaded and held, it goes on as it was.
    if !p.cover(host, min, max) {
        return;
    }
    if let Some(old) = p.room.take() {
        make_room(host, p, old, (min, max));
    }
    // Live: the burners follow their redstone (and their own `powered`), the propellers their drive.
    let Some(level) = host.level(dimension) else { return };
    let now = util::game_time(&*host);
    for b in &mut ship.burners {
        let w = plots::to_plot(origin, b.local);
        let text = crate::compat::state_text(&*host, level, w);
        if text.as_deref().is_some_and(|t| t.starts_with(rules::STEAM_VENT)) {
            // A Steam Vent: redstone opens it and scales it; its boiler below sets how much it can give.
            b.power = host.neighbor_signal(dimension, w).clamp(0, 15) as u8;
            b.on = b.power > 0;
            b.output = vent_output(&*host, w, Some(now));
            continue;
        }
        let powered = text.is_some_and(|t| t.contains("powered=true"));
        b.on = powered || host.neighbor_signal(dimension, w) > 0;
        b.power = 15;
        // Its value panel, set in the plot like any block's.
        b.output = panel_at(&*host, w, rules::BURNER);
    }
    for pr in &mut ship.propellers {
        let w = plots::to_plot(origin, pr.local);
        pr.rpm = drive_speed(&*host, w, pr.facing).clamp(-256.0, 256.0);
        pr.on = pr.rpm != 0.0;
        pr.powered = host.neighbor_signal(dimension, w) > 0;
    }
    // Offroad's wheel mounts: their tires, speed and redstone (`wheels.rs`).
    wheels::read(&*host, dimension, origin, &ship.moving);
    // What its clients draw turning: its Propeller Bearings' sails and its tires (`draw.rs`).
    draw::note_parts(ship, dimension, origin, now);
}

/// Reads a live ship's blocks again from its plot. A changed set of blocks rebuilds its body, and a ship that fell
/// apart keeps its largest part; the others come back as new ships (with plots of their own).
fn resync(host: &mut dyn Host, ship: &mut Ship, world: &mut SableWorld) -> Vec<Ship> {
    let dimension = host.dimension();
    let (min, max) = (ship.min, ship.max);
    // Blocks in a chunk that isn't loaded read as gone: a plot is read only once all of it is there.
    let Some(origin) = ship.plot.as_ref().filter(|p| p.live && p.covers(min, max)).map(|p| p.origin) else { return Vec::new() };
    let Some(level) = host.level(dimension) else { return Vec::new() };
    let mut found: Vec<(Pos, State)> = Vec::new();
    for x in min[0] - 1..=max[0] + 1 {
        for y in min[1] - 1..=max[1] + 1 {
            for z in min[2] - 1..=max[2] + 1 {
                let w = plots::to_plot(origin, [x, y, z]);
                let Some(text) = crate::compat::state_text(&*host, level, w) else { continue };
                if is_air(text.split('[').next().unwrap_or("")) {
                    continue;
                }
                found.push((w, State::parse(&text)));
            }
        }
    }
    let local_of = |w: Pos| plots::from_plot(origin, w).unwrap_or([0; 3]);
    let glue = std::mem::take(&mut ship.moving.glue);
    let mut moving = engine::capture(host, ship.moving.anchor, &found, &[], &local_of);
    moving.glue = glue;
    // `perf`: nothing changed (the read every few seconds, mostly): the ship stays as it is, its balloons and parts
    // not worked out again.
    let old = &ship.moving;
    if old.sails == moving.sails
        && old.disabled == moving.disabled
        && old.anchor == moving.anchor
        && old.blocks.len() == moving.blocks.len()
        && old.blocks.iter().zip(&moving.blocks).all(|(a, b)| a.local == b.local && a.state == b.state && a.data == b.data)
    {
        ship.moving.glue = moving.glue;
        return Vec::new();
    }
    let before: HashSet<Pos> = ship.moving.blocks.iter().map(|b| b.local).collect();
    let after: HashSet<Pos> = moving.blocks.iter().map(|b| b.local).collect();
    let mut parted = Vec::new();
    if moving.blocks.is_empty() {
        ship.moving = moving;
        return parted;
    }
    if before != after {
        let cells: Vec<Pos> = after.iter().copied().collect();
        let parts = plots::connected_parts(&cells);
        if parts.len() > 1 {
            let keep: HashSet<Pos> = parts[0].iter().copied().collect();
            let (pose, velocity, spin) = body_pose(world, ship.body);
            for part in &parts[1..] {
                let set: HashSet<Pos> = part.iter().copied().collect();
                let piece = Moving {
                    anchor: moving.anchor,
                    blocks: moving.blocks.iter().filter(|b| set.contains(&b.local)).cloned().collect(),
                    glue: Vec::new(),
                    sails: 0,
                    disabled: None,
                };
                // The piece leaves this plot (no drops: its blocks go on in its own plot).
                engine::remove_from_world(host, &piece, &|l| plots::to_plot(origin, l), &mut |_, _, _| false);
                if let Some(new) = split_off(world, &ship.dimension, piece, pose, velocity, spin) {
                    parted.push(new);
                }
            }
            moving.blocks.retain(|b| keep.contains(&b.local));
        }
        rebuild_body(world, ship, &moving);
    }
    let (cells, min, max) = cells_of(&moving);
    ship.burners = refreshed_burners(&moving, &ship.burners);
    ship.propellers = refreshed_propellers(&moving, &ship.propellers);
    ship.lifting = liftings(&cells, min, max, &ship.burners, &ship.lifting);
    ship.cells = cells;
    ship.tally = None;
    if before != after {
        let old = (ship.min, ship.max);
        ship.min = min;
        ship.max = max;
        // The chunks it grew into may still be loading: the room is made once they are there (`plot_step`).
        if let Some(p) = ship.plot.as_mut() {
            p.room.get_or_insert(old);
        }
    }
    ship.moving = moving;
    ship.data_at = i64::MIN;
    if let Some(a) = ship.anchor {
        engine::set_live(&ship.dimension, a, ship.moving.clone());
    }
    parted
}

fn body_pose(world: &SableWorld, body: BodyId) -> ((DVec3, DQuat), DVec3, DVec3) {
    let pose = world.body_world_transform(body).unwrap_or((DVec3::ZERO, DQuat::IDENTITY));
    let state = world.state(body);
    (pose, state.map_or(DVec3::ZERO, |s| s.linear_velocity), state.map_or(DVec3::ZERO, |s| s.angular_velocity))
}

/// A ship's body made again for a new set of blocks, where it was and moving as it moved.
fn rebuild_body(world: &mut SableWorld, ship: &mut Ship, moving: &Moving) {
    ship.shapes_at = crate::solid::shapes::version();
    let ((position, rotation), velocity, spin) = body_pose(world, ship.body);
    let mut desc = body_desc(moving, position, rotation);
    desc.linear_velocity = velocity;
    desc.angular_velocity = spin;
    if let Ok(body) = world.spawn_body(desc) {
        world.despawn(ship.body);
        ship.body = body;
    }
}

/// A part that broke off a ship, as a ship of its own at the same pose (its plot is asked for on its first tick).
fn split_off(world: &mut SableWorld, dimension: &str, moving: Moving, pose: (DVec3, DQuat), velocity: DVec3, spin: DVec3) -> Option<Ship> {
    if moving.blocks.is_empty() {
        return None;
    }
    let mut desc = body_desc(&moving, pose.0, pose.1);
    desc.linear_velocity = velocity;
    desc.angular_velocity = spin;
    let body = world.spawn_body(desc).ok()?;
    let (cells, min, max) = cells_of(&moving);
    let burners = refreshed_burners(&moving, &[]);
    let propellers = refreshed_propellers(&moving, &[]);
    let lifting = liftings(&cells, min, max, &burners, &[]);
    Some(Ship {
        dimension: dimension.to_owned(),
        body,
        moving,
        cells,
        min,
        max,
        burners,
        propellers,
        lifting,
        anchor: None,
        data_at: i64::MIN,
        shapes_at: 0,
        honey: Vec::new(),
        prev: None,
        born_from: 0,
        plot: None,
        held: plot::Held::new(),
        tally: None,
    })
}

/// The burners of a structure, keeping what was known of the ones that stay.
fn refreshed_burners(moving: &Moving, old: &[Burner]) -> Vec<Burner> {
    moving
        .blocks
        .iter()
        .filter(|b| rules::is_lifter(&b.state.name))
        .map(|b| old.iter().find(|o| o.local == b.local).cloned().unwrap_or(Burner {
            local: b.local,
            output: if b.state.name == rules::STEAM_VENT { 0.0 } else { rules::panel_output(rules::BURNER, panel_of(b.data.as_ref())) },
            on: b.state.get("powered") == Some("true"),
            power: if b.state.name == rules::STEAM_VENT { 0 } else { 15 },
        }))
        .collect()
}

fn refreshed_propellers(moving: &Moving, old: &[Propeller]) -> Vec<Propeller> {
    moving
        .blocks
        .iter()
        .filter(|b| rules::is_propeller(b.state.name.as_str()))
        .map(|b| {
            let facing = pivot_or_facing(&b.state);
            match old.iter().find(|o| o.local == b.local) {
                Some(o) => Propeller { facing, ..o.clone() },
                None => Propeller { local: b.local, facing, rpm: 0.0, on: false, powered: false },
            }
        })
        .collect()
}

/// What clicks changed in the anchor's copy of a live ship (a lever, a door: `structure_click.rs`) goes into the plot.
fn adopt_clicks(host: &mut dyn Host, ship: &Ship) {
    let (Some(anchor), Some(origin)) = (ship.anchor, ship.plot.as_ref().filter(|p| p.live).map(|p| p.origin)) else { return };
    let Some(entity) = host.mod_block_entity(anchor) else { return };
    let Some(live) = engine::live(&ship.dimension, anchor, &entity.nbt) else { return };
    for clicked in &live.moving.blocks {
        let Some(ours) = ship.moving.blocks.iter().find(|b| b.local == clicked.local) else { continue };
        if ours.state != clicked.state {
            engine::place_state(host, plots::to_plot(origin, clicked.local), &clicked.state);
        }
    }
}

/// Lets go of a plot: its blocks go (without drops), its chunks are no longer held.
fn clear_plot(host: &mut dyn Host, ship: &mut Ship) {
    for (_, t) in ship.held.drain() {
        plot::release(host, t);
    }
    let Some(p) = ship.plot.take() else { return };
    for t in &p.requests {
        plot::release(host, *t);
    }
    if p.live {
        engine::remove_from_world(host, &ship.moving, &|l| plots::to_plot(p.origin, l), &mut |_, _, _| false);
    }
    plot::let_go(host, p.index);
    plot::forget_touched(host.dimension(), p.index, &|_| true);
}

/// The id of the ship an anchor holds.
fn ship_of_anchor(host: &dyn Host, anchor: Pos) -> Option<u64> {
    if host.block(anchor) != ANCHOR {
        return None;
    }
    long_of(&host.mod_block_entity(anchor)?.nbt, SHIP_ID).map(|v| v as u64)
}

// --- clicks on a ship (server, through `structure_click.rs`) ----------------------------------------------------

/// A click on block `local` (named `name`) of the ship whose anchor is `anchor`. True when it was taken.
pub fn clicked(host: &mut dyn Host, anchor: Pos, local: Pos, name: &str, who: u128, wrench: bool) -> bool {
    let Some(id) = ship_of_anchor(&*host, anchor) else { return false };
    if name == rules::ASSEMBLER && !wrench {
        set_down(host, id, who);
        return true;
    }
    let mut ships = lock(&SHIPS);
    let Some(ship) = ships.get_mut(&id) else { return false };
    // A live ship's burners and propellers are blocks in its plot: a click changes the block there.
    if let Some(origin) = ship.plot.as_ref().filter(|p| p.live).map(|p| p.origin) {
        let Some(block) = ship.moving.blocks.iter().find(|b| b.local == local) else { return false };
        // The block as it is now in the plot (a burner switched since assembly), not the carried copy's state.
        let cell = plots::to_plot(origin, local);
        let now = host
            .level(host.dimension())
            .and_then(|level| crate::compat::state_text(&*host, level, cell))
            .map(|text| State::parse(&text))
            .filter(|state| state.name == block.state.name);
        let mut state = now.unwrap_or_else(|| block.state.clone());
        let line = if name == rules::BURNER && !wrench {
            let on = state.get("powered") != Some("true");
            state.set("powered", if on { "true" } else { "false" });
            Some(if on { ("aeronautics.burner.on", "Hot Air Burner lit") } else { ("aeronautics.burner.off", "Hot Air Burner out") })
        } else if rules::is_propeller(name) && wrench && state.get("reversed").is_some() {
            let reversed = state.get("reversed") == Some("true");
            state.set("reversed", if reversed { "false" } else { "true" });
            None
        } else {
            return false;
        };
        drop(ships);
        engine::place_state(host, cell, &state);
        if let Some((key, english)) = line {
            say(host, who, key, english);
        }
        return true;
    }
    if name == rules::BURNER && !wrench {
        // `assumed`: the burner on a ship is switched by a click; redstone on board isn't read yet.
        let Some(b) = ship.burners.iter_mut().find(|b| b.local == local) else { return false };
        b.on = !b.on;
        let on = b.on;
        ship.data_at = i64::MIN;
        drop(ships);
        let (key, english) = if on { ("aeronautics.burner.on", "Hot Air Burner lit") } else { ("aeronautics.burner.off", "Hot Air Burner out") };
        say(host, who, key, english);
        return true;
    }
    if rules::is_propeller(name) {
        if wrench {
            // `docs`: "The Thrust can also be reversed using a wrench".
            if let Some(block) = ship.moving.blocks.iter_mut().find(|b| b.local == local && b.state.get("reversed").is_some()) {
                let reversed = block.state.get("reversed") == Some("true");
                block.state.set("reversed", if reversed { "false" } else { "true" });
            }
            ship.tally = None;
            let moving = ship.moving.clone();
            ship.data_at = i64::MIN;
            drop(ships);
            engine::set_live(host.dimension(), anchor, moving);
            return true;
        }
        // `assumed`: a click stops or restarts a propeller on a ship; its drive is the speed it had when assembled.
        let Some(p) = ship.propellers.iter_mut().find(|p| p.local == local) else { return false };
        p.on = !p.on && p.rpm != 0.0;
        let on = p.on;
        ship.data_at = i64::MIN;
        drop(ships);
        let (key, english) = if on { ("aeronautics.propeller.on", "Propeller running") } else { ("aeronautics.propeller.off", "Propeller stopped") };
        say(host, who, key, english);
        return true;
    }
    false
}

/// Any Physics Assembler on a ship sets it down (`docs`, "any Physics Assembler can be used for disassembly").
fn set_down(host: &mut dyn Host, id: u64, who: u128) {
    let dimension = host.dimension();
    let (refusal, plan) = {
        let mut levels = lock(&LEVELS);
        let ships = lock(&SHIPS);
        let Some(ship) = ships.get(&id) else { return };
        let Some(world) = levels.get_mut(dimension).and_then(|l| l.world.as_mut()) else { return };
        let Some((position, rotation)) = world.body_world_transform(ship.body) else { return };
        let state = world.state(ship.body);
        let speed = state.map_or(0.0, |s| s.linear_velocity.length());
        let turn = state.map_or(0.0, |s| s.angular_velocity.length());
        let q = from_dquat(rotation);
        let quarters = rules::aligned_quarters(q).unwrap_or(0);
        let origin = [position.x.round() as i32, position.y.round() as i32, position.z.round() as i32];
        let target = |local: Pos| add(origin, rules::turn_cell(local, quarters));
        let inside = ship.moving.blocks.iter().all(|b| (-64..320).contains(&target(b.local)[1]));
        let ground = ship.moving.blocks.iter().any(|b| {
            let below = sub(b.local, [0, 1, 0]);
            if ship.cells.contains_key(&below) {
                return false;
            }
            let w = target(b.local);
            (1..=2).any(|d| engine::solid(&State::parse(&host.block([w[0], w[1] - d, w[2]]))))
        });
        match rules::may_set_down(speed, turn, q, inside, ground) {
            Err(r) => (Some(r), None),
            Ok(quarters) => (None, Some((origin, quarters))),
        }
    };
    if let Some(r) = refusal {
        say(host, who, r.key(), r.english());
        return;
    }
    let Some((origin, quarters)) = plan else { return };
    // Its plot is still loading (the first moments after a world opens): blocks there can't be taken out yet.
    if lock(&SHIPS).get(&id).is_some_and(|s| s.plot.as_ref().is_some_and(|p| p.live && !p.covers(s.min, s.max))) {
        return;
    }
    // A live ship's blocks are read from its plot once more, so what ran there is what lands.
    {
        let mut levels = lock(&LEVELS);
        let mut ships = lock(&SHIPS);
        if let (Some(ship), Some(world)) = (ships.get_mut(&id), levels.get_mut(dimension).and_then(|l| l.world.as_mut())) {
            let _ = resync(host, ship, world);
        }
    }
    let Some(mut ship) = lock(&SHIPS).remove(&id) else { return };
    joints::forget(id);
    clear_plot(host, &mut ship);
    if let Some(world) = lock(&LEVELS).get_mut(dimension).and_then(|l| l.world.as_mut()) {
        world.despawn(ship.body);
    }
    if let Some(a) = ship.anchor {
        remove_anchor(host, a);
    }
    let mut moving = ship.moving.clone();
    // A swivel's link block stays behind: its cell is the bearing's.
    moving.blocks.retain(|b| !joints::left_behind(&b.state.name));
    // The burners and propellers are written back as they were last set.
    for block in &mut moving.blocks {
        if block.state.name == rules::BURNER {
            let on = ship.burners.iter().any(|b| b.local == block.local && b.on);
            block.state.set("powered", if on { "true" } else { "false" });
        }
    }
    let transform = Transform::from_angle(origin, Axis::Y, quarters as f32 * 90.0);
    engine::place_in_world(host, &moving, &transform, &mut |_, _, _| false);
    super::super_glue::restore(host, &moving.glue, &transform);
    super::super_glue::restore_honey(host, &ship.honey, &transform);
    refresh_terrain(dimension);
    util::create_sound_at(host, "contraption_disassemble", origin, 1.0, 1.0);
}

// --- news to the clients ---------------------------------------------------------------------------------------------

struct Published {
    dimension: String,
    position: [f64; 3],
    time: i64,
    bytes: Vec<u8>,
}

static PUBLISHED: LazyLock<Mutex<HashMap<Pos, Published>>> = LazyLock::new(Mutex::default);
/// The pose time each player was last sent for each anchor: a player's tick may come before or after the level's.
static SENT: LazyLock<Mutex<HashMap<u128, HashMap<Pos, i64>>>> = LazyLock::new(Mutex::default);
static RECEIVED: LazyLock<Mutex<HashMap<Pos, Pose>>> = LazyLock::new(Mutex::default);

fn publish(dimension: &str, anchor: Pos, pose: &Pose) {
    lock(&PUBLISHED).insert(anchor, Published { dimension: dimension.to_owned(), position: pose.position, time: pose.time, bytes: pose.encode(anchor) });
}

fn send_news(host: &mut dyn Host) {
    let Some(player) = host.acting_player() else { return };
    let dimension = host.dimension();
    let now = util::game_time(&*host);
    let out: Vec<Vec<u8>> = {
        let mut published = lock(&PUBLISHED);
        published.retain(|_, p| now - p.time <= 40);
        let mut sent = lock(&SENT);
        let seen = sent.entry(player.uuid).or_default();
        seen.retain(|anchor, _| published.contains_key(anchor));
        let mut out = Vec::new();
        for (anchor, p) in published.iter() {
            if p.dimension != dimension || seen.get(anchor).is_some_and(|t| *t >= p.time) {
                continue;
            }
            let d = [0, 1, 2].map(|i| p.position[i] - player.position[i]);
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > NEWS_RANGE * NEWS_RANGE {
                continue;
            }
            seen.insert(*anchor, p.time);
            out.push(p.bytes.clone());
        }
        out
    };
    for bytes in out {
        let _ = host.net_send_to_player(player.uuid, CHANNEL, &bytes);
    }
}

/// The pose to draw an anchor from: the news if it is newer than the block entity's data.
fn latest(pos: Pos, nbt: &Compound) -> Option<Pose> {
    let saved = Pose::read(nbt);
    let received = lock(&RECEIVED).get(&pos).copied();
    match (saved, received) {
        (Some(s), Some(r)) => Some(if r.time > s.time { r } else { s }),
        (s, r) => s.or(r),
    }
}

// --- the solid registry --------------------------------------------------------------------------------------------

/// Where a ship is at game time `t` and a tick before, for the solid module: from the physics on the server (its
/// anchor's data is only rewritten every two seconds), from the news on a client.
pub fn solid_sample(host: &dyn Host, pos: Pos, entity: &ModBlockEntity, t: f64) -> Option<crate::solid::Sample> {
    if entity.id != ANCHOR {
        return None;
    }
    let (now, prev) = if host.window() {
        let pose = latest(pos, &entity.nbt)?;
        (pose.at(t), pose.at(t - 1.0))
    } else {
        let id = long_of(&entity.nbt, SHIP_ID)? as u64;
        let levels = lock(&LEVELS);
        let ships = lock(&SHIPS);
        let ship = ships.get(&id)?;
        let world = levels.get(&ship.dimension)?.world.as_ref()?;
        let (p, q) = world.body_world_transform(ship.body)?;
        let (pp, pq) = ship.prev.unwrap_or((p, q));
        ((p.to_array(), from_dquat(q)), (pp.to_array(), from_dquat(pq)))
    };
    Some(crate::solid::Sample::Free { now: now.0, prev: prev.0, rotation: now.1, prev_rotation: prev.1 })
}

/// Where a point of a live ship's plot is in the world now, and the ship's turn (x, y, z, w): for blocks on a ship that
/// measure distances and directions in the world (Simulated's Directional and Modulating Linked Receivers). `None`
/// for a point in no live plot, and while the ships' table is busy (it is never waited for).
pub fn plot_point_in_world(dimension: &str, point: [f64; 3]) -> Option<([f64; 3], Quat)> {
    let cell = point.map(|c| c.floor() as i32);
    if !plots::in_plot_strip(cell) {
        return None;
    }
    let ships = SHIPS.try_lock().ok()?;
    let ship = ships.values().find(|ship| {
        ship.dimension == dimension
            && ship.plot.as_ref().is_some_and(|p| p.live && plots::from_plot(p.origin, cell).is_some())
    })?;
    let origin = ship.plot.as_ref()?.origin;
    let (position, rotation) = ship.prev?;
    let local = DVec3::new(point[0] - f64::from(origin[0]), point[1] - f64::from(origin[1]), point[2] - f64::from(origin[2]));
    Some(((position + rotation * local).to_array(), from_dquat(rotation)))
}

// --- drawing (client) ----------------------------------------------------------------------------------------------

fn submit(host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
    let Some(parsed) = engine::parsed(event.pos, event.entity) else { return };
    let Some(pose) = latest(event.pos, &event.entity.nbt) else { return };
    let draw = &mut *event.draw;
    let now = draw.game_time as f64 + f64::from(draw.partial);
    let (position, rotation) = pose.at(now);
    let origin = [0, 1, 2].map(|i| (position[i] - f64::from(event.pos[i])) as f32);
    let (axis, angle) = to_dquat(rotation).to_axis_angle();
    draw.push();
    draw.translate(origin);
    if angle.abs() > 1e-6 {
        draw.rotate_about([axis.x as f32, axis.y as f32, axis.z as f32], angle.to_degrees() as f32, [0.0; 3]);
    }
    // Its blocks, the sails its Propeller Bearings turn and the tires on its Wheel Mounts (`draw.rs`).
    draw::ship_blocks(host, draw, event.pos, &parsed, origin, to_dquat(rotation).as_quat());
    draw.pop();
    // The ropes this ship draws (those with no end in the world).
    draw::ropes(host, draw, event.pos);
}

/// The number a burner's or vent's value panel is set to (`ScrollValue` in its block entity), if it was ever set.
fn panel_of(nbt: Option<&Compound>) -> Option<i32> {
    nbt.filter(|n| util::has(n, super::value_box::SCROLL_VALUE)).map(|n| crate::int(n, super::value_box::SCROLL_VALUE))
}

/// What the burner or vent at `at` is set to give at most (its value panel).
fn panel_at(host: &dyn Host, at: Pos, block: &str) -> f64 {
    let entity = host.mod_block_entity(at);
    rules::panel_output(block, panel_of(entity.as_ref().map(|e| &e.nbt)))
}

/// A Steam Vent's output at `at`: its value panel's setting (at most [`rules::VENT_MAX`]) times the efficiency of the
/// boiler below it, as Create's steam engines share a boiler (`Boiler::engine_efficiency`; `assumed`: the tank is
/// right below the vent). With `now`, the vent also counts as one engine on that boiler, so vents and engines share
/// its heat.
fn vent_output(host: &dyn Host, at: Pos, now: Option<i64>) -> f64 {
    use crate::machines::steam_engine_boiler as boiler;
    let below = [at[0], at[1] - 1, at[2]];
    let Some(tank) = boiler::tank_at(host, below) else { return 0.0 };
    if let Some(now) = now {
        boiler::register(host.dimension(), tank.controller, at, boiler::Attached::Engine, now);
    }
    // `config`: steam lifts `physics.steamStrength` where hot air lifts `hotAirStrength`, so a vent's steam counts as
    // that share of hot air in the balloon (the same at the defaults).
    panel_at(host, at, rules::STEAM_VENT) * f64::from(tank.boiler.engine_efficiency(tank.size).clamp(0.0, 1.0)) * rules::steam_share()
}

/// Where a propeller points: its `facing`; for a Smart Propeller, which has none, its pivot (`axis`), as east or south.
fn pivot_or_facing(state: &State) -> Dir {
    match (state.get("facing"), state.get("axis")) {
        (Some(f), _) => Dir::from_name(f).unwrap_or(Dir::Up),
        (None, Some("z")) => Dir::South,
        (None, Some(_)) => Dir::East,
        (None, None) => Dir::Up,
    }
}

/// A propeller on its shaft: a kinetic block with one shaft face, out of its back, that takes its `propeller_impact`.
fn propeller_tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    let shafts = if event.entity.id == rules::SMART_PROPELLER {
        // `assumed`: its shaft runs along its pivot axis, through both ends.
        let x = host.block_property(event.pos, "axis").as_deref() != Some("z");
        if x { vec![Dir::East, Dir::West] } else { vec![Dir::South, Dir::North] }
    } else {
        let Some(facing) = util::facing(host, event.pos, "facing") else { return };
        vec![facing.opposite()]
    };
    let node = create_kinetics::Node {
        impact: propeller_impact(event.entity.id.as_str()),
        ..create_kinetics::Node::passive(create_kinetics::Kind::shafts(&shafts))
    };
    let _ = crate::kinetic::tick(host, event.pos, event.entity, node);
}

// --- the goggles (`machines/airship_goggles.rs`) ------------------------------------------------------------------

/// What the goggles read of one block of a ship, from its anchor's block entity (the update tag on a client, the saved
/// data on the server, rewritten every [`DATA_EVERY`] ticks) and its pose.
pub struct ShipBlock {
    /// Its state on the ship.
    pub state: State,
    /// Its block entity's data as the structure keeps it: on the server; a client's copy of the structure has none.
    pub data: Option<Compound>,
    /// The world position of its middle now.
    pub centre: [f64; 3],
    /// The ship's turn (x, y, z, w).
    pub rotation: Quat,
    /// The velocity of that point, blocks a second (`assumed`: the ship's velocity plus its spin about its origin).
    pub velocity: [f64; 3],
    /// What each cell of the ship holds.
    pub cells: std::sync::Arc<HashMap<Pos, String>>,
    /// A burner's or vent's saved output and whether it is on.
    pub burner: Option<(f64, bool)>,
    /// A propeller's facing and live speed.
    pub propeller: Option<(Dir, f64)>,
    /// A lifter's balloon: its room (cells) and the hot air in it.
    pub balloon: Option<(usize, f64)>,
}

/// One ship's cells and balloons, kept while its structure and burners stay the same: the goggles ask every frame.
struct GoggleCache {
    parsed: usize,
    burners: Vec<Pos>,
    cells: std::sync::Arc<HashMap<Pos, String>>,
    /// Each balloon's burners (their cells) and room, in the order the server keeps their hot air.
    balloons: Vec<(Vec<Pos>, usize)>,
}

static GOGGLE_CACHE: LazyLock<Mutex<HashMap<Pos, GoggleCache>>> = LazyLock::new(Mutex::default);

/// `v` turned by `q` (x, y, z, w).
pub fn rotate(q: Quat, v: [f64; 3]) -> [f64; 3] {
    (to_dquat(q) * DVec3::from_array(v)).to_array()
}

/// The block at `local` of the ship drawn by the anchor at `anchor`, as the goggles read it. `None` when the anchor
/// holds no running ship or no such block.
pub fn ship_block(host: &dyn Host, anchor: Pos, local: Pos) -> Option<ShipBlock> {
    let entity = host.mod_block_entity(anchor).filter(|e| e.id == ANCHOR)?;
    let parsed = engine::parsed(anchor, &entity)?;
    let block = parsed.moving.blocks.iter().find(|b| b.local == local)?;
    let (state, data) = (block.state.clone(), block.data.clone());
    let pose = latest(anchor, &entity.nbt)?;
    let (burners, propellers, air) = read_parts(&entity.nbt);
    let burner_cells: Vec<Pos> = burners.iter().map(|b| b.local).collect();
    let key = std::sync::Arc::as_ptr(&parsed) as usize;
    let (cells, balloons) = {
        let mut cache = lock(&GOGGLE_CACHE);
        let fresh = cache.get(&anchor).is_some_and(|c| c.parsed == key && c.burners == burner_cells);
        if !fresh {
            let (cells, min, max) = cells_of(&parsed.moving);
            let balloons = liftings(&cells, min, max, &burners, &[])
                .iter()
                .map(|l| (l.burners.iter().filter_map(|&i| burners.get(i)).map(|b| b.local).collect(), l.balloon.cells.len()))
                .collect();
            if cache.len() > 16 {
                cache.clear();
            }
            cache.insert(anchor, GoggleCache { parsed: key, burners: burner_cells, cells: std::sync::Arc::new(cells), balloons });
        }
        let c = cache.get(&anchor)?;
        (c.cells.clone(), c.balloons.clone())
    };
    let middle = [0, 1, 2].map(|i| f64::from(local[i]) + 0.5);
    let arm = rotate(pose.rotation, middle);
    let centre = [0, 1, 2].map(|i| pose.position[i] + arm[i]);
    let w = DVec3::from_array(pose.spin);
    let velocity = (DVec3::from_array(pose.velocity) + w.cross(DVec3::from_array(arm))).to_array();
    let burner = burners.iter().find(|b| b.local == local).map(|b| (b.output, b.on));
    let propeller = propellers.iter().find(|p| p.local == local).map(|p| (p.facing, p.rpm));
    let balloon = balloons
        .iter()
        .position(|(members, _)| members.contains(&local))
        .map(|i| (balloons[i].1, air.get(i).copied().unwrap_or(0.0)));
    Some(ShipBlock { state, data, centre, rotation: pose.rotation, velocity, cells, burner, propeller, balloon })
}

/// The ship's block at world cell `world` (server), found through the ship's pose now: its anchor and local cell, for
/// `/airship goggles`. A ship is seldom on the world's grid, so the world block stands for the ship's block it overlaps
/// most (`rules::airship_goggles::ship_cell_near`). `None` for a cell no ship's block overlaps.
pub fn ship_cell_at(dimension: &str, world: Pos) -> Option<(Pos, Pos)> {
    let ships = lock(&SHIPS);
    let point = DVec3::new(f64::from(world[0]) + 0.5, f64::from(world[1]) + 0.5, f64::from(world[2]) + 0.5);
    ships.values().filter(|s| s.dimension == dimension).find_map(|s| {
        let (position, rotation) = s.prev?;
        let local = (rotation.inverse() * (point - position)).to_array();
        let cell = create_kinetics::rules::airship_goggles::ship_cell_near(local, &|c| s.cells.contains_key(&c))?;
        Some((s.anchor?, cell))
    })
}

/// A Steam Vent's output at `at` in the world (its panel times its boiler's efficiency), for the goggles.
pub fn vent_output_at(host: &dyn Host, at: Pos) -> f64 {
    vent_output(host, at, None)
}

/// What the burner's or vent's value panel at `at` is set to give at most, for the goggles.
pub fn panel_output_at(host: &dyn Host, at: Pos, block: &str) -> f64 {
    panel_at(host, at, block)
}

// --- `/airship` (operators) ----------------------------------------------------------------------------------------

/// `/airship list` tells how many ships run in the player's dimension; `/airship clear` removes them all, blocks and
/// all (for test worlds: nothing is put back); `/airship config` lists the config values in force that differ from the
/// defaults, `/airship config <key>` tells one (`hotAirStrength` or `physics.hotAirStrength`).
fn command(host: &mut dyn Host, who: u128, rest: &str) {
    let dimension = host.dimension();
    let line = match rest.trim() {
        "list" | "" => {
            let levels = lock(&LEVELS);
            let world = levels.get(dimension).and_then(|l| l.world.as_ref());
            let ships = lock(&SHIPS);
            let mut lines = vec![format!("{} simulated contraption(s) in {dimension}", ships.values().filter(|s| s.dimension == dimension).count())];
            for s in ships.values().filter(|s| s.dimension == dimension) {
                let pose = world.and_then(|w| w.body_world_transform(s.body));
                let at = pose.map(|(p, _)| p.to_array().map(|v| v.round() as i64));
                let plot = s.plot.as_ref().map(|p| {
                    format!("plot {} {} at {:?}", p.index, if p.live { "live" } else { "loading" }, p.origin)
                });
                // The body's exact pose, for tests and operators: position, then rotation (x, y, z, w).
                let exact = pose.map_or_else(String::new, |(p, r)| {
                    format!(", pose {:.4} {:.4} {:.4} {:.6} {:.6} {:.6} {:.6}", p.x, p.y, p.z, r.x, r.y, r.z, r.w)
                });
                let rpms: Vec<String> = s.propellers.iter().map(|p| format!("{:.1}", p.rpm)).collect();
                lines.push(format!(
                    "  {} blocks at {:?}, anchor {:?}, {}{exact}, rpm [{}]",
                    s.moving.blocks.len(),
                    at,
                    s.anchor,
                    plot.unwrap_or_else(|| "no plot".into()),
                    rpms.join(" ")
                ));
            }
            lines.join("\n")
        }
        "clear" => {
            let gone: Vec<Ship> = {
                let mut ships = lock(&SHIPS);
                let ids: Vec<u64> = ships.iter().filter(|(_, s)| s.dimension == dimension).map(|(id, _)| *id).collect();
                ids.into_iter().filter_map(|id| {
                    joints::forget(id);
                    ships.remove(&id)
                }).collect()
            };
            if let Some(world) = lock(&LEVELS).get_mut(dimension).and_then(|l| l.world.as_mut()) {
                for ship in &gone {
                    world.despawn(ship.body);
                }
            }
            let n = gone.len();
            for mut ship in gone {
                if let Some(a) = ship.anchor {
                    remove_anchor(host, a);
                }
                clear_plot(host, &mut ship);
            }
            format!("Removed {n} simulated contraption(s)")
        }
        "config" => {
            let config = create_kinetics::rules::airship_config::current();
            let changed = create_kinetics::rules::airship_config::describe(&config);
            if changed.is_empty() { "Airship config: all defaults".to_owned() } else { format!("Airship config:\n{}", changed.join("\n")) }
        }
        other if other.starts_with("config ") => {
            let key = other["config ".len()..].trim();
            let config = create_kinetics::rules::airship_config::current();
            create_kinetics::rules::airship_config::lookup(&config, key).unwrap_or_else(|| format!("No airship config key {key}"))
        }
        rest if rest.starts_with("goggles") => crate::machines::airship_goggles::command(&*host, rest),
        rest if rest.starts_with("panel") => panels::command(host, who, rest),
        _ => "/airship [list | clear | config [key] | goggles <x> <y> <z> | panel <x> <y> <z> [<side> <value>]]".to_owned(),
    };
    host.tell(who, Text::literal(line));
}

impl Hooks for Airships {
    fn register_commands(&self, _: &mut dyn Host, event: &mut crate::compat::RegisterCommandsEvent<'_>) {
        for usage in ["airship", "airship <text:text>"] {
            let mut c = crate::compat::NativeCommand::new(usage);
            c.level = 2;
            event.commands.push(c);
        }
    }

    fn perform_command(&self, host: &mut dyn Host, event: &mut crate::compat::PerformCommandEvent<'_>) -> Flow {
        let line = event.command.trim();
        let Some(rest) = (if line == "airship" { Some("") } else { line.strip_prefix("airship ") }) else {
            return Flow::Continue;
        };
        if event.player.permission < 2 {
            return Flow::Continue;
        }
        command(host, event.player.uuid, rest);
        Flow::Cancel
    }

    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        if host.window() {
            return Flow::Continue;
        }
        let block = host.block(event.pos);
        let name = block.split('[').next().unwrap_or_default();
        if name != rules::ASSEMBLER && !rules::is_propeller(name) {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        let held = host.held_stack(player.uuid);
        if name != rules::ASSEMBLER {
            // `docs`: "The Thrust can also be reversed using a wrench": in the world as on a ship ([`clicked`]); the bearings have no such state. A
            // sneaking one picks it up.
            if held.is_none_or(|s| &*s.item != util::WRENCH) || host.block_property(event.pos, "reversed").is_none() {
                return Flow::Continue;
            }
            if !util::first_click(&*host, player.uuid, event.pos) {
                return Flow::Cancel;
            }
            return util::wrench(host, event.pos, |host| {
                let reversed = host.block_property(event.pos, "reversed").as_deref() == Some("true");
                host.set_block_property(event.pos, "reversed", if reversed { "false" } else { "true" });
            });
        }
        if held.as_ref().is_some_and(|s| &*s.item == util::WRENCH || &*s.item == "create:super_glue") {
            return Flow::Continue;
        }
        if assemble(host, event.pos, player.uuid) { Flow::Cancel } else { Flow::Continue }
    }

    fn level_tick_post(&self, host: &mut dyn Host, event: &mut LevelTickPostEvent<'_>) {
        if host.window() {
            return;
        }
        level_tick(host, event.dimension);
    }

    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        send_news(host);
    }

    fn net_from_server(&self, _: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != CHANNEL {
            return;
        }
        let Some((anchor, pose)) = Pose::decode(event.data) else { return };
        let mut received = lock(&RECEIVED);
        if received.len() > 1024 {
            received.retain(|_, p| pose.time - p.time <= 200);
        }
        if received.get(&anchor).is_none_or(|old| old.time < pose.time) {
            received.insert(anchor, pose);
        }
    }

    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        if rules::is_propeller(event.block) {
            return Some((event.block.to_owned(), crate::kinetic::new_entity()));
        }
        if rules::is_lifter(event.block) {
            // Its value panel's number, the top of its range until set (`machines/value_box.rs` writes it).
            return Some((event.block.to_owned(), Compound::new()));
        }
        (event.block == ANCHOR).then(|| (ANCHOR.to_owned(), Compound::new()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == ANCHOR || rules::is_propeller(event.block) {
            event.ticks = true;
        }
    }

    /// An anchor whose ship the server doesn't run yet (after a restart) brings it back; a stale copy goes.
    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if rules::is_propeller(event.entity.id.as_str()) {
            propeller_tick(host, event);
            return;
        }
        if event.entity.id != ANCHOR || host.window() {
            return;
        }
        let id = long_of(&event.entity.nbt, SHIP_ID).map(|v| v as u64);
        let known = id.is_some_and(|id| lock(&SHIPS).get(&id).is_some_and(|s| s.anchor == Some(event.pos)));
        if !known {
            let entity = event.entity.clone();
            revive(host, event.pos, &entity);
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        if rules::is_lifter(&event.entity.id) {
            // The client draws the value panel from it.
            return Some(event.entity.nbt.clone());
        }
        if event.entity.id != ANCHOR {
            return None;
        }
        let mut tag = event.entity.nbt.clone();
        tag.insert(engine::CONTRAPTION.into(), engine::client_contraption(event.entity));
        Some(tag)
    }

    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        if event.block == ANCHOR {
            submit(host, event);
        }
    }

    fn block_entity_render_bounding_box(&self, _: &dyn Host, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
        if event.block != ANCHOR {
            return;
        }
        let reach = engine::parsed(event.pos, event.entity)
            .map_or(8, |p| p.extent.iter().map(|e| e.abs()).max().unwrap_or(0) + 4) as f32
            + ANCHOR_RADIUS as f32
            + 2.0;
        for i in 0..3 {
            event.bounds[i] = event.bounds[i].min(-reach);
            event.bounds[i + 3] = event.bounds[i + 3].max(1.0 + reach);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pose_goes_through_its_message_and_runs_on_by_its_velocities() {
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let pose = Pose { position: [1.0, 70.0, -3.0], rotation: [0.0, h, 0.0, h], velocity: [2.0, 0.0, 0.0], spin: [0.0, 1.0, 0.0], time: 100 };
        let (anchor, back) = Pose::decode(&pose.encode([4, 5, -6])).unwrap();
        assert_eq!(anchor, [4, 5, -6]);
        assert_eq!(back, pose);
        let (p, q) = pose.at(102.0);
        assert!((p[0] - 1.2).abs() < 1e-9);
        assert!(to_dquat(q).angle_between(to_dquat(pose.rotation)) > 0.09);
        assert_eq!(pose.at(500.0).0, pose.at(103.0).0);
        assert!(Pose::decode(&[0; 7]).is_none());
    }

    #[test]
    fn a_shell_above_a_burner_is_one_lifting_balloon_for_both_its_burners() {
        let mut cells = HashMap::new();
        for x in 0..5 {
            for y in 0..5 {
                for z in 0..5 {
                    let edge = |v: i32| v == 0 || v == 4;
                    if edge(x) || edge(y) || edge(z) {
                        cells.insert([x, y, z], "aeronautics:white_envelope".to_owned());
                    }
                }
            }
        }
        cells.insert([2, 0, 2], rules::BURNER.to_owned());
        cells.insert([1, 0, 2], rules::BURNER.to_owned());
        let burners = vec![
            Burner { local: [2, 0, 2], output: 500.0, on: true, power: 15 },
            Burner { local: [1, 0, 2], output: 500.0, on: false, power: 15 },
        ];
        let l = liftings(&cells, [0, 0, 0], [4, 4, 4], &burners, &[]);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].burners, vec![0, 1]);
        assert_eq!(l[0].balloon.cells.len(), 27);
    }

    /// A 6 x 3 x 5 hull of planks with a stone keel, a glass row and a lever: three materials of whole cubes and a
    /// block with no shape.
    fn hull() -> Moving {
        let mut blocks = Vec::new();
        for x in 0..6 {
            for y in 0..3 {
                for z in 0..5 {
                    let name = match (y, z) {
                        (0, 2) => "minecraft:stone",
                        (2, 0) => "minecraft:glass",
                        _ => "minecraft:oak_planks",
                    };
                    blocks.push(engine::MovedBlock { local: [x, y, z], state: State::new(name), data: None });
                }
            }
        }
        blocks.push(engine::MovedBlock { local: [2, 3, 2], state: State::new("minecraft:lever"), data: None });
        Moving { anchor: [0, 0, 0], blocks, glue: Vec::new(), sails: 0, disabled: None }
    }

    #[test]
    fn merged_colliders_weigh_and_turn_as_the_blocks_do() {
        let moving = hull();
        let at = DVec3::new(3.0, 70.0, -2.0);
        let merged = body_desc_merged(&moving, at, DQuat::IDENTITY, true);
        let single = body_desc_merged(&moving, at, DQuat::IDENTITY, false);
        assert_eq!(single.blocks.len(), moving.blocks.len());
        assert!(merged.blocks.len() <= 8, "{} colliders", merged.blocks.len());
        let mut world = new_world();
        let a = world.spawn_body(merged).unwrap();
        let b = world.spawn_body(single).unwrap();
        let (ma, mb) = (world.body_mass_properties(a).unwrap(), world.body_mass_properties(b).unwrap());
        assert!((ma.mass - mb.mass).abs() < 1e-4 * mb.mass, "{} {}", ma.mass, mb.mass);
        assert!((ma.centre_of_mass - mb.centre_of_mass).length() < 1e-4, "{} {}", ma.centre_of_mass, mb.centre_of_mass);
        let scale = mb.inertia.to_cols_array().iter().fold(0.0f64, |m, v| m.max(v.abs()));
        for (x, y) in ma.inertia.to_cols_array().iter().zip(mb.inertia.to_cols_array()) {
            assert!((x - y).abs() < 1e-4 * scale, "{:?} {:?}", ma.inertia, mb.inertia);
        }
    }

    #[test]
    fn a_ship_of_merged_colliders_rests_on_the_ground_as_one_of_single_blocks() {
        let rest = |merge: bool| {
            let mut world = new_world();
            world.add_static_blocks((-4..10).flat_map(|x| (-4..9).map(move |z| IVec3::new(x, 63, z))));
            // Dropped from half a block up, a little turned, onto the stone floor.
            let turn = DQuat::from_rotation_y(0.2);
            let body = world.spawn_body(body_desc_merged(&hull(), DVec3::new(0.0, 64.5, 0.0), turn, merge)).unwrap();
            for _ in 0..100 {
                world.advance(rules::TICK);
            }
            let (p, q) = world.body_world_transform(body).unwrap();
            let v = world.state(body).unwrap().linear_velocity;
            (p, q, v)
        };
        let (pa, qa, va) = rest(true);
        let (pb, qb, vb) = rest(false);
        assert!((pa.y - 64.0).abs() < 0.02 && (pb.y - 64.0).abs() < 0.02, "{pa} {pb}");
        assert!((pa - pb).length() < 0.02, "{pa} {pb}");
        assert!(qa.angle_between(qb) < 0.01, "{qa} {qb}");
        assert!(va.length() < 0.05 && vb.length() < 0.05, "{va} {vb}");
    }

    /// As `level_tick` does when a block under a ship goes: the terrain cleared, the ship woken, what is left read
    /// again. The floor read then used to drop the wake, and a ship that had been asleep hung in the air.
    #[test]
    fn a_ship_asleep_falls_onto_a_floor_read_again_when_its_platform_goes() {
        let layer = |y: i32| (-4..10).flat_map(move |x| (-4..9).map(move |z| IVec3::new(x, y, z)));
        let mut world = new_world();
        world.add_static_blocks(layer(60).chain(layer(63)));
        let body = world.spawn_body(body_desc(&hull(), DVec3::new(0.0, 64.0, 0.0), DQuat::IDENTITY)).unwrap();
        for _ in 0..200 {
            world.advance(rules::TICK);
        }
        assert_eq!(world.is_sleeping(body), Some(true));
        world.clear_terrain();
        world.wake_body(body, true);
        world.add_static_blocks(layer(60));
        for _ in 0..60 {
            world.advance(rules::TICK);
        }
        let y = world.body_world_transform(body).unwrap().0.y;
        assert!((y - 61.0).abs() < 0.05, "{y}");
    }

    /// Every ship starts on the block grid: its hull's edges lie on the floor's seams, where the next block's hidden side
    /// used to hold it (`TerrainSeams` in the vendored `sable-core`). A wall still stops it where it touches.
    #[test]
    fn a_pushed_ship_slides_over_the_floors_seams_and_stops_at_a_wall() {
        let mut world = new_world();
        let floor = (-4..30).flat_map(|x| (-4..9).flat_map(move |z| (61..64).map(move |y| IVec3::new(x, y, z))));
        let wall = (64..68).flat_map(|y| (-4..9).map(move |z| IVec3::new(12, y, z)));
        world.add_static_blocks(floor.chain(wall));
        let body = world.spawn_body(body_desc(&hull(), DVec3::new(0.0, 64.0, 0.0), DQuat::IDENTITY)).unwrap();
        let mass = world.state(body).unwrap().mass;
        let mut x = Vec::new();
        for _ in 0..2 {
            for _ in 0..60 {
                let centre = world.centre_of_mass(body).unwrap();
                world.apply_force_at(body, DVec3::new(9.0 * mass, 0.0, 0.0), centre - DVec3::Y);
                world.wake_body(body, false);
                world.advance(rules::TICK);
            }
            x.push(world.body_world_transform(body).unwrap().0);
        }
        assert!(x[0].x > 3.0, "held: {:?}", x[0]);
        // The hull is six blocks long.
        assert!((x[1].x - 6.0).abs() < 0.05 && (x[1].y - 64.0).abs() < 0.05, "{:?}", x[1]);
    }

    #[test]
    fn the_terrain_read_after_a_move_is_the_new_slab_only() {
        struct Floor;
        impl Host for Floor {
            fn block(&self, pos: Pos) -> String {
                if pos[1] <= 63 { "minecraft:stone".to_owned() } else { "minecraft:air".to_owned() }
            }
        }
        let b = [0, 60, 0, 9, 66, 9];
        let all = solid_cells(&Floor, b, None);
        assert_eq!(all.len(), 10 * 4 * 10);
        let moved = [1, 60, 0, 10, 66, 9];
        let new: Vec<IVec3> = solid_cells(&Floor, moved, Some(b)).into_iter().map(|(c, _)| c).collect();
        assert_eq!(new.len(), 4 * 10);
        assert!(new.iter().all(|c| c.x == 10));
        // What both reads add is what reading the moved box whole adds.
        let mut world = new_world();
        read_terrain(&mut world, &Floor, b, None);
        read_terrain(&mut world, &Floor, moved, Some(b));
        let mut whole = new_world();
        read_terrain(&mut whole, &Floor, b, None);
        read_terrain(&mut whole, &Floor, moved, None);
        assert_eq!(world.terrain_blocks(), whole.terrain_blocks());
        // A box past the cap: only the cells the first read reached count as read.
        assert!(read_with([0, 0, 0, 9, 9, 9], [9, 9, 9]) && !read_with([0, 0, 0, 999, 99, 999], [999, 99, 999]));
    }

    #[test]
    fn the_tally_counts_what_the_tick_used_to_count() {
        let mut moving = hull();
        moving.blocks.push(engine::MovedBlock { local: [0, 3, 0], state: State::new("aeronautics:levitite"), data: None });
        moving.blocks.push(engine::MovedBlock { local: [4, 3, 0], state: State::new("aeronautics:levitite"), data: None });
        moving.blocks.push(engine::MovedBlock { local: [1, 3, 4], state: State::new("aeronautics:white_envelope"), data: None });
        moving.blocks.push(engine::MovedBlock {
            local: [5, 3, 4],
            state: State::new("aeronautics:wooden_propeller").with("facing", "east").with("reversed", "true"),
            data: None,
        });
        let (cells, _, _) = cells_of(&moving);
        let propellers = refreshed_propellers(&moving, &[]);
        let t = Tally::of(&cells, &moving, &propellers);
        assert_eq!(t.airtight, 1);
        assert_eq!(t.floats.len(), 1);
        assert!((t.floats[0].1 - 2.0).abs() < 1e-12);
        assert_eq!(t.float_middle, DVec3::new(2.0, 3.0, 0.0));
        let p = &t.propellers[&[5, 3, 4]];
        assert!(p.reversed && p.block == "aeronautics:wooden_propeller" && p.sails == 0);
    }

    #[test]
    fn the_world_box_of_a_turned_ship_covers_its_blocks() {
        let b = world_box([0, 0, 0], [3, 0, 0], DVec3::new(10.0, 64.0, 10.0), DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2), 0);
        assert!(b[2] <= 6 && b[5] >= 10, "{b:?}");
    }
}
