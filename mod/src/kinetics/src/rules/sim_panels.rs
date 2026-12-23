//! The value panels of Simulated's and Offroad's blocks (Create's value boxes, `value_box_blocks.rs` places them): what
//! each one is called, the range or options it takes, what it starts at and the block entity key it is kept under, and
//! the small rules that read them. The texts name the panels (`docs`): "This behavior can be configured using the value
//! panel" (the Swivel Bearing), "The angle limit can be configured on the value panel" (the Torsion Spring), "The
//! maximum turning angle can be configured using the value panel" (the Steering Wheel), "Using the value panel, the
//! rate of change can be configured" and "Configured delays can range up to an hour" (the Accumulator and Inductor),
//! "The value boxes can configure the angle of maximum signal... and invert the output direction" (the Gimbal Sensor),
//! "The value box can configure the speed of maximum signal" and "It can also change the output side" (the Velocity
//! Sensor), "The maximum distance can be configured using the value panel" (the Optical Sensor), "The max casting
//! distance can be adjusted on the back" (the Laser Pointer), and Offroad's "Suspension Strength".
//!
//! The Altitude Sensor's range and the Modulating Linked Receiver's ranges are set in a screen in the original ("The
//! minimum and maximum altitudes can be changed in the UI", "Right-click it to open the Configuration UI"); here they
//! are value panels too (`adapted`). Every range's ends, and where a panel sits on its block, are `assumed` unless a
//! line below says otherwise.

/// Create's `ScrollValue`: where a block's one panel keeps its number.
pub const SCROLL: &str = "ScrollValue";

/// The blocks whose ids no other rules module names.
pub const STEERING_WHEEL: &str = "simulated:steering_wheel";
pub const ACCUMULATOR: &str = "simulated:redstone_accumulator";
pub const INDUCTOR: &str = "simulated:redstone_inductor";
pub const MODULATING_RECEIVER: &str = "simulated:modulating_linked_receiver";

// --- the Swivel Bearing ------------------------------------------------------------------------------------------------

/// `docs`: the panel's name, "Redstone Locking Behavior".
pub const SWIVEL_LABEL: &str = "simulated.scroll_option.swivel_default_locked";
/// `docs`: its four options, the first the default (`Unpowered -> Locked`). `assumed`: their order.
pub const SWIVEL_MODES: [&str; 4] = [
    "simulated.generic.swivel_default_locked",
    "simulated.generic.swivel_default_unlocked",
    "simulated.generic.swivel_default_always_locked",
    "simulated.generic.swivel_default_always_unlocked",
];

/// Whether a Swivel Bearing set to `mode` (an index into [`SWIVEL_MODES`]) holds its ship's angle with redstone
/// `powered`: "Unpowered -> Locked", "Powered -> Locked", "Always Locked", "Always Unlocked".
pub fn swivel_locked(mode: i32, powered: bool) -> bool {
    match mode {
        1 => powered,
        2 => true,
        3 => false,
        _ => !powered,
    }
}

/// The torque about the axis that brakes an unlocked swivel turning at `spin` rad/s against its parent, for a body of
/// `inertia` about that axis; never more than stops it in one step of `dt` seconds. `friction` is `config`'s
/// `physics.swivel_friction`, 0.3 by default; `assumed`: what it means, the share of that spin it is braked by a second.
pub fn swivel_friction_torque(friction: f64, inertia: f64, spin: f64, dt: f64) -> f64 {
    if !(friction.is_finite() && inertia.is_finite() && spin.is_finite() && inertia > 0.0) {
        return 0.0;
    }
    let friction = friction.max(0.0);
    let rate = if dt > 0.0 { friction.min(1.0 / dt) } else { friction };
    -rate * inertia * spin
}

// --- the Torsion Spring and the Steering Wheel ---------------------------------------------------------------------------

/// `docs`: "Max Angle".
pub const TORSION_LABEL: &str = "simulated.torsion_spring.angle_limit";
/// `assumed`: 1 to 360 degrees either way, 90 to start (`rules::torsion_spring::DEFAULT_LIMIT`).
pub const TORSION_MIN: i32 = 1;
pub const TORSION_MAX: i32 = 360;
pub const TORSION_DEFAULT: i32 = 90;

/// This port's line ("Max Angle"): the Steering Wheel's panel has no name of its own in the mod's texts.
pub const STEERING_LABEL: &str = "simulated.steering_wheel.angle_limit";
/// Where the wheel keeps it: not `ScrollValue`, which is the angle a click turns it by (the valve handle's, 45).
pub const STEERING_KEY: &str = "MaxAngle";
/// `assumed`: 45 to 720 degrees either way (a click turns it 45), 90 to start.
pub const STEERING_MIN: i32 = 45;
pub const STEERING_MAX: i32 = 720;
pub const STEERING_DEFAULT: i32 = 90;

/// What a comparator reads from a Steering Wheel at `angle` with its limit at `max` (`docs`: "The output Signal is
/// proportional to the configured maximum Angle"): 0 to 15.
pub fn steering_signal(angle: i32, max: i32) -> i32 {
    let max = max.max(1);
    ((angle.unsigned_abs().min(max as u32) as f32 / max as f32) * 15.0).round() as i32
}

/// A panel's number kept within `min..=max`, `default` when it was never set.
pub fn setting(value: Option<i32>, min: i32, max: i32, default: i32) -> i32 {
    value.map_or(default, |v| v.clamp(min, max))
}

// --- the Wheel Mount ------------------------------------------------------------------------------------------------------

/// `docs`: "Suspension Strength".
pub const SUSPENSION_LABEL: &str = "offroad.scroll_option.suspension_strength";
/// `assumed`: 1 to 50; 10 to start (`measured`: the default `ScrollValue`).
pub const SUSPENSION_MIN: i32 = 1;
pub const SUSPENSION_MAX: i32 = 50;

// --- the Accumulator and the Inductor ---------------------------------------------------------------------------------------

/// This port's line ("Interval").
pub const INTERVAL_LABEL: &str = "simulated.redstone_diode.interval";

// --- the sensors ---------------------------------------------------------------------------------------------------------------

/// This port's lines: the Altitude Sensor's heights and which way its signal rises.
pub const ALTITUDE_LOW_LABEL: &str = "simulated.altitude_sensor.min_height";
pub const ALTITUDE_HIGH_LABEL: &str = "simulated.altitude_sensor.max_height";
pub const ALTITUDE_WAY_LABEL: &str = "simulated.altitude_sensor.direction";
pub const ALTITUDE_WAYS: [&str; 2] = ["simulated.altitude_sensor.rising", "simulated.altitude_sensor.falling"];
pub const ALTITUDE_LOW: &str = "MinHeight";
pub const ALTITUDE_HIGH: &str = "MaxHeight";
pub const ALTITUDE_FALLING: &str = "Falling";
/// `assumed`: the overworld's build space, the whole of it to start (`rules::sensors::ALTITUDE_MIN`, `ALTITUDE_MAX`).
pub const ALTITUDE_FLOOR: i32 = -64;
pub const ALTITUDE_CEILING: i32 = 320;

/// `docs`: "Max Speed"; `assumed`: 1 to 64 blocks a second, 15 to start (`rules::sensors::MAX_SPEED`).
pub const VELOCITY_LABEL: &str = "simulated.velocity_sensor.description";
pub const VELOCITY_MIN: i32 = 1;
pub const VELOCITY_MAX: i32 = 64;
pub const VELOCITY_DEFAULT: i32 = 15;
/// This port's line ("Output Side"); `docs`: its options "Away" and "Towards", away to start.
pub const VELOCITY_SIDE_LABEL: &str = "simulated.velocity_sensor.output_side";
pub const VELOCITY_SIDES: [&str; 2] = ["simulated.velocity_sensor.selection.away", "simulated.velocity_sensor.selection.towards"];
/// The key the side was kept under before it had a panel (a Wrench switched it), kept.
pub const VELOCITY_TOWARDS: &str = "Towards";

/// This port's lines: the Gimbal Sensor's angle of full signal and its output direction. `assumed`: 1 to 90 degrees,
/// 45 to start (`rules::sensors::MAX_TILT_DEGREES`).
pub const GIMBAL_LABEL: &str = "simulated.gimbal_sensor.max_angle";
pub const GIMBAL_MIN: i32 = 1;
pub const GIMBAL_MAX: i32 = 90;
pub const GIMBAL_DEFAULT: i32 = 45;
pub const GIMBAL_WAY_LABEL: &str = "simulated.gimbal_sensor.direction";
pub const GIMBAL_WAYS: [&str; 2] = ["simulated.gimbal_sensor.downhill", "simulated.gimbal_sensor.uphill"];
pub const GIMBAL_INVERTED: &str = "Inverted";

/// `docs`: "Max Detection Distance"; `config`: up to `blocks.optical_sensor_max_range` (`AirshipConfig::optical_top`, 15 by
/// default); `assumed`: from 1 block, 15 to start (`rules::sensors::OPTICAL_RANGE`), or the top when that is lower.
pub const OPTICAL_LABEL: &str = "simulated.optical_sensor.max_length";
pub const OPTICAL_MIN: i32 = 1;
pub const OPTICAL_DEFAULT: i32 = 15;

/// `docs`: "Max Casting Distance", on the back; `config`: up to `blocks.laser_pointer_max_range` (`AirshipConfig::laser_top`,
/// 100 by default); `assumed`: from 1 block, 32 to start (`rules::sensors::LASER_RANGE`), or the top when that is lower.
pub const LASER_LABEL: &str = "simulated.laser_pointer.max_length";
pub const LASER_MIN: i32 = 1;
pub const LASER_DEFAULT: i32 = 32;

// --- the Modulating Linked Receiver ------------------------------------------------------------------------------------------

/// `docs`: "Minimum Range" and "Maximum Range" (its screen's lines), kept under the keys the port already used.
pub const RECEIVER_MIN_LABEL: &str = "simulated.gui.modulating_linked_receiver.minimum_range";
pub const RECEIVER_MAX_LABEL: &str = "simulated.gui.modulating_linked_receiver.maximum_range";
pub const RECEIVER_MIN: &str = "MinRange";
pub const RECEIVER_MAX: &str = "MaxRange";
/// `assumed`: 0 to 256 blocks (the link's range, `rules::redstone_link::LINK_RANGE`).
pub const RECEIVER_RANGE: i32 = 256;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_swivel_modes_lock_as_their_names_say() {
        assert!(swivel_locked(0, false) && !swivel_locked(0, true));
        assert!(!swivel_locked(1, false) && swivel_locked(1, true));
        assert!(swivel_locked(2, false) && swivel_locked(2, true));
        assert!(!swivel_locked(3, false) && !swivel_locked(3, true));
        // An unknown number is the default.
        assert!(swivel_locked(9, false));
        assert_eq!(SWIVEL_MODES.len(), 4);
    }

    #[test]
    fn swivel_friction_brakes_the_spin_and_never_past_stopping() {
        let t = swivel_friction_torque(0.3, 10.0, 2.0, 0.05);
        assert!((t + 0.3 * 10.0 * 2.0).abs() < 1e-12);
        assert_eq!(swivel_friction_torque(0.3, 10.0, 0.0, 0.05), 0.0);
        assert_eq!(swivel_friction_torque(0.3, 0.0, 3.0, 0.05), 0.0);
        assert_eq!(swivel_friction_torque(0.3, f64::NAN, 3.0, 0.05), 0.0);
        // None at all, and more than a step can carry: it stops, no further.
        assert_eq!(swivel_friction_torque(0.0, 10.0, 2.0, 0.05), 0.0);
        assert!((swivel_friction_torque(500.0, 10.0, 2.0, 0.05) + 10.0 * 2.0 / 0.05).abs() < 1e-9);
        // Its spin after a second of it alone: e^-0.3 of it.
        let (mut spin, inertia) = (1.0f64, 4.0);
        for _ in 0..20 {
            spin += swivel_friction_torque(0.3, inertia, spin, 0.05) / inertia * 0.05;
        }
        assert!((spin - (-0.3f64).exp()).abs() < 0.01, "{spin}");
    }

    #[test]
    fn the_steering_signal_is_its_share_of_the_set_limit() {
        assert_eq!(steering_signal(0, 90), 0);
        assert_eq!(steering_signal(45, 90), 8);
        assert_eq!(steering_signal(-90, 90), 15);
        assert_eq!(steering_signal(400, 90), 15);
        assert_eq!(steering_signal(90, 180), 8);
        assert_eq!(steering_signal(90, 0), 15);
    }

    #[test]
    fn a_setting_is_kept_in_its_range() {
        assert_eq!(setting(None, TORSION_MIN, TORSION_MAX, TORSION_DEFAULT), 90);
        assert_eq!(setting(Some(0), TORSION_MIN, TORSION_MAX, TORSION_DEFAULT), 1);
        assert_eq!(setting(Some(999), TORSION_MIN, TORSION_MAX, TORSION_DEFAULT), 360);
        assert_eq!(setting(Some(45), STEERING_MIN, STEERING_MAX, STEERING_DEFAULT), 45);
    }
}
