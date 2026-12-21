//! Simulated's Plunger Launcher (`simulated:plunger_launcher`): "Fires a rope-attached Plunger. Two fired Plungers
//! will connect and pull attached blocks together"; a sneaking click "Removes all rope-attached Plungers"; "No
//! Durability will be used. Instead, Air pressure is drained from the Tank" while wearing a Backtank (`docs`, its
//! tooltip). No game types: the glue is `machines/airship/joints/plungers.rs`.
//!
//! `adapted`: the original fires a plunger entity (`simulated:launched_plunger`); this port has no entity of its own,
//! so a shot is a ray from the eye up to the range, and the plunger sticks where it hits at once, on a world block or
//! a flying ship's block.
//!
//! `config` (Simulated's `equipment`, as the Cogtopia lab captured it): `maxPlungerLauncherShots` 100 (its durability),
//! `maxPlungerLauncherRange` 64. `assumed`: how fast two connected plungers reel together (2 blocks a second, never more
//! than a quarter block ahead of where the ends are), that they stop a block apart, and that a full backtank's air
//! is worth as many shots as the durability.

use crate::rules::airship_joints::ROPE_MIN;

pub const PLUNGER_LAUNCHER: &str = "simulated:plunger_launcher";
/// `equipment.maxPlungerLauncherShots` (config): the launcher's durability.
pub const MAX_SHOTS: u32 = 100;
/// `equipment.maxPlungerLauncherRange` (config), blocks.
pub const RANGE: f64 = 64.0;
/// `assumed`: the rope between two plungers shortens this much a tick (2 blocks a second)...
pub const REEL_PER_TICK: f64 = 0.1;
/// `assumed`: ...but never more than this far shorter than the ends are apart, so it pulls without snapping.
pub const REEL_LEAD: f64 = 0.25;

/// The air a shot drains from a worn backtank holding `max_air` when full (`assumed`: a full tank is worth the
/// launcher's durability).
pub fn backtank_cost(max_air: i32) -> i32 {
    (max_air / MAX_SHOTS as i32).max(1)
}

/// The rope's length after a tick of reeling, its ends `distance` apart.
pub fn reel(length: f64, distance: f64) -> f64 {
    let next = (length - REEL_PER_TICK).max(distance - REEL_LEAD).max(ROPE_MIN).min(length);
    if next.is_finite() { next } else { length }
}

/// What a shot does with the plunger it fires.
#[derive(Clone, Debug, PartialEq)]
pub enum Shot<A> {
    /// It waits for the next one.
    Waiting(A),
    /// It connects to the one that waited.
    Connected(A, A),
}

/// A plunger `new` fired while `waiting` (the player's last unconnected one) waits.
pub fn shoot<A>(waiting: Option<A>, new: A) -> Shot<A> {
    match waiting {
        Some(first) => Shot::Connected(first, new),
        None => Shot::Waiting(new),
    }
}

/// Which hit a shot takes: the nearer of the world's and a ship's (distances along the ray), each within range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    World,
    Ship,
}

pub fn nearer(world: Option<f64>, ship: Option<f64>) -> Option<Hit> {
    let ok = |d: Option<f64>| d.filter(|d| d.is_finite() && *d <= RANGE);
    match (ok(world), ok(ship)) {
        (Some(w), Some(s)) => Some(if s < w { Hit::Ship } else { Hit::World }),
        (Some(_), None) => Some(Hit::World),
        (None, Some(_)) => Some(Hit::Ship),
        (None, None) => None,
    }
}

/// What the shots so far do to the launcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    Damaged(u32),
    Broken,
}

pub fn wear(damage: u32, shots: u32) -> Wear {
    let total = damage.saturating_add(shots);
    if total >= MAX_SHOTS { Wear::Broken } else { Wear::Damaged(total) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_shots_connect_and_a_third_waits_again() {
        assert_eq!(shoot(None, 1), Shot::Waiting(1));
        assert_eq!(shoot(Some(1), 2), Shot::Connected(1, 2));
    }

    #[test]
    fn the_rope_reels_in_at_two_blocks_a_second_and_stops_a_block_apart() {
        assert!((reel(10.0, 10.0) - 9.9).abs() < 1e-12);
        // The ends lag: it waits for them a quarter block ahead.
        assert!((reel(9.0, 12.0) - 9.0).abs() < 1e-12);
        assert!((reel(11.9, 12.0) - 11.8).abs() < 1e-12);
        assert_eq!(reel(1.0, 1.0), 1.0);
        assert_eq!(reel(1.05, 0.5), 1.0);
    }

    #[test]
    fn the_nearer_hit_within_range_wins() {
        assert_eq!(nearer(Some(10.0), Some(5.0)), Some(Hit::Ship));
        assert_eq!(nearer(Some(4.0), Some(5.0)), Some(Hit::World));
        assert_eq!(nearer(Some(70.0), None), None);
        assert_eq!(nearer(None, Some(64.0)), Some(Hit::Ship));
        assert_eq!(nearer(None, None), None);
    }

    #[test]
    fn a_hundred_shots_break_it_and_a_tank_pays_instead() {
        assert_eq!(wear(98, 1), Wear::Damaged(99));
        assert_eq!(wear(99, 1), Wear::Broken);
        assert_eq!(backtank_cost(1500), 15);
        assert_eq!(backtank_cost(50), 1);
    }
}
