//! Simulated's Docking Connector and Redstone Magnet: blocks that pull ships at each other.
//!
//! - **Docking Connector** (`docs`: "Docking Connectors can create rigid connections in pairs", "Extended Connectors
//!   attempt to align with each other", "Once sufficiently aligned, the Connectors will lock together", "The Connection
//!   is rigid, but keeps the two sides independent", "Either Connector can be retracted to undock"). A redstone signal
//!   extends it (`assumed`: its `powered` and `extended` states follow its signal). Two extended connectors on
//!   different ships (or one in the world), their fronts within 4 blocks (`assumed`) and facing each other, pull their
//!   fronts together and turn to face each other with the configured strength (1000 N, clamped to 500 blocks/s² and
//!   50 rad/s², `config`); within 0.5 blocks and 20° (`config`) they lock: a fixed joint, held as they met, between
//!   ships that stay two ships, until either retracts. A locked pair passes items and fluids, and a comparator reads
//!   the docking progress: `docking.rs`.
//! - **Redstone Magnet** (`docs`: "can attract or repel other Redstone Magnets", "Opposite poles attract each other",
//!   "Similar poles repel each other", "Attracting magnets attempt to align with each other"). A powered magnet is two
//!   poles, north at its front face and south at its back, each scaled by its signal; poles of other powered magnets
//!   within 8 blocks push or pull as the inverse square, 1000 N at a block (`config` strength, `assumed` law), forces at
//!   the poles, so unlike magnets also turn to line up; the totals are clamped like the connector's (`config`).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use cogtopia_physics_api::{BodyId, BodyKind, ForceSink};
use create_kinetics::rules::airship_docking as passing;
use create_kinetics::rules::airship_joints::{self as rules, DOCKING, MAGNET};
use create_kinetics::{Dir, Pos};
use glam::{DQuat, DVec3};
use sable_core::SableWorld;
use simulated_core::ConstraintSolver;

use crate::compat::{BlockEntityEvent, BlockEntityTickEvent, Compound, Host, Tag};
use crate::util;

use super::super::{Ship, lock};
use super::springs::world_point;
use super::{Parent, docking, dvec, ground_body, hold, least_inertia, locate, new_id};

const ID: &str = "PullId";
/// How many ticks after a connector or magnet last reported it still counts.
const PATIENCE: i64 = 2;

#[derive(Clone, Debug)]
struct Puller {
    dimension: String,
    /// The block's own position: in the world, or in its ship's plot.
    pos: Pos,
    at: Parent,
    facing: Dir,
    /// The redstone level, 0 to 15; for a connector, whether it is extended (15) or not (0).
    power: i32,
    seen: i64,
    /// A connector's docking progress for comparators, and when the step worked it out.
    progress: (i32, i64),
}

impl Puller {
    fn reports(&self, now: i64) -> bool {
        now - self.seen <= PATIENCE
    }
}

/// Whether two connectors stand on things that move against each other: two ships, or a ship and the world.
fn apart(a: Parent, b: Parent) -> bool {
    match (a, b) {
        (Parent::World(_), Parent::World(_)) => false,
        (Parent::Ship(x, _), Parent::Ship(y, _)) => x != y,
        _ => true,
    }
}

struct Dock {
    dimension: String,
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
    let connector = event.entity.id == DOCKING;
    if connector && (host.block_property(pos, "extended").as_deref() == Some("true")) != powered {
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
    let power = if connector && powered { 15 } else { signal };
    let mut puller = Puller { dimension: dimension.clone(), pos, at, facing, power, seen: now, progress: (0, now) };
    let (new, reading) = {
        let mut pulls = lock(&PULLS);
        let table = if connector { &mut pulls.connectors } else { &mut pulls.magnets };
        let known = table.get(&id).map(|p| p.progress);
        // A retracted connector reads nothing, and so does one no step has looked at lately (no ship flies here).
        if let Some(known) = known.filter(|(_, at)| powered && now - at <= PATIENCE) {
            puller.progress = known;
        }
        let reading = puller.progress.0;
        table.insert(id, puller);
        (known.is_none(), reading)
    };
    if connector {
        docking::publish(host, &dimension, pos, reading);
    }
    // A connector or magnet put in the world is a collider for ships from its first tick, not from the next reading
    // of the world's colliders (a ship pulled at it would pass through).
    if new && world_block {
        super::super::refresh_terrain(&dimension);
    }
}

/// The pair the connector at `pos` is locked in, while both ends are extended and still report.
pub(super) fn link(dimension: &str, pos: Pos, now: i64) -> Option<passing::Link> {
    link_in(&lock(&PULLS), dimension, pos, now)
}

fn link_in(pulls: &Pulls, dimension: &str, pos: Pos, now: i64) -> Option<passing::Link> {
    let end = |id| pulls.connectors.get(&id).filter(|p| p.dimension == dimension && p.power > 0 && p.reports(now));
    pulls.docks.iter().filter(|d| d.dimension == dimension).find_map(|dock| {
        let (a, b) = (end(dock.a)?, end(dock.b)?);
        let (own, other) = if a.pos == pos { (a, b) } else { (b, a) };
        (own.pos == pos && apart(a.at, b.at)).then_some(passing::Link {
            facing: own.facing,
            partner: other.pos,
            partner_facing: other.facing,
        })
    })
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
    pulls.connectors.retain(|_, p| p.reports(now) || p.dimension != dimension);
    pulls.magnets.retain(|_, p| p.reports(now) || p.dimension != dimension);
    let mut pushes = Pushes::default();
    // Docking connectors: the locked pairs hold; the others pull.
    let extended: Vec<(u64, Puller)> =
        pulls.connectors.iter().filter(|(_, p)| p.dimension == dimension && p.power > 0).map(|(id, p)| (*id, p.clone())).collect();
    let find = |id: u64| extended.iter().find(|(i, _)| *i == id).map(|(_, p)| p.clone());
    // Another level's pairs are left to its own step.
    pulls.docks.retain(|d| {
        d.dimension != dimension || matches!((find(d.a), find(d.b)), (Some(a), Some(b)) if apart(a.at, b.at))
    });
    let ground = ground_body(world, dimension);
    let mut docked: Vec<u64> = Vec::new();
    // What comparators read of each connector.
    let mut progress: HashMap<u64, i32> = HashMap::new();
    for dock in pulls.docks.iter_mut().filter(|d| d.dimension == dimension) {
        progress.extend([(dock.a, passing::LOCKED), (dock.b, passing::LOCKED)]);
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
            if docked.contains(ida) || docked.contains(idb) || !apart(pa.at, pb.at) {
                continue;
            }
            let (ba, bb) = (body_of(pa.at, ships, world), body_of(pb.at, ships, world));
            if ba.is_none() && bb.is_none() {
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
                new_docks.push(Dock {
                    dimension: dimension.to_owned(),
                    a: *ida,
                    b: *idb,
                    turn: qa.inverse() * qb,
                    solver: ConstraintSolver::new(),
                });
                progress.extend([(*ida, passing::LOCKED), (*idb, passing::LOCKED)]);
                continue;
            }
            for id in [ida, idb] {
                let best = progress.entry(*id).or_default();
                *best = (*best).max(passing::progress(distance));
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
    for (id, _) in &extended {
        if let Some(p) = pulls.connectors.get_mut(id) {
            p.progress = (progress.get(id).copied().unwrap_or(0), now);
        }
    }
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
    let docks = pulls.docks.iter().filter(|d| d.dimension == dimension).count();
    if n > 0 || docks > 0 {
        out.push(format!("  {n} extended docking connector(s), {docks} docked pair(s)"));
    }
    if m > 0 {
        out.push(format!("  {m} powered redstone magnet(s)"));
    }
    out
}

/// Two connectors locked with each other for `docking.rs`' tests, at their positions and facings.
#[cfg(test)]
pub(super) fn lock_for_test(dimension: &str, a: (Pos, Dir), b: (Pos, Dir)) {
    let mut pulls = lock(&PULLS);
    let ids = [new_id(), new_id()];
    for (id, (ship, (pos, facing))) in ids.iter().zip([a, b].into_iter().enumerate()) {
        pulls.connectors.insert(*id, tests::extended(dimension, pos, Parent::Ship(ship as u64 + 1, pos), facing, 0));
    }
    pulls.docks.push(tests::dock(dimension, ids));
}

#[cfg(test)]
mod tests {
    use super::super::super::split_off;
    use super::*;
    use crate::machines::contraption::{MovedBlock, Moving};
    use cogtopia_physics_api::{PhysicsWorld, StepConfig};
    use create_kinetics::rules::airship as ship_rules;
    use create_kinetics::rules::contraption::State;
    use glam::IVec3;

    pub(super) fn extended(dimension: &str, pos: Pos, at: Parent, facing: Dir, seen: i64) -> Puller {
        Puller { dimension: dimension.to_owned(), pos, at, facing, power: 15, seen, progress: (0, seen) }
    }

    pub(super) fn dock(dimension: &str, [a, b]: [u64; 2]) -> Dock {
        Dock { dimension: dimension.to_owned(), a, b, turn: DQuat::IDENTITY, solver: ConstraintSolver::new() }
    }

    const QUAY: Pos = [3, 64, 0];
    const PLOT: Pos = [9000, 100, 9000];

    #[test]
    fn a_pair_links_both_ways_while_both_ends_report_and_are_extended() {
        let pulls = |change: &dyn Fn(&mut Pulls)| {
            let mut pulls = Pulls::default();
            pulls.connectors.insert(1, extended("here", QUAY, Parent::World(QUAY), Dir::West, 10));
            pulls.connectors.insert(2, extended("here", PLOT, Parent::Ship(7, [0; 3]), Dir::East, 10));
            pulls.docks.push(dock("here", [1, 2]));
            change(&mut pulls);
            pulls
        };
        let locked = pulls(&|_| {});
        let to_ship = passing::Link { facing: Dir::West, partner: PLOT, partner_facing: Dir::East };
        let to_quay = passing::Link { facing: Dir::East, partner: QUAY, partner_facing: Dir::West };
        assert_eq!(link_in(&locked, "here", QUAY, 11), Some(to_ship));
        assert_eq!(link_in(&locked, "here", PLOT, 11), Some(to_quay));
        assert_eq!(link_in(&locked, "there", QUAY, 11), None);
        assert_eq!(link_in(&locked, "here", [0; 3], 11), None);
        // Neither stands in a chunk that stopped ticking.
        assert_eq!(link_in(&locked, "here", QUAY, 11 + PATIENCE), None);
        // The far one was retracted; the ship was set down.
        let retracted = pulls(&|p| p.connectors.get_mut(&2).unwrap().power = 0);
        assert_eq!(link_in(&retracted, "here", QUAY, 11), None);
        let set_down = pulls(&|p| p.connectors.get_mut(&2).unwrap().at = Parent::World([2, 64, 0]));
        assert_eq!(link_in(&set_down, "here", QUAY, 11), None);
    }

    /// A raft on a floor with a connector two blocks from the quay's: it comes over, its reading rising, and locks;
    /// another level's steps leave the pair alone; a retracted end undocks it.
    #[test]
    fn a_raft_docks_with_its_reading_rising_to_full_and_undocks_when_one_end_retracts() {
        const LEVEL: &str = "test:harbour";
        let (quay, raft) = (0xD0C1, 0xD0C2);
        let mut world = SableWorld::new(StepConfig {
            dt: ship_rules::TICK,
            max_substeps: 1,
            gravity: DVec3::new(0.0, -ship_rules::GRAVITY, 0.0),
        });
        world.add_static_blocks((-6..8).flat_map(|x| (-4..5).map(move |z| IVec3::new(x, 63, z))));
        let mut blocks = vec![MovedBlock { local: [0; 3], state: State::new(DOCKING).with("facing", "east"), data: None }];
        for z in -1..=1 {
            blocks.push(MovedBlock { local: [-1, 0, z], state: State::new("minecraft:oak_planks"), data: None });
        }
        let moving = Moving { blocks, ..Moving::default() };
        let pose = (DVec3::new(0.0, 64.0, 0.0), DQuat::IDENTITY);
        let ship = split_off(&mut world, LEVEL, moving, pose, DVec3::ZERO, DVec3::ZERO).expect("a raft");
        let ships = HashMap::from([(7, ship)]);
        let mut tick = |now: i64, raft_power: i32| {
            {
                let mut pulls = lock(&PULLS);
                for (id, pos, at, facing, power) in [
                    (quay, QUAY, Parent::World(QUAY), Dir::West, 15),
                    (raft, PLOT, Parent::Ship(7, [0; 3]), Dir::East, raft_power),
                ] {
                    pulls.connectors.insert(id, Puller { power, ..extended(LEVEL, pos, at, facing, now) });
                }
            }
            step(&mut world, &ships, LEVEL, now);
            world.advance(ship_rules::TICK);
            lock(&PULLS).connectors[&quay].progress.0
        };
        let first = tick(0, 15);
        assert!((1..passing::LOCKED).contains(&first), "{first}");
        assert_eq!(link(LEVEL, QUAY, 0), None);
        let mut now = 0;
        let mut best = first;
        while best < passing::LOCKED {
            now += 1;
            assert!(now < 200, "it never docked: {best}");
            best = tick(now, 15);
        }
        let docked = link(LEVEL, QUAY, now).expect("a link");
        assert_eq!((docked.partner, docked.partner_facing), (PLOT, Dir::East));
        // Another level's step.
        let mut elsewhere = SableWorld::new(StepConfig { dt: ship_rules::TICK, max_substeps: 1, gravity: DVec3::ZERO });
        step(&mut elsewhere, &HashMap::new(), "test:elsewhere", now);
        assert!(link(LEVEL, QUAY, now).is_some());
        assert_eq!(tick(now + 1, 15), passing::LOCKED);
        assert_eq!(tick(now + 2, 0), 0);
        assert_eq!(link(LEVEL, QUAY, now + 2), None);
    }
}
