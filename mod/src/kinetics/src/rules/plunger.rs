//! Simulated's Plunger Launcher (`simulated:plunger_launcher`): "Fires a rope-attached Plunger. Two fired Plungers
//! will connect and pull attached blocks together"; a sneaking click "Removes all rope-attached Plungers"; "No
//! Durability will be used. Instead, Air pressure is drained from the Tank" while wearing a Backtank (`docs`, its
//! tooltip). No game types: the glue is `machines/airship/joints/plungers.rs`.
//!
//! A shot is a plunger entity, `simulated:launched_plunger` (the mod's own id, `entity.simulated.launched_plunger`
//! "Launched Plunger" in its lang), a thrown type of this port's (a copy of the snowball: gravity 0.03 and drag 0.99 a
//! tick, as vanilla's thrown items fly). It sticks where it first hits a block, in the world or on a flying ship, and
//! can miss: past the range from where it was fired, or on hitting a mob, it is lost.
//!
//! `config` (Simulated's `equipment`, as the Cogtopia lab captured it): `maxPlungerLauncherShots` 100 (its durability),
//! `maxPlungerLauncherRange` 64; the functions here take the numbers in force ([`max_shots`], [`range`]). `assumed`: the
//! launch speed (3 blocks a tick, a full bow's arrow, with no spread), that a plunger flying farther than the range from
//! where it was fired (or longer than 10 s) is lost, that one hitting a mob is lost, how fast two connected plungers
//! reel together (2 blocks a second, never more than a quarter block ahead of where the ends are), that they stop a
//! block apart, and that a full backtank's air is worth as many shots as the durability.

use crate::rules::airship_joints::ROPE_MIN;

pub const PLUNGER_LAUNCHER: &str = "simulated:plunger_launcher";
/// The plunger in flight: the entity type (`data/simulated/horizon/entity_type/launched_plunger.json`), and the
/// placeholder item it is drawn as (the item would throw it too; the glue refuses that use).
pub const LAUNCHED_PLUNGER: &str = "simulated:launched_plunger";
/// `assumed`: how fast a plunger leaves the launcher, blocks a tick (a full bow's arrow), and its spread (none).
pub const LAUNCH_SPEED: f32 = 3.0;
pub const SPREAD: f32 = 0.0;
/// `assumed`: a plunger still flying after this many ticks is lost (10 s).
pub const MAX_FLIGHT_TICKS: i64 = 200;
/// The thrown type's flight, as vanilla's snowball (`ThrowableProjectile`): its speed is kept this much a tick, then
/// gravity takes this off its upward speed.
pub const DRAG: f64 = 0.99;
pub const GRAVITY: f64 = 0.03;
/// `data`: the launcher item's own `minecraft:max_damage`, the default of `equipment.maxPlungerLauncherShots`.
pub const ITEM_SHOTS: u32 = 100;
/// `assumed`: the rope between two plungers shortens this much a tick (2 blocks a second)...
pub const REEL_PER_TICK: f64 = 0.1;
/// `assumed`: ...but never more than this far shorter than the ends are apart, so it pulls without snapping.
pub const REEL_LEAD: f64 = 0.25;

/// `equipment.maxPlungerLauncherShots` in force (config): the launcher's durability, [`ITEM_SHOTS`] by default.
pub fn max_shots() -> u32 {
    super::airship_config::current().plunger_max_shots()
}

/// `equipment.maxPlungerLauncherRange` in force (config), blocks: 64 by default, at least 1.
pub fn range() -> f64 {
    super::airship_config::current().plunger_range.max(1) as f64
}

/// The air a shot drains from a worn backtank holding `max_air` when full (`assumed`: a full tank is worth the
/// launcher's durability, `shots`).
pub fn backtank_cost(max_air: i32, shots: u32) -> i32 {
    (i64::from(max_air) / i64::from(shots.max(1))).max(1) as i32
}

/// The rope's length after a tick of reeling, its ends `distance` apart.
pub fn reel(length: f64, distance: f64) -> f64 {
    let next = (length - REEL_PER_TICK).max(distance - REEL_LEAD).max(ROPE_MIN).min(length);
    if next.is_finite() { next } else { length }
}

/// Whether a plunger fired at `from` and now at `at`, `ticks` after it was fired, is lost: the rope runs out past
/// `range`, or it flew too long.
pub fn lost(from: [f64; 3], at: [f64; 3], ticks: i64, range: f64) -> bool {
    let d = [0, 1, 2].map(|i| at[i] - from[i]);
    let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    !(far <= range) || ticks > MAX_FLIGHT_TICKS
}

/// Whether the world block named `block` (`minecraft:stone`, properties allowed) still holds a plunger: not once it is
/// broken (air, or water or lava flowing in) or is something a block can be put in place of.
pub fn holds(block: &str) -> bool {
    let name = block.split('[').next().unwrap_or(block);
    !crate::rules::contraption::replaceable(&crate::rules::contraption::State::new(name))
}

/// A plunger's flight with no wind and nothing in its way: where it is after each tick, from `start` at `velocity`
/// (blocks a tick), as the thrown type moves it (`ThrowableProjectile.tick`: gravity, then drag, then the move; seen in
/// the game: a level shot from 4.52 blocks up lands after 17 ticks 47.9 blocks out, this says 18 and 49.2). For the
/// tests and the scene's expectations.
pub fn flight(start: [f64; 3], velocity: [f64; 3], ticks: usize) -> Vec<[f64; 3]> {
    let (mut p, mut v) = (start, velocity);
    let mut out = Vec::with_capacity(ticks);
    for _ in 0..ticks {
        v = [v[0] * DRAG, (v[1] - GRAVITY) * DRAG, v[2] * DRAG];
        p = [0, 1, 2].map(|i| p[i] + v[i]);
        out.push(p);
    }
    out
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

/// Which hit a plunger takes in one tick's move: the nearer of the world's and a ship's (distances along the move),
/// each within `range`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    World,
    Ship,
}

pub fn nearer(world: Option<f64>, ship: Option<f64>, range: f64) -> Option<Hit> {
    let ok = |d: Option<f64>| d.filter(|d| d.is_finite() && *d <= range);
    match (ok(world), ok(ship)) {
        (Some(w), Some(s)) => Some(if s < w { Hit::Ship } else { Hit::World }),
        (Some(_), None) => Some(Hit::World),
        (None, Some(_)) => Some(Hit::Ship),
        (None, None) => None,
    }
}

/// The first cell a ray from `origin` along `dir` (any length) enters within `max` blocks for which `solid` holds, and
/// how far along the ray it is entered (0 when the ray starts inside it): a grid walk (Amanatides and Woo), for the
/// blocks of a ship in its own frame, each taken as a whole cube.
pub fn first_cell(origin: [f64; 3], dir: [f64; 3], max: f64, solid: &dyn Fn([i32; 3]) -> bool) -> Option<([i32; 3], f64)> {
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    if !(len > 0.0) || !len.is_finite() || !origin.iter().all(|c| c.is_finite()) {
        return None;
    }
    let d = dir.map(|c| c / len);
    let mut cell = origin.map(|c| c.floor() as i32);
    let step = d.map(|c| if c > 0.0 { 1 } else if c < 0.0 { -1 } else { 0 });
    let mut next = [0.0f64; 3];
    let mut delta = [f64::INFINITY; 3];
    for i in 0..3 {
        if step[i] != 0 {
            delta[i] = 1.0 / d[i].abs();
            let edge = if step[i] > 0 { f64::from(cell[i]) + 1.0 } else { f64::from(cell[i]) };
            next[i] = (edge - origin[i]) / d[i];
        } else {
            next[i] = f64::INFINITY;
        }
    }
    let mut t = 0.0;
    while t <= max {
        if solid(cell) {
            return Some((cell, t));
        }
        let i = if next[0] <= next[1] && next[0] <= next[2] { 0 } else if next[1] <= next[2] { 1 } else { 2 };
        t = next[i];
        next[i] += delta[i];
        cell[i] += step[i];
    }
    None
}

/// What the shots so far do to a launcher good for `max` of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    Damaged(u32),
    Broken,
}

pub fn wear(damage: u32, shots: u32, max: u32) -> Wear {
    let total = damage.saturating_add(shots);
    if total >= max { Wear::Broken } else { Wear::Damaged(total) }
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
        assert_eq!(nearer(Some(10.0), Some(5.0), 64.0), Some(Hit::Ship));
        assert_eq!(nearer(Some(4.0), Some(5.0), 64.0), Some(Hit::World));
        assert_eq!(nearer(Some(70.0), None, 64.0), None);
        assert_eq!(nearer(None, Some(64.0), 64.0), Some(Hit::Ship));
        assert_eq!(nearer(None, None, 64.0), None);
    }

    #[test]
    fn the_grid_walk_finds_the_first_block_and_how_far() {
        let solid = |c: [i32; 3]| c == [5, 0, 0] || c == [9, 0, 0];
        let (cell, t) = first_cell([0.5, 0.5, 0.5], [1.0, 0.0, 0.0], 64.0, &solid).unwrap();
        assert_eq!(cell, [5, 0, 0]);
        assert!((t - 4.5).abs() < 1e-9);
        // Downhill at 45 degrees: enters [5, 0, 0] through its top-west edge.
        let (cell, t) = first_cell([3.5, 2.5, 0.5], [1.0, -1.0, 0.0], 64.0, &|c| c[1] <= 0 && c[0] >= 5).unwrap();
        assert_eq!(cell, [5, 0, 0]);
        assert!((t - 1.5 * 2f64.sqrt()).abs() < 1e-9);
        assert_eq!(first_cell([0.5, 0.5, 0.5], [1.0, 0.0, 0.0], 4.0, &solid), None);
        assert_eq!(first_cell([0.5, 0.5, 0.5], [-1.0, 0.0, 0.0], 64.0, &solid), None);
        assert_eq!(first_cell([5.5, 0.5, 0.5], [0.0, 1.0, 0.0], 64.0, &solid), Some(([5, 0, 0], 0.0)));
    }

    #[test]
    fn the_scenes_shot_from_eight_blocks_west_meets_the_rafts_assembler() {
        // The in-game scene: the eye 7.5 blocks west of the ship's origin (its assembler) and 1.62 above, aimed at
        // the middle of the plank east of the assembler; the raft is local x 0..3 (the assembler at x 0), z -1..1.
        let raft = |c: [i32; 3]| c[1] == 0 && (0..=3).contains(&c[0]) && (-1..=1).contains(&c[2]);
        let (cell, t) = first_cell([-7.5, 1.62, 0.5], [9.0, -1.12, 6e-17], 64.0, &raft).unwrap();
        assert_eq!(cell, [0, 0, 0]);
        assert!((t - 7.5 / (9.0f64 / 9.0f64.hypot(1.12))).abs() < 1e-6, "{t}");
    }

    #[test]
    fn a_level_shot_takes_ticks_to_cross_ten_blocks_and_drops_a_little() {
        // The scene's first shot: a block 10 blocks off, fired level. The earlier ray stuck at once; a plunger at 3
        // blocks a tick is there in the fourth tick, having dropped under half a block.
        let path = flight([0.0, 0.0, 0.0], [f64::from(LAUNCH_SPEED), 0.0, 0.0], 10);
        let tick = path.iter().position(|p| p[0] >= 10.0).expect("it gets there") + 1;
        assert_eq!(tick, 4);
        assert!(path[tick - 1][1] < 0.0 && path[tick - 1][1] > -0.5, "{:?}", path[tick - 1]);
        // Fired level from a 1.5-block height into open air, it comes down within the range: it lands, it doesn't
        // stick in the air.
        let path = flight([0.0, 1.5, 0.0], [f64::from(LAUNCH_SPEED), 0.0, 0.0], 40);
        let lands = path.iter().position(|p| p[1] <= 0.0).expect("it falls") + 1;
        assert!(lands > 5 && !lost([0.0, 1.5, 0.0], path[lands - 1], lands as i64, 64.0), "{lands} {:?}", path[lands - 1]);
    }

    #[test]
    fn a_level_shot_lands_where_the_game_put_it() {
        // In the game: fired level from 4.52 blocks over a floor, the plunger landed after 17 ticks, 47.9 blocks out.
        let path = flight([0.0, 4.52, 0.0], [f64::from(LAUNCH_SPEED), 0.0, 0.0], 60);
        let lands = path.iter().position(|p| p[1] <= 0.0).expect("it falls") + 1;
        assert_eq!(lands, 18);
        assert!((path[lands - 1][0] - 49.15).abs() < 0.05, "{:?}", path[lands - 1]);
    }

    #[test]
    fn a_plunger_is_lost_past_the_range_or_after_ten_seconds() {
        assert!(!lost([0.0; 3], [63.9, 0.0, 0.0], 30, 64.0));
        assert!(lost([0.0; 3], [0.0, 64.1, 0.0], 30, 64.0));
        assert!(lost([0.0; 3], [10.0, 0.0, 0.0], 3, 8.0), "a shorter range");
        assert!(lost([0.0; 3], [1.0, 0.0, 0.0], MAX_FLIGHT_TICKS + 1, 64.0));
        assert!(lost([0.0; 3], [f64::NAN, 0.0, 0.0], 1, 64.0));
    }

    #[test]
    fn a_broken_block_holds_no_plunger() {
        assert!(holds("minecraft:stone"));
        assert!(holds("minecraft:oak_planks[waterlogged=false]"));
        assert!(!holds("minecraft:air"));
        assert!(!holds("minecraft:water[level=0]"));
        assert!(!holds("minecraft:cave_air"));
    }

    #[test]
    fn a_hundred_shots_break_it_and_a_tank_pays_instead() {
        assert_eq!(wear(98, 1, ITEM_SHOTS), Wear::Damaged(99));
        assert_eq!(wear(99, 1, ITEM_SHOTS), Wear::Broken);
        assert_eq!(backtank_cost(1500, ITEM_SHOTS), 15);
        assert_eq!(backtank_cost(50, ITEM_SHOTS), 1);
        // As many as the config says.
        assert_eq!((wear(98, 1, 200), wear(9, 1, 10)), (Wear::Damaged(99), Wear::Broken));
        assert_eq!((backtank_cost(900, 10), backtank_cost(900, 0)), (90, 900));
    }
}
