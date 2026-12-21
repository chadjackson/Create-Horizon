//! Simulated's Docking Connector and Redstone Magnet: blocks that pull ships at each other.
//!
//! - **Docking Connector** (`docs`: "Docking Connectors can create rigid connections in pairs", "Extended Connectors
//!   attempt to align with each other", "Once sufficiently aligned, the Connectors will lock together", "The Connection
//!   is rigid, but keeps the two sides independent", "Either Connector can be retracted to undock"). A redstone signal
//!   extends it (`assumed`: its `powered` and `extended` states follow its signal). Two extended connectors on
//!   different ships (or one in the world), their fronts within 4 blocks (`assumed`) and facing each other, pull their
//!   fronts together and turn to face each other with the configured strength (1000 N, clamped to 500 blocks/s² and
//!   50 rad/s², `config`); within 0.5 blocks and 20° (`config`) they lock: a fixed joint, held as they met, between
//!   ships that stay two ships, until either retracts. Not ported: moving items, fluids and energy through it, and the
//!   comparator's docking progress.
//! - **Redstone Magnet** (`docs`: "can attract or repel other Redstone Magnets", "Opposite poles attract each other",
//!   "Similar poles repel each other", "Attracting magnets attempt to align with each other"). A powered magnet is two
//!   poles, north at its front face and south at its back, each scaled by its signal; poles of other powered magnets
//!   within 8 blocks push or pull as the inverse square, 1000 N at a block (`config` strength, `assumed` law), forces at
//!   the poles, so unlike magnets also turn to line up; the totals are clamped like the connector's (`config`).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use cogtopia_physics_api::{BodyId, BodyKind, ForceSink};
use create_kinetics::rules::airship_joints::{self as rules, DOCKING, MAGNET};
use create_kinetics::Dir;
use glam::{DQuat, DVec3};
use sable_core::SableWorld;
use simulated_core::ConstraintSolver;

use crate::compat::{BlockEntityEvent, BlockEntityTickEvent, Compound, Host, Tag};
use crate::util;

use super::super::{Ship, lock};
use super::springs::world_point;
use super::{Parent, dvec, ground_body, hold, least_inertia, locate, new_id};

const ID: &str = "PullId";

#[derive(Clone, Debug)]
struct Puller {
    dimension: String,
    at: Parent,
    facing: Dir,
    /// The redstone level, 0 to 15; for a connector, whether it is extended (15) or not (0).
    power: i32,
    seen: i64,
}

struct Dock {
    a: u64,
    b: u64,
    /// B's turn in A's frame when they locked.
    turn: DQuat,
    solver: ConstraintSolver,
}

#[derive(Default)]
struct Pulls {
    connectors: HashMap<u64, Puller>,
    magnets: HashMap<u64, Puller>,
    docks: Vec<Dock>,
}

static PULLS: LazyLock<Mutex<Pulls>> = LazyLock::new(Mutex::default);

pub(super) fn block_entity(event: &BlockEntityEvent<'_>) -> Option<(String, Compound)> {
    if event.block != DOCKING && event.block != MAGNET {
        return None;
    }
    let mut nbt = Compound::new();
    nbt.insert(ID.into(), Tag::Long(0));
    Some((event.block.to_owned(), nbt))
}

pub(super) fn tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    if host.window() {
        return;
    }
    let pos = event.pos;
    let Some(facing) = util::facing(&*host, pos, "facing") else { return };
    let dimension = host.dimension().to_owned();
    let signal = host.neighbor_signal(&dimension, pos).clamp(0, 15);
    let powered = signal > 0;
    if (host.block_property(pos, "powered").as_deref() == Some("true")) != powered {
        host.set_block_property(pos, "powered", if powered { "true" } else { "false" });
    }
    let docking = event.entity.id == DOCKING;
    if docking && (host.block_property(pos, "extended").as_deref() == Some("true")) != powered {
        host.set_block_property(pos, "extended", if powered { "true" } else { "false" });
    }
    let mut id = util::long(&event.entity.nbt, ID) as u64;
    if id == 0 {
        id = new_id();
        event.entity.nbt.insert(ID.into(), Tag::Long(id as i64));
    }
    let Some(at) = locate(&dimension, pos) else { return };
    let now = util::game_time(&*host);
    let world_block = matches!(at, Parent::World(_));
    let puller = Puller { dimension: dimension.clone(), at, facing, power: if docking && powered { 15 } else { signal }, seen: now };
    let new = {
        let mut pulls = lock(&PULLS);
        let table = if docking { &mut pulls.connectors } else { &mut pulls.magnets };
        table.insert(id, puller).is_none()
    };
    // A connector or magnet put in the world is a collider for ships from its first tick, not from the next reading
    // of the world's colliders (a ship pulled at it would pass through).
    if new && world_block {
        super::super::refresh_terrain(&dimension);
    }
}

fn body_of(at: Parent, ships: &HashMap<u64, Ship>, world: &SableWorld) -> Option<BodyId> {
    match at {
        Parent::Ship(id, _) => ships.get(&id).map(|s| s.body).filter(|b| world.body_kind(*b) == Some(BodyKind::Dynamic)),
        Parent::World(_) => None,
    }
}

/// A puller's frame: the rotation of what it stands on.
fn rotation_of(at: Parent, ships: &HashMap<u64, Ship>, world: &SableWorld) -> Option<DQuat> {
    match at {
        Parent::World(_) => Some(DQuat::IDENTITY),
        Parent::Ship(id, _) => world.body_world_transform(ships.get(&id)?.body).map(|(_, q)| q),
    }
}

/// The front face's centre of a puller in the world, its local point in its own body's frame, and its facing in the world.
fn front(p: &Puller, ships: &HashMap<u64, Ship>, world: &SableWorld) -> Option<(DVec3, DVec3, DVec3)> {
    let n = dvec(p.facing.normal());
    let (point, _) = world_point(p.at, n * 0.5, ships, Some(world))?;
    let local = match p.at {
        Parent::World(c) => dvec(c) + DVec3::splat(0.5) + n * 0.5,
        Parent::Ship(_, l) => dvec(l) + DVec3::splat(0.5) + n * 0.5,
    };
    Some((point, local, rotation_of(p.at, ships, world)? * n))
}

/// Forces and torques gathered per body, applied clamped.
#[derive(Default)]
struct Pushes(HashMap<BodyId, (DVec3, DVec3)>);

impl Pushes {
    fn add(&mut self, world: &SableWorld, body: Option<BodyId>, force: DVec3, at: DVec3) {
        let Some(body) = body else { return };
        let com = world.centre_of_mass(body).unwrap_or(at);
        let e = self.0.entry(body).or_default();
        e.0 += force;
        e.1 += (at - com).cross(force);
    }

    fn torque(&mut self, body: Option<BodyId>, torque: DVec3) {
        if let Some(body) = body {
            self.0.entry(body).or_default().1 += torque;
        }
    }

    /// Applies them, clamped by `kind`'s limits (`config`).
    fn apply(self, world: &mut SableWorld, kind: rules::PullKind) {
        for (body, (force, torque)) in self.0 {
            let mass = world.state(body).map_or(0.0, |s| s.mass);
            let inertia = least_inertia(world, body).unwrap_or(0.0);
            let (f, t) = rules::clamp_pull_by(kind, force.to_array(), torque.to_array(), mass, inertia);
            world.apply_force(body, DVec3::from_array(f));
            world.apply_torque(body, DVec3::from_array(t));
            world.wake_body(body, false);
        }
    }
}

pub(super) fn step(world: &mut SableWorld, ships: &HashMap<u64, Ship>, dimension: &str, now: i64) {
    let mut pulls = lock(&PULLS);
    if pulls.connectors.is_empty() && pulls.magnets.is_empty() {
        return;
    }
    pulls.connectors.retain(|_, p| now - p.seen <= 2 || p.dimension != dimension);
    pulls.magnets.retain(|_, p| now - p.seen <= 2 || p.dimension != dimension);
    let mut pushes = Pushes::default();
    // Docking connectors: the locked pairs hold; the others pull.
    let extended: Vec<(u64, Puller)> =
        pulls.connectors.iter().filter(|(_, p)| p.dimension == dimension && p.power > 0).map(|(id, p)| (*id, p.clone())).collect();
    let find = |id: u64| extended.iter().find(|(i, _)| *i == id).map(|(_, p)| p.clone());
    pulls.docks.retain(|d| find(d.a).is_some() && find(d.b).is_some());
    let ground = ground_body(world, dimension);
    let mut docked: Vec<u64> = Vec::new();
    for dock in &mut pulls.docks {
        let (Some(pa), Some(pb)) = (find(dock.a), find(dock.b)) else { continue };
        let (Some(a), Some(b)) = (front(&pa, ships, world), front(&pb, ships, world)) else { continue };
        let body_a = body_of(pa.at, ships, world).or(ground);
        let body_b = body_of(pb.at, ships, world).or(ground);
        let (Some(body_a), Some(body_b)) = (body_a, body_b) else { continue };
        let (stiffness, damping) = create_kinetics::rules::airship_config::current().swivel_hold();
        hold(world, &mut dock.solver, body_a, a.1, body_b, b.1, dock.turn, stiffness, damping);
        docked.extend([dock.a, dock.b]);
    }
    let mut new_docks = Vec::new();
    for (i, (ida, pa)) in extended.iter().enumerate() {
        for (idb, pb) in &extended[i + 1..] {
            if docked.contains(ida) || docked.contains(idb) || pa.at == pb.at {
                continue;
            }
            let (ba, bb) = (body_of(pa.at, ships, world), body_of(pb.at, ships, world));
            let same_ship = matches!((pa.at, pb.at), (Parent::Ship(x, _), Parent::Ship(y, _)) if x == y);
            if same_ship || (ba.is_none() && bb.is_none()) {
                continue;
            }
            let (Some(a), Some(b)) = (front(pa, ships, world), front(pb, ships, world)) else { continue };
            let line = b.0 - a.0;
            let distance = line.length();
            let facing_each_other = a.2.dot(line) >= 0.0 && b.2.dot(-line) >= 0.0;
            if distance > rules::DOCKING_REACH || !facing_each_other {
                continue;
            }
            let angle = a.2.angle_between(-b.2).to_degrees();
            if rules::docks(distance, angle) {
                let qa = rotation_of(pa.at, ships, world).unwrap_or(DQuat::IDENTITY);
                let qb = rotation_of(pb.at, ships, world).unwrap_or(DQuat::IDENTITY);
                new_docks.push(Dock { a: *ida, b: *idb, turn: qa.inverse() * qb, solver: ConstraintSolver::new() });
                continue;
            }
            let pull = rules::docking_pull(distance);
            let n = if distance > 1e-6 { line / distance } else { DVec3::ZERO };
            pushes.add(world, ba, n * pull, a.0);
            pushes.add(world, bb, -n * pull, b.0);
            // Turning to face each other: about the axis that takes A's facing onto -B's.
            let turn = a.2.cross(-b.2);
            let strength = rules::docking_strength();
            pushes.torque(ba, turn * strength);
            pushes.torque(bb, -turn * strength);
        }
    }
    pulls.docks.extend(new_docks);
    // Magnets: two poles each, clamped apart from the connectors (each has its own clamps in the config).
    let mut magnet_pushes = Pushes::default();
    let magnets: Vec<Puller> = pulls.magnets.values().filter(|p| p.dimension == dimension && p.power > 0).cloned().collect();
    for (i, ma) in magnets.iter().enumerate() {
        for mb in &magnets[i + 1..] {
            let same_ship = matches!((ma.at, mb.at), (Parent::Ship(x, _), Parent::Ship(y, _)) if x == y);
            let (ba, bb) = (body_of(ma.at, ships, world), body_of(mb.at, ships, world));
            if same_ship || ma.at == mb.at || (ba.is_none() && bb.is_none()) {
                continue;
            }
            let poles = |m: &Puller| -> Option<[(DVec3, f64); 2]> {
                let n = dvec(m.facing.normal());
                let s = f64::from(m.power) / 15.0;
                let (north, _) = world_point(m.at, n * 0.5, ships, Some(&*world))?;
                let (south, _) = world_point(m.at, -n * 0.5, ships, Some(&*world))?;
                Some([(north, s), (south, -s)])
            };
            let (Some(pa), Some(pb)) = (poles(ma), poles(mb)) else { continue };
            for (xa, qa) in pa {
                for (xb, qb) in pb {
                    let line = xb - xa;
                    let r = line.length();
                    if r < 1e-6 {
                        continue;
                    }
                    let f = rules::pole_force(qa, qb, r) * (line / r);
                    // Positive pushes apart: B along the line, A against it.
                    magnet_pushes.add(world, bb, f, xb);
                    magnet_pushes.add(world, ba, -f, xa);
                }
            }
        }
    }
    drop(pulls);
    pushes.apply(world, rules::PullKind::Docking);
    magnet_pushes.apply(world, rules::PullKind::Magnet);
}

pub(super) fn describe(dimension: &str) -> Vec<String> {
    let pulls = lock(&PULLS);
    let mut out = Vec::new();
    let n = pulls.connectors.values().filter(|p| p.dimension == dimension && p.power > 0).count();
    let m = pulls.magnets.values().filter(|p| p.dimension == dimension && p.power > 0).count();
    if n > 0 || !pulls.docks.is_empty() {
        out.push(format!("  {n} extended docking connector(s), {} docked pair(s)", pulls.docks.len()));
    }
    if m > 0 {
        out.push(format!("  {m} powered redstone magnet(s)"));
    }
    out
}

