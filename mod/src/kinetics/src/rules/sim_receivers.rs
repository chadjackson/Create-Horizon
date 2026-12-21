//! Simulated's Directional Linked Receiver and Modulating Linked Receiver
//! (`simulated:directional_linked_receiver`, `simulated:modulating_linked_receiver`): receivers on
//! the Redstone Link's frequencies (`rules::redstone_link`) whose signal depends on where the
//! transmitters are. The game glue is `machines/sim_receivers.rs`.
//!
//! What the mod says (`docs`: their ponder scenes; `data`: their block states, `facing` and
//! `powered`):
//! - Directional: it "can detect the angle to other nearby Redstone Links"; a link straight in
//!   front is received at full strength, a shallower angle gives less, and none from behind it. It
//!   respects the links' item frequencies.
//! - Modulating: it "can detect the distance to other nearby Redstone Links"; its configuration sets
//!   a minimum and a maximum range. Within the minimum range a link is received at full strength,
//!   outside the maximum not at all, and in between in proportion. It respects the frequencies too.
//!
//! `assumed`, for the README:
//! - Distances and angles are measured between the blocks' centres; "nearby" is the Redstone
//!   Link's own range (256 blocks); the strongest of the transmitters it hears wins.
//! - Directional: the strength falls in a straight line with the angle off its facing, from the
//!   transmitter's full signal at 0° to nothing at 90° (rounded to the nearest level).
//! - Modulating: in between, the strength falls in a straight line with the distance (rounded); its
//!   ranges start at 2 and 16 blocks, and step through [`RANGES`].

use crate::rules::redstone_link::{LINK_RANGE, MAX_SIGNAL};

/// The ranges a Modulating Linked Receiver's minimum and maximum step through (`assumed`).
pub const RANGES: [i32; 10] = [0, 1, 2, 4, 8, 16, 32, 64, 128, 256];
/// Its ranges when placed (`assumed`).
pub const DEFAULT_MIN: i32 = 2;
pub const DEFAULT_MAX: i32 = 16;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn in_range(distance: f64) -> bool {
    distance < LINK_RANGE as f64
}

fn level(strength: f64) -> i32 {
    // A hair over, so a half that float error left just under still rounds up.
    ((strength + 1e-9).round() as i32).clamp(0, MAX_SIGNAL)
}

/// What a Directional Linked Receiver at `at` facing `facing` (a unit vector) hears from a
/// transmitter at `from` giving `transmit`.
pub fn directional(at: [f64; 3], facing: [f64; 3], from: [f64; 3], transmit: i32) -> i32 {
    let to = sub(from, at);
    let distance = length(to);
    if transmit <= 0 || !in_range(distance) {
        return 0;
    }
    if distance < 1e-6 {
        return transmit.min(MAX_SIGNAL);
    }
    let cos = (to[0] * facing[0] + to[1] * facing[1] + to[2] * facing[2]) / distance / length(facing).max(1e-9);
    let angle = cos.clamp(-1.0, 1.0).acos();
    let share = 1.0 - angle / std::f64::consts::FRAC_PI_2;
    if share <= 0.0 { 0 } else { level(f64::from(transmit) * share) }
}

/// What a Modulating Linked Receiver at `at` with ranges `min` and `max` hears from a transmitter
/// at `from` giving `transmit`.
pub fn modulating(at: [f64; 3], min: i32, max: i32, from: [f64; 3], transmit: i32) -> i32 {
    let distance = length(sub(from, at));
    if transmit <= 0 || !in_range(distance) {
        return 0;
    }
    let (min, max) = (f64::from(min.max(0)), f64::from(max.max(0)));
    if distance <= min {
        return transmit.min(MAX_SIGNAL);
    }
    if distance > max || max <= min {
        return 0;
    }
    level(f64::from(transmit) * (max - distance) / (max - min))
}

/// The strongest of what each transmitter gives a receiver (`hear` is one transmitter's share).
pub fn strongest(transmitters: &[([f64; 3], i32)], hear: impl Fn([f64; 3], i32) -> i32) -> i32 {
    transmitters.iter().map(|(at, transmit)| hear(*at, *transmit)).max().unwrap_or(0).clamp(0, MAX_SIGNAL)
}

/// `v` turned by the unit quaternion `q` (x, y, z, w): a receiver's facing on a turned ship.
pub fn rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let u = [q[0], q[1], q[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let uv = cross(u, v);
    let uuv = cross(u, uv);
    [0, 1, 2].map(|i| v[i] + 2.0 * (q[3] * uv[i] + uuv[i]))
}

/// The next range a click sets, after `now`: up through [`RANGES`], round to the first again.
pub fn next_range(now: i32) -> i32 {
    RANGES.iter().copied().find(|r| *r > now).unwrap_or(RANGES[0])
}

/// The two ranges kept in order: a minimum stepped past the maximum takes the maximum along.
pub fn ordered(min: i32, max: i32) -> (i32, i32) {
    let min = min.clamp(0, LINK_RANGE as i32);
    let max = max.clamp(0, LINK_RANGE as i32);
    (min, max.max(min))
}

/// The two ranges after a value panel set one of them (`set_min` for the minimum): the other gives way when they
/// cross (`assumed`).
pub fn follow(min: i32, max: i32, set_min: bool) -> (i32, i32) {
    let (min, max) = (min.clamp(0, LINK_RANGE as i32), max.clamp(0, LINK_RANGE as i32));
    if min <= max {
        (min, max)
    } else if set_min {
        (min, min)
    } else {
        (max, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_set_past_the_other_takes_it_along() {
        assert_eq!(follow(4, 16, true), (4, 16));
        assert_eq!(follow(20, 16, true), (20, 20));
        assert_eq!(follow(20, 16, false), (16, 16));
        assert_eq!(follow(0, 999, false), (0, 256));
    }

    const AT: [f64; 3] = [0.5, 64.5, 0.5];
    const NORTH: [f64; 3] = [0.0, 0.0, -1.0];

    fn ahead(blocks: f64, sideways: f64) -> [f64; 3] {
        [AT[0] + sideways, AT[1], AT[2] - blocks]
    }

    #[test]
    fn straight_ahead_is_full_strength_and_a_shallower_angle_less() {
        assert_eq!(directional(AT, NORTH, ahead(10.0, 0.0), 15), 15);
        assert_eq!(directional(AT, NORTH, ahead(10.0, 0.0), 9), 9);
        // 45 degrees off: half.
        assert_eq!(directional(AT, NORTH, ahead(10.0, 10.0), 15), 8);
        // Nearly side on.
        assert_eq!(directional(AT, NORTH, ahead(1.0, 10.0), 15), 1);
        let a = directional(AT, NORTH, ahead(10.0, 2.0), 15);
        let b = directional(AT, NORTH, ahead(10.0, 6.0), 15);
        assert!(15 > a && a > b && b > 0, "{a} {b}");
    }

    #[test]
    fn nothing_from_beside_or_behind_or_out_of_range() {
        assert_eq!(directional(AT, NORTH, ahead(0.0, 5.0), 15), 0);
        assert_eq!(directional(AT, NORTH, ahead(-5.0, 0.0), 15), 0);
        assert_eq!(directional(AT, NORTH, ahead(-5.0, 1.0), 15), 0);
        assert_eq!(directional(AT, NORTH, ahead(300.0, 0.0), 15), 0);
        assert_eq!(directional(AT, NORTH, ahead(10.0, 0.0), 0), 0);
    }

    #[test]
    fn within_the_minimum_range_full_outside_the_maximum_nothing_and_in_proportion_between() {
        let at = |d: f64| modulating(AT, 4, 20, ahead(d, 0.0), 15);
        assert_eq!(at(1.0), 15);
        assert_eq!(at(4.0), 15);
        assert_eq!(at(12.0), 8);
        assert_eq!(at(16.0), 4);
        assert_eq!(at(20.0), 0);
        assert_eq!(at(21.0), 0);
        let mut last = 15;
        for d in 4..=20 {
            let now = at(f64::from(d));
            assert!(now <= last);
            last = now;
        }
        // A weaker transmitter scales down; a direction doesn't matter.
        assert_eq!(modulating(AT, 4, 20, ahead(0.0, 12.0), 10), 5);
        assert_eq!(modulating(AT, 4, 20, ahead(-12.0, 0.0), 15), 8);
    }

    #[test]
    fn the_strongest_transmitter_wins() {
        let links = [(ahead(10.0, 10.0), 15), (ahead(5.0, 0.0), 6), (ahead(-3.0, 0.0), 15)];
        assert_eq!(strongest(&links, |from, t| directional(AT, NORTH, from, t)), 8);
        assert_eq!(strongest(&[], |from, t| directional(AT, NORTH, from, t)), 0);
    }

    #[test]
    fn a_turned_ship_turns_the_facing() {
        let quarter = std::f64::consts::FRAC_PI_4;
        // A quarter turn about up takes north to west.
        let q = [0.0, quarter.sin(), 0.0, quarter.cos()];
        let west = rotate(q, NORTH);
        assert!((west[0] + 1.0).abs() < 1e-9 && west[2].abs() < 1e-9, "{west:?}");
        assert_eq!(rotate([0.0, 0.0, 0.0, 1.0], NORTH), NORTH);
        // A receiver facing north on that ship hears a link to its west.
        assert_eq!(directional(AT, west, [AT[0] - 10.0, AT[1], AT[2]], 15), 15);
    }

    #[test]
    fn the_ranges_step_up_and_round_and_stay_in_order() {
        assert_eq!(next_range(0), 1);
        assert_eq!(next_range(16), 32);
        assert_eq!(next_range(20), 32);
        assert_eq!(next_range(256), 0);
        assert_eq!(ordered(32, 16), (32, 32));
        assert_eq!(ordered(2, 16), (2, 16));
        assert_eq!(ordered(-1, 999), (0, 256));
    }
}
