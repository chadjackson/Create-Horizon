//! Sliding along a Simulated rope with a Wrench (the zipline). The game side is `machines/airship/joints/zipline.rs`.
//!
//! Evidence:
//! - `docs` (the ropes' ponder scene): a rope between two towers is slid down holding a wrench.
//! - `config`: `blocks.max_rope_zipline_angle` 85, the steepest rope that can be slid down.
//!
//! `assumed`, the rest: the angle is that of the straight line between the rope's ends, from level; a right click with
//! the Wrench takes the rope looked at, within [`REACH`] blocks and [`GRAB`] of the line of sight; the player hangs with
//! their feet [`HANG`] blocks under it; gravity's share along the rope speeds them up, less a drag, to at most
//! [`MAX_SPEED`], so they slide to its lowest point, and hang still on a level one; they let go by sneaking, by putting
//! the Wrench away, at the end they slide towards, or when something takes them [`LET_GO`] blocks off.
//!
//! A rope is the points it is drawn through (`rules::airship_draw::rope_points`), and a place on it is the distance
//! along them from the first.

pub type V3 = [f64; 3];

/// How far away a rope can be taken, in blocks (a survival player's reach).
pub const REACH: f64 = 4.5;
/// How near the line of sight must pass to the rope, in blocks.
pub const GRAB: f64 = 0.35;
/// A block must be this much farther than the rope, or the click is the block's.
pub const BLOCK_MARGIN: f64 = 0.75;
/// The feet of a hanging player are this far under the rope.
pub const HANG: f64 = 2.1;
/// The game's gravity on a player, blocks a tick each tick, and the share of the speed lost a tick.
pub const GRAVITY: f64 = 0.08;
pub const DRAG: f64 = 0.02;
/// The fastest slide, blocks a tick.
pub const MAX_SPEED: f64 = 1.0;
/// The slide never gets farther than this ahead of the player, who may be held up by a block.
pub const LEAD: f64 = 2.0;
/// The slide ends this near the end it goes towards.
pub const END: f64 = 1.0;
/// A player this far from where they should hang has lost the rope.
pub const LET_GO: f64 = 6.0;
/// The share of the gap to where they should hang that a player is pulled back each tick, as a Handle's.
pub const PULL: f64 = 0.4;

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn along(a: V3, d: V3, k: f64) -> V3 {
    [a[0] + d[0] * k, a[1] + d[1] * k, a[2] + d[2] * k]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn distance(a: V3, b: V3) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// Whether a rope between `a` and `b` is no steeper than `max` degrees from level.
pub fn slidable(a: V3, b: V3, max: f64) -> bool {
    let d = sub(b, a);
    let level = (d[0] * d[0] + d[2] * d[2]).sqrt();
    d[1].abs().atan2(level).to_degrees() <= max
}

/// The rope's length along its points.
pub fn length(points: &[V3]) -> f64 {
    points.windows(2).map(|p| distance(p[0], p[1])).sum()
}

/// The point `s` along the rope (kept on it), and the rope's direction there, towards its second end.
pub fn at(points: &[V3], s: f64) -> Option<(V3, V3)> {
    let mut left = s.max(0.0);
    let mut last = None;
    for p in points.windows(2) {
        let long = distance(p[0], p[1]);
        if long < 1e-9 {
            continue;
        }
        let direction = sub(p[1], p[0]).map(|v| v / long);
        if left <= long {
            return Some((along(p[0], direction, left), direction));
        }
        left -= long;
        last = Some((p[1], direction));
    }
    last
}

/// The place on the rope nearest to `p`, and how far off it is.
pub fn nearest(points: &[V3], p: V3) -> Option<(f64, f64)> {
    let mut before = 0.0;
    let mut best: Option<(f64, f64)> = None;
    for q in points.windows(2) {
        let long = distance(q[0], q[1]);
        if long < 1e-9 {
            continue;
        }
        let direction = sub(q[1], q[0]).map(|v| v / long);
        let u = dot(sub(p, q[0]), direction).clamp(0.0, long);
        let off = distance(p, along(q[0], direction, u));
        if best.is_none_or(|(_, b)| off < b) {
            best = Some((before + u, off));
        }
        before += long;
    }
    best
}

/// Where the line of sight from `eye` along the unit vector `look` meets the rope: the place on the rope and how far
/// from the eye. The nearest, of the segments it passes within [`GRAB`] of and within [`REACH`].
pub fn looked_at(points: &[V3], eye: V3, look: V3) -> Option<(f64, f64)> {
    let mut before = 0.0;
    let mut best: Option<(f64, f64)> = None;
    for q in points.windows(2) {
        let long = distance(q[0], q[1]);
        if long < 1e-9 {
            continue;
        }
        let d = sub(q[1], q[0]).map(|v| v / long);
        // The two lines' closest points, then each kept to its own stretch.
        let from = sub(q[0], eye);
        let b = dot(look, d);
        let across = 1.0 - b * b;
        let u = if across > 1e-9 { (b * dot(from, look) - dot(from, d)) / across } else { 0.0 };
        let t = dot(sub(along(q[0], d, u.clamp(0.0, long)), eye), look).clamp(0.0, REACH);
        let u = dot(sub(along(eye, look, t), q[0]), d).clamp(0.0, long);
        let off = distance(along(eye, look, t), along(q[0], d, u));
        if off <= GRAB && best.is_none_or(|(_, b)| t < b) {
            best = Some((before + u, t));
        }
        before += long;
    }
    best
}

/// A slide: how far along the rope the player hangs, and how fast they go (blocks a tick, towards the second end).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    pub s: f64,
    pub speed: f64,
}

impl Slide {
    /// One tick along the rope for a player whose feet are at `feet`, and the velocity that takes them there. `None`
    /// when the slide is over: at an end, or the player is too far off. `carried` is how the rope itself moves where
    /// the player hangs (blocks a tick), for one tied to a ship.
    pub fn tick(&mut self, points: &[V3], feet: V3, carried: V3) -> Option<V3> {
        let whole = length(points);
        let hand = [feet[0], feet[1] + HANG, feet[2]];
        let (own, _) = nearest(points, hand)?;
        let (_, direction) = at(points, self.s)?;
        self.speed = ((self.speed - GRAVITY * direction[1]) * (1.0 - DRAG)).clamp(-MAX_SPEED, MAX_SPEED);
        self.s += self.speed;
        if (self.speed > 0.0 && self.s >= whole - END) || (self.speed < 0.0 && self.s <= END) {
            return None;
        }
        let ahead = (self.s - own) * self.speed.signum();
        if ahead > LEAD {
            self.s = own + LEAD * self.speed.signum();
            self.speed *= 0.5;
        }
        let (point, direction) = at(points, self.s)?;
        let gap = sub(point, hand);
        // Written so that a place that isn't a number lets go.
        if !(dot(gap, gap).sqrt() <= LET_GO) {
            return None;
        }
        let v = [0, 1, 2].map(|i| gap[i] * PULL + direction[i] * self.speed + carried[i]);
        v.iter().all(|c| c.is_finite()).then(|| v.map(|c| c.clamp(-2.0, 2.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::airship_draw::rope_points;

    /// Slides a player from `s` for at most `ticks`, moving them by the velocity given: where they end, the fastest
    /// they went, and whether it ended by itself.
    fn ride(points: &[V3], s: f64, ticks: usize) -> (V3, Slide, f64, bool) {
        let start = at(points, s).unwrap().0;
        let mut feet = [start[0], start[1] - HANG, start[2]];
        let mut slide = Slide { s, speed: 0.0 };
        let mut fastest = 0.0f64;
        for _ in 0..ticks {
            let Some(v) = slide.tick(points, feet, [0.0; 3]) else { return (feet, slide, fastest, true) };
            feet = along(feet, v, 1.0);
            fastest = fastest.max(slide.speed.abs());
        }
        (feet, slide, fastest, false)
    }

    #[test]
    fn only_a_rope_steeper_than_the_config_is_refused() {
        assert!(slidable([0.0; 3], [10.0, -10.0, 0.0], 85.0));
        assert!(!slidable([0.0; 3], [0.0, -10.0, 0.0], 85.0));
        assert!(!slidable([0.0; 3], [0.5, 10.0, 0.0], 85.0));
        assert!(!slidable([0.0; 3], [10.0, 10.0, 0.0], 30.0));
        assert!(slidable([0.0; 3], [0.0, 0.0, 9.0], 0.0));
    }

    #[test]
    fn a_taut_sloping_rope_is_slid_down_to_its_low_end() {
        let points = rope_points([0.0, 20.0, 0.0], [24.0, 10.0, 0.0], 26.0);
        let (feet, _, fastest, ended) = ride(&points, 1.0, 400);
        assert!(ended && feet[0] > 20.0 && feet[1] < 10.0, "{feet:?}");
        assert!(fastest > 0.3 && fastest <= MAX_SPEED, "{fastest}");
        // The same rope the other way round: still down.
        let back: Vec<V3> = points.iter().rev().copied().collect();
        let (feet, slide, _, ended) = ride(&back, length(&back) - 1.0, 400);
        assert!(ended && feet[0] > 20.0 && slide.speed < 0.0, "{feet:?}");
    }

    #[test]
    fn a_hanging_rope_is_slid_to_its_lowest_point_and_a_level_one_not_at_all() {
        let points = rope_points([0.0, 20.0, 0.0], [20.0, 20.0, 0.0], 24.0);
        let (feet, slide, _, ended) = ride(&points, 3.0, 3000);
        assert!(!ended && (feet[0] - 10.0).abs() < 1.5 && slide.speed.abs() < 0.1, "{feet:?} {slide:?}");
        let level = [[0.0, 5.0, 0.0], [10.0, 5.0, 0.0]];
        let (feet, _, _, ended) = ride(&level, 4.0, 100);
        assert!(!ended && distance(feet, [4.0, 5.0 - HANG, 0.0]) < 1e-9, "{feet:?}");
    }

    #[test]
    fn a_player_held_up_by_a_block_is_waited_for_and_one_carried_off_lets_go() {
        let points = rope_points([0.0, 20.0, 0.0], [24.0, 10.0, 0.0], 26.0);
        let stuck = {
            let p = at(&points, 5.0).unwrap().0;
            [p[0], p[1] - HANG, p[2]]
        };
        let mut slide = Slide { s: 5.0, speed: 0.0 };
        for _ in 0..200 {
            assert!(slide.tick(&points, stuck, [0.0; 3]).is_some());
        }
        assert!(slide.s <= 5.0 + LEAD + 1e-6, "{slide:?}");
        assert!(Slide { s: 5.0, speed: 0.0 }.tick(&points, [5.0, 40.0, 0.0], [0.0; 3]).is_none());
        assert!(Slide { s: 5.0, speed: 0.0 }.tick(&points, [f64::NAN; 3], [0.0; 3]).is_none());
        assert!(Slide { s: 0.0, speed: 0.0 }.tick(&[], [0.0; 3], [0.0; 3]).is_none());
    }

    #[test]
    fn a_rope_is_taken_by_looking_at_it_within_reach() {
        let rope = [[-5.0, 3.0, 2.0], [0.0, 3.0, 2.0], [5.0, 3.0, 2.0]];
        let eye = [1.0, 1.6, 0.0];
        let look = |to: V3| {
            let d = sub(to, eye);
            let n = dot(d, d).sqrt();
            d.map(|v| v / n)
        };
        let (s, t) = looked_at(&rope, eye, look([1.0, 3.0, 2.0])).expect("aimed at");
        assert!((s - 6.0).abs() < 1e-6 && (t - distance(eye, [1.0, 3.0, 2.0])).abs() < 1e-6, "{s} {t}");
        assert!(looked_at(&rope, eye, look([1.0, 1.6, 2.0])).is_none(), "under it");
        assert!(looked_at(&rope, eye, look([1.0, 0.2, -2.0])).is_none(), "away from it");
        assert!(looked_at(&rope, [1.0, 1.6, -8.0], [0.0, 0.14, 0.99]).is_none(), "too far");
        // Along the rope itself: its near end.
        assert!(looked_at(&rope, [-6.0, 3.0, 2.0], [1.0, 0.0, 0.0]).is_some_and(|(s, t)| s < 1.0 && t < 2.0));
    }

    #[test]
    fn the_rope_of_a_moving_ship_carries_its_rider() {
        let level = [[0.0, 5.0, 0.0], [10.0, 5.0, 0.0]];
        let v = Slide { s: 4.0, speed: 0.0 }.tick(&level, [4.0, 5.0 - HANG, 0.0], [0.0, 0.1, 0.3]).unwrap();
        assert!(distance(v, [0.0, 0.1, 0.3]) < 1e-9, "{v:?}");
    }
}
