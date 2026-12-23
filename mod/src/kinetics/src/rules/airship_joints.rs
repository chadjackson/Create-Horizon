//! Simulated's joints between ships (Create Simulated 1.3.3): the Swivel Bearing, which hinges a second ship to the
//! first, and Merging Glue (a slime ball), which makes two ships one. The rules, with no game types; the glue is
//! `machines/airship/joints.rs`, the solver the Cogtopia port's `simulated-core` (vendored, `mod/src/vendor/`).
//!
//! Where each rule comes from (`docs`, `data`, `measured`, `assumed`, as `rules::airship` says):
//! - the Swivel Bearing "attaches to the block in front"; "Super Glue or Honey Glue select a group of blocks"; "when
//!   powered via the cog, it will assemble into a Simulated Contraption"; "with Redstone Power the Swivel Bearing
//!   unlocks, spinning freely", by default (`Unpowered -> Locked`) (`docs`, its ponders and value panel's texts);
//! - its link block drops the bearing, and an assembled bearing weighs 0.75 where a bare one weighs 1 (`data`): the
//!   bearing's turning top, the link block, goes with the new ship;
//! - its hold on the second ship is the servo the Cogtopia lab measured: stiffness 1600 s⁻², damping 40 s⁻¹;
//! - Merging Glue is any `#c:slime_balls` (`data`, `simulated:merging_glue` item tag): "A Slime Ball can be used to
//!   merge any two Simulated Contraptions"; it refuses two upward or two downward faces, a horizontal face with a
//!   vertical one, the same block, the same ship, a block in the way and a face without support (`docs`, its lines).

use crate::rules::contraption::rotate_pos;
use crate::rules::super_glue::GlueBox;
use crate::{Axis, Dir, Pos};

pub const SWIVEL: &str = "simulated:swivel_bearing";
pub const LINK: &str = "simulated:swivel_bearing_link_block";
pub const MERGING_GLUE: &str = "simulated:merging_glue";
/// `data`: the `simulated:merging_glue` item tag is `#c:slime_balls`; vanilla's slime ball is the one this port knows.
pub const SLIME_BALL: &str = "minecraft:slime_ball";

/// `measured` (Cogtopia lab, CT 154): the swivel servo's stiffness, angular acceleration per radian (s⁻²).
pub const SWIVEL_STIFFNESS: f64 = 1600.0;
/// `measured`: the swivel servo's damping (s⁻¹).
pub const SWIVEL_DAMPING: f64 = 40.0;
/// `config`: `kinetics.stressValues.v2.impact.swivel_bearing`.
pub const SWIVEL_IMPACT: f32 = 4.0;
/// `config`: `blocks.max_swivel_bearing_speed`, RPM: faster, the bearing says "Too Fast" and stops turning its ship.
pub const SWIVEL_MAX_RPM: f64 = 96.0;
/// `assumed`: the most blocks a Swivel Bearing takes into its ship.
pub const SWIVEL_MAX_BLOCKS: usize = 2048;
/// `assumed`: ticks a bearing waits for its ship (not yet read back after a restart) before it lets it go.
pub const SWIVEL_PATIENCE: i64 = 200;
/// `config`: `assembly.mergingGlueRange`: how far apart the two glued faces may be, in blocks.
pub const MERGE_RANGE: f64 = 4.0;
/// `assumed`: ticks a first Merging Glue click waits for its second.
pub const MERGE_PATIENCE: i64 = 600;

/// Create's `convertToAngular`: the degrees a bearing turns in a tick at `rpm`.
pub fn degrees_per_tick(rpm: f64) -> f64 {
    rpm * 360.0 / 60.0 / 20.0
}

/// The bearing's angle after a tick at `rpm`, in degrees (kept unwrapped: the servo follows the long way round).
pub fn swivel_advance(angle: f64, rpm: f64) -> f64 {
    if !(rpm.abs() <= swivel_max_rpm()) {
        return angle;
    }
    let next = angle + degrees_per_tick(rpm);
    if next.is_finite() { next } else { angle }
}

/// `config`: `blocks.max_swivel_bearing_speed` in force ([`SWIVEL_MAX_RPM`] by default).
pub fn swivel_max_rpm() -> f64 {
    super::airship_config::current().max_swivel_bearing_speed
}

/// `config`: `assembly.mergingGlueRange` in force ([`MERGE_RANGE`] by default).
pub fn merge_range() -> f64 {
    super::airship_config::current().merging_glue_range
}

/// `docs`: by default (`Unpowered -> Locked`) a bearing holds its ship's angle unless powered.
pub fn swivel_locked(powered: bool) -> bool {
    !powered
}

/// The face of the swivel bearing's cog shaft: out of its back, as a Mechanical Bearing's. `assumed`: the cog (that
/// the ponder drives it by) turns with it on the same axis.
pub fn swivel_shaft(facing: Dir) -> Dir {
    facing.opposite()
}

fn inside(b: &GlueBox, p: Pos) -> bool {
    (0..3).all(|i| p[i] >= b.min[i] && p[i] <= b.max[i])
}

fn overlap(a: &GlueBox, b: &GlueBox) -> bool {
    (0..3).all(|i| a.min[i] <= b.max[i] && b.min[i] <= a.max[i])
}

fn volume(b: &GlueBox) -> i64 {
    (0..3).map(|k| i64::from(b.max[k] - b.min[k] + 1)).product()
}

/// The cells a Swivel Bearing at `bearing` facing `facing` takes: the block in front, and the cells of the glue boxes
/// that hold it, grown through boxes that overlap them (`assumed`: boxes holding the bearing itself stay with its
/// ship, so the glue of the ship it stands on isn't taken). Never the bearing's own cell; sorted.
pub fn swivel_cells(bearing: Pos, facing: Dir, boxes: &[GlueBox]) -> Vec<Pos> {
    let n = facing.normal();
    let front = [bearing[0] + n[0], bearing[1] + n[1], bearing[2] + n[2]];
    let usable: Vec<&GlueBox> = boxes.iter().filter(|b| !inside(b, bearing) && volume(b) <= 64 * 64 * 64).collect();
    let mut chosen: Vec<usize> = usable.iter().enumerate().filter(|(_, b)| inside(b, front)).map(|(i, _)| i).collect();
    let mut grew = true;
    while grew {
        grew = false;
        for (i, b) in usable.iter().enumerate() {
            if !chosen.contains(&i) && chosen.iter().any(|&j| overlap(b, usable[j])) {
                chosen.push(i);
                grew = true;
            }
        }
    }
    let mut cells = std::collections::BTreeSet::from([front]);
    for &i in &chosen {
        let b = usable[i];
        for x in b.min[0]..=b.max[0] {
            for y in b.min[1]..=b.max[1] {
                for z in b.min[2]..=b.max[2] {
                    cells.insert([x, y, z]);
                }
            }
        }
    }
    cells.remove(&bearing);
    cells.into_iter().collect()
}

/// Why a Merging Glue click is refused (`docs`: `simulated.merging_glue.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeRefusal {
    NotShips,
    SameShip,
    SameBlock,
    UpUp,
    DownDown,
    HorizontalVertical,
    OutOfRange,
    BlockExists,
    NoSupport,
    TooLarge,
}

impl MergeRefusal {
    pub fn key(self) -> &'static str {
        match self {
            MergeRefusal::NotShips => "simulated.merging_glue.only_between_sub_levels",
            MergeRefusal::SameShip => "simulated.merging_glue.same_sub_level",
            MergeRefusal::SameBlock => "simulated.merging_glue.same_block",
            MergeRefusal::UpUp => "simulated.merging_glue.invalid_directions.up_up",
            MergeRefusal::DownDown => "simulated.merging_glue.invalid_directions.down_down",
            MergeRefusal::HorizontalVertical => "simulated.merging_glue.invalid_directions.horizontal_vertical",
            MergeRefusal::OutOfRange => "simulated.merging_glue.out_of_range",
            MergeRefusal::BlockExists => "simulated.merging_glue.block_exists",
            MergeRefusal::NoSupport => "simulated.merging_glue.not_enough_support",
            MergeRefusal::TooLarge => "simulated.gui.assembly.exception.too_large",
        }
    }

    pub fn english(self) -> &'static str {
        match self {
            MergeRefusal::NotShips => "Can only glue between Simulated Contraptions!",
            MergeRefusal::SameShip => "Cannot glue on the same Simulated Contraption!",
            MergeRefusal::SameBlock => "Same block position!",
            MergeRefusal::UpUp => "Cannot glue two upwards faces together!",
            MergeRefusal::DownDown => "Cannot glue two downwards faces together!",
            MergeRefusal::HorizontalVertical => "Cannot glue horizontal and vertical faces together!",
            MergeRefusal::OutOfRange => "Out of range!",
            MergeRefusal::BlockExists => "A block exists here!",
            MergeRefusal::NoSupport => "This face does not have enough support!",
            MergeRefusal::TooLarge => "Too many blocks to assemble",
        }
    }
}

/// Whether two faces, as they point in the world now, may be glued: an upward one to a downward one, or two
/// horizontal ones (`docs`). `a` and `b` are the faces' world directions rounded to the nearest axis.
pub fn merge_faces(a: Dir, b: Dir) -> Result<(), MergeRefusal> {
    match (a, b) {
        (Dir::Up, Dir::Up) => Err(MergeRefusal::UpUp),
        (Dir::Down, Dir::Down) => Err(MergeRefusal::DownDown),
        (Dir::Up, Dir::Down) | (Dir::Down, Dir::Up) => Ok(()),
        (x, y) if (x.axis() == Axis::Y) != (y.axis() == Axis::Y) => Err(MergeRefusal::HorizontalVertical),
        _ => Ok(()),
    }
}

/// The nearest axis direction to a world vector.
pub fn nearest_dir(v: [f64; 3]) -> Dir {
    let mut best = Dir::Up;
    let mut score = f64::MIN;
    for d in Dir::ALL {
        let n = d.normal();
        let s = v[0] * f64::from(n[0]) + v[1] * f64::from(n[1]) + v[2] * f64::from(n[2]);
        if s > score {
            score = s;
            best = d;
        }
    }
    best
}

/// The quarter turns about the vertical (right-handed, as [`rotate_pos`]) that take ship B's frame onto ship A's when
/// B's face `face_b` (in B's frame) is glued to A's face `face_a` (in A's frame). `yaw` is B's turn about the vertical
/// relative to A, in radians: two horizontal faces must end up facing each other, which fixes the turn; an upward face
/// on a downward one leaves B at the quarter turn nearest its own. `None` when the faces can't meet by a turn about
/// the vertical.
pub fn merge_quarters(face_a: Dir, face_b: Dir, yaw: f64) -> Option<i32> {
    let target = face_a.opposite().normal();
    if face_a.axis() == Axis::Y {
        if face_b.normal() != target {
            return None;
        }
        let q = (yaw / std::f64::consts::FRAC_PI_2).round() as i64;
        return Some(q.rem_euclid(4) as i32);
    }
    (0..4).find(|&k| rotate_pos(face_b.normal(), Axis::Y, k) == target)
}

/// Where ship B's cells go in ship A's frame: `turned(cell) + offset`, so that B's glued block `cell_b` sits against
/// A's glued block `cell_a` across A's face `face_a`.
pub fn merge_offset(cell_a: Pos, face_a: Dir, cell_b: Pos, quarters: i32) -> Pos {
    let n = face_a.normal();
    let turned = rotate_pos(cell_b, Axis::Y, quarters);
    [cell_a[0] + n[0] - turned[0], cell_a[1] + n[1] - turned[1], cell_a[2] + n[2] - turned[2]]
}

/// B's cell `cell` in A's frame.
pub fn merged_cell(cell: Pos, quarters: i32, offset: Pos) -> Pos {
    let t = rotate_pos(cell, Axis::Y, quarters);
    [t[0] + offset[0], t[1] + offset[1], t[2] + offset[2]]
}

/// The first of B's cells that would land on one of A's (`A block exists here!`), if any.
pub fn merge_clash(a: &std::collections::HashSet<Pos>, b: &[Pos], quarters: i32, offset: Pos) -> Option<Pos> {
    b.iter().map(|c| merged_cell(*c, quarters, offset)).find(|c| a.contains(c))
}

/// A ship's turn about the vertical (radians, right-handed about +Y) from its rotation quaternion `[x, y, z, w]`:
/// where its own +X points, seen from above.
pub fn yaw_of(q: [f64; 4]) -> f64 {
    let [x, y, z, w] = q;
    // The rotated unit X: (1 - 2(y² + z²), 2(xy + wz), 2(xz - wy)).
    let vx = 1.0 - 2.0 * (y * y + z * z);
    let vz = 2.0 * (x * z - w * y);
    (-vz).atan2(vx)
}

// --- the Spring (`simulated:spring`, block and item) ----------------------------------------------------------------

pub const SPRING: &str = "simulated:spring";
/// `data`: the spring's sizes (its `size` state); `docs`: a wrench "adjusts the strength of the spring".
pub const SPRING_SIZES: [&str; 3] = ["small", "medium", "large"];
/// `assumed`: the shortest and longest rest lengths, in blocks.
pub const SPRING_MIN: f64 = 1.0;
pub const SPRING_MAX: f64 = 16.0;
/// `assumed`: how far a click with a spring lengthens or (sneaking) shortens it, in blocks.
pub const SPRING_STEP: f64 = 0.5;
/// `assumed`: how far apart two spring ends may be clicked, in blocks.
pub const SPRING_RANGE: f64 = 24.0;
/// `assumed`: ticks an end waits for its partner before it breaks off.
pub const SPRING_PATIENCE: i64 = 100;

/// `assumed`: a size's stiffness, newtons (mass units times blocks/s²) per block of stretch.
pub fn spring_stiffness(size: &str) -> f64 {
    match size {
        "large" => 640.0,
        "medium" => 160.0,
        _ => 40.0,
    }
}

/// The size a wrench gives a spring of `size`: the next one round.
pub fn next_size(size: &str) -> &'static str {
    let i = SPRING_SIZES.iter().position(|s| *s == size).unwrap_or(0);
    SPRING_SIZES[(i + 1) % SPRING_SIZES.len()]
}

/// Why a spring can't be made between two ends `distance` blocks apart (`docs`: `simulated.spring.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpringRefusal {
    SameBlock,
    OutOfRange,
    TooCompressed,
    TooStretched,
    BlockExists,
    NoSupport,
}

impl SpringRefusal {
    pub fn key(self) -> &'static str {
        match self {
            SpringRefusal::SameBlock => "simulated.spring.same_block",
            SpringRefusal::OutOfRange => "simulated.spring.out_of_range",
            SpringRefusal::TooCompressed => "simulated.spring.too_compressed",
            SpringRefusal::TooStretched => "simulated.spring.too_stretched",
            SpringRefusal::BlockExists => "simulated.spring.block_exists",
            SpringRefusal::NoSupport => "simulated.spring.not_enough_support",
        }
    }

    pub fn english(self) -> &'static str {
        match self {
            SpringRefusal::SameBlock => "Same block position!",
            SpringRefusal::OutOfRange => "Out of range!",
            SpringRefusal::TooCompressed => "Too compressed!",
            SpringRefusal::TooStretched => "Too stretched!",
            SpringRefusal::BlockExists => "A block exists here!",
            SpringRefusal::NoSupport => "This face does not have enough support!",
        }
    }
}

/// The rest length of a new spring whose two ends are `distance` blocks apart: that distance, if it is one a spring
/// may have.
pub fn spring_rest(distance: f64) -> Result<f64, SpringRefusal> {
    if !distance.is_finite() || distance > SPRING_RANGE {
        Err(SpringRefusal::OutOfRange)
    } else if distance < SPRING_MIN {
        Err(SpringRefusal::TooCompressed)
    } else if distance > SPRING_MAX {
        Err(SpringRefusal::TooStretched)
    } else {
        Ok(distance)
    }
}

/// A click with a spring on a spring: longer, or shorter when sneaking, within the limits. The new length and whether
/// it reached a limit.
pub fn spring_adjust(rest: f64, shorter: bool) -> (f64, bool) {
    let next = if shorter { rest - SPRING_STEP } else { rest + SPRING_STEP };
    let clamped = next.clamp(SPRING_MIN, SPRING_MAX);
    (clamped, clamped != next || clamped == SPRING_MIN || clamped == SPRING_MAX)
}

/// The pull of a spring along the line from end A to end B (positive pulls them together): Hooke's law with
/// `assumed` damping of a tenth of the stiffness, per block/s of the ends' closing speed (`closing` positive when
/// they move apart).
pub fn spring_pull(stiffness: f64, rest: f64, distance: f64, apart_speed: f64) -> f64 {
    let pull = stiffness * (distance - rest) + 0.1 * stiffness * apart_speed;
    if pull.is_finite() { pull } else { 0.0 }
}

/// [`spring_pull`] as one tick of `dt` seconds can carry it on bodies of reduced mass `mass` (the two ends' masses
/// combined as `1 / (1/m1 + 1/m2)`; one end's alone when the other is the world): an explicit force stiffer or more
/// damped than the step allows would throw the bodies about, so the stiffness is kept under `m / (4 dt²)` and the
/// damping under `m / (2 dt)` (`assumed`).
pub fn spring_pull_capped(stiffness: f64, rest: f64, distance: f64, apart_speed: f64, mass: f64, dt: f64) -> f64 {
    if !(mass.is_finite() && mass > 0.0 && dt > 0.0) {
        return 0.0;
    }
    let k = stiffness.min(mass / (4.0 * dt * dt));
    // `assumed`: damped to seven tenths of critical for the masses it joins (a tenth of the stiffness at the least),
    // so a hung raft settles instead of bobbing.
    let c = (0.1 * stiffness).max(1.4 * (k * mass).sqrt()).min(mass / (2.0 * dt));
    let pull = k * (distance - rest) + c * apart_speed;
    if pull.is_finite() { pull } else { 0.0 }
}

// --- Ropes (`simulated:rope_connector`, `simulated:rope_winch`, the `simulated:rope_coupling` item) ------------------

pub const ROPE_CONNECTOR: &str = "simulated:rope_connector";
pub const ROPE_WINCH: &str = "simulated:rope_winch";
pub const ROPE_COUPLING: &str = "simulated:rope_coupling";
/// `config`: `blocks.max_rope_range`, blocks.
pub const ROPE_RANGE: f64 = 40.0;
/// `config`: `blocks.max_rope_winch_stretch_allowed`, blocks: `assumed`, a rope stretched this far past its length snaps.
pub const ROPE_STRETCH: f64 = 25.0;
/// `config`: `kinetics.stressValues.v2.impact.rope_winch`.
pub const WINCH_IMPACT: f32 = 4.0;
/// `assumed`: the shortest rope a winch reels in to, in blocks.
pub const ROPE_MIN: f64 = 1.0;
/// `assumed`: a winch reels one block of rope per turn of its shaft; positive speed reels in.
pub fn winch_reel(length: f64, rpm: f64) -> f64 {
    let next = length - rpm / 60.0 / 20.0;
    if next.is_finite() { next.clamp(ROPE_MIN, rope_range()) } else { length }
}

/// `config`: `blocks.max_rope_range` in force ([`ROPE_RANGE`] by default), never under [`ROPE_MIN`].
pub fn rope_range() -> f64 {
    let range = super::airship_config::current().max_rope_range;
    if range.is_finite() { range.max(ROPE_MIN) } else { ROPE_RANGE }
}

/// Why two rope ends can't be joined (`docs`: "A pair of Rope Winches cannot connect").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RopeRefusal {
    TwoWinches,
    SameBlock,
    OutOfRange,
}

impl RopeRefusal {
    pub fn key(self) -> &'static str {
        match self {
            RopeRefusal::TwoWinches => "simulated.rope.two_winches",
            RopeRefusal::SameBlock => "simulated.rope.same_block",
            RopeRefusal::OutOfRange => "simulated.rope.out_of_range",
        }
    }

    pub fn english(self) -> &'static str {
        match self {
            RopeRefusal::TwoWinches => "A pair of Rope Winches cannot connect",
            RopeRefusal::SameBlock => "Same block position!",
            RopeRefusal::OutOfRange => "Out of range!",
        }
    }
}

/// A rope between ends named `a` and `b`, `distance` apart: its length, or why not.
pub fn rope_length(a: &str, b: &str, same: bool, distance: f64) -> Result<f64, RopeRefusal> {
    if same {
        Err(RopeRefusal::SameBlock)
    } else if a == ROPE_WINCH && b == ROPE_WINCH {
        Err(RopeRefusal::TwoWinches)
    } else if !distance.is_finite() || distance > rope_range() {
        Err(RopeRefusal::OutOfRange)
    } else {
        Ok(distance.max(ROPE_MIN))
    }
}

/// A rope's pull (positive pulls the ends together): nothing while slack; taut, as stiff and damped as a step of `dt`
/// carries for reduced mass `mass` (`assumed`: a rope barely stretches).
pub fn rope_pull(length: f64, distance: f64, apart_speed: f64, mass: f64, dt: f64) -> f64 {
    if distance <= length {
        return 0.0;
    }
    spring_pull_capped(f64::INFINITY, length, distance, apart_speed.max(0.0), mass, dt).max(0.0)
}

/// Whether a rope this far past its length snaps.
pub fn rope_snaps(length: f64, distance: f64) -> bool {
    distance > length + super::airship_config::current().max_rope_winch_stretch
}

// --- the Docking Connector and the Redstone Magnet ---------------------------------------------------------------------

pub const DOCKING: &str = "simulated:docking_connector";
pub const MAGNET: &str = "simulated:redstone_magnet";
/// `config`: `physics.dockingConnectorStrength` and `physics.redstoneMagnetStrength`, newtons.
pub const DOCKING_STRENGTH: f64 = 1000.0;
pub const MAGNET_STRENGTH: f64 = 1000.0;
/// `config`: `...LinearAccelerationClamping` (blocks/s²) and `...AngularAccelerationClamping` (rad/s²), the same for both.
pub const PULL_LINEAR_CLAMP: f64 = 500.0;
pub const PULL_ANGULAR_CLAMP: f64 = 50.0;
/// `config`: `physics.docking_connector_angle` (degrees) and `docking_connector_distance` (blocks): within both, two
/// extended connectors lock.
pub const DOCKING_LOCK_ANGLE: f64 = 20.0;
pub const DOCKING_LOCK_DISTANCE: f64 = 0.5;
/// `assumed`: how far apart two extended connectors start pulling at each other, and how far magnets reach, in blocks.
pub const DOCKING_REACH: f64 = 4.0;
pub const MAGNET_REACH: f64 = 8.0;

/// The pull of a docking connector toward another `distance` away (newtons): full strength within reach, eased off as
/// they meet so they don't slam (`assumed`).
pub fn docking_pull(distance: f64) -> f64 {
    if !(distance.is_finite() && distance <= DOCKING_REACH) {
        return 0.0;
    }
    let c = super::airship_config::current();
    let lock = c.docking_connector_distance;
    if !(lock > 0.0) {
        return c.docking_connector_strength;
    }
    c.docking_connector_strength * (distance / lock).min(1.0)
}

/// `config`: `physics.dockingConnectorStrength` in force ([`DOCKING_STRENGTH`] by default): also the torque that turns
/// two connectors to face each other.
pub fn docking_strength() -> f64 {
    super::airship_config::current().docking_connector_strength
}

/// Whether two extended connectors, their fronts `distance` apart and their facings `angle` degrees from facing each
/// other, lock.
pub fn docks(distance: f64, angle: f64) -> bool {
    let c = super::airship_config::current();
    distance <= c.docking_connector_distance && angle <= c.docking_connector_angle
}

/// The force between two magnet poles `r` apart with strengths `a` and `b` (signed: north +, south -, scaled by
/// redstone), along the line from the first to the second: positive pushes them apart (like poles repel). `assumed`:
/// inverse square, the configured strength at one block and never more (closer poles are touching magnets: a harder
/// pull there only threw a raft through the block it touched), none beyond reach.
pub fn pole_force(a: f64, b: f64, r: f64) -> f64 {
    if !(r.is_finite() && r <= MAGNET_REACH) {
        return 0.0;
    }
    super::airship_config::current().redstone_magnet_strength * a * b / (r * r).max(1.0)
}

/// A force and a torque scaled down so they accelerate a body of `mass` and least inertia `inertia` no more than the
/// configured clamps (the docking connector's: [`clamp_pull_by`] takes the magnet's).
pub fn clamp_pull(force: [f64; 3], torque: [f64; 3], mass: f64, inertia: f64) -> ([f64; 3], [f64; 3]) {
    clamp_pull_by(PullKind::Docking, force, torque, mass, inertia)
}

/// What pulls: a Docking Connector or a Redstone Magnet, each with its own clamps (`config`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullKind {
    Docking,
    Magnet,
}

/// [`clamp_pull`] with `puller`'s clamps in force.
pub fn clamp_pull_by(puller: PullKind, force: [f64; 3], torque: [f64; 3], mass: f64, inertia: f64) -> ([f64; 3], [f64; 3]) {
    let c = super::airship_config::current();
    let (linear, angular) = match puller {
        PullKind::Docking => (c.docking_linear_clamp, c.docking_angular_clamp),
        PullKind::Magnet => (c.magnet_linear_clamp, c.magnet_angular_clamp),
    };
    clamp_pull_to(force, torque, mass, inertia, linear, angular)
}

fn clamp_pull_to(force: [f64; 3], torque: [f64; 3], mass: f64, inertia: f64, linear: f64, angular: f64) -> ([f64; 3], [f64; 3]) {
    let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let scale = |v: [f64; 3], limit: f64| {
        let n = len(v);
        if n > limit && n > 0.0 { v.map(|c| c * limit / n) } else { v }
    };
    (scale(force, linear.max(0.0) * mass.max(0.0)), scale(torque, angular.max(0.0) * inertia.max(0.0)))
}

// --- the Creative Physics Staff ------------------------------------------------------------------------------------------

pub const STAFF: &str = "simulated:creative_physics_staff";
/// `config`: `physics.physics_staff_linear_stiffness` (s⁻²) and `_linear_damping` (s⁻¹): the hold of a dragged or
/// locked ship's place. Its turn has its own numbers, `physics_staff_angular_stiffness` 10000 and `_angular_damping` 850
/// (`AirshipConfig::staff_angular_hold`).
pub const STAFF_STIFFNESS: f64 = 2650.0;
pub const STAFF_DAMPING: f64 = 125.0;
/// `assumed`: the nearest and furthest a dragged ship is held, in blocks.
pub const STAFF_MIN: f64 = 2.0;
pub const STAFF_MAX: f64 = 32.0;

/// `assumed`: how much further (up) or nearer (down) one step of the wheel holds a dragged ship, in blocks.
pub const STAFF_SCROLL: f64 = 1.0;
/// The most a wheel message moves a dragged ship, in steps, and the most a turn message turns it, in mouse units.
const STAFF_MAX_STEPS: f64 = 32.0;
const STAFF_MAX_TURN: f64 = 1200.0;
/// The degrees a mouse unit turns a view (`Entity.turn`); `assumed` for a ship turned with Tab held.
const STAFF_DEGREES: f64 = 0.15;

/// How far away a dragged ship is held after the wheel turned by `steps` ("Adjusts _how far away_ you are _dragging_",
/// `docs`). Not finite leaves it.
pub fn staff_scrolled(distance: f64, steps: f64) -> f64 {
    let steps = if steps.is_finite() { steps.clamp(-STAFF_MAX_STEPS, STAFF_MAX_STEPS) } else { 0.0 };
    (distance + steps * STAFF_SCROLL).clamp(STAFF_MIN, STAFF_MAX)
}

/// How a dragged ship turns for a mouse move of (`xo`, `yo`) made with Tab held, by a player looking along `yaw`: first
/// about the player's right (the axis given, radians), then about the vertical (radians). `assumed`: as if its near
/// side were pushed the way the mouse goes, as fast as the view would have turned.
pub fn staff_turning(yaw: f64, xo: f64, yo: f64) -> ([f64; 3], f64, f64) {
    let bounded = |v: f64| if v.is_finite() { v.clamp(-STAFF_MAX_TURN, STAFF_MAX_TURN) } else { 0.0 };
    let y = if yaw.is_finite() { yaw.to_radians() } else { 0.0 };
    ([-y.cos(), 0.0, -y.sin()], (bounded(yo) * STAFF_DEGREES).to_radians(), (bounded(xo) * STAFF_DEGREES).to_radians())
}

/// Client to server: what a player does with the staff in hand.
pub const STAFF_CHANNEL: &str = "simulated:staff";
/// Server to client: whether this player is dragging a ship (the wheel and Tab are the staff's while they are).
pub const STAFF_NEWS: &str = "simulated:staff_drag";

/// What a client says of the staff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StaffMessage {
    /// A right click: drag the ship looked at, or let go.
    Drag,
    /// A left click: lock the ship looked at (or dragged) in place, or unlock it.
    Lock,
    /// The wheel, in steps.
    Scroll(f32),
    /// The mouse moved with the rotate key held.
    Turn(f32, f32),
}

impl StaffMessage {
    pub fn encode(&self) -> Vec<u8> {
        let (tag, a, b) = match *self {
            StaffMessage::Drag => (0u8, 0.0, 0.0),
            StaffMessage::Lock => (1, 0.0, 0.0),
            StaffMessage::Scroll(steps) => (2, steps, 0.0),
            StaffMessage::Turn(x, y) => (3, x, y),
        };
        let mut out = vec![tag];
        out.extend(a.to_le_bytes());
        out.extend(b.to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let [tag, rest @ ..] = bytes else { return None };
        if rest.len() != 8 {
            return None;
        }
        let number = |i: usize| f32::from_le_bytes([rest[i], rest[i + 1], rest[i + 2], rest[i + 3]]);
        let (a, b) = (number(0), number(4));
        match tag {
            0 => Some(StaffMessage::Drag),
            1 => Some(StaffMessage::Lock),
            2 if a.is_finite() => Some(StaffMessage::Scroll(a)),
            3 if a.is_finite() && b.is_finite() => Some(StaffMessage::Turn(a, b)),
            _ => None,
        }
    }
}

/// Where a player at eye `eye` looking along yaw/pitch (degrees, Minecraft's) holds a ship `distance` away.
pub fn staff_point(eye: [f64; 3], yaw: f64, pitch: f64, distance: f64) -> [f64; 3] {
    let (y, p) = (yaw.to_radians(), pitch.to_radians());
    let look = [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()];
    let d = distance.clamp(STAFF_MIN, STAFF_MAX);
    [eye[0] + look[0] * d, eye[1] + look[1] * d, eye[2] + look[2] * d]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bearing_turns_at_creates_rate_and_holds_unless_powered() {
        assert!((degrees_per_tick(16.0) - 4.8).abs() < 1e-12);
        assert!((swivel_advance(350.0, 32.0) - 359.6).abs() < 1e-9);
        assert_eq!(swivel_advance(10.0, f64::NAN), 10.0);
        assert!(swivel_locked(false));
        assert!(!swivel_locked(true));
        assert_eq!(swivel_shaft(Dir::Up), Dir::Down);
    }

    #[test]
    fn a_swivel_takes_the_block_in_front_and_its_glue_but_not_the_glue_holding_itself() {
        // Bearing at the origin facing up. Box A holds the bearing and the floor; box B the arm above; box C overlaps B.
        let a = GlueBox::span([-2, -1, -2], [2, 0, 2]);
        let b = GlueBox::span([0, 1, 0], [3, 1, 0]);
        let c = GlueBox::span([3, 1, 0], [3, 3, 0]);
        let far = GlueBox::span([10, 1, 10], [11, 1, 10]);
        let cells = swivel_cells([0, 0, 0], Dir::Up, &[a, b, c, far]);
        assert!(cells.contains(&[0, 1, 0]) && cells.contains(&[3, 1, 0]) && cells.contains(&[3, 3, 0]));
        assert!(!cells.contains(&[0, 0, 0]) && !cells.contains(&[1, 0, 0]) && !cells.contains(&[10, 1, 10]));
        assert_eq!(cells.len(), 4 + 2);
        // Without glue: the block in front alone.
        assert_eq!(swivel_cells([5, 5, 5], Dir::East, &[]), vec![[6, 5, 5]]);
    }

    #[test]
    fn glued_faces_must_meet_up_to_down_or_side_to_side() {
        assert_eq!(merge_faces(Dir::Up, Dir::Up), Err(MergeRefusal::UpUp));
        assert_eq!(merge_faces(Dir::Down, Dir::Down), Err(MergeRefusal::DownDown));
        assert_eq!(merge_faces(Dir::Up, Dir::East), Err(MergeRefusal::HorizontalVertical));
        assert_eq!(merge_faces(Dir::North, Dir::Down), Err(MergeRefusal::HorizontalVertical));
        assert_eq!(merge_faces(Dir::Up, Dir::Down), Ok(()));
        assert_eq!(merge_faces(Dir::East, Dir::West), Ok(()));
        // Two sides at right angles: B is turned to face A.
        assert_eq!(merge_faces(Dir::East, Dir::North), Ok(()));
        assert_eq!(MergeRefusal::NotShips.english(), "Can only glue between Simulated Contraptions!");
    }

    #[test]
    fn side_faces_fix_the_turn_and_top_faces_keep_the_nearest_one() {
        // A's east face to B's west face, B unturned: no turn; B's north face: a turn that brings north to west.
        assert_eq!(merge_quarters(Dir::East, Dir::West, 0.0), Some(0));
        let k = merge_quarters(Dir::East, Dir::North, 0.0).unwrap();
        assert_eq!(rotate_pos(Dir::North.normal(), Axis::Y, k), Dir::West.normal());
        // A's top to B's bottom: B keeps the quarter turn nearest its yaw.
        assert_eq!(merge_quarters(Dir::Up, Dir::Down, 0.2), Some(0));
        assert_eq!(merge_quarters(Dir::Up, Dir::Down, 1.4), Some(1));
        assert_eq!(merge_quarters(Dir::Up, Dir::Down, -1.6), Some(3));
        assert_eq!(merge_quarters(Dir::Up, Dir::Up, 0.0), None);
    }

    #[test]
    fn b_lands_against_a_across_the_glued_faces() {
        // A's block (2,0,1) east face; B's block (0,0,1) west face, B unturned: B's block lands at (3,0,1).
        let offset = merge_offset([2, 0, 1], Dir::East, [0, 0, 1], 0);
        assert_eq!(merged_cell([0, 0, 1], 0, offset), [3, 0, 1]);
        assert_eq!(merged_cell([2, 0, 0], 0, offset), [5, 0, 0]);
        // Turned: B's north face glued to A's east face.
        let k = merge_quarters(Dir::East, Dir::North, 0.0).unwrap();
        let offset = merge_offset([2, 0, 1], Dir::East, [0, 0, 0], k);
        assert_eq!(merged_cell([0, 0, 0], k, offset), [3, 0, 1]);
        // The cell in front of B's glued face is A's glued block; the cell behind it lands further east.
        assert_eq!(merged_cell([0, 0, -1], k, offset), [2, 0, 1]);
        assert_eq!(merged_cell([0, 0, 1], k, offset), [4, 0, 1]);
        let a: std::collections::HashSet<Pos> = [[2, 0, 1], [4, 0, 1]].into_iter().collect();
        assert_eq!(merge_clash(&a, &[[0, 0, 0], [0, 0, 1]], k, offset), Some([4, 0, 1]));
        assert_eq!(merge_clash(&a, &[[0, 0, 0]], k, offset), None);
    }

    #[test]
    fn the_yaw_of_a_turn_about_the_vertical_is_its_angle() {
        let h = (0.3f64 / 2.0).sin();
        let w = (0.3f64 / 2.0).cos();
        assert!((yaw_of([0.0, h, 0.0, w]) - 0.3).abs() < 1e-12);
        assert!(yaw_of([0.0, 0.0, 0.0, 1.0]).abs() < 1e-12);
        assert_eq!(nearest_dir([0.1, -0.9, 0.2]), Dir::Down);
        assert_eq!(nearest_dir([-0.8, 0.1, 0.5]), Dir::West);
    }

    #[test]
    fn a_spring_is_as_long_as_it_was_made_pulls_by_hookes_law_and_a_wrench_stiffens_it() {
        assert_eq!(spring_rest(3.0), Ok(3.0));
        assert_eq!(spring_rest(0.5), Err(SpringRefusal::TooCompressed));
        assert_eq!(spring_rest(20.0), Err(SpringRefusal::TooStretched));
        assert_eq!(spring_rest(40.0), Err(SpringRefusal::OutOfRange));
        assert_eq!(spring_adjust(3.0, false), (3.5, false));
        assert_eq!(spring_adjust(1.2, true), (1.0, true));
        assert_eq!(spring_adjust(16.0, false), (16.0, true));
        assert_eq!(next_size("small"), "medium");
        assert_eq!(next_size("large"), "small");
        assert!(spring_stiffness("large") > spring_stiffness("medium") && spring_stiffness("medium") > spring_stiffness("small"));
        // Stretched by a block, still: it pulls; at rest and still: nothing; closing fast: it eases off.
        assert_eq!(spring_pull(40.0, 3.0, 4.0, 0.0), 40.0);
        assert_eq!(spring_pull(40.0, 3.0, 3.0, 0.0), 0.0);
        assert!(spring_pull(40.0, 3.0, 4.0, -5.0) < 40.0);
        assert_eq!(SpringRefusal::TooStretched.english(), "Too stretched!");
        // A light raft can't take a large spring's full stiffness in a 20 Hz step.
        assert_eq!(spring_pull_capped(40.0, 3.0, 4.0, 0.0, 100.0, 0.05), 40.0);
        assert!(spring_pull_capped(640.0, 3.0, 4.0, 0.0, 2.0, 0.05) <= 2.0 / (4.0 * 0.0025) + 1e-9);
        assert_eq!(spring_pull_capped(640.0, 3.0, 4.0, 0.0, 0.0, 0.05), 0.0);
    }

    #[test]
    fn a_swivel_bearing_is_turned_through_a_shaft_into_its_back() {
        use crate::{Kind, Node, solve};
        use std::collections::BTreeMap;
        // A creative motor facing up, a plain shaft (an engaged clutch), the bearing facing up: its cog's shaft at its back.
        let mut nodes = BTreeMap::new();
        nodes.insert([0, 0, 0], Node { generated: 16.0, capacity: 1000.0, ..Node::passive(Kind::Motor(Dir::Up)) });
        nodes.insert([0, 1, 0], Node::passive(Kind::Shaft(Axis::Y)));
        let back = swivel_shaft(Dir::Up);
        let top = back.sign() > 0;
        nodes.insert([0, 2, 0], Node { impact: SWIVEL_IMPACT, ..Node::passive(Kind::encased_cog(Axis::Y, false, top, !top)) });
        let s = solve(&nodes);
        assert!(s.speeds.get(&[0, 2, 0]).is_some_and(|v| v.abs() > 0.0), "{:?}", s.speeds);
    }

    #[test]
    fn a_swivel_too_fast_stops_turning_its_ship_and_merging_reaches_four_blocks() {
        assert_eq!(swivel_advance(10.0, 128.0), 10.0);
        assert!(swivel_advance(10.0, 96.0) > 10.0);
        assert_eq!(MERGE_RANGE, 4.0);
    }

    #[test]
    fn a_rope_joins_a_winch_or_connector_pulls_only_when_taut_and_a_winch_reels_it() {
        assert_eq!(rope_length(ROPE_WINCH, ROPE_CONNECTOR, false, 6.0), Ok(6.0));
        assert_eq!(rope_length(ROPE_CONNECTOR, ROPE_CONNECTOR, false, 0.2), Ok(ROPE_MIN));
        assert_eq!(rope_length(ROPE_WINCH, ROPE_WINCH, false, 6.0), Err(RopeRefusal::TwoWinches));
        assert_eq!(rope_length(ROPE_WINCH, ROPE_CONNECTOR, false, 41.0), Err(RopeRefusal::OutOfRange));
        assert_eq!(rope_length(ROPE_WINCH, ROPE_CONNECTOR, true, 6.0), Err(RopeRefusal::SameBlock));
        assert_eq!(rope_pull(6.0, 5.0, 3.0, 10.0, 0.05), 0.0);
        let taut = rope_pull(6.0, 6.5, 0.0, 10.0, 0.05);
        assert!((taut - 10.0 / (4.0 * 0.0025) * 0.5).abs() < 1e-9, "{taut}");
        // 60 RPM is a turn a second: a twentieth of a block a tick, in.
        assert!((winch_reel(6.0, 60.0) - 5.95).abs() < 1e-12);
        assert!((winch_reel(6.0, -60.0) - 6.05).abs() < 1e-12);
        assert_eq!(winch_reel(1.0, 600.0), ROPE_MIN);
        assert!(rope_snaps(6.0, 31.5) && !rope_snaps(6.0, 30.0));
    }

    #[test]
    fn docking_connectors_pull_lock_within_the_configured_angle_and_distance() {
        assert_eq!(docking_pull(5.0), 0.0);
        assert_eq!(docking_pull(3.0), DOCKING_STRENGTH);
        assert!(docking_pull(0.25) < DOCKING_STRENGTH);
        assert!(docks(0.4, 15.0) && !docks(0.6, 5.0) && !docks(0.3, 25.0));
    }

    #[test]
    fn magnet_poles_repel_alike_and_attract_unlike_and_pulls_are_clamped() {
        assert_eq!(pole_force(1.0, 1.0, 1.0), MAGNET_STRENGTH);
        assert_eq!(pole_force(1.0, -1.0, 2.0), -MAGNET_STRENGTH / 4.0);
        assert_eq!(pole_force(1.0, 1.0, 9.0), 0.0);
        assert_eq!(pole_force(1.0, -1.0, 0.2), -MAGNET_STRENGTH);
        let (f, t) = clamp_pull([0.0, 3000.0, 0.0], [0.0, 0.0, 10.0], 2.0, 0.1);
        assert_eq!(f, [0.0, 1000.0, 0.0]);
        assert!((t[2] - 5.0).abs() < 1e-12);
    }

    #[test]
    fn the_staff_holds_a_ship_where_the_player_looks() {
        // Yaw 0 looks south (+z), pitch 90 straight down.
        let p = staff_point([0.0, 64.0, 0.0], 0.0, 0.0, 5.0);
        assert!((p[2] - 5.0).abs() < 1e-9 && p[0].abs() < 1e-9);
        let down = staff_point([0.0, 64.0, 0.0], 0.0, 90.0, 100.0);
        assert!((down[1] - (64.0 - STAFF_MAX)).abs() < 1e-9);
    }

    #[test]
    fn the_wheel_holds_a_dragged_ship_further_or_nearer() {
        assert_eq!(staff_scrolled(5.0, 3.0), 8.0);
        assert_eq!(staff_scrolled(5.0, -1.0), 4.0);
        assert_eq!(staff_scrolled(5.0, -30.0), STAFF_MIN);
        assert_eq!(staff_scrolled(5.0, 1e9), STAFF_MAX);
        assert_eq!(staff_scrolled(5.0, f64::NAN), 5.0);
    }

    #[test]
    fn the_mouse_pushes_a_dragged_ships_near_side() {
        // Looking north (yaw 180): right is east, and the ship's near side is its south one.
        let (right, pitch, yaw) = staff_turning(180.0, 100.0, 100.0);
        assert!((right[0] - 1.0).abs() < 1e-9 && right[2].abs() < 1e-9, "{right:?}");
        assert!((yaw.to_degrees() - 15.0).abs() < 1e-9 && (pitch.to_degrees() - 15.0).abs() < 1e-9);
        // Looking south, right is west; looking east (yaw -90), right is south.
        assert!((staff_turning(0.0, 0.0, 0.0).0[0] + 1.0).abs() < 1e-9);
        assert!((staff_turning(-90.0, 0.0, 0.0).0[2] - 1.0).abs() < 1e-9);
        let (_, pitch, yaw) = staff_turning(f64::NAN, f64::INFINITY, 1e12);
        assert!(yaw == 0.0 && pitch.is_finite() && pitch.to_degrees() <= 180.0 + 1e-9);
    }

    #[test]
    fn a_staff_message_survives_the_wire() {
        for m in [StaffMessage::Drag, StaffMessage::Lock, StaffMessage::Scroll(-2.5), StaffMessage::Turn(40.0, -3.25)] {
            assert_eq!(StaffMessage::decode(&m.encode()), Some(m));
        }
        assert_eq!(StaffMessage::decode(&[]), None);
        assert_eq!(StaffMessage::decode(&[0]), None);
        assert_eq!(StaffMessage::decode(&StaffMessage::Scroll(f32::NAN).encode()), None);
        let mut other = StaffMessage::Drag.encode();
        other[0] = 9;
        assert_eq!(StaffMessage::decode(&other), None);
    }
}
