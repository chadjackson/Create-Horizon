//! Simulated's Directional Gearshift and Analog Transmission (`simulated:directional_gearshift`,
//! `simulated:analog_transmission`). The game glue is `machines/sim_gearshift.rs`; how they join a
//! network is `Kind::clutch`, `Kind::Shaft`, `Kind::gearshift` and `Kind::transmission`.
//!
//! What the mod says (`docs`: their ponder scenes, `data`: their block states):
//! - The Directional Gearshift ("Controlling rotational direction"): unpowered it relays no
//!   rotation; with its straight side powered it relays it; with its reverse side powered it
//!   reverses it; with both powered it stops relaying. Its states are `facing`, `axis_along_first`
//!   (Create's directional axis blocks': the shaft runs across the facing) and `left_powered`,
//!   `right_powered`.
//! - The Analog Transmission ("Controlling rotational speed"): unpowered it is an Encased Cogwheel;
//!   an analog signal slows its cogwheel against its shaft, more for a stronger signal ("10 RPM",
//!   then "4 RPM" in the scene); driven through its cogwheel it speeds the shaft up instead ("64
//!   RPM"); at a full signal, or where it would break for speed ("Too Fast"), the shaft and the
//!   cogwheel let go of each other and turn on their own. Its states are `axis` and `powered`.
//!
//! `assumed`, for the README:
//! - The cogwheel turns at (16 - signal)/16 of the shaft: the scene's numbers for a 16 RPM input
//!   (signal 6 gives 10 RPM, 12 gives 4, and 4 RPM in through the cogwheel at signal 12 gives 64).
//! - The straight side is the left one seen from the front with the shaft upright (`left_powered`),
//!   the reverse side the right one.
//! - Let go, the cogwheel stands still and meshes with nothing; the shaft turns on.

use crate::rules::fluid_pipe::valve_rotation_axis;
use crate::{Axis, Dir, Kind};

/// What a Directional Gearshift does with the rotation through it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relay {
    /// Unpowered, or powered on both sides: nothing passes (a powered clutch).
    Cut,
    /// The straight side powered: a shaft.
    Straight,
    /// The reverse side powered: the far end turns the other way (a powered gearshift).
    Reverse,
}

/// The gearshift's relay for its two sides' signals.
pub fn relay(left_powered: bool, right_powered: bool) -> Relay {
    match (left_powered, right_powered) {
        (true, false) => Relay::Straight,
        (false, true) => Relay::Reverse,
        _ => Relay::Cut,
    }
}

/// The axis of a Directional Gearshift's shaft: across its facing, as `axis_along_first` picks
/// (Create's `DirectionalAxisKineticBlock`).
pub fn shaft_axis(facing: Dir, along_first: bool) -> Axis {
    valve_rotation_axis(facing, along_first)
}

fn positive(axis: Axis) -> Dir {
    match axis {
        Axis::X => Dir::East,
        Axis::Y => Dir::Up,
        Axis::Z => Dir::South,
    }
}

fn cross(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The gearshift's left and right sides: across both its facing and its shaft. Left is the left
/// of someone looking at its front with the shaft's positive end up (`facing` × up).
pub fn sides(facing: Dir, along_first: bool) -> (Dir, Dir) {
    let up = positive(shaft_axis(facing, along_first)).normal();
    let left = Dir::from_normal(cross(facing.normal(), up)).unwrap_or(Dir::Up);
    (left, left.opposite())
}

/// The gearshift as its network sees it.
pub fn gearshift_kind(axis: Axis, relay: Relay) -> Kind {
    match relay {
        Relay::Cut => Kind::clutch(axis),
        Relay::Straight => Kind::Shaft(axis),
        Relay::Reverse => Kind::gearshift(axis),
    }
}

/// The share of the shaft's speed a transmission's cogwheel turns at, in sixteenths, for `signal`;
/// `None` at a full signal, where they let go.
pub fn transmission_slow(signal: i32) -> Option<u8> {
    let signal = signal.clamp(0, 15);
    (signal < 15).then(|| (16 - signal) as u8)
}

/// The transmission as its network sees it: its cogwheel geared to its shaft, or a bare shaft once
/// they let go.
pub fn transmission_kind(axis: Axis, signal: i32) -> Kind {
    match transmission_slow(signal) {
        Some(slow) => Kind::transmission(axis, slow),
        None => Kind::Shaft(axis),
    }
}

/// How fast the transmission's cogwheel turns when its shaft turns at `rpm`: 0 once let go.
pub fn cog_speed(rpm: f32, signal: i32, slipped: bool) -> f32 {
    match transmission_slow(signal) {
        Some(slow) if !slipped => rpm * f32::from(slow) / 16.0,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{Node, Pos, solve};

    fn motor(facing: Dir, rpm: f32) -> Node {
        Node { kind: Kind::Motor(facing), generated: rpm, capacity: 16384.0, impact: 0.0 }
    }

    #[test]
    fn the_gearshift_cuts_relays_or_reverses_by_which_side_is_powered() {
        assert_eq!(relay(false, false), Relay::Cut);
        assert_eq!(relay(true, false), Relay::Straight);
        assert_eq!(relay(false, true), Relay::Reverse);
        assert_eq!(relay(true, true), Relay::Cut);
        // A motor west of a gearshift along x, a shaft east of it.
        let speeds = |relay| {
            let nodes: BTreeMap<Pos, Node> = [
                ([0, 0, 0], motor(Dir::East, 32.0)),
                ([1, 0, 0], Node::passive(gearshift_kind(Axis::X, relay))),
                ([2, 0, 0], Node::passive(Kind::Shaft(Axis::X))),
            ]
            .into_iter()
            .collect();
            solve(&nodes).speeds[&[2, 0, 0]]
        };
        assert_eq!(speeds(Relay::Cut), 0.0);
        assert_eq!(speeds(Relay::Straight), 32.0);
        assert_eq!(speeds(Relay::Reverse), -32.0);
    }

    #[test]
    fn its_sides_are_across_its_facing_and_its_shaft() {
        // Facing north with the shaft upright: the left is east, as seen from the north.
        let (facing, along) = (Dir::North, false);
        assert_eq!(shaft_axis(facing, along), Axis::Y);
        assert_eq!(sides(facing, along), (Dir::East, Dir::West));
        // The shaft along x: up and down are its sides.
        assert_eq!(shaft_axis(Dir::North, true), Axis::X);
        let (left, right) = sides(Dir::North, true);
        assert_eq!((left.axis(), right), (Axis::Y, left.opposite()));
        // Every placement has two sides, across both.
        for facing in Dir::ALL {
            for along in [false, true] {
                let axis = shaft_axis(facing, along);
                let (left, right) = sides(facing, along);
                assert_ne!(left.axis(), axis);
                assert_ne!(left.axis(), facing.axis());
                assert_eq!(right, left.opposite());
            }
        }
    }

    #[test]
    fn a_signal_slows_the_cogwheel_by_sixteenths_and_a_full_one_lets_go() {
        assert_eq!(transmission_slow(0), Some(16));
        assert_eq!(transmission_slow(6), Some(10));
        assert_eq!(transmission_slow(14), Some(2));
        assert_eq!(transmission_slow(15), None);
        // The ponder's numbers from a 16 RPM shaft.
        assert_eq!(cog_speed(16.0, 6, false), 10.0);
        assert_eq!(cog_speed(16.0, 12, false), 4.0);
        assert_eq!(cog_speed(16.0, 15, false), 0.0);
        assert_eq!(cog_speed(16.0, 6, true), 0.0);
        assert_eq!(transmission_kind(Axis::Y, 15), Kind::Shaft(Axis::Y));
    }

    /// A motor on the shaft (below), the transmission, and a small cogwheel beside it.
    fn through_the_shaft(signal: i32, rpm: f32) -> (f32, f32, Vec<Pos>) {
        let nodes: BTreeMap<Pos, Node> = [
            ([0, -1, 0], motor(Dir::Up, rpm)),
            ([0, 0, 0], Node::passive(transmission_kind(Axis::Y, signal))),
            ([1, 0, 0], Node::passive(Kind::Cogwheel(Axis::Y))),
        ]
        .into_iter()
        .collect();
        let s = solve(&nodes);
        (s.speeds[&[0, 0, 0]], s.speeds[&[1, 0, 0]], s.slipped)
    }

    /// A motor turning a small cogwheel that meshes with the transmission's, and a shaft out of
    /// the transmission's top.
    fn through_the_cog(signal: i32, rpm: f32) -> (f32, f32, Vec<Pos>, Vec<Pos>) {
        let nodes: BTreeMap<Pos, Node> = [
            ([1, -1, 0], motor(Dir::Up, rpm)),
            ([1, 0, 0], Node::passive(Kind::Cogwheel(Axis::Y))),
            ([0, 0, 0], Node::passive(transmission_kind(Axis::Y, signal))),
            ([0, 1, 0], Node::passive(Kind::Shaft(Axis::Y))),
        ]
        .into_iter()
        .collect();
        let s = solve(&nodes);
        (s.speeds[&[1, 0, 0]], s.speeds[&[0, 1, 0]], s.slipped, s.breaks)
    }

    #[test]
    fn driven_through_its_shaft_the_cogwheel_slows_down() {
        // Unpowered: an Encased Cogwheel (the neighbour turns the other way at the same speed).
        assert_eq!(through_the_shaft(0, 16.0).1, -16.0);
        assert_eq!(through_the_shaft(6, 16.0).1, -10.0);
        assert_eq!(through_the_shaft(12, 16.0).1, -4.0);
        // Full signal: the cogwheel lets go and the neighbour stands still.
        let (shaft, cog, _) = through_the_shaft(15, 16.0);
        assert_eq!((shaft, cog), (16.0, 0.0));
    }

    #[test]
    fn driven_through_its_cogwheel_the_shaft_speeds_up_until_it_would_be_too_fast() {
        let (cog, shaft, slipped, breaks) = through_the_cog(12, 16.0);
        assert_eq!((cog, shaft), (16.0, -64.0));
        assert!(slipped.is_empty() && breaks.is_empty());
        // 16 RPM through a 2/16 gear would be 128; 64 RPM would be 512: it lets go, nothing breaks.
        assert_eq!(through_the_cog(14, 16.0).1, -128.0);
        let (cog, shaft, slipped, breaks) = through_the_cog(14, 64.0);
        assert_eq!((cog, shaft), (64.0, 0.0));
        assert_eq!(slipped, vec![[0, 0, 0]]);
        assert!(breaks.is_empty());
    }
}
