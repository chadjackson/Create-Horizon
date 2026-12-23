//! Joints between ships (Create Simulated): the Swivel Bearing, which hinges a second ship to the block or ship it
//! stands on and turns it, and Merging Glue (a slime ball), which makes two ships one. The rules are
//! `create_kinetics::rules::airship_joints`; the hinge is the Cogtopia port's soft constraint solver (`simulated-core`,
//! vendored), stepped with the level's ships in `level_tick`.
//!
//! # The Swivel Bearing
//!
//! - **Assembly** (`docs`: "attach to the block in front", "Super Glue or Honey Glue select a group of blocks", "when
//!   powered via the cog, it will assemble"): the first tick its cog turns, the block in front and what its glue holds
//!   ([`rules::swivel_cells`]) become a ship of their own, with the bearing's turning top, the link block
//!   (`simulated:swivel_bearing_link_block`, `data`: it drops the bearing), in the bearing's own cell of that ship. It
//!   works in the world and on a ship (in its plot, `plot.rs`).
//! - **The hinge** holds the link block's centre on the bearing's and turns the new ship to the bearing's angle, which
//!   follows the bearing's speed as a Mechanical Bearing's does. It is one constraint of `simulated-core`'s solver: a
//!   fixed joint whose first body's frame is turned by that angle about the bearing's axis, so its rows are solved
//!   implicitly (stable at the 20 Hz step) with the servo the Cogtopia lab measured, stiffness 1600 s⁻² and damping
//!   40 s⁻¹. Powered by redstone the bearing unlocks (`docs`): the constraint becomes a hinge that spins freely, braked
//!   by the config's `swivel_friction` (0.3 of its spin a second, `assumed`), and locked again it holds the angle the
//!   ship had then. Its value panel ("Redstone Locking Behavior", on the sides round its axis) picks when it locks:
//!   unpowered (the default), powered, always or never (`rules::sim_panels::swivel_locked`).
//! - **The two bodies don't collide** with each other (collision groups), and a bearing in the world is not a
//!   collider for ships, so the link block that shares its cell isn't pushed out of it.
//! - **Saving:** the bearing's block entity holds the ship's id and its angle (`Child`, `Angle`); the ship saves with
//!   its own anchor. After a restart the bearing finds its ship again by the id and the joint is rebuilt from both.
//!   A ship set down or removed lets its bearing go ([`forget`]).
//!
//! # Merging Glue
//!
//! A slime ball clicked on one ship's block face, then on another's: the second ship is turned a quarter turn at a
//! time about the vertical and moved so the two faces touch, and its blocks join the first ship's plot. The two are one
//! ship from then on (one body, one plot). The larger of the two stays where it is. `assumed`: the merge is immediate
//! and no Merging Glue block is left between them; the moved ship's momentum is not kept.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use cogtopia_physics_api::{BodyDesc, BodyId, BodyKind, BodyState, CollisionGroups, ForceSink, PhysicsWorld};
use create_kinetics::rules::airship_joints::{self as rules, MergeRefusal};
use create_kinetics::rules::airship_placement as placement;
use create_kinetics::rules::airship_plot as plots;
use create_kinetics::rules::sim_panels as panels;
use create_kinetics::rules::contraption::{State, Transform};
use create_kinetics::rules::deployer::horizontal_direction;
use create_kinetics::rules::super_glue::GlueBox;
use create_kinetics::{Axis, Dir, Kind, Node, Pos, looking};
use glam::{DQuat, DVec3, IVec3};
use sable_core::SableWorld;
use simulated_core::{ConstraintId, ConstraintSolver, ConstraintSpec, signed_twist};

use crate::compat::{
    AnalogOutputEvent, BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockStateId, Compound, Flow,
    HasAnalogOutputEvent, Hooks, Host, ItemStack, LevelHost, NativeInventoryKind, PerformCommandEvent,
    RegisterCommandsEvent, RightClickBlockEvent, StateForPlacementEvent, Tag, Text,
};
use crate::machines::contraption::{self as engine, MovedBlock};
use crate::{kinetic, util};

use super::{LEVELS, SHIPS, Ship, lock};

pub(crate) mod docking;
mod plungers;
mod pulls;
mod ropes;
mod springs;
mod staff;
pub mod staff_client;
mod zipline;

pub use springs::SPRING;
/// The ropes a dimension's clients draw (`airship/draw.rs`).
pub(super) use ropes::lines as rope_lines;
/// A ship's Rope Winches and their speeds (`airship/draw.rs`).
pub(super) use ropes::winches;

pub use rules::{DOCKING, LINK, MAGNET, MERGING_GLUE, ROPE_CONNECTOR, ROPE_WINCH, SWIVEL};

/// Of the joint blocks, those with no item (the link block drops the bearing; Merging Glue is a slime ball).
pub const BLOCK_ONLY: &[&str] = &[LINK, MERGING_GLUE];
/// Simulated's items with no block of their own.
pub const ITEMS: &[&str] = &[rules::ROPE_COUPLING, rules::STAFF, create_kinetics::rules::plunger::PLUNGER_LAUNCHER];

/// The bearing's block entity: the id of its ship (0 for none), its angle in degrees, how long its ship is missing.
const CHILD: &str = "Child";
const ANGLE: &str = "Angle";
const MISSING: &str = "Missing";

/// The constraint id inside each joint's own solver (one constraint each).
const HINGE: ConstraintId = ConstraintId(1);
/// `assumed`: the solver's cap on a correction's speed, raised from 5 so a fast swivel's ship can follow.
const MAX_CORRECTION: f64 = 40.0;

struct Joints;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Joints)
}

/// What a bearing stands on: a world cell, or a ship and its local cell.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Parent {
    World(Pos),
    Ship(u64, Pos),
}

/// One swivel's hinge, as its bearing last reported it, with its solver's memory.
struct Swivel {
    dimension: String,
    parent: Parent,
    facing: Dir,
    /// The angle the ship is held at, radians (only while locked).
    target: f64,
    /// How fast the target turns, radians a second.
    rate: f64,
    locked: bool,
    /// The game time the bearing last reported.
    seen: i64,
    /// The twist the ship has now about the bearing's axis, radians in [-π, π].
    measured: f64,
    /// How far apart the two anchor points are now, blocks.
    gap: f64,
    solver: ConstraintSolver,
}

#[derive(Default)]
struct Table {
    /// By the hinged ship's id.
    swivels: HashMap<u64, Swivel>,
    /// Ships that were set down or removed: their bearings let go at once.
    gone: HashSet<u64>,
    /// Per dimension: the fixed body that world bearings hang their ships from.
    ground: HashMap<String, BodyId>,
    /// Per dimension: the collision groups given to bodies.
    applied: HashMap<String, HashMap<BodyId, CollisionGroups>>,
    /// Every bearing that ticked lately, for `/shipjoints`: where it is, what it stands on, its speed, whether it is
    /// assembled and with which ship, and when.
    bearings: HashMap<(String, Pos), (Option<Parent>, f32, bool, u64, i64)>,
}

static TABLE: LazyLock<Mutex<Table>> = LazyLock::new(Mutex::default);

/// A Merging Glue click waiting for its second: by player.
struct Pick {
    dimension: String,
    ship: u64,
    local: Pos,
    face: Dir,
    at: i64,
}

static PICKS: LazyLock<Mutex<HashMap<u128, Pick>>> = LazyLock::new(Mutex::default);

fn add(a: Pos, b: Pos) -> Pos {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Pos, b: Pos) -> Pos {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dvec(p: Pos) -> DVec3 {
    IVec3::from_array(p).as_dvec3()
}

fn new_id() -> u64 {
    (util::random() as u64) << 32 | u64::from(util::random() as u32) | 1
}

/// A ship was set down, lost or cleared: its hinge goes, and its bearing lets go on its next tick.
pub fn forget(ship: u64) {
    {
        let mut table = lock(&TABLE);
        table.swivels.remove(&ship);
        table.gone.insert(ship);
    }
    plungers::forget(ship);
}

/// A block a ship is set down without: the link block (its cell is the bearing's).
pub fn left_behind(name: &str) -> bool {
    name == LINK
}

/// World cells that are no colliders for ships: a world bearing's cell, which its ship's link block shares.
pub fn not_terrain(name: &str) -> bool {
    name == SWIVEL
}

// --- the physics step (called from `level_tick`, LEVELS and SHIPS held) ------------------------------------------

/// The state the solver reads of a bearing's own body, turned by the bearing's angle about its axis through its
/// anchor point (the fixed joint then holds the second body at that turn), and turning at the angle's rate.
struct Turned<'a> {
    world: &'a mut SableWorld,
    body: BodyId,
    turn: DQuat,
    axis: DVec3,
    rate: f64,
    anchor: DVec3,
}

impl ForceSink for Turned<'_> {
    fn state(&self, body: BodyId) -> Option<BodyState> {
        let mut s = self.world.state(body)?;
        if body == self.body {
            let point = s.translation + s.rotation * self.anchor;
            let axis = s.rotation * self.axis;
            let turned = s.rotation * self.turn;
            s.translation = point - turned * self.anchor;
            s.rotation = turned;
            if self.rate != 0.0 {
                let spin = axis * self.rate;
                let com = self.world.centre_of_mass(body).unwrap_or(point);
                s.angular_velocity += spin;
                // The anchor point's own speed is unchanged: only the frame turns.
                s.linear_velocity -= spin.cross(point - com);
            }
        }
        Some(s)
    }

    fn body_kind(&self, body: BodyId) -> Option<BodyKind> {
        self.world.body_kind(body)
    }

    fn centre_of_mass(&self, body: BodyId) -> Option<DVec3> {
        self.world.centre_of_mass(body)
    }

    fn apply_force(&mut self, body: BodyId, force: DVec3) {
        self.world.apply_force(body, force);
    }

    fn apply_force_at(&mut self, body: BodyId, force: DVec3, point: DVec3) {
        self.world.apply_force_at(body, force, point);
    }

    fn apply_torque(&mut self, body: BodyId, torque: DVec3) {
        self.world.apply_torque(body, torque);
    }
}

fn ground(table: &mut Table, world: &mut SableWorld, dimension: &str) -> Option<BodyId> {
    if let Some(id) = table.ground.get(dimension).copied().filter(|id| world.state(*id).is_some()) {
        return Some(id);
    }
    let mut desc = BodyDesc::from_blocks(None, DVec3::ZERO, DQuat::IDENTITY, IVec3::ZERO, std::iter::empty());
    desc.kind = BodyKind::Static;
    let id = world.spawn_body(desc).ok()?;
    table.ground.insert(dimension.to_owned(), id);
    Some(id)
}

/// The one inertia the solver takes for a body: its smallest moment about its centre of mass (`assumed`: the mean
/// overrates how a long ship turns about its length, and the solver then overshoots and drifts).
/// The level's fixed body (for joints to the world), made on first use.
fn ground_body(world: &mut SableWorld, dimension: &str) -> Option<BodyId> {
    let mut table = lock(&TABLE);
    ground(&mut table, world, dimension)
}

/// One step of a fixed joint between `a` (at its local `anchor_a`, its frame turned by `turn`) and `b` (at
/// `anchor_b`), stiffness `k` (s⁻²) and damping `d` (s⁻¹), through `solver`'s memory.
#[allow(clippy::too_many_arguments)]
fn hold(world: &mut SableWorld, solver: &mut ConstraintSolver, a: BodyId, anchor_a: DVec3, b: BodyId, anchor_b: DVec3, turn: DQuat, k: f64, d: f64) {
    hold_with(world, solver, a, anchor_a, b, anchor_b, turn, (k, d), (k, d));
}

/// [`hold`] with a stiffness and damping for the place (`linear`) and others for the turn (`angular`).
#[allow(clippy::too_many_arguments)]
fn hold_with(
    world: &mut SableWorld,
    solver: &mut ConstraintSolver,
    a: BodyId,
    anchor_a: DVec3,
    b: BodyId,
    anchor_b: DVec3,
    turn: DQuat,
    linear: (f64, f64),
    angular: (f64, f64),
) {
    if a == b {
        return;
    }
    for body in [a, b] {
        if let Some(i) = least_inertia(world, body) {
            solver.set_inertia(body, i);
        }
    }
    solver.max_correction_velocity = MAX_CORRECTION;
    let spec = ConstraintSpec::fixed_at(HINGE, a, b, anchor_a, anchor_b)
        .with_stiffness(linear.0)
        .with_damping(linear.1)
        .with_angular(angular.0, angular.1);
    let mut sink = Turned { world: &mut *world, body: a, turn, axis: DVec3::Y, rate: 0.0, anchor: anchor_a };
    solver.solve(&[spec], &mut sink, rules_tick());
    world.wake_body(b, false);
    if world.body_kind(a) == Some(BodyKind::Dynamic) {
        world.wake_body(a, false);
    }
}

fn least_inertia(world: &SableWorld, body: BodyId) -> Option<f64> {
    let m = world.body_mass_properties(body)?.inertia_about_com();
    let least = m.x_axis.x.min(m.y_axis.y).min(m.z_axis.z);
    (least.is_finite() && least > 0.0).then_some(least)
}

/// One step of every hinge of the level, before the world steps: forces through the solver, the twist and gap read
/// back, and the hinged bodies kept from colliding with each other.
pub(super) fn step(world: &mut SableWorld, ships: &HashMap<u64, Ship>, dimension: &str, now: i64) {
    springs::step(world, ships, dimension, now);
    ropes::step(world, ships, dimension, now);
    plungers::step(world, ships, dimension, now);
    pulls::step(world, ships, dimension, now);
    staff::step(world, ships, dimension, now);
    let mut table = lock(&TABLE);
    let idle = !table.swivels.values().any(|s| s.dimension == dimension)
        && table.applied.get(dimension).is_none_or(|a| a.is_empty());
    if idle {
        return;
    }
    let ground = ground(&mut table, world, dimension);
    let mut wanted: HashMap<BodyId, CollisionGroups> = HashMap::new();
    let mut ids: Vec<u64> = table.swivels.iter().filter(|(_, s)| s.dimension == dimension).map(|(id, _)| *id).collect();
    ids.sort_unstable();
    let mut bit = 0u8;
    for id in ids {
        let Some(child) = ships.get(&id) else { continue };
        let Some(j) = table.swivels.get_mut(&id) else { continue };
        // A bearing that stopped reporting (its plot is loading, its chunk unloaded) holds nothing.
        if now - j.seen > rules::SWIVEL_PATIENCE {
            continue;
        }
        let (a, anchor_a) = match j.parent {
            Parent::World(pos) => match ground {
                Some(g) => (g, dvec(pos) + DVec3::splat(0.5)),
                None => continue,
            },
            Parent::Ship(parent, local) => match ships.get(&parent) {
                Some(p) => (p.body, dvec(local) + DVec3::splat(0.5)),
                None => continue,
            },
        };
        let b = child.body;
        if a == b {
            continue;
        }
        for body in [a, b] {
            if let Some(i) = least_inertia(world, body) {
                j.solver.set_inertia(body, i);
            }
        }
        j.solver.max_correction_velocity = MAX_CORRECTION;
        let axis = dvec(j.facing.normal());
        let anchor_b = DVec3::splat(0.5);
        let config = create_kinetics::rules::airship_config::current();
        let ((hold_stiffness, hold_damping), friction) = (config.swivel_hold(), config.swivel_friction);
        let spec = if j.locked {
            ConstraintSpec::fixed_at(HINGE, a, b, anchor_a, anchor_b)
        } else {
            ConstraintSpec::hinge(HINGE, a, b, anchor_a, anchor_b, axis, None)
        }
        .with_stiffness(hold_stiffness)
        .with_damping(hold_damping);
        let (turn, rate) = if j.locked { (DQuat::from_axis_angle(axis, j.target), j.rate) } else { (DQuat::IDENTITY, 0.0) };
        let mut sink = Turned { world: &mut *world, body: a, turn, axis, rate, anchor: anchor_a };
        j.solver.solve(&[spec], &mut sink, rules_tick());
        if let (Some(sa), Some(sb)) = (world.state(a), world.state(b)) {
            j.measured = signed_twist(sa.rotation.inverse() * sb.rotation, axis);
            j.gap = ((sa.translation + sa.rotation * anchor_a) - (sb.translation + sb.rotation * anchor_b)).length();
            // Unlocked, the hinge's friction (`config`: `swivel_friction`) brakes its ship's spin against its parent.
            if !j.locked
                && let Some(inertia) = least_inertia(world, b)
            {
                let w_axis = sa.rotation * axis;
                let spin = (sb.angular_velocity - sa.angular_velocity).dot(w_axis);
                let torque = panels::swivel_friction_torque(friction, inertia, spin, rules_tick());
                if torque != 0.0 {
                    world.apply_torque(b, w_axis * torque);
                    if world.body_kind(a) == Some(BodyKind::Dynamic) {
                        world.apply_torque(a, -w_axis * torque);
                    }
                }
            }
        }
        world.wake_body(b, false);
        if world.body_kind(a) == Some(BodyKind::Dynamic) {
            world.wake_body(a, false);
        }
        // The pair doesn't collide: the hinged body is in a layer of its own that its parent leaves out.
        bit = bit % 31 + 1;
        let layer = 1u32 << bit;
        wanted.entry(b).or_insert(CollisionGroups::ALL).memberships = layer;
        if Some(a) != ground {
            let g = wanted.entry(a).or_insert(CollisionGroups::ALL);
            g.filter &= !layer;
        }
    }
    let applied = table.applied.entry(dimension.to_owned()).or_default();
    for (body, groups) in &wanted {
        if applied.get(body) != Some(groups) && world.set_collision_groups(*body, *groups) {
            applied.insert(*body, *groups);
        }
    }
    let stale: Vec<BodyId> = applied.keys().filter(|b| !wanted.contains_key(b)).copied().collect();
    for body in stale {
        world.set_collision_groups(body, CollisionGroups::ALL);
        applied.remove(&body);
    }
    table.bearings.retain(|_, b| now - b.4 <= 200);
    // Hinges of ships that are gone.
    table.swivels.retain(|id, s| s.dimension != dimension || ships.contains_key(id) || now - s.seen <= rules::SWIVEL_PATIENCE);
}

fn rules_tick() -> f64 {
    create_kinetics::rules::airship::TICK
}

// --- the bearing (its block entity, in the world or in a ship's plot) ------------------------------------------------

/// Where a bearing at `pos` stands: in the world, or in the plot of a live ship. `None` for a plot cell no live ship
/// owns (a plot still loading).
fn locate(dimension: &str, pos: Pos) -> Option<Parent> {
    if !plots::in_plot_strip(pos) {
        return Some(Parent::World(pos));
    }
    let index = plots::plot_of(pos)?;
    let ships = lock(&SHIPS);
    let (id, ship) = ships
        .iter()
        .find(|(_, s)| s.dimension == dimension && s.plot.as_ref().is_some_and(|p| p.index == index && p.live))?;
    let origin = ship.plot.as_ref()?.origin;
    Some(Parent::Ship(*id, plots::from_plot(origin, pos)?))
}

fn double(nbt: &Compound, key: &str) -> f64 {
    match util::get(nbt, key) {
        Some(Tag::Double(bits)) => f64::from_bits(*bits),
        _ => 0.0,
    }
}

fn set_child(nbt: &mut Compound, child: u64, angle: f64) {
    nbt.insert(CHILD.into(), Tag::Long(child as i64));
    nbt.insert(ANGLE.into(), Tag::Double(angle.to_bits()));
    nbt.insert(MISSING.into(), Tag::Int(0));
}

fn swivel_tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    let Some(facing) = util::facing(&*host, pos, "facing") else { return };
    let shaft = rules::swivel_shaft(facing);
    let top = shaft.sign() > 0;
    let node = Node { impact: create_kinetics::rules::airship_config::current().swivel_bearing_impact as f32, ..Node::passive(Kind::encased_cog(facing.axis(), false, top, !top)) };
    let Some((rpm, changed)) = kinetic::tick(host, pos, event.entity, node) else { return };
    if changed {
        host.block_entity_sync(pos);
    }
    if host.window() {
        return;
    }
    let dimension = host.dimension().to_owned();
    let powered = host.neighbor_signal(&dimension, pos) > 0;
    if (host.block_property(pos, "powered").as_deref() == Some("true")) != powered {
        host.set_block_property(pos, "powered", if powered { "true" } else { "false" });
    }
    let now = util::game_time(&*host);
    let assembled = host.block_property(pos, "assembled").as_deref() == Some("true");
    let child = util::long(&event.entity.nbt, CHILD) as u64;
    let located = locate(&dimension, pos);
    lock(&TABLE).bearings.insert((dimension.clone(), pos), (located, rpm, assembled, child, now));
    let Some(parent) = located else { return };
    if !assembled || child == 0 {
        if assembled {
            host.set_block_property(pos, "assembled", "false");
        }
        if rpm != 0.0
            && let Some(id) = assemble(host, pos, facing, parent, now)
        {
            set_child(&mut event.entity.nbt, id, 0.0);
            host.set_block_property(pos, "assembled", "true");
            host.block_entity_sync(pos);
        }
        return;
    }
    let gone = lock(&TABLE).gone.remove(&child);
    let alive = !gone && lock(&SHIPS).contains_key(&child);
    if !alive {
        let missing = match util::get(&event.entity.nbt, MISSING) {
            Some(Tag::Int(m)) => *m + 1,
            _ => 1,
        };
        if gone || i64::from(missing) > rules::SWIVEL_PATIENCE {
            set_child(&mut event.entity.nbt, 0, 0.0);
            host.set_block_property(pos, "assembled", "false");
            host.block_entity_sync(pos);
        } else {
            event.entity.nbt.insert(MISSING.into(), Tag::Int(missing));
        }
        return;
    }
    // Its value panel's "Redstone Locking Behavior" (`ScrollValue`, `rules::sim_panels::SWIVEL_MODES`).
    let locked = panels::swivel_locked(crate::int(&event.entity.nbt, panels::SCROLL), powered);
    let before = double(&event.entity.nbt, ANGLE);
    let angle = {
        let mut table = lock(&TABLE);
        let j = table.swivels.entry(child).or_insert_with(|| Swivel {
            dimension: dimension.clone(),
            parent,
            facing,
            target: before.to_radians(),
            rate: 0.0,
            locked,
            seen: now,
            measured: before.to_radians(),
            gap: 0.0,
            solver: ConstraintSolver::new(),
        });
        // Unlocked, the bearing's angle is the ship's; locked again, it holds the ship where it was.
        let angle = if locked && j.locked {
            rules::swivel_advance(before, f64::from(rpm)).rem_euclid(360.0)
        } else {
            j.measured.to_degrees()
        };
        j.dimension.clone_from(&dimension);
        j.parent = parent;
        j.facing = facing;
        j.target = angle.to_radians();
        let fast = !(f64::from(rpm).abs() <= rules::swivel_max_rpm());
        j.rate = if locked && !fast { rules::degrees_per_tick(f64::from(rpm)).to_radians() * 20.0 } else { 0.0 };
        j.locked = locked;
        j.seen = now;
        angle
    };
    if angle != before {
        event.entity.nbt.insert(ANGLE.into(), Tag::Double(angle.to_bits()));
    }
    if !matches!(util::get(&event.entity.nbt, MISSING), Some(Tag::Int(0))) {
        event.entity.nbt.insert(MISSING.into(), Tag::Int(0));
    }
}

/// The swivel's assembly: the block in front and what its glue holds become a ship hinged at the bearing. Returns the
/// new ship's id.
fn assemble(host: &mut dyn Host, pos: Pos, facing: Dir, parent: Parent, now: i64) -> Option<u64> {
    let dimension = host.dimension().to_owned();
    let level = host.level(&dimension)?;
    let mut boxes = super::super::super_glue::load(host).boxes;
    boxes.extend(super::super::super_glue::load_kind(host, super::super::super_glue::Kind::Honey).boxes);
    // On a ship, its Honey Glue isn't in the level (the ship keeps it, relative to itself): it counts where it is.
    if let Parent::Ship(id, local) = parent {
        let origin = sub(pos, local);
        if let Some(ship) = lock(&SHIPS).get(&id) {
            boxes.extend(ship.honey.iter().map(|g| GlueBox::span(add(g.min, origin), add(g.max, origin))));
        }
    }
    let mut found: Vec<(Pos, State)> = Vec::new();
    for cell in rules::swivel_cells(pos, facing, &boxes) {
        // A world bearing takes nothing from the plots, a ship's nothing from outside its own plot.
        let own = match parent {
            Parent::World(_) => !plots::in_plot_strip(cell),
            Parent::Ship(..) => plots::plot_of(cell) == plots::plot_of(pos),
        };
        if !own {
            continue;
        }
        let Some(text) = crate::compat::state_text(&*host, level, cell) else { continue };
        let state = State::parse(&text);
        if state.is_air()
            || matches!(
                state.name.as_str(),
                "minecraft:bedrock" | "minecraft:barrier" | "minecraft:end_portal_frame" | super::ANCHOR | SWIVEL | LINK
            )
        {
            continue;
        }
        found.push((cell, state));
    }
    let front = add(pos, facing.normal());
    if !found.iter().any(|(p, _)| *p == front) || found.len() > rules::SWIVEL_MAX_BLOCKS {
        return None;
    }
    // Where the new ship starts: the bearing's cell as it is now, turned as what it stands on.
    let (translation, rotation, velocity, spin) = match parent {
        Parent::World(_) => (dvec(pos), DQuat::IDENTITY, DVec3::ZERO, DVec3::ZERO),
        Parent::Ship(id, local) => {
            let levels = lock(&LEVELS);
            let ships = lock(&SHIPS);
            let ship = ships.get(&id)?;
            let world = levels.get(&dimension)?.world.as_ref()?;
            let (p, q) = world.body_world_transform(ship.body)?;
            let s = world.state(ship.body)?;
            let com = world.centre_of_mass(ship.body).unwrap_or(p);
            let at = p + q * dvec(local);
            let centre = at + q * DVec3::splat(0.5);
            (at, q, s.linear_velocity + s.angular_velocity.cross(centre - com), s.angular_velocity)
        }
    };
    let local_of = |p: Pos| sub(p, pos);
    let mut moving = engine::capture(host, pos, &found, &[], &local_of);
    let cells: Vec<Pos> = found.iter().map(|(p, _)| *p).collect();
    let honey: Vec<GlueBox> = super::super::super_glue::capture_honey(host, &cells, &cells, [0; 3])
        .into_iter()
        .map(|g| GlueBox::span(local_of(g.min), local_of(g.max)))
        .collect();
    engine::remove_from_world(host, &moving, &|l| add(l, pos), &mut |_, _, _| false);
    // The Honey Glue it took from the ship it stands on goes with it.
    if let Parent::Ship(id, local) = parent {
        let front_local = add(local, facing.normal());
        if let Some(ship) = lock(&SHIPS).get_mut(&id) {
            ship.honey.retain(|g| !(0..3).all(|i| front_local[i] >= g.min[i] && front_local[i] <= g.max[i]));
        }
    }
    // The bearing's turning top goes with the ship, in the bearing's own cell of it.
    let link = State::parse(&format!("{LINK}[facing={}]", facing.name()));
    moving.blocks.push(MovedBlock { local: [0, 0, 0], state: link, data: None });
    let spawned = {
        let mut levels = lock(&LEVELS);
        let level = levels.entry(dimension.clone()).or_default();
        let world = level.world.get_or_insert_with(super::new_world);
        let mut ships = lock(&SHIPS);
        match super::split_off(world, &dimension, moving.clone(), (translation, rotation), velocity, spin) {
            Some(mut ship) => {
                ship.honey = honey;
                ship.born_from = now;
                ship.plot = super::new_plot(host, &ships, &ship, pos[1]);
                let id = new_id();
                ships.insert(id, ship);
                Some(id)
            }
            None => None,
        }
    };
    if spawned.is_none() {
        // Nothing is lost to a refusal: the blocks go back.
        moving.blocks.retain(|b| b.state.name != LINK);
        engine::place_in_world(host, &moving, &Transform::translation(pos), &mut |_, _, _| false);
        return None;
    }
    super::refresh_terrain(&dimension);
    util::create_sound_at(host, "contraption_assemble", pos, 1.0, 1.0);
    spawned
}

// --- Merging Glue (a slime ball on two ships) ----------------------------------------------------------------------

fn say(host: &mut dyn Host, who: u128, key: &str, english: &str) {
    host.action_bar(who, Text::translate_with_fallback(key, english, vec![]));
}

/// A click on ship block `local`, face `face` (both in the ship's frame), of the ship whose anchor is `anchor`, from
/// `structure_click.rs`. True when it was a Merging Glue click (a slime ball in hand).
pub fn clicked(host: &mut dyn Host, anchor: Pos, local: Pos, face: Dir, held: Option<&ItemStack>, who: u128) -> bool {
    let Some(item) = held.map(|s| s.item.to_string()) else { return false };
    if item == super::diagram::ITEM {
        let Some(id) = super::ship_of_anchor(&*host, anchor) else { return false };
        return super::diagram::clicked(host, id, who);
    }
    // The staff's clicks are told by the client (`staff_client.rs`): one that gets here does nothing more.
    if item == rules::STAFF {
        return true;
    }
    if item == rules::ROPE_COUPLING || item == ropes::SHEARS {
        let Some(id) = super::ship_of_anchor(&*host, anchor) else { return false };
        let name = lock(&SHIPS).get(&id).and_then(|s| s.cells.get(&local).cloned()).unwrap_or_default();
        if ropes::clicked(host, Parent::Ship(id, local), &name, &item, who) {
            return true;
        }
    }
    if item == SPRING || item == util::WRENCH {
        let Some(id) = super::ship_of_anchor(&*host, anchor) else { return false };
        let name = lock(&SHIPS).get(&id).and_then(|s| s.cells.get(&local).cloned()).unwrap_or_default();
        return springs::clicked(host, Parent::Ship(id, local), &name, face, &item, who);
    }
    if item != rules::SLIME_BALL {
        return false;
    }
    let Some(id) = super::ship_of_anchor(&*host, anchor) else { return false };
    let dimension = host.dimension().to_owned();
    let now = util::game_time(&*host);
    // The same click heard again (the off hand's turn, late): neither a second face nor "Same block position!".
    if springs::repeat_on(who, Parent::Ship(id, local), now) {
        return true;
    }
    let first = lock(&PICKS).remove(&who).filter(|p| p.dimension == dimension && now - p.at <= rules::MERGE_PATIENCE);
    let Some(first) = first else {
        lock(&PICKS).insert(who, Pick { dimension, ship: id, local, face, at: now });
        say(host, who, "simulated.merging_glue.first", "First face selected");
        return true;
    };
    if first.ship == id {
        let r = if first.local == local { MergeRefusal::SameBlock } else { MergeRefusal::SameShip };
        say(host, who, r.key(), r.english());
        // The first face stays chosen when its own block is clicked again (most often the same click heard late).
        if first.local == local {
            lock(&PICKS).insert(who, first);
        }
        return true;
    }
    try_merge(host, Waiting { who, first, second: id, local, face, anchor, until: now + MERGE_WAIT });
    true
}

/// How long a merge waits for the plot's chunks its joined ship reaches into (`assumed`; they take a few ticks).
const MERGE_WAIT: i64 = 200;

/// A merge both of whose faces are chosen, waiting for the chunks its joined ship needs in the plot.
struct Waiting {
    who: u128,
    first: Pick,
    second: u64,
    local: Pos,
    face: Dir,
    anchor: Pos,
    until: i64,
}

static WAITING: LazyLock<Mutex<Vec<Waiting>>> = LazyLock::new(Mutex::default);

fn try_merge(host: &mut dyn Host, w: Waiting) {
    match merge(host, &w.first, w.second, w.local, w.face) {
        Ok(true) => {
            consume_slime(host, w.who);
            util::create_sound_at(host, "contraption_assemble", w.anchor, 1.0, 1.2);
        }
        Ok(false) if util::game_time(&*host) < w.until => lock(&WAITING).push(w),
        Err(Some(r)) => say(host, w.who, r.key(), r.english()),
        Ok(false) | Err(None) => say(host, w.who, "simulated.merging_glue.connection_terminated", "Selection discarded"),
    }
}

/// The level tick: the merges waiting for their chunks go on.
pub(super) fn waiting_merges(host: &mut dyn Host, dimension: &str) {
    let mine: Vec<Waiting> = {
        let mut waiting = lock(&WAITING);
        if waiting.is_empty() {
            return;
        }
        let (mine, rest) = waiting.drain(..).partition(|w| w.first.dimension == dimension);
        *waiting = rest;
        mine
    };
    for w in mine {
        try_merge(host, w);
    }
}

/// Takes the slime ball out of the player's hand (a merge that waited ends in the level's tick, not in a click).
fn consume_slime(host: &mut dyn Host, who: u128) {
    let Some(player) = host.server_players().into_iter().find(|p| p.uuid == who && p.game_mode != util::CREATIVE) else { return };
    let Some(held) = host.held_stack(who).filter(|s| s.count > 0 && &*s.item == rules::SLIME_BALL) else { return };
    let mut used = held.clone();
    used.count -= 1;
    let new = (used.count > 0).then_some(used);
    let _ = host.set_inventory_slot_typed(who, NativeInventoryKind::Player, usize::from(player.selected_slot), Some(&held), new);
}

/// What a merge does, worked out under the locks.
struct Plan {
    keep: u64,
    join: u64,
    keep_origin: Pos,
    quarters: i32,
    offset: Pos,
    min: Pos,
    max: Pos,
}

/// `Err(None)`: the first ship is gone (the selection is discarded).
fn plan_merge(first: &Pick, second: u64, local: Pos, face: Dir, dimension: &str) -> Result<Plan, Option<MergeRefusal>> {
    let levels = lock(&LEVELS);
    let ships = lock(&SHIPS);
    let world = levels.get(dimension).and_then(|l| l.world.as_ref()).ok_or(None)?;
    let a = ships.get(&first.ship).ok_or(None)?;
    let b = ships.get(&second).ok_or(Some(MergeRefusal::NotShips))?;
    let live = |s: &Ship| s.plot.as_ref().is_some_and(|p| p.live);
    if !live(a) || !live(b) {
        return Err(Some(MergeRefusal::NotShips));
    }
    let (pa, qa) = world.body_world_transform(a.body).ok_or(None)?;
    let (pb, qb) = world.body_world_transform(b.body).ok_or(None)?;
    let world_face = |q: DQuat, f: Dir| rules::nearest_dir((q * dvec(f.normal())).to_array());
    rules::merge_faces(world_face(qa, first.face), world_face(qb, face)).map_err(Some)?;
    let face_point = |p: DVec3, q: DQuat, cell: Pos, f: Dir| p + q * (dvec(cell) + DVec3::splat(0.5) + dvec(f.normal()) * 0.5);
    let gap = (face_point(pa, qa, first.local, first.face) - face_point(pb, qb, local, face)).length();
    if !(gap <= rules::merge_range()) {
        return Err(Some(MergeRefusal::OutOfRange));
    }
    for (ship, cell, f) in [(a, first.local, first.face), (b, local, face)] {
        let Some(block) = ship.moving.blocks.iter().find(|m| m.local == cell) else { return Err(None) };
        // `assumed`: a face has support when its block is solid.
        if !engine::solid(&block.state) {
            return Err(Some(MergeRefusal::NoSupport));
        }
        if ship.cells.contains_key(&add(cell, f.normal())) {
            return Err(Some(MergeRefusal::BlockExists));
        }
    }
    // The larger ship stays; the other comes to it.
    let a_first = a.moving.blocks.len() >= b.moving.blocks.len();
    let (keep, keep_id, keep_q, keep_cell, keep_face, join, join_id, join_q, join_cell, join_face) = if a_first {
        (a, first.ship, qa, first.local, first.face, b, second, qb, local, face)
    } else {
        (b, second, qb, local, face, a, first.ship, qa, first.local, first.face)
    };
    let yaw = rules::yaw_of(super::from_dquat(keep_q.inverse() * join_q));
    let quarters = rules::merge_quarters(keep_face, join_face, yaw).ok_or(Some(MergeRefusal::HorizontalVertical))?;
    let offset = rules::merge_offset(keep_cell, keep_face, join_cell, quarters);
    let keep_cells: HashSet<Pos> = keep.cells.keys().copied().collect();
    let join_cells: Vec<Pos> = join.cells.keys().copied().collect();
    if rules::merge_clash(&keep_cells, &join_cells, quarters, offset).is_some() {
        return Err(Some(MergeRefusal::BlockExists));
    }
    let (mut min, mut max) = (keep.min, keep.max);
    for c in &join_cells {
        let m = rules::merged_cell(*c, quarters, offset);
        for i in 0..3 {
            min[i] = min[i].min(m[i]);
            max[i] = max[i].max(m[i]);
        }
    }
    if !plots::fits(min, max) || keep.moving.blocks.len() + join.moving.blocks.len() > create_kinetics::rules::airship::max_blocks() {
        return Err(Some(MergeRefusal::TooLarge));
    }
    let keep_origin = keep.plot.as_ref().map(|p| p.origin).ok_or(None)?;
    Ok(Plan { keep: keep_id, join: join_id, keep_origin, quarters, offset, min, max })
}

/// Two ships become one: the smaller one's blocks join the larger one's plot, turned and moved so the glued faces
/// touch, and the larger one's body is made again with them. `Ok(false)`: not yet, a chunk of either plot that the
/// joined ship needs isn't loaded (blocks put there would be lost).
fn merge(host: &mut dyn Host, first: &Pick, second: u64, local: Pos, face: Dir) -> Result<bool, Option<MergeRefusal>> {
    let dimension = host.dimension().to_owned();
    let plan = plan_merge(first, second, local, face, &dimension)?;
    {
        let mut ships = lock(&SHIPS);
        let mut there = true;
        if let Some(plot) = ships.get_mut(&plan.keep).and_then(|s| s.plot.as_mut()) {
            there &= plot.cover(host, plan.min, plan.max);
        }
        if let Some(join) = ships.get_mut(&plan.join) {
            let (min, max) = (join.min, join.max);
            there &= join.plot.as_mut().is_some_and(|p| p.cover(host, min, max));
        }
        if !there {
            return Ok(false);
        }
    }
    // What ran in the joining ship's plot is what joins.
    {
        let mut levels = lock(&LEVELS);
        let mut ships = lock(&SHIPS);
        if let (Some(ship), Some(world)) = (ships.get_mut(&plan.join), levels.get_mut(&dimension).and_then(|l| l.world.as_mut())) {
            let _ = super::resync(host, ship, world);
        }
    }
    let Some(mut joined) = lock(&SHIPS).remove(&plan.join) else { return Err(None) };
    if let Some(world) = lock(&LEVELS).get_mut(&dimension).and_then(|l| l.world.as_mut()) {
        world.despawn(joined.body);
    }
    forget(plan.join);
    // The land in the staying ship's plot makes way for it (before its blocks are there: these mustn't go with it).
    if let Some(ship) = lock(&SHIPS).get(&plan.keep)
        && let Some(plot) = &ship.plot
    {
        super::make_room(host, plot, (ship.min, ship.max), (plan.min, plan.max));
    }
    // Its blocks (and their glue) into the staying ship's plot, then its own copy goes.
    let into_plot = Transform { offset: add(plan.keep_origin, plan.offset), axis: Axis::Y, quarters: plan.quarters };
    engine::place_in_world(host, &joined.moving, &into_plot, &mut |_, _, _| false);
    super::super::super_glue::restore_honey(host, &joined.honey, &into_plot);
    if let Some(a) = joined.anchor {
        super::remove_anchor(host, a);
    }
    super::clear_plot(host, &mut joined);
    super::refresh_terrain(&dimension);
    // The staying ship reads its plot again over the larger box: one body with both.
    let into_keep = Transform { offset: plan.offset, axis: Axis::Y, quarters: plan.quarters };
    let mut levels = lock(&LEVELS);
    let mut ships = lock(&SHIPS);
    let (Some(ship), Some(world)) = (ships.get_mut(&plan.keep), levels.get_mut(&dimension).and_then(|l| l.world.as_mut())) else {
        return Ok(true);
    };
    ship.min = plan.min;
    ship.max = plan.max;
    ship.moving.glue.extend(joined.moving.glue.iter().map(|g| g.transformed(&into_keep)));
    ship.honey.extend(joined.honey.iter().map(|g| g.transformed(&into_keep)));
    let parted = super::resync(host, ship, world);
    let y = ship.plot.as_ref().map_or(64, |p| p.origin[1]);
    for mut part in parted {
        part.plot = super::new_plot(host, &ships, &part, y);
        ships.insert(new_id(), part);
    }
    Ok(true)
}

// --- `/shipjoints` (operators: what the hinges are doing, for tests) ------------------------------------------------

fn command(host: &mut dyn Host, who: u128) {
    let dimension = host.dimension().to_owned();
    let now = util::game_time(&*host);
    let table = lock(&TABLE);
    let mut lines = vec![format!("{} swivel joint(s) in {dimension}", table.swivels.values().filter(|s| s.dimension == dimension).count())];
    let mut ids: Vec<&u64> = table.swivels.keys().collect();
    ids.sort();
    for id in ids {
        let s = &table.swivels[id];
        if s.dimension != dimension {
            continue;
        }
        let parent = match s.parent {
            Parent::World(p) => format!("world {p:?}"),
            Parent::Ship(ship, local) => format!("ship {ship} at {local:?}"),
        };
        lines.push(format!(
            "  ship {id} on {parent}, facing {}, {}, target {:.2} deg, twist {:.2} deg, gap {:.4}",
            s.facing.name(),
            if s.locked { "locked" } else { "unlocked" },
            s.target.to_degrees().rem_euclid(360.0),
            s.measured.to_degrees().rem_euclid(360.0),
            s.gap
        ));
    }
    let mut seen: Vec<_> = table.bearings.iter().filter(|((d, _), b)| *d == dimension && now - b.4 <= 40).collect();
    seen.sort_by_key(|((_, p), _)| *p);
    for ((_, pos), (at, rpm, assembled, child, _)) in seen {
        let on = match at {
            Some(Parent::World(_)) => "the world".to_owned(),
            Some(Parent::Ship(id, local)) => format!("ship {id} at {local:?}"),
            None => "a plot no live ship owns".to_owned(),
        };
        lines.push(format!("  bearing at {pos:?} on {on}: {rpm:.1} rpm, {}, ship {child}", if *assembled { "assembled" } else { "not assembled" }));
    }
    drop(table);
    let picks = lock(&PICKS).len();
    if picks > 0 {
        lines.push(format!("  {picks} Merging Glue face(s) waiting for their second"));
    }
    // Every ship's body: awake or asleep, and its speed (a ship that should fall and doesn't).
    {
        let levels = lock(&LEVELS);
        let ships = lock(&SHIPS);
        if let Some(world) = levels.get(&dimension).and_then(|l| l.world.as_ref()) {
            let mut ids: Vec<&u64> = ships.iter().filter(|(_, s)| s.dimension == dimension).map(|(id, _)| id).collect();
            ids.sort();
            for id in ids {
                let body = ships[id].body;
                let speed = world.state(body).map_or(0.0, |s| s.linear_velocity.length());
                let asleep = world.is_sleeping(body).unwrap_or(false);
                // What is under it: straight down from its centre of mass, itself left out.
                let below = world.centre_of_mass(body).and_then(|c| {
                    let filter = cogtopia_physics_api::RayFilter::excluding(body);
                    world.raycast_world(c, DVec3::NEG_Y, 8.0, filter)
                });
                let under = match below {
                    Some(hit) => match (hit.body, hit.block) {
                        (Some(b), _) => {
                            let other = ships.iter().find(|(_, s)| s.body == b).map_or_else(|| format!("body {}", b.0), |(i, _)| format!("ship {i}"));
                            format!("{other} {:.2} below", hit.distance)
                        }
                        (None, Some(cell)) => format!("terrain {:?} {:.2} below", cell.to_array(), hit.distance),
                        (None, None) => format!("something {:.2} below", hit.distance),
                    },
                    None => "nothing within 8 below".to_owned(),
                };
                lines.push(format!("  ship {id}: {}, {speed:.2} blocks/s, {under}", if asleep { "asleep" } else { "awake" }));
            }
        }
    }
    lines.extend(springs::describe());
    lines.extend(ropes::describe(&dimension, now));
    lines.extend(plungers::describe(&dimension));
    lines.extend(pulls::describe(&dimension));
    lines.extend(staff::describe(&dimension));
    host.tell(who, Text::literal(lines.join("\n")));
}

impl Hooks for Joints {
    fn register_commands(&self, _: &mut dyn Host, event: &mut RegisterCommandsEvent<'_>) {
        let mut c = crate::compat::NativeCommand::new("shipjoints");
        c.level = 2;
        event.commands.push(c);
    }

    fn perform_command(&self, host: &mut dyn Host, event: &mut PerformCommandEvent<'_>) -> Flow {
        if event.command.trim() != "shipjoints" || event.player.permission < 2 {
            return Flow::Continue;
        }
        command(host, event.player.uuid);
        Flow::Cancel
    }

    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        if let Flow::Cancel = ropes::right_click_block(host, event) {
            return Flow::Cancel;
        }
        if let Flow::Cancel = springs::right_click_block(host, event) {
            return Flow::Cancel;
        }
        let held = host.acting_player().and_then(|player| host.held_stack(player.uuid));
        held.map_or(Flow::Continue, |stack| zipline::click(host, &stack.item, Some(event.pos)))
    }

    fn net_from_client(&self, _: &mut dyn Host, event: &mut crate::compat::NetFromClientEvent<'_>) {
        if event.channel == rules::STAFF_CHANNEL {
            staff::heard(event.player, event.data);
        }
    }

    fn net_from_server(&self, _: &mut dyn Host, event: &mut crate::compat::NetFromServerEvent<'_>) {
        if event.channel == rules::STAFF_NEWS {
            staff_client::told(event.data);
        }
    }

    fn player_tick(&self, host: &mut dyn Host, _: &mut crate::compat::PlayerTickEvent) {
        staff::player_tick(host);
        zipline::player_tick(host);
    }

    /// The Plunger Launcher (`plungers.rs`), and a Wrench at a rope with no block behind it (`zipline.rs`).
    fn use_item(&self, host: &mut dyn Host, event: &mut crate::compat::UseItemEvent<'_>) -> Flow {
        if let Flow::Cancel = plungers::use_item(host, event.stack) {
            return Flow::Cancel;
        }
        zipline::click(host, &event.stack.item, None)
    }

    fn inventory_tick(&self, host: &mut dyn Host, event: &mut crate::compat::InventoryTickEvent) {
        plungers::inventory_tick(host, event);
    }

    /// The plungers in flight, the blocks under the stuck ones, and their saving.
    fn level_tick_post(&self, host: &mut dyn Host, event: &mut crate::compat::LevelTickPostEvent<'_>) {
        plungers::level_tick(host, event.dimension);
    }

    fn hears_projectile_impacts(&self, _: &dyn Host, event: &mut crate::compat::HearsProjectileImpactsEvent) {
        plungers::hears(event);
    }

    /// A plunger lands.
    fn projectile_impact(&self, host: &mut dyn Host, event: &mut crate::compat::ProjectileImpactEvent<'_>) -> Flow {
        plungers::impact(host, event)
    }

    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        if let Some(spring) = springs::block_entity(event) {
            return Some(spring);
        }
        if let Some(rope) = ropes::block_entity(event) {
            return Some(rope);
        }
        if let Some(pull) = pulls::block_entity(event) {
            return Some(pull);
        }
        (event.block == SWIVEL).then(|| {
            let mut nbt = kinetic::new_entity();
            set_child(&mut nbt, 0, 0.0);
            (SWIVEL.to_owned(), nbt)
        })
    }

    /// How the directional blocks of the three mods stand when placed (`rules::airship_placement`), these joints and
    /// the airship's own (propellers, the Steam Vent, the Mounted Potato Cannon, the Physics Assembler).
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
        let context = event.context;
        let click = placement::Click {
            face: util::dir(context.face),
            look: looking(context.yaw, context.pitch),
            level: horizontal_direction(context.yaw),
            sneaking: context.sneaking,
        };
        let mut state = event.state;
        for (key, value) in placement::placed(&context.item, click)? {
            state = level.state_with_property(state, key, value)?;
        }
        Some(Some(state))
    }

    /// A bearing's or winch's speed, and a bearing's value panel (`value_box::decorate` adds its `ScrollValue`).
    fn block_entity_update_tag(&self, event: &mut crate::compat::BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        (event.entity.id == SWIVEL || event.entity.id == ROPE_WINCH).then(|| kinetic::update_tag(event.entity))
    }

    /// A comparator reads a Docking Connector's progress (`docking.rs`).
    fn has_analog_output(&self, level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        docking::has_analog_output(level, event);
    }

    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        docking::analog_output(level, event);
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if [SWIVEL, SPRING, ROPE_CONNECTOR, ROPE_WINCH, DOCKING, MAGNET].contains(&event.block) {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id == SWIVEL {
            swivel_tick(host, event);
        } else if event.entity.id == SPRING {
            springs::tick(host, event);
        } else if event.entity.id == ROPE_CONNECTOR || event.entity.id == ROPE_WINCH {
            ropes::tick(host, event);
        } else if event.entity.id == DOCKING || event.entity.id == MAGNET {
            pulls::tick(host, event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cogtopia_physics_api::{BlockCollider, StepConfig};

    fn slab(world: &mut SableWorld, at: DVec3, cells: &[[i32; 3]]) -> BodyId {
        let mut desc = BodyDesc::from_blocks(None, at, DQuat::IDENTITY, IVec3::ZERO, std::iter::empty());
        for c in cells {
            let cell = IVec3::from_array(*c);
            desc.blocks.push(BlockCollider {
                block: cell,
                min: cell.as_dvec3(),
                max: cell.as_dvec3() + DVec3::ONE,
                friction: 0.6,
                restitution: 0.0,
                density: 0.5,
            });
        }
        world.spawn_body(desc).unwrap()
    }

    fn world() -> SableWorld {
        SableWorld::new(StepConfig {
            dt: rules_tick(),
            max_substeps: 1,
            gravity: DVec3::new(0.0, -create_kinetics::rules::airship::GRAVITY, 0.0),
        })
    }

    /// A ground-fixed bearing at (0, 64, 0) facing up holds a four-block arm above it, turns it at 16 RPM when locked,
    /// and keeps the link's centre on the bearing's within a few centimetres.
    #[test]
    fn a_locked_swivel_holds_its_arm_up_and_turns_it_with_the_bearing() {
        let mut w = world();
        let mut table = Table::default();
        let g = ground(&mut table, &mut w, "test").unwrap();
        let arm = slab(&mut w, DVec3::new(0.0, 64.0, 0.0), &[[0, 0, 0], [0, 1, 0], [1, 1, 0], [2, 1, 0], [3, 1, 0]]);
        let mut solver = ConstraintSolver::new();
        solver.max_correction_velocity = MAX_CORRECTION;
        if let Some(i) = least_inertia(&w, arm) {
            solver.set_inertia(arm, i);
        }
        let anchor_a = DVec3::new(0.5, 64.5, 0.5);
        let rate = rules::degrees_per_tick(16.0).to_radians() * 20.0;
        let mut target = 0.0;
        let mut worst_gap: f64 = 0.0;
        let mut last_twist = 0.0;
        for tick in 0..200 {
            target += rate * rules_tick();
            let spec = ConstraintSpec::fixed_at(HINGE, g, arm, anchor_a, DVec3::splat(0.5))
                .with_stiffness(rules::SWIVEL_STIFFNESS)
                .with_damping(rules::SWIVEL_DAMPING);
            let mut sink = Turned { world: &mut w, body: g, turn: DQuat::from_axis_angle(DVec3::Y, target), axis: DVec3::Y, rate, anchor: anchor_a };
            solver.solve(&[spec], &mut sink, rules_tick());
            w.advance(rules_tick());
            let s = w.state(arm).unwrap();
            let gap = (s.translation + s.rotation * DVec3::splat(0.5) - anchor_a).length();
            if tick > 20 {
                worst_gap = worst_gap.max(gap);
            }
            last_twist = signed_twist(s.rotation, DVec3::Y);
        }
        assert!(worst_gap < 0.15, "the arm sags or drifts off the bearing: {worst_gap}");
        // 200 ticks at 4.8 degrees a tick: 960 degrees, i.e. 240 past two turns.
        let want = (target + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        let lag = (last_twist - want + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        assert!(lag.abs().to_degrees() < 10.0, "the arm lags the bearing by {} degrees", lag.to_degrees());
        let s = w.state(arm).unwrap();
        assert!(s.rotation.to_axis_angle().0.y.abs() > 0.99 || s.rotation.to_axis_angle().1.abs() < 1e-6);
    }

    /// Without the hinge the same arm falls: the comparison case.
    #[test]
    fn without_the_swivel_the_arm_falls() {
        let mut w = world();
        let arm = slab(&mut w, DVec3::new(0.0, 64.0, 0.0), &[[0, 0, 0], [0, 1, 0], [1, 1, 0], [2, 1, 0], [3, 1, 0]]);
        for _ in 0..40 {
            w.advance(rules_tick());
        }
        assert!(w.state(arm).unwrap().translation.y < 60.0);
    }

    /// Unlocked, the hinge holds the point but lets the arm spin: a push about the axis turns it and it keeps turning.
    #[test]
    fn an_unlocked_swivel_spins_freely() {
        let mut w = world();
        let mut table = Table::default();
        let g = ground(&mut table, &mut w, "test").unwrap();
        let arm = slab(&mut w, DVec3::new(0.0, 64.0, 0.0), &[[0, 0, 0], [0, 1, 0], [1, 1, 0], [-1, 1, 0]]);
        let mut solver = ConstraintSolver::new();
        solver.max_correction_velocity = MAX_CORRECTION;
        if let Some(i) = least_inertia(&w, arm) {
            solver.set_inertia(arm, i);
        }
        let anchor_a = DVec3::new(0.5, 64.5, 0.5);
        let mut gap: f64 = 0.0;
        for tick in 0..100 {
            if tick < 5 {
                w.apply_torque(arm, DVec3::new(0.0, 2.0, 0.0));
            }
            let spec = ConstraintSpec::hinge(HINGE, g, arm, anchor_a, DVec3::splat(0.5), DVec3::Y, None)
                .with_stiffness(rules::SWIVEL_STIFFNESS)
                .with_damping(rules::SWIVEL_DAMPING);
            let mut sink = Turned { world: &mut w, body: g, turn: DQuat::IDENTITY, axis: DVec3::Y, rate: 0.0, anchor: anchor_a };
            solver.solve(&[spec], &mut sink, rules_tick());
            w.advance(rules_tick());
            let s = w.state(arm).unwrap();
            if tick > 20 {
                gap = gap.max((s.translation + s.rotation * DVec3::splat(0.5) - anchor_a).length());
            }
        }
        let s = w.state(arm).unwrap();
        assert!(gap < 0.15, "{gap}");
        assert!(s.angular_velocity.y.abs() > 0.05, "it stopped: {:?}", s.angular_velocity);
    }

    /// A raft asleep on a block whose block is taken away falls once woken, strongly or weakly. (A weak wake used to be
    /// lost: the raft was put back to sleep before gravity moved it, and floated.)
    #[test]
    fn a_ship_asleep_on_a_removed_block_falls_when_woken() {
        for strong in [false, true] {
            let mut w = world();
            w.add_static_blocks((-2..=2).flat_map(|x| (-2..=2).map(move |z| IVec3::new(x, 63, z))));
            let raft = slab(&mut w, DVec3::new(0.0, 64.0, 0.0), &[[0, 0, 0], [1, 0, 0], [0, 0, 1], [1, 0, 1]]);
            for _ in 0..200 {
                w.advance(rules_tick());
            }
            assert_eq!(w.is_sleeping(raft), Some(true), "the raft should be asleep on its platform");
            let rest = w.state(raft).unwrap().translation.y;
            w.clear_terrain();
            w.wake_body(raft, strong);
            for _ in 0..10 {
                w.advance(rules_tick());
            }
            let fallen = w.state(raft).unwrap().translation.y;
            assert!(fallen < rest - 1.0, "woken (strongly: {strong}) it should fall: {rest} -> {fallen}");
        }
    }
}
