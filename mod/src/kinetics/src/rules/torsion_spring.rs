//! Simulated's Torsion Spring (`simulated:torsion_spring`): the rules, with no game types. The glue is
//! `machines/torsion_spring.rs`.
//!
//! What it does (`docs`, its ponder): "Torsion Springs relay rotation within a set range of angles"; "When the input
//! stops rotating, the Spring returns to its starting angle"; "The angle limit can be configured on the value panel";
//! "When powered by Redstone, Torsion Springs will not spring back"; "Redstone Comparators can be used to read the
//! current angle of the spring". Its back is the input, its front the output shaft (`docs`: "Output Shaft").
//!
//! The angle is in degrees from where it started, signed by the way the output has turned; it moves by Create's
//! `convertToAngular` (0.3 degrees a tick per RPM) while rotation passes through.

/// The block (and its item).
pub const ID: &str = "simulated:torsion_spring";
/// `config` (`kinetics.stressValues.v2.impact.torsion_spring`): stress units per RPM while it relays.
pub const IMPACT: f32 = 16.0;
/// `config` (`kinetics.stressValues.v2.capacity.torsion_spring`): stress units per RPM while it springs back.
pub const CAPACITY: f32 = 8.0;
/// `assumed`: the angle limit either way, in degrees (its value panel, which sets it, isn't ported).
pub const DEFAULT_LIMIT: f32 = 90.0;
/// `assumed`: how fast it springs back, in RPM (slower near the start, so it stops on it).
pub const RETURN_RPM: f32 = 32.0;
/// Angles closer to the start than this are the start.
const EPSILON: f32 = 1e-3;

/// Create's `convertToAngular`: degrees a tick at `rpm`.
pub fn degrees_per_tick(rpm: f32) -> f32 {
    rpm * 360.0 / 60.0 / 20.0
}

/// What the spring is this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Input and output turn as one (a shaft through it).
    Pass,
    /// At its limit while the input pushes on: the output is let go of (a disengaged clutch).
    Limit,
    /// The input has stopped: the output turns back toward the start at this many RPM, driven by the spring.
    Return(f32),
    /// The input has stopped and it is powered: the output stays where it is.
    Hold,
}

/// The mode for a tick. `angle` is where it is, `input` the speed of the shaft behind it, `sign` how the output turns
/// for the input's sign (+1 or -1, as learnt while it relays), `powered` its redstone, `limit` its limit.
pub fn mode(angle: f32, input: f32, sign: f32, powered: bool, limit: f32) -> Mode {
    if input != 0.0 && input.is_finite() {
        let step = degrees_per_tick(input) * sign;
        // Within the range, or turning back into it: rotation passes through.
        if angle.abs() < limit - EPSILON || angle * step < 0.0 {
            return Mode::Pass;
        }
        return Mode::Limit;
    }
    if powered {
        return Mode::Hold;
    }
    if angle.abs() <= EPSILON {
        return Mode::Pass;
    }
    // Never past the start: at most what brings it back in one tick.
    let rpm = RETURN_RPM.min(angle.abs() / degrees_per_tick(1.0));
    Mode::Return(-angle.signum() * rpm)
}

/// The angle after a tick in `mode`, the output having turned at `own` RPM.
pub fn advance(angle: f32, mode: Mode, own: f32, limit: f32) -> f32 {
    let next = match mode {
        Mode::Pass => (angle + degrees_per_tick(own)).clamp(-limit, limit),
        // Springing back it is the spring that drives: it turns as far as it set out to (`own`, the network's answer,
        // may still be last tick's, and stopped it one step short of the start).
        Mode::Return(rpm) => {
            let n = angle + degrees_per_tick(rpm);
            // It springs back to the start and no further.
            if n * angle <= 0.0 { 0.0 } else { n }
        }
        Mode::Limit | Mode::Hold => angle,
    };
    if !next.is_finite() {
        angle
    } else if next.abs() <= EPSILON {
        0.0
    } else {
        next
    }
}

/// The output's turning sign for the input's, learnt while it relays: `own` and `input` both turning.
pub fn learnt_sign(previous: f32, own: f32, input: f32) -> f32 {
    if own != 0.0 && input != 0.0 { (own * input).signum() } else if previous < 0.0 { -1.0 } else { 1.0 }
}

/// What a comparator reads (`docs`): the angle's share of the limit, 0 to 15.
pub fn comparator(angle: f32, limit: f32) -> i32 {
    if limit <= 0.0 || !angle.is_finite() {
        return 0;
    }
    ((angle.abs().min(limit) / limit) * 15.0).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_passes_through_within_the_range_and_stops_at_the_limit() {
        assert_eq!(degrees_per_tick(16.0), 4.8);
        assert_eq!(mode(0.0, 16.0, 1.0, false, 90.0), Mode::Pass);
        let mut a = 0.0;
        for _ in 0..30 {
            let m = mode(a, 16.0, 1.0, false, 90.0);
            a = advance(a, m, if m == Mode::Pass { 16.0 } else { 0.0 }, 90.0);
        }
        assert_eq!(a, 90.0);
        assert_eq!(mode(a, 16.0, 1.0, false, 90.0), Mode::Limit);
        // The other way turns it back into the range.
        assert_eq!(mode(a, -16.0, 1.0, false, 90.0), Mode::Pass);
        // The learnt sign matters: an output that turns against the input reaches the other limit.
        assert_eq!(mode(-90.0, 16.0, -1.0, false, 90.0), Mode::Limit);
        assert_eq!(learnt_sign(1.0, -16.0, 16.0), -1.0);
        assert_eq!(learnt_sign(-1.0, 0.0, 16.0), -1.0);
    }

    #[test]
    fn with_the_input_stopped_it_springs_back_to_the_start_unless_powered() {
        assert_eq!(mode(90.0, 0.0, 1.0, true, 90.0), Mode::Hold);
        assert_eq!(advance(90.0, Mode::Hold, 0.0, 90.0), 90.0);
        let mut a = 90.0;
        let mut ticks = 0;
        while a != 0.0 && ticks < 100 {
            let m = mode(a, 0.0, 1.0, false, 90.0);
            let Mode::Return(rpm) = m else { panic!("{m:?}") };
            assert!(rpm < 0.0 && rpm >= -RETURN_RPM);
            a = advance(a, m, rpm, 90.0);
            assert!(a >= 0.0);
            ticks += 1;
        }
        assert_eq!(a, 0.0);
        // 90 degrees at 32 RPM (9.6 degrees a tick): 10 ticks, the last one shorter.
        assert_eq!(ticks, 10);
        assert_eq!(mode(0.0, 0.0, 1.0, false, 90.0), Mode::Pass);
        assert_eq!(advance(-5.0, Mode::Return(32.0), 32.0, 90.0), 0.0);
    }

    #[test]
    fn a_comparator_reads_the_angles_share_of_the_limit() {
        assert_eq!(comparator(0.0, 90.0), 0);
        assert_eq!(comparator(45.0, 90.0), 8);
        assert_eq!(comparator(-90.0, 90.0), 15);
        assert_eq!(comparator(120.0, 90.0), 15);
        assert_eq!(comparator(f32::NAN, 90.0), 0);
    }
}
