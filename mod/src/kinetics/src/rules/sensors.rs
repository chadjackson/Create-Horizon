//! Simulated's sensors, the rules (`machines/sensors.rs` is the glue): the Altitude, Velocity, Gimbal, Optical and
//! Laser Sensors and the Laser Pointer. Each turns what it senses into a redstone level, 0 to 15.
//!
//! What they do comes from the mod's in-game texts (`docs`: their ponder scenes and goggle lines) and their block
//! states (`data`). Every range and scale the texts leave open is this port's (`assumed`), marked where it's set.
//!
//! On a flying ship a sensor reads the ship's pose (the airship module's `ship_frame`), so a sensor senses the world
//! where the ship is, not the far plot its block is kept in. Off a ship a sensor is a still block: its altitude is
//! its own height, its speed 0, and it stands level.

use crate::rules::collider::{Quat, quat_rotate};
use crate::{Dir, Pos};

pub const ALTITUDE: &str = "simulated:altitude_sensor";
pub const VELOCITY: &str = "simulated:velocity_sensor";
pub const GIMBAL: &str = "simulated:gimbal_sensor";
pub const OPTICAL: &str = "simulated:optical_sensor";
pub const LASER_SENSOR: &str = "simulated:laser_sensor";
pub const LASER_POINTER: &str = "simulated:laser_pointer";

/// The six, in the order the content declares them.
pub const ALL: [&str; 6] = [ALTITUDE, VELOCITY, GIMBAL, OPTICAL, LASER_SENSOR, LASER_POINTER];

/// The blocks that give a signal (the pointer takes one).
pub fn is_sensor(block: &str) -> bool {
    matches!(block, ALTITUDE | VELOCITY | GIMBAL | OPTICAL | LASER_SENSOR)
}

pub fn is_any(block: &str) -> bool {
    is_sensor(block) || block == LASER_POINTER
}

/// `x` of the way from 0 to 15, rounded: the share of a sensor's range it has reached.
pub fn level_of(share: f64) -> i32 {
    if !share.is_finite() {
        return 0;
    }
    (share.clamp(0.0, 1.0) * 15.0).round() as i32
}

// --- the Altitude Sensor ------------------------------------------------------------------------------------------

/// `docs`: "The Altitude Sensor outputs a redstone signal based on its elevation"; "By default, travelling upwards
/// increases the signal strength". `assumed`: the default range is the overworld's build space, 0 at its floor
/// (y -64) and 15 at its top (y 320), about 26 blocks a level. Its UI, where the range is set and the signal can be
/// made to fall with height, isn't ported.
pub const ALTITUDE_MIN: f64 = -64.0;
pub const ALTITUDE_MAX: f64 = 320.0;

/// What an Altitude Sensor at height `y` gives.
pub fn altitude_signal(y: f64) -> i32 {
    altitude_signal_in(y, ALTITUDE_MIN, ALTITUDE_MAX, false)
}

/// What an Altitude Sensor at height `y` gives with its range set to `low..high` (`docs`: "The minimum and maximum
/// altitudes can be changed"), rising with height or, `falling`, the other way round ("It can also be set to decrease
/// in strength as it travels upwards"). `assumed`: the ends given either way round mean the same range; a range of no
/// height is a step at it.
pub fn altitude_signal_in(y: f64, low: f64, high: f64, falling: bool) -> i32 {
    let (low, high) = if low <= high { (low, high) } else { (high, low) };
    let share = if high - low < 1e-9 { if y >= high { 1.0 } else { 0.0 } } else { (y - low) / (high - low) };
    let level = level_of(share);
    if falling { 15 - level } else { level }
}

/// The goggle line "Air Pressure: %s", as a percentage of the air at sea level (`docs`: the advancement "Observe an
/// Altitude Sensor at 0% atmospheric pressure"). `assumed`: the pressure that weakens lift
/// ([`crate::rules::airship::pressure`]), capped at 100 %.
pub fn air_pressure_percent(y: f64) -> i32 {
    (crate::rules::airship::pressure(y).min(1.0) * 100.0).round() as i32
}

// --- the Velocity Sensor ------------------------------------------------------------------------------------------

/// `docs`: "The Velocity Sensor outputs a redstone signal based on its speed"; "The value box can configure the speed
/// of maximum signal". `assumed`: the speed of full signal is 15 blocks a second (one level per block a second), as
/// its value box isn't ported.
pub const MAX_SPEED: f64 = 15.0;

/// The level for a speed of `along` blocks a second along the sensor's axis (either way).
pub fn speed_signal(along: f64) -> i32 {
    speed_signal_at(along, MAX_SPEED)
}

/// [`speed_signal`] with the speed of full signal set to `max` blocks a second (its value box).
pub fn speed_signal_at(along: f64, max: f64) -> i32 {
    level_of(along.abs() / max.max(1e-9))
}

/// Which face a Velocity Sensor gives its signal from, as its `powered` state says it: 0 none, 1 the face it points
/// at (`facing`), 2 the face behind. `docs`: "By default, power is output away from the direction of motion", "It can
/// also change the output side to be towards the direction of motion", "Velocity is only measured through the facing
/// axis". `along` is its speed along `facing` (positive when it moves the way it points); `towards` the switched side.
pub fn velocity_powered(along: f64, towards: bool) -> u8 {
    velocity_powered_at(along, towards, MAX_SPEED)
}

/// [`velocity_powered`] with the speed of full signal at `max`.
pub fn velocity_powered_at(along: f64, towards: bool, max: f64) -> u8 {
    if speed_signal_at(along, max) == 0 {
        return 0;
    }
    // Moving the way it points: the face ahead is towards the motion.
    let ahead = along > 0.0;
    if ahead == towards { 1 } else { 2 }
}

/// The signal a Velocity Sensor pointing `facing`, in state `powered`, gives towards `side` (the direction from the
/// sensor to the block that reads it).
pub fn velocity_side_signal(facing: Dir, powered: u8, level: i32, side: Dir) -> i32 {
    match powered {
        1 if side == facing => level,
        2 if side == facing.opposite() => level,
        _ => 0,
    }
}

// --- the Gimbal Sensor --------------------------------------------------------------------------------------------

/// `docs`: "The Gimbal Sensor outputs a redstone signal based on its orientation", "By default, the signal is
/// emitted downhill", "Each axis operates independently of one another". `assumed`: full signal at a tilt of 45°
/// (its value boxes, which set the angle and invert the output, aren't ported).
pub const MAX_TILT_DEGREES: f64 = 45.0;

/// The level for a side that dips `degrees` below the horizon (none for a side that rises).
pub fn tilt_signal(degrees: f64) -> i32 {
    tilt_signal_at(degrees, MAX_TILT_DEGREES)
}

/// [`tilt_signal`] with full signal at a tilt of `max` degrees (its value box).
pub fn tilt_signal_at(degrees: f64, max: f64) -> i32 {
    level_of(degrees / max.max(1e-9))
}

/// How far, in degrees, the side `side` of a block turned by `rotation` (the ship's) dips below the horizon: the
/// angle its outward direction makes under the horizontal plane (negative when it points up).
pub fn dip_degrees(rotation: Quat, side: Dir) -> f64 {
    let n = side.normal();
    let world = quat_rotate(rotation, [f64::from(n[0]), f64::from(n[1]), f64::from(n[2])]);
    (-world[1]).clamp(-1.0, 1.0).asin().to_degrees()
}

/// What a Gimbal Sensor gives towards each horizontal side, in [`Dir::ALL`] order (up and down give nothing): the
/// downhill side of each axis, by how far it dips.
pub fn gimbal_signals(rotation: Quat) -> [i32; 6] {
    gimbal_signals_with(rotation, MAX_TILT_DEGREES, false)
}

/// [`gimbal_signals`] with full signal at `max` degrees, and, `inverted` (`docs`: "...and invert the output
/// direction"), out of the uphill sides instead.
pub fn gimbal_signals_with(rotation: Quat, max: f64, inverted: bool) -> [i32; 6] {
    Dir::ALL.map(|side| {
        if side.axis() == crate::Axis::Y {
            return 0;
        }
        let dip = dip_degrees(rotation, side);
        tilt_signal_at(if inverted { -dip } else { dip }, max)
    })
}

/// The goggle and Display Link angles ("X Angle", "Z Angle"), in degrees: the tilt along each horizontal axis, its
/// east (x) or south (z) side up being positive.
pub fn gimbal_angles(rotation: Quat) -> (f64, f64) {
    (-dip_degrees(rotation, Dir::East), -dip_degrees(rotation, Dir::South))
}

// --- the Optical Sensor and the lasers ----------------------------------------------------------------------------

/// Where an Optical or Laser Sensor looks, from its states: `target=wall` along its `facing`, `floor` down, `ceiling`
/// up (`data`: the states; `assumed`: their meaning).
pub fn look_of(target: &str, facing: Dir) -> Dir {
    match target {
        "floor" => Dir::Down,
        "ceiling" => Dir::Up,
        _ => facing,
    }
}

/// The states an Optical or Laser Sensor is placed in, clicked on face `clicked` (`assumed`: it looks away from the
/// block it is put against, as an observer's face does): `(target, facing)`, the facing kept for the floor and the
/// ceiling from where the player looks (`looking`).
pub fn placed_look(clicked: Dir, looking: Dir) -> (&'static str, Dir) {
    match clicked {
        Dir::Up => ("ceiling", looking),
        Dir::Down => ("floor", looking),
        wall => ("wall", wall),
    }
}

/// `docs`: "Optical Sensors can detect blocks which obstruct its laser pointer"; "The maximum distance can be
/// configured using the value panel". `assumed`: 16 blocks (its value panel isn't ported).
pub const OPTICAL_RANGE: f64 = 16.0;

/// `docs`: "The Optical Sensor's signal strength is relative to its detected block's distance". `distance` is how far
/// from the sensor's face the beam was stopped (0 for a block right against it), `None` when nothing stopped it within
/// the range. `assumed`: 15 against the face, falling evenly to 1 at the end of the range.
pub fn optical_signal(distance: Option<f64>) -> i32 {
    optical_signal_in(distance, OPTICAL_RANGE)
}

/// [`optical_signal`] with the beam's reach set to `range` blocks (its value panel).
pub fn optical_signal_in(distance: Option<f64>, range: f64) -> i32 {
    let range = range.max(1e-9);
    match distance {
        Some(d) if d.is_finite() && d <= range => {
            let share = 1.0 - d.max(0.0) / range;
            (1 + (share * 14.0).round() as i32).clamp(1, 15)
        }
        _ => 0,
    }
}

/// `docs`: "Laser pointers emit a laser when powered", "The max casting distance can be adjusted on the back".
/// `assumed`: 32 blocks (its value panel isn't ported).
pub const LASER_RANGE: f64 = 32.0;

/// A Laser Pointer's power from the redstone it gets: the level itself, or once a wrench has inverted it, 15 less it
/// (`docs`: "Right clicking the front or back face with a wrench inverts redstone power"; "[Laser Sensors] will emit a
/// signal dependent on the laser power"; `assumed`: the power is the pointer's input level).
pub fn laser_power(input: i32, inverted: bool) -> i32 {
    let input = input.clamp(0, 15);
    if inverted { 15 - input } else { input }
}

/// What a Laser Sensor gives for the lasers that reach it this tick: the strongest (`assumed`).
pub fn laser_sensor_signal(powers: impl IntoIterator<Item = i32>) -> i32 {
    powers.into_iter().map(|p| p.clamp(0, 15)).max().unwrap_or(0)
}

/// The middle of the face of cell `pos` that looks along `dir`: where a sensor's beam starts.
pub fn face_point(centre: [f64; 3], dir: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| centre[i] + dir[i] * 0.5)
}

/// The cells an axis-aligned beam from `pos` along `dir` passes, nearest first, up to `range` cells.
pub fn beam_cells(pos: Pos, dir: Dir, range: f64) -> impl Iterator<Item = (Pos, f64)> {
    let n = dir.normal();
    let cells = range.max(0.0).floor() as i32;
    (1..=cells).map(move |k| ([pos[0] + n[0] * k, pos[1] + n[1] * k, pos[2] + n[2] * k], f64::from(k - 1)))
}

// --- a sensor's frame ---------------------------------------------------------------------------------------------

/// Where a sensor is and how it moves, in the world: off a ship, its block's middle, still and level; on a flying ship,
/// the ship's pose at that block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub position: [f64; 3],
    pub rotation: Quat,
    pub velocity: [f64; 3],
}

impl Frame {
    pub fn still(pos: Pos) -> Self {
        Frame { position: pos.map(|v| f64::from(v) + 0.5), rotation: [0.0, 0.0, 0.0, 1.0], velocity: [0.0; 3] }
    }

    /// A direction of the block (`dir`, in its own cells) as it points in the world.
    pub fn world_dir(&self, dir: Dir) -> [f64; 3] {
        let n = dir.normal();
        quat_rotate(self.rotation, [f64::from(n[0]), f64::from(n[1]), f64::from(n[2])])
    }

    /// Its speed along the block's direction `dir`, blocks a second.
    pub fn speed_along(&self, dir: Dir) -> f64 {
        let d = self.world_dir(dir);
        (0..3).map(|i| self.velocity[i] * d[i]).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter turn about `axis` (x, y or z) by `degrees`.
    fn turn(axis: usize, degrees: f64) -> Quat {
        let h = degrees.to_radians() / 2.0;
        let mut q = [0.0, 0.0, 0.0, h.cos()];
        q[axis] = h.sin();
        q
    }

    #[test]
    fn an_altitude_sensor_reads_more_the_higher_it_is() {
        assert_eq!(altitude_signal(-64.0), 0);
        assert_eq!(altitude_signal(320.0), 15);
        assert_eq!(altitude_signal(500.0), 15);
        assert_eq!(altitude_signal(-100.0), 0);
        assert_eq!(altitude_signal(f64::NAN), 0);
        // A raft resting at y 64 against one lifted to y 120 and to y 200.
        let rest = altitude_signal(64.0);
        assert_eq!(rest, 5);
        assert!(altitude_signal(120.0) > rest);
        assert!(altitude_signal(200.0) > altitude_signal(120.0));
    }

    #[test]
    fn the_air_thins_to_nothing_at_the_build_height() {
        assert_eq!(air_pressure_percent(63.0), 100);
        assert_eq!(air_pressure_percent(-40.0), 100);
        assert!(air_pressure_percent(191.0) < 40);
        assert_eq!(air_pressure_percent(320.0), 0);
    }

    #[test]
    fn a_velocity_sensor_reads_nothing_at_rest_and_its_speed_along_its_axis() {
        assert_eq!(speed_signal(0.0), 0);
        assert_eq!(speed_signal(0.3), 0);
        assert_eq!(speed_signal(-5.0), 5);
        assert_eq!(speed_signal(40.0), 15);
        // Falling at 6 blocks a second, pointing up: measured; pointing east: nothing along its axis.
        let falling = Frame { velocity: [0.0, -6.0, 0.0], ..Frame::still([0, 70, 0]) };
        assert_eq!(speed_signal(falling.speed_along(Dir::Up)), 6);
        assert_eq!(speed_signal(falling.speed_along(Dir::East)), 0);
        assert_eq!(speed_signal(Frame::still([0, 70, 0]).speed_along(Dir::Up)), 0);
    }

    #[test]
    fn by_default_a_velocity_sensor_gives_its_signal_away_from_its_motion() {
        // Pointing up, falling (moving down, against its facing): away from the motion is up, its front.
        assert_eq!(velocity_powered(-6.0, false), 1);
        assert_eq!(velocity_side_signal(Dir::Up, 1, 6, Dir::Up), 6);
        assert_eq!(velocity_side_signal(Dir::Up, 1, 6, Dir::Down), 0);
        // Rising: away is down, behind it; switched to towards, the front again.
        assert_eq!(velocity_powered(6.0, false), 2);
        assert_eq!(velocity_side_signal(Dir::Up, 2, 6, Dir::Down), 6);
        assert_eq!(velocity_powered(6.0, true), 1);
        assert_eq!(velocity_powered(0.0, true), 0);
        assert_eq!(velocity_side_signal(Dir::North, 0, 6, Dir::North), 0);
    }

    #[test]
    fn a_gimbal_sensor_gives_its_signal_downhill_on_each_axis_on_its_own() {
        let level = gimbal_signals([0.0, 0.0, 0.0, 1.0]);
        assert_eq!(level, [0; 6]);
        // Rolled about z by 45°: +x turns up (the east side rises, the west side dips).
        let rolled = gimbal_signals(turn(2, 45.0));
        let at = |d: Dir| rolled[Dir::ALL.iter().position(|&x| x == d).unwrap()];
        assert_eq!(at(Dir::West), 15);
        assert_eq!(at(Dir::East), 0);
        assert_eq!(at(Dir::North), 0);
        assert_eq!(at(Dir::South), 0);
        // Pitched about x by 15°: +z turns down (the south side dips), a third of the way.
        let pitched = gimbal_signals(turn(0, 15.0));
        let at = |d: Dir| pitched[Dir::ALL.iter().position(|&x| x == d).unwrap()];
        assert_eq!(at(Dir::South), 5);
        assert_eq!(at(Dir::North), 0);
        assert_eq!(at(Dir::West), 0);
        let (x, z) = gimbal_angles(turn(2, 45.0));
        assert!((x - 45.0).abs() < 1e-9 && z.abs() < 1e-9);
        // A turn about the vertical alone is level.
        assert_eq!(gimbal_signals(turn(1, 70.0)), [0; 6]);
    }

    #[test]
    fn the_panels_set_the_sensors_ranges_and_inversion() {
        // Altitude: a range of 100 to 200, rising and falling.
        assert_eq!(altitude_signal_in(100.0, 100.0, 200.0, false), 0);
        assert_eq!(altitude_signal_in(150.0, 100.0, 200.0, false), 8);
        assert_eq!(altitude_signal_in(250.0, 100.0, 200.0, false), 15);
        assert_eq!(altitude_signal_in(250.0, 200.0, 100.0, false), 15);
        assert_eq!(altitude_signal_in(100.0, 100.0, 200.0, true), 15);
        assert_eq!(altitude_signal_in(250.0, 100.0, 200.0, true), 0);
        assert_eq!(altitude_signal(80.0), altitude_signal_in(80.0, ALTITUDE_MIN, ALTITUDE_MAX, false));
        // Velocity: full signal at 5 blocks/s.
        assert_eq!(speed_signal_at(5.0, 5.0), 15);
        assert_eq!(speed_signal_at(-2.5, 5.0), 8);
        assert_eq!(velocity_powered_at(1.0, false, 5.0), 2);
        assert_eq!(velocity_powered_at(1.0, true, 5.0), 1);
        // Gimbal: full at 15°, and inverted gives out of the side that rises.
        let pitched = gimbal_signals_with(turn(0, 15.0), 15.0, false);
        let at = |l: [i32; 6], d: Dir| l[Dir::ALL.iter().position(|&x| x == d).unwrap()];
        assert_eq!(at(pitched, Dir::South), 15);
        let inverted = gimbal_signals_with(turn(0, 15.0), 15.0, true);
        assert_eq!(at(inverted, Dir::South), 0);
        assert_eq!(at(inverted, Dir::North), 15);
        // Optical: a reach of 4 blocks.
        assert_eq!(optical_signal_in(Some(4.0), 4.0), 1);
        assert_eq!(optical_signal_in(Some(5.0), 4.0), 0);
        assert_eq!(optical_signal_in(Some(0.0), 4.0), 15);
    }

    #[test]
    fn an_optical_sensor_sees_nearer_blocks_brighter() {
        assert_eq!(optical_signal(None), 0);
        assert_eq!(optical_signal(Some(0.0)), 15);
        assert_eq!(optical_signal(Some(OPTICAL_RANGE)), 1);
        assert_eq!(optical_signal(Some(OPTICAL_RANGE + 0.5)), 0);
        assert!(optical_signal(Some(3.0)) > optical_signal(Some(9.0)));
        assert_eq!(optical_signal(Some(f64::NAN)), 0);
    }

    #[test]
    fn sensors_look_away_from_what_they_are_put_on() {
        assert_eq!(placed_look(Dir::Up, Dir::South), ("ceiling", Dir::South));
        assert_eq!(placed_look(Dir::Down, Dir::West), ("floor", Dir::West));
        assert_eq!(placed_look(Dir::East, Dir::North), ("wall", Dir::East));
        assert_eq!(look_of("ceiling", Dir::South), Dir::Up);
        assert_eq!(look_of("floor", Dir::South), Dir::Down);
        assert_eq!(look_of("wall", Dir::South), Dir::South);
    }

    #[test]
    fn a_beam_passes_its_cells_nearest_first() {
        let cells: Vec<_> = beam_cells([0, 64, 0], Dir::North, 3.0).collect();
        assert_eq!(cells, vec![([0, 64, -1], 0.0), ([0, 64, -2], 1.0), ([0, 64, -3], 2.0)]);
        assert_eq!(face_point([0.5, 64.5, 0.5], [0.0, 0.0, -1.0]), [0.5, 64.5, 0.0]);
    }

    #[test]
    fn a_laser_carries_its_pointers_power_and_a_sensor_takes_the_strongest() {
        assert_eq!(laser_power(0, false), 0);
        assert_eq!(laser_power(9, false), 9);
        assert_eq!(laser_power(9, true), 6);
        assert_eq!(laser_power(0, true), 15);
        assert_eq!(laser_power(40, false), 15);
        assert_eq!(laser_sensor_signal([3, 12, 7]), 12);
        assert_eq!(laser_sensor_signal(std::iter::empty()), 0);
        assert!(is_sensor(LASER_SENSOR) && !is_sensor(LASER_POINTER) && is_any(LASER_POINTER));
        assert_eq!(ALL.len(), 6);
    }

    #[test]
    fn on_a_turned_ship_a_sensor_reads_along_its_turned_axis() {
        // A ship turned a quarter about z: the block's up points west (-x) in the world.
        let f = Frame { velocity: [-4.0, 0.0, 0.0], rotation: turn(2, 90.0), position: [0.0; 3] };
        let up = f.world_dir(Dir::Up);
        assert!((up[0] + 1.0).abs() < 1e-9 && up[1].abs() < 1e-9);
        assert!((f.speed_along(Dir::Up) - 4.0).abs() < 1e-9);
    }
}
