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
/// `assumed`: a bearing's stress impact, Create's Mechanical Bearing's (4).
pub const SWIVEL_IMPACT: f32 = 4.0;
/// `assumed`: the most blocks a Swivel Bearing takes into its ship.
pub const SWIVEL_MAX_BLOCKS: usize = 2048;
/// `assumed`: ticks a bearing waits for its ship (not yet read back after a restart) before it lets it go.
pub const SWIVEL_PATIENCE: i64 = 200;
/// `assumed`: how far apart the two glued faces may be, in blocks, when the second is clicked.
pub const MERGE_RANGE: f64 = 8.0;
/// `assumed`: ticks a first Merging Glue click waits for its second.
pub const MERGE_PATIENCE: i64 = 600;

/// Create's `convertToAngular`: the degrees a bearing turns in a tick at `rpm`.
pub fn degrees_per_tick(rpm: f64) -> f64 {
    rpm * 360.0 / 60.0 / 20.0
}

/// The bearing's angle after a tick at `rpm`, in degrees (kept unwrapped: the servo follows the long way round).
pub fn swivel_advance(angle: f64, rpm: f64) -> f64 {
    let next = angle + degrees_per_tick(rpm);
    if next.is_finite() { next } else { angle }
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
    let c = (0.1 * stiffness).min(mass / (2.0 * dt));
    let pull = k * (distance - rest) + c * apart_speed;
    if pull.is_finite() { pull } else { 0.0 }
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
}
