//! Simulated's Redstone Accumulator and Redstone Inductor (`simulated:redstone_accumulator`,
//! `simulated:redstone_inductor`): two diodes that hold an analog signal and change it a level at a
//! time. The game glue is `machines/sim_diodes.rs`.
//!
//! What the mod says (`docs`: their ponder scenes, `data`: their block states):
//! - The Accumulator "stores an analog signal that can be modified over time": signals at its back
//!   raise its output, signals from its sides lower it, and its value panel sets the rate of change
//!   ("Input Delay"), up to an hour. Its states are `facing`, `powered` (the back), `side_powered`
//!   and `powering` (it gives a signal).
//! - The Inductor "outputs an analog signal that changes over time to match its input"; its value
//!   panel sets the rate, up to an hour, and it copies or inverts (`Copy`, `Invert`; the state's
//!   `inverted`). Its states are `facing`, `inverted` and `powered`.
//!
//! `assumed`, for the README:
//! - Each step is one level, once per interval while there is something to do; the interval runs
//!   from the moment there is, and starts again when there is nothing to do.
//! - The Accumulator's back and sides together cancel out (it holds); the strength of a signal
//!   doesn't matter, only that there is one.
//! - The interval is 10 ticks unless set (`DEFAULT_DELAY`), and is set by the Pulse Repeater's
//!   steps (`diodes::STEPS`: 2 ticks to an hour).
//! - An inverted Inductor aims for 15 less its input; its `powered` shows that its output is above 0.
//! - Like Create's diodes, the input is the side `facing` names and the output the opposite side.

use crate::Dir;

/// The interval between two steps when none is set (`assumed`), in ticks.
pub const DEFAULT_DELAY: i32 = 10;
/// The strongest signal.
pub const MAX: i32 = 15;

/// What an Accumulator's inputs ask of it: up (its back), down (its sides), or nothing.
pub fn accumulator_direction(back: bool, sides: bool) -> i32 {
    match (back, sides) {
        (true, false) => 1,
        (false, true) => -1,
        _ => 0,
    }
}

/// The level an Inductor aims for: its input, or 15 less it when inverted.
pub fn inductor_target(input: i32, inverted: bool) -> i32 {
    let input = input.clamp(0, MAX);
    if inverted { MAX - input } else { input }
}

/// Which way an Inductor at `value` moves towards `target`: -1, 0 or 1.
pub fn inductor_direction(value: i32, target: i32) -> i32 {
    (target - value).signum()
}

/// One tick of a diode that steps `value` by `direction` once every `delay` ticks: the new value
/// and count. `count` is the ticks the present wish has lasted; nothing to do (a direction of 0,
/// or the value already at its end) sets it back to 0.
pub fn step(value: i32, count: i32, direction: i32, delay: i32) -> (i32, i32) {
    let value = value.clamp(0, MAX);
    let next = (value + direction).clamp(0, MAX);
    if next == value {
        return (value, 0);
    }
    let count = count.max(0) + 1;
    if count >= delay.max(1) { (next, 0) } else { (value, count) }
}

/// The two sides of a diode facing `facing` (its back is `facing`, its front the opposite).
pub fn sides(facing: Dir) -> [Dir; 2] {
    match facing {
        Dir::North | Dir::South => [Dir::West, Dir::East],
        _ => [Dir::North, Dir::South],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `ticks` ticks of a diode from `value` asking `direction`, and answers the values seen.
    fn run(mut value: i32, direction: impl Fn(i32) -> i32, delay: i32, ticks: usize) -> Vec<i32> {
        let mut count = 0;
        let mut seen = Vec::new();
        for _ in 0..ticks {
            (value, count) = step(value, count, direction(value), delay);
            seen.push(value);
        }
        seen
    }

    #[test]
    fn the_back_charges_an_accumulator_a_level_each_interval_and_it_holds_what_it_has() {
        let up = accumulator_direction(true, false);
        let seen = run(0, |_| up, 10, 40);
        assert_eq!(seen[8], 0);
        assert_eq!(seen[9], 1);
        assert_eq!(seen[19], 2);
        assert_eq!(seen[39], 4);
        // Nothing at its inputs: it holds.
        let hold = accumulator_direction(false, false);
        assert_eq!(run(4, |_| hold, 10, 100), vec![4; 100]);
        // Both at once cancel out.
        assert_eq!(accumulator_direction(true, true), 0);
    }

    #[test]
    fn the_sides_discharge_an_accumulator_down_to_nothing() {
        let down = accumulator_direction(false, true);
        let seen = run(3, |_| down, 2, 20);
        assert_eq!(seen[1], 2);
        assert_eq!(seen[5], 0);
        assert_eq!(*seen.last().unwrap(), 0);
        // Full: it stays at 15 however long the back is powered.
        let up = accumulator_direction(true, false);
        assert_eq!(*run(14, |_| up, 2, 50).last().unwrap(), 15);
    }

    #[test]
    fn an_inductor_follows_its_input_a_level_at_a_time() {
        let target = inductor_target(12, false);
        let seen = run(0, |v| inductor_direction(v, target), 10, 200);
        // Twelve intervals of ten ticks to get there, then it stays.
        assert_eq!(seen[9], 1);
        assert_eq!(seen[59], 6);
        assert_eq!(seen[119], 12);
        assert_eq!(seen[199], 12);
        // And down again when the input drops.
        let seen = run(12, |v| inductor_direction(v, inductor_target(4, false)), 10, 200);
        assert_eq!(seen[9], 11);
        assert_eq!(seen[79], 4);
        assert_eq!(seen[199], 4);
    }

    #[test]
    fn an_inverted_inductor_aims_for_fifteen_less_its_input() {
        assert_eq!(inductor_target(0, true), 15);
        assert_eq!(inductor_target(15, true), 0);
        assert_eq!(inductor_target(4, true), 11);
        assert_eq!(inductor_target(40, false), 15);
        let seen = run(0, |v| inductor_direction(v, inductor_target(0, true)), 2, 40);
        assert_eq!(seen[29], 15);
    }

    #[test]
    fn a_wish_that_stops_starts_its_interval_again() {
        // Five ticks up, then nothing, then up again: the second wish waits a whole interval.
        let (mut value, mut count) = (0, 0);
        for _ in 0..5 {
            (value, count) = step(value, count, 1, 10);
        }
        assert_eq!((value, count), (0, 5));
        (value, count) = step(value, count, 0, 10);
        assert_eq!((value, count), (0, 0));
        for _ in 0..9 {
            (value, count) = step(value, count, 1, 10);
        }
        assert_eq!(value, 0);
        (value, _) = step(value, count, 1, 10);
        assert_eq!(value, 1);
    }

    #[test]
    fn the_sides_are_across_the_facing() {
        assert_eq!(sides(Dir::North), [Dir::West, Dir::East]);
        assert_eq!(sides(Dir::East), [Dir::North, Dir::South]);
    }
}
