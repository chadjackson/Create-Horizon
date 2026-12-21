//! Offroad's wheels on a ship: each Wheel Mount with a tire, in the ship's plot, is a raycast wheel pushing the ship's
//! body (`machines/wheel_mount.rs` is the block; `rules::offroad` the rules). The suspension, the tyre and the brake are
//! the Cogtopia port's measured `offroad-core` (vendored): its spring `400 · ScrollValue` N per block with a damper of
//! `0.0265 · k`, cast down the ship's own down axis against the world, and its viscous tyre (0.880 per second along the
//! tire, 7.624 across). Each wheel is stepped as a one-wheel vehicle in its own frame (the tire rolls across its
//! mount's facing, so wheels of one ship can roll different ways), carrying an even share of the ship's weight.
//!
//! Where it differs from `offroad-core` alone:
//! - **Drive** comes from Create's rotation, not an engine: a mount turning at some RPM pulls its tire's contact to
//!   the rim's speed (`rules::offroad::drive_force`); a still one rolls freely.
//! - **Steering** is the mount's own (`docs`: redstone from a side turns it toward that side), through
//!   `offroad-core`'s steering angle (0.6 rad at full lock, less at speed).
//! - **Brakes**: redstone on the mount's top is `offroad-core`'s service brake at full (`docs`: "Brakes the attached
//!   wheel"), applied here so it stops the wheel without shaking (`rules::offroad::brake_force`).
//! - **One physics step a tick**: the measured springs are solved implicitly together with the ship's body
//!   (`rules::offroad::suspension`), and the tyre's drags kept to what one step can take (`stable_drag`).
//!
//! The level tick reads the mounts in [`read`] (the plot step, with the game) and pushes in [`apply`] (with the
//! physics world): the reading waits between them in a table of its own, held only to put it in and take it out.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use cogtopia_physics_api::{
    BodyDesc, BodyId, BodySnapshot, BodyState, CollisionGroups, ForceSink, PhysicsError, PhysicsWorld, RayFilter, RayHit,
    StepConfig, WorldSnapshot,
};
use create_kinetics::rules::airship as ship_rules;
use create_kinetics::rules::airship_plot as plots;
use create_kinetics::rules::offroad as rules;
use create_kinetics::{Dir, Pos};
use glam::{DMat3, DQuat, DVec3};
use offroad_core::{DriveInput, EngineSpec, LATERAL_DRAG_PER_S, ROLLING_DRAG_PER_S, Tyre, TyreModel, Vehicle, Wheel};
use sable_core::SableWorld;

use crate::compat::Host;
use crate::machines::contraption::Moving;
use crate::machines::wheel_mount;

/// One wheel as its plot says it is this tick.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// The mount's cell, local to the ship.
    pub local: Pos,
    pub facing: Dir,
    pub tyre: Tyre,
    /// The mount's speed, RPM.
    pub rpm: f64,
    /// Redstone on its top.
    pub brake: bool,
    /// `-1..=1`, from the redstone on its sides (`rules::offroad::steer`).
    pub steer: f64,
    /// Its Suspension Strength.
    pub suspension: i32,
}

/// The readings of each live plot (dimension, plot origin), from the plot step to the push of the same tick.
static READINGS: LazyLock<Mutex<HashMap<(String, Pos), Vec<Reading>>>> = LazyLock::new(Mutex::default);

fn readings() -> MutexGuard<'static, HashMap<(String, Pos), Vec<Reading>>> {
    READINGS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The tyre of a tire item.
pub fn tyre(item: &str) -> Option<Tyre> {
    Some(match item {
        rules::SMALL_TIRE => Tyre::Small,
        rules::TIRE => Tyre::Standard,
        rules::LARGE_TIRE => Tyre::Large,
        rules::MONSTROUS_TIRE => Tyre::Monstrous,
        _ => return None,
    })
}

/// How strongly the block on the `side` of `pos` powers it (`SignalGetter.getSignal(pos.relative(side), side)`).
fn signal_from(host: &dyn Host, level: crate::compat::LevelRef, pos: Pos, side: Dir) -> i32 {
    let n = side.normal();
    let from = [pos[0] + n[0], pos[1] + n[1], pos[2] + n[2]];
    level.signal(host.new_host(), from, crate::util::direction(side)).unwrap_or(0)
}

/// Reads the wheels of a live ship from its plot at `origin`: its mounts with a tire, their speed and their redstone.
pub fn read(host: &dyn Host, dimension: &str, origin: Pos, moving: &Moving) {
    let mut found = Vec::new();
    let level = host.level(dimension);
    for block in moving.blocks.iter().filter(|b| b.state.name == rules::WHEEL_MOUNT) {
        let w = plots::to_plot(origin, block.local);
        let Some(entity) = host.mod_block_entity(w) else { continue };
        let Some(tyre) = wheel_mount::tire_of(&entity.nbt).as_deref().and_then(tyre) else { continue };
        let facing = rules::mount_facing(block.state.get("facing"));
        let (brake, steer) = match level {
            Some(level) => {
                let [ahead, behind] = rules::steering_sides(facing);
                (
                    signal_from(host, level, w, Dir::Up) > 0,
                    rules::steer(facing, signal_from(host, level, w, ahead), signal_from(host, level, w, behind)),
                )
            }
            None => (false, 0.0),
        };
        found.push(Reading {
            local: block.local,
            facing,
            tyre,
            rpm: f64::from(crate::kinetic::speed(&entity)).clamp(-256.0, 256.0),
            brake,
            steer,
            suspension: wheel_mount::suspension_of(&entity.nbt),
        });
    }
    let key = (dimension.to_owned(), origin);
    let mut table = readings();
    if found.is_empty() {
        table.remove(&key);
    } else {
        table.insert(key, found);
    }
}

/// The readings [`read`] left for a plot, left in place: for the client's drawing of the tires (`draw.rs`).
pub fn peek(dimension: &str, origin: Pos) -> Vec<Reading> {
    let table = readings();
    if table.is_empty() {
        return Vec::new();
    }
    table.get(&(dimension.to_owned(), origin)).cloned().unwrap_or_default()
}

/// The code of a tyre in a ship's parts message (`rules::airship_draw::tire_code` of its item).
pub fn tyre_code(tyre: Tyre) -> u8 {
    let item = match tyre {
        Tyre::Small => rules::SMALL_TIRE,
        Tyre::Standard => rules::TIRE,
        Tyre::Large => rules::LARGE_TIRE,
        Tyre::Monstrous => rules::MONSTROUS_TIRE,
    };
    create_kinetics::rules::airship_draw::tire_code(item)
}

/// The readings [`read`] left for a plot, taken (they are good for one tick).
fn take(dimension: &str, origin: Pos) -> Vec<Reading> {
    let mut table = readings();
    if table.is_empty() {
        return Vec::new();
    }
    table.remove(&(dimension.to_owned(), origin)).unwrap_or_default()
}

/// The wheels of the live ship whose plot is at `origin` push its `body`, at `position` turned by `rotation`. True
/// when they pushed (the body is then woken).
pub fn apply(world: &mut SableWorld, body: BodyId, dimension: &str, origin: Option<Pos>, position: DVec3, rotation: DQuat) -> bool {
    let Some(origin) = origin else { return false };
    let wheels = take(dimension, origin);
    if wheels.is_empty() {
        return false;
    }
    push(world, body, &wheels, position, rotation)
}

/// One wheel ready to step: its spec, frame and ray.
struct Prepared<'a> {
    reading: &'a Reading,
    spec: Wheel,
    frame: DQuat,
    from: DVec3,
    hit: RayHit,
}

/// A body's inertia about its centre of mass, body-local.
fn inertia_about_com(world: &SableWorld, body: BodyId) -> Option<DMat3> {
    let props = world.body_mass_properties(body)?;
    let c = props.centre_of_mass;
    let shift = props.mass * (DMat3::IDENTITY * c.length_squared() - DMat3::from_cols(c * c.x, c * c.y, c * c.z));
    let about_com = props.inertia - shift;
    about_com.is_finite().then_some(about_com)
}

/// The mass a push along `direction` at `arm` from the centre of mass meets on the body:
/// `1 / (1/m + (r × d)·I⁻¹(r × d))`, with `inverse` the inverse inertia in world axes.
fn effective_mass(mass: f64, inverse: Option<DMat3>, arm: DVec3, direction: DVec3) -> f64 {
    let Some(inv) = inverse else { return mass };
    let w = arm.cross(direction);
    let inverse_mass = 1.0 / mass + w.dot(inv * w);
    if inverse_mass.is_finite() && inverse_mass > 0.0 { 1.0 / inverse_mass } else { mass }
}

fn array(m: DMat3) -> [[f64; 3]; 3] {
    // Rows of `m`.
    let t = m.transpose();
    [t.x_axis.to_array(), t.y_axis.to_array(), t.z_axis.to_array()]
}

fn push(world: &mut SableWorld, body: BodyId, wheels: &[Reading], position: DVec3, rotation: DQuat) -> bool {
    let Some(state) = world.state(body) else { return false };
    if !(state.mass.is_finite() && state.mass > 0.0) {
        return false;
    }
    let com = world.centre_of_mass(body).unwrap_or(state.translation);
    let up = (rotation * DVec3::Y).normalize_or(DVec3::Y);
    // Every wheel's ray first: the ship's weight is shared by the wheels on the ground.
    let mut ready = Vec::new();
    for reading in wheels {
        let spec = Wheel::from_scroll_value(DVec3::ZERO, reading.suspension, reading.tyre);
        let [f, u, r] = rules::wheel_frame(reading.facing);
        let frame = DQuat::from_mat3(&DMat3::from_cols(DVec3::from_array(f), DVec3::from_array(u), DVec3::from_array(r)));
        let from = position + rotation * DVec3::from_array(rules::axle(reading.local, reading.facing));
        let reach = spec.radius + spec.suspension_rest;
        if let Some(hit) = world.raycast_world(from, -up, reach, RayFilter::excluding(body))
            && hit.distance.is_finite()
            && hit.point.is_finite()
        {
            ready.push(Prepared { reading, spec, frame, from, hit });
        }
    }
    if ready.is_empty() {
        return false;
    }
    let n = ready.len() as f64;
    let share = state.mass / n;
    let dt = ship_rules::TICK;
    let turn = DMat3::from_quat(rotation);
    let inertia = inertia_about_com(world, body).map(|i| turn * i * turn.transpose());
    let inverse = inertia.filter(|i| i.determinant().abs() > 1e-12).map(|i| i.inverse());
    // The springs: `offroad-core`'s measured law, solved with the body (`rules::offroad::suspension`).
    let struts: Vec<rules::Strut> = ready
        .iter()
        .map(|p| rules::Strut {
            normal: p.hit.normal.normalize_or(up).to_array(),
            arm: (p.hit.point - com).to_array(),
            stiffness: p.spec.stiffness,
            damping: p.spec.damping,
            compression: (p.spec.radius + p.spec.suspension_rest - p.hit.distance).clamp(0.0, p.spec.suspension_rest),
        })
        .collect();
    // The tyres first: `offroad-core`'s measured drag, steering and (below) brake and drive, wheel by wheel. What they
    // push is known to the springs' step below.
    let mut pushes: Vec<(DVec3, DVec3)> = Vec::new();
    for p in &ready {
        let wheel = Wheel { stiffness: 0.0, damping: 0.0, steerable: true, ..p.spec.clone() };
        let vehicle = Vehicle {
            body,
            wheels: vec![wheel],
            mass: share,
            engine: EngineSpec {
                max_torque: 0.0,
                idle_rpm: 0.0,
                max_rpm: 1.0,
                final_drive: 1.0,
                gear_ratios: vec![1.0],
                wheel_radius: p.spec.radius,
            },
            rolling_resistance: 0.0,
        };
        let velocity = state.linear_velocity + state.angular_velocity.cross(p.from - com);
        let turned = rotation * p.frame;
        // The tire's heading and its side, steered as `offroad-core` will steer it this step.
        let angle = vehicle.steer_angle(0, p.reading.steer, velocity.dot(turned * DVec3::X));
        let heading = turned * DVec3::new(angle.cos(), 0.0, angle.sin());
        let side = turned * DVec3::new(-angle.sin(), 0.0, angle.cos());
        let arm = p.hit.point - com;
        let along = effective_mass(state.mass, inverse, arm, heading) / n;
        let across = effective_mass(state.mass, inverse, arm, side) / n;
        let rolling = rules::stable_drag(ROLLING_DRAG_PER_S, share, along, dt);
        let model = TyreModel::Viscous {
            rolling_lambda: rolling,
            lateral_lambda: rules::stable_drag(LATERAL_DRAG_PER_S, share, across, dt),
        };
        // The brake is applied below (`rules::offroad::brake_force`), not by `offroad-core`.
        let input = DriveInput { steer: p.reading.steer, ..DriveInput::default() };
        let telemetry = {
            let mut view = WheelView {
                world: &mut *world,
                body,
                state: BodyState { translation: p.from, rotation: turned, linear_velocity: velocity, ..state },
            };
            vehicle.step_with_tyre_model(&input, &mut view, dt, &model)
        };
        let Some(contact) = telemetry.wheel_contacts.first().filter(|c| c.contact) else { continue };
        pushes.push((contact.friction_force, p.hit.point));
        let v_long = velocity.dot(heading);
        // Create's rotation turns the tire: it pulls the contact to the rim's speed.
        let rim = rules::rim_speed(p.reading.rpm, p.spec.radius);
        if rim != 0.0 {
            let grip = (rules::stable_drag(ROLLING_DRAG_PER_S + rules::DRIVE_GRIP_PER_S, share, along, dt) - rolling).max(0.0);
            let force = rules::drive_force(rim, v_long, share, rolling, grip, share * ship_rules::GRAVITY);
            world.apply_force_at(body, heading * force, p.hit.point);
            pushes.push((heading * force, p.hit.point));
        }
        if p.reading.brake {
            let force = rules::brake_force(v_long, share, along, dt, ship_rules::GRAVITY);
            world.apply_force_at(body, heading * force, p.hit.point);
            pushes.push((heading * force, p.hit.point));
        }
    }
    // The springs, stepped with the body under its weight and the tyres' pushes.
    let weight = DVec3::new(0.0, -state.mass * ship_rules::GRAVITY, 0.0);
    let springs = match inertia {
        Some(i) => rules::suspension(
            state.mass,
            array(i),
            state.linear_velocity.to_array(),
            state.angular_velocity.to_array(),
            (weight + pushes.iter().map(|(f, _)| *f).sum::<DVec3>()).to_array(),
            pushes.iter().map(|(f, at)| (*at - com).cross(*f)).sum::<DVec3>().to_array(),
            &struts,
            dt,
        ),
        None => vec![0.0; struts.len()],
    };
    for ((p, strut), force) in ready.iter().zip(&struts).zip(&springs) {
        if *force > 0.0 {
            world.apply_force_at(body, DVec3::from_array(strut.normal) * *force, p.hit.point);
        }
    }
    // A ship on its wheels stays awake: a ship put to sleep in the middle of a bounce would stay there.
    true
}

/// The physics world as one wheel sees it: its body stands at the wheel's ray start, turned into the wheel's frame
/// and moving as that point moves, so `offroad-core`'s one-wheel vehicle reads its suspension and tyre there. Forces
/// and rays go to the real world, at the real points.
struct WheelView<'a> {
    world: &'a mut SableWorld,
    body: BodyId,
    state: BodyState,
}

impl ForceSink for WheelView<'_> {
    fn state(&self, body: BodyId) -> Option<BodyState> {
        if body == self.body { Some(self.state) } else { self.world.state(body) }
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

impl PhysicsWorld for WheelView<'_> {
    fn step(&mut self, config: &StepConfig) {
        PhysicsWorld::step(self.world, config);
    }
    fn spawn(&mut self, desc: BodyDesc) -> Result<BodyId, PhysicsError> {
        PhysicsWorld::spawn(self.world, desc)
    }
    fn despawn(&mut self, body: BodyId) -> Option<BodySnapshot> {
        PhysicsWorld::despawn(self.world, body)
    }
    fn raycast(&self, origin: DVec3, direction: DVec3, max_distance: f64, filter: RayFilter) -> Option<RayHit> {
        self.world.raycast_world(origin, direction, max_distance, filter)
    }
    fn body_ids(&self) -> Vec<BodyId> {
        PhysicsWorld::body_ids(self.world)
    }
    fn snapshot(&self) -> WorldSnapshot {
        PhysicsWorld::snapshot(self.world)
    }
    fn restore(&mut self, snapshot: &WorldSnapshot) -> Result<(), PhysicsError> {
        PhysicsWorld::restore(self.world, snapshot)
    }
    fn set_collision_groups(&mut self, body: BodyId, groups: CollisionGroups) -> bool {
        PhysicsWorld::set_collision_groups(self.world, body, groups)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cogtopia_physics_api::BlockCollider;
    use glam::IVec3;

    fn world() -> SableWorld {
        SableWorld::new(StepConfig { dt: ship_rules::TICK, max_substeps: 1, gravity: DVec3::new(0.0, -ship_rules::GRAVITY, 0.0) })
    }

    /// The lab's car: a 3 × 1 × 3 stone floor with four mounts on its east and west sides (tires outside), at `y`
    /// over a stone ground at 0 (its top at 1).
    fn car(world: &mut SableWorld, y: f64) -> (BodyId, Vec<Reading>) {
        let mut desc = BodyDesc::from_blocks(None, DVec3::new(0.0, y, 0.0), DQuat::IDENTITY, IVec3::ZERO, std::iter::empty());
        let mut cells: Vec<(IVec3, f64)> = Vec::new();
        for x in 0..3 {
            for z in 0..3 {
                cells.push((IVec3::new(x, 0, z), 2.0));
            }
        }
        let mounts = [([-1, 0, 0], Dir::West), ([3, 0, 0], Dir::East), ([-1, 0, 2], Dir::West), ([3, 0, 2], Dir::East)];
        for (m, _) in &mounts {
            cells.push((IVec3::from_array(*m), rules::MOUNT_MASS));
        }
        for (cell, mass) in cells {
            desc.blocks.push(BlockCollider {
                block: cell,
                min: cell.as_dvec3(),
                max: cell.as_dvec3() + DVec3::ONE,
                friction: 0.6,
                restitution: 0.0,
                density: mass,
            });
        }
        desc.linear_damping = ship_rules::DAMPING_PER_S;
        desc.angular_damping = ship_rules::DAMPING_PER_S;
        desc.gravity_scale = 1.0;
        let body = world.spawn_body(desc).expect("a body");
        let mut ground = Vec::new();
        for x in -6..10 {
            for z in -6..40 {
                ground.push(IVec3::new(x, 0, z));
            }
        }
        world.add_static_blocks(ground);
        let readings = mounts
            .iter()
            .map(|(m, f)| Reading { local: *m, facing: *f, tyre: Tyre::Standard, rpm: 0.0, brake: false, steer: 0.0, suspension: 10 })
            .collect();
        (body, readings)
    }

    fn run(world: &mut SableWorld, body: BodyId, wheels: &[Reading], ticks: usize) -> (DVec3, DQuat) {
        for _ in 0..ticks {
            let (p, q) = world.body_world_transform(body).unwrap();
            if push(world, body, wheels, p, q) {
                world.wake_body(body, false);
            }
            world.advance(ship_rules::TICK);
        }
        world.body_world_transform(body).unwrap()
    }

    #[test]
    fn a_car_rests_on_its_wheels_at_the_measured_height() {
        let mut w = world();
        let (body, wheels) = car(&mut w, 2.0);
        let (p, q) = run(&mut w, body, &wheels, 200);
        // The ground's top is at 1; the mounts' centres (local y 0.5) ride 1.4662 over it, less the sag under load.
        let centre = p.y + 0.5;
        assert!(centre > 1.0 + 1.38 && centre < 1.0 + 1.47, "mounts' centre at {centre}");
        assert!(q.angle_between(DQuat::IDENTITY) < 0.02, "tilted {q:?}");
        let v = w.state(body).unwrap().linear_velocity;
        assert!(v.length() < 0.05, "still moving {v}");
        // Without tires it sits on its blocks.
        let mut w2 = world();
        let (body2, _) = car(&mut w2, 2.0);
        let (p2, _) = run(&mut w2, body2, &[], 100);
        assert!((p2.y - 1.0).abs() < 0.1, "{}", p2.y);
    }

    #[test]
    fn a_driven_car_rolls_the_way_its_wheels_turn_and_an_undriven_one_stays() {
        let mut w = world();
        let (body, mut wheels) = car(&mut w, 2.0);
        let (start, _) = run(&mut w, body, &wheels, 100);
        let (still, _) = run(&mut w, body, &wheels, 60);
        assert!((still - start).length() < 0.05, "an undriven car crept {:?}", still - start);
        // 32 RPM about +x on every mount (one shaft through each axle): the tires roll it toward +z.
        for r in &mut wheels {
            r.rpm = 32.0;
        }
        let (moved, q) = run(&mut w, body, &wheels, 100);
        let d = moved - still;
        let rim = rules::rim_speed(32.0, 1.0);
        assert!(d.z > 0.5 * rim * 5.0 * 0.5, "rolled {d:?} (rim {rim} blocks/s)");
        assert!(d.x.abs() < 0.2 * d.z, "drifted sideways {d:?}");
        assert!(q.angle_between(DQuat::IDENTITY) < 0.1, "{q:?}");
        let v = w.state(body).unwrap().linear_velocity;
        assert!((v.z - rim).abs() < 0.25 * rim, "speed {v} against the rim's {rim}");
        // The other way round, the other way.
        for r in &mut wheels {
            r.rpm = -32.0;
        }
        let (back, _) = run(&mut w, body, &wheels, 120);
        assert!(w.state(body).unwrap().linear_velocity.z < 0.0 && back.z < moved.z + rim * 6.0, "{back:?}");
    }

    #[test]
    fn brakes_stop_it_and_a_side_signal_turns_it() {
        let mut w = world();
        let (body, mut wheels) = car(&mut w, 2.0);
        run(&mut w, body, &wheels, 100);
        for r in &mut wheels {
            r.rpm = 32.0;
        }
        run(&mut w, body, &wheels, 80);
        // Steered: the front pair (the +z end) swung the same way round, the west tire toward the front and the east
        // one toward the back, yaws the car.
        for r in wheels.iter_mut().filter(|r| r.local[2] == 2) {
            r.steer = if r.facing == Dir::West { rules::steer(r.facing, 15, 0) } else { rules::steer(r.facing, 0, 15) };
        }
        let (_, q) = run(&mut w, body, &wheels, 60);
        assert!(q.angle_between(DQuat::IDENTITY) > 0.1, "didn't turn: {q:?}");
        // Unpowered and braked, it stops.
        for r in &mut wheels {
            r.rpm = 0.0;
            r.steer = 0.0;
            r.brake = true;
        }
        run(&mut w, body, &wheels, 60);
        assert!(w.state(body).unwrap().linear_velocity.length() < 0.3, "{}", w.state(body).unwrap().linear_velocity);
    }

    #[test]
    fn tires_are_the_four_items() {
        assert_eq!(tyre("offroad:tire"), Some(Tyre::Standard));
        assert_eq!(tyre("offroad:monstrous_tire"), Some(Tyre::Monstrous));
        assert_eq!(tyre("minecraft:stone"), None);
        assert!(rules::TIRES.iter().all(|t| tyre(t).is_some()));
    }
}
