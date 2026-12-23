//! Offroad's Borehead Bearing and Rock Cutting Wheel (`offroad:borehead_bearing`, `offroad:rockcutting_wheel`): a
//! bearing that turns the structure in front of it and, through the Rock Cutting Wheels in it, digs. No game types: the
//! glue is `machines/borehead.rs`.
//!
//! Evidence (no code of Offroad was read):
//! - `docs`, its ponder: it attaches the block in front of it; with a storage container and Rock Cutting Wheels in the
//!   structure it works as a drill; the wheels attach to blocks and to each other without Super Glue; it reverses the
//!   rotation and turns at 0.25x the speed it is given; the mining speed depends on the rotation put in; the drops go
//!   into the structure's storage; with the storage full it can't break blocks, and items can be taken out of the
//!   bearing itself. "The more blocks a Borehead Bearing attempts to break, the slower it will operate"; the wheels
//!   "break blocks in a range around themselves". Its two assembly lines and its "unable to excavate" line.
//! - `config` (`offroad-server.toml`, `rules::airship_config`; the defaults as the Cogtopia lab captured them): search
//!   radius 1.5, stall recovery 10 ticks, stalling enabled, rotation divisor 4, stress impact 8. Each drives its rule
//!   here ([`Settings`]).
//! - `data`: `offroad:borehead_effective` (`#c:ores`) and `offroad:borehead_super_effective` (ancient debris); the
//!   block states (`facing`, `axis_along_first`, as Create's Deployer has them).
//!
//! `assumed` (this port's choices, each marked where it is defined): how a wheel's reach is measured (cells whose
//! centre is within the radius of the wheel's centre), that only cells in front of the bearing's face are cut (so it
//! never eats its own drive), how hard a block is to cut (Create's drill: a block of hardness `h` takes `10 h / s`
//! ticks at `s = |rpm| / 100`), that the cut is shared out evenly among all the blocks in reach (the "slower with more
//! blocks"), the effective tags' factors (2 and 4), that the head stands still while anything is in reach and turns
//! again after the recovery ticks, the impact of 8 per wheel (its stress tooltip is headed "Rock Cutting Wheels"), and
//! "full" meaning no empty slot.

use std::collections::{BTreeMap, HashSet};

use crate::rules::airship_config::AirshipConfig;
use crate::rules::contraption::{Fail, State};
use crate::{Axis, Dir, Pos};

pub const BEARING: &str = "offroad:borehead_bearing";
pub const WHEEL: &str = "offroad:rockcutting_wheel";

/// `assumed`: the farthest a wheel's search is let reach, whatever the config says, in blocks.
pub const MAX_RADIUS: f64 = 8.0;

/// The bearing's numbers (`config`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// `kinetics.stressValues.v2.impact.borehead_bearing`, taken per Rock Cutting Wheel (`assumed`: the stress tooltip
    /// line is "Rock Cutting Wheels"); a bearing with no structure counts one.
    pub impact: f32,
    /// `blocks.borehead_bearing_search_radius`: how far round itself a wheel cuts, in blocks.
    pub radius: f64,
    /// `blocks.borehead_bearing_rotation_divisor`: the structure turns at the input over this, reversed (docs).
    pub divisor: f32,
    /// `blocks.borehead_bearing_stall_recovery_ticks`: the ticks with nothing in reach before it turns again.
    pub recovery: u32,
    /// `blocks.borehead_bearing_stalling_enabled`: whether the head stands still while it cuts.
    pub stalling: bool,
}

impl Settings {
    /// The numbers `config` sets, each kept to what the bearing can work with (a divisor must be above 0).
    pub fn of(config: &AirshipConfig) -> Settings {
        let d = AirshipConfig::DEFAULT;
        let divisor = if config.borehead_divisor > 0.0 { config.borehead_divisor } else { d.borehead_divisor };
        Settings {
            impact: config.borehead_impact.max(0.0) as f32,
            radius: config.borehead_radius.clamp(0.0, MAX_RADIUS),
            divisor: divisor as f32,
            recovery: config.borehead_recovery_ticks.clamp(0, i64::from(u32::MAX)) as u32,
            stalling: config.borehead_stalling,
        }
    }

    /// Those in force.
    pub fn current() -> Settings {
        Settings::of(&super::airship_config::current())
    }
}

/// The effective tags (data) and how much faster they cut (`assumed`).
pub const EFFECTIVE_TAG: &str = "offroad:borehead_effective";
pub const SUPER_EFFECTIVE_TAG: &str = "offroad:borehead_super_effective";
pub const EFFECTIVE: f64 = 2.0;
pub const SUPER_EFFECTIVE: f64 = 4.0;

/// The structure's speed for an input of `rpm`: reversed, over `divisor` (a quarter by default; docs, config), no faster
/// than anything turns.
pub fn structure_rpm(rpm: f32, divisor: f32) -> f32 {
    (-rpm / divisor).clamp(-256.0, 256.0)
}

/// The stress impact with `wheels` Rock Cutting Wheels on its structure, `each` for one.
pub fn impact(wheels: usize, each: f32) -> f32 {
    each * wheels.max(1) as f32
}

/// The block's shaft axis: across its facing, as `axis_along_first` picks it (`DirectionalAxisKineticBlock`).
pub fn rotation_axis(facing: Dir, along_first: bool) -> Axis {
    crate::rules::deployer::rotation_axis(facing, along_first)
}

/// Its two shaft ends.
pub fn shaft_faces(facing: Dir, along_first: bool) -> [Dir; 2] {
    crate::rules::deployer::shaft_faces(facing, along_first)
}

/// Whether `state` is a Rock Cutting Wheel.
pub fn is_wheel(state: &State) -> bool {
    state.is(WHEEL)
}

/// `BoreheadBearing`'s assembly checks (its two lines): the structure needs an inventory (`is_storage`) and a wheel.
/// The number of wheels.
pub fn check<'a>(states: impl IntoIterator<Item = &'a State>, is_storage: &dyn Fn(&str) -> bool) -> Result<usize, Fail> {
    let (mut wheels, mut storage) = (0, false);
    for state in states {
        wheels += usize::from(is_wheel(state));
        storage |= is_storage(&state.name);
    }
    if !storage {
        return Err(Fail::NoBoreheadStorage);
    }
    if wheels == 0 {
        return Err(Fail::NoRockCuttingWheels);
    }
    Ok(wheels)
}

/// The cells a wheel whose centre is at `centre` reaches: those whose centre lies within `r` blocks (`assumed`: centre
/// to centre). At rest on the grid, at the default 1.5, that is its six neighbours and twelve edge neighbours.
pub fn reach(centre: [f64; 3], r: f64) -> Vec<Pos> {
    let lo = centre.map(|c| (c - r - 0.5).floor() as i32);
    let hi = centre.map(|c| (c + r - 0.5).ceil() as i32);
    let mut out = Vec::new();
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                let d2: f64 = [x, y, z]
                    .iter()
                    .zip(centre)
                    .map(|(&c, w)| (f64::from(c) + 0.5 - w).powi(2))
                    .sum();
                if d2 <= r * r + 1e-9 {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

/// Whether `cell` is in front of the bearing at `bearing` facing `facing`: at least one layer out, where its
/// structure starts (`assumed`: so the wheels never cut the bearing or what drives it). `bearing_centre` and
/// `normal` are in the frame the cell is in (on a ship: the world, turned with the ship).
pub fn in_front(bearing_centre: [f64; 3], normal: [f64; 3], cell: Pos) -> bool {
    let d: f64 = (0..3).map(|i| (f64::from(cell[i]) + 0.5 - bearing_centre[i]) * normal[i]).sum();
    d >= 0.5
}

/// How much faster a block cuts: 4 for the super effective tag, 2 for the effective one (data, `assumed` factors).
pub fn effectiveness(effective: bool, super_effective: bool) -> f64 {
    if super_effective {
        SUPER_EFFECTIVE
    } else if effective {
        EFFECTIVE
    } else {
        1.0
    }
}

/// The share of a block cut in one tick (1 is broken): Create's drill rate for the input's `rpm` (`10 h / s` ticks
/// for hardness `h` at `s = |rpm| / 100`), shared out among the `targets` in reach (`assumed`). A block with no
/// hardness goes at once.
pub fn cut_per_tick(rpm: f32, hardness: f32, effectiveness: f64, targets: usize) -> f64 {
    let s = f64::from(crate::rules::drill::break_speed(rpm));
    if s <= 0.0 || targets == 0 {
        return 0.0;
    }
    if hardness <= 0.0 {
        return 1.0;
    }
    s * effectiveness / (10.0 * f64::from(hardness) * targets as f64)
}

/// A block the wheels reach: where it is, how hard it is and how effectively it cuts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub pos: Pos,
    pub hardness: f32,
    pub effectiveness: f64,
}

/// What one tick of cutting did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cut {
    /// Cells broken this tick.
    pub broken: Vec<Pos>,
    /// Cracks to show (stage 0 to 9) and to clear (-1).
    pub cracks: Vec<(Pos, i32)>,
}

/// The bearing's memory of its cutting: each block's progress and the ticks since anything was in reach.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cutting {
    pub progress: BTreeMap<Pos, f64>,
    /// Ticks in a row with nothing in reach.
    pub clear: u32,
}

impl Cutting {
    /// One tick: every target is cut its share (none when `blocked`: the storage is full); cracks of cells no longer
    /// reached are cleared.
    pub fn tick(&mut self, targets: &[Target], rpm: f32, blocked: bool) -> Cut {
        let mut cut = Cut::default();
        let reached: HashSet<Pos> = targets.iter().map(|t| t.pos).collect();
        let gone: Vec<Pos> = self.progress.keys().filter(|p| !reached.contains(*p)).copied().collect();
        for p in gone {
            self.progress.remove(&p);
            cut.cracks.push((p, -1));
        }
        if targets.is_empty() {
            self.clear = self.clear.saturating_add(1);
            return cut;
        }
        self.clear = 0;
        if blocked {
            return cut;
        }
        for t in targets {
            let step = cut_per_tick(rpm, t.hardness, t.effectiveness, targets.len());
            if step <= 0.0 {
                continue;
            }
            let p = self.progress.entry(t.pos).or_insert(0.0);
            let before = (*p * 10.0) as i32;
            *p += step;
            if *p >= 1.0 {
                self.progress.remove(&t.pos);
                cut.broken.push(t.pos);
                cut.cracks.push((t.pos, -1));
            } else {
                let stage = ((*p * 10.0) as i32).min(9);
                if stage != before {
                    cut.cracks.push((t.pos, stage));
                }
            }
        }
        cut
    }

    /// Whether the head is held still: while anything is in reach, and for the recovery ticks after; never with
    /// stalling off (config).
    pub fn stalled(&self, s: &Settings) -> bool {
        s.stalling && self.clear < s.recovery.max(1)
    }
}

/// "Full": no empty slot in the structure's storage (`assumed`).
pub fn full(empty_slots: usize) -> bool {
    empty_slots == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_turns_a_quarter_the_other_way() {
        let s = Settings::of(&AirshipConfig::DEFAULT);
        assert_eq!(structure_rpm(64.0, s.divisor), -16.0);
        assert_eq!(structure_rpm(-32.0, s.divisor), 8.0);
        assert_eq!(structure_rpm(64.0, 0.01), -256.0);
        assert_eq!(impact(0, s.impact), 8.0);
        assert_eq!(impact(3, s.impact), 24.0);
    }

    #[test]
    fn the_config_sets_its_numbers_within_what_works() {
        let c = AirshipConfig { borehead_radius: 100.0, borehead_divisor: 0.0, borehead_recovery_ticks: -3, borehead_impact: 2.0, ..AirshipConfig::DEFAULT };
        assert_eq!(Settings::of(&c), Settings { impact: 2.0, radius: MAX_RADIUS, divisor: 4.0, recovery: 0, stalling: true });
        assert_eq!(
            Settings::of(&AirshipConfig::DEFAULT),
            Settings { impact: 8.0, radius: 1.5, divisor: 4.0, recovery: 10, stalling: true }
        );
    }

    #[test]
    fn the_shaft_is_across_the_facing() {
        for facing in Dir::ALL {
            for along in [false, true] {
                let [a, b] = shaft_faces(facing, along);
                assert_ne!(a.axis(), facing.axis());
                assert_eq!(a.opposite(), b);
            }
        }
    }

    #[test]
    fn it_needs_storage_and_a_wheel() {
        let chest = State::new("minecraft:chest");
        let wheel = State::new(WHEEL);
        let stone = State::new("minecraft:stone");
        let storage = |n: &str| n == "minecraft:chest";
        assert_eq!(check([&stone, &wheel], &storage), Err(Fail::NoBoreheadStorage));
        assert_eq!(check([&stone, &chest], &storage), Err(Fail::NoRockCuttingWheels));
        assert_eq!(check([&wheel, &chest, &wheel], &storage), Ok(2));
        assert!(Fail::NoRockCuttingWheels.message().contains("Rock Cutting Wheels"));
        assert!(Fail::NoBoreheadStorage.message().contains("inventory"));
    }

    #[test]
    fn a_wheel_reaches_its_faces_and_edges_not_its_corners() {
        let cells = reach([0.5, 0.5, 0.5], 1.5);
        // Itself, 6 faces, 12 edges.
        assert_eq!(cells.len(), 19);
        assert!(cells.contains(&[1, 0, 0]) && cells.contains(&[1, 1, 0]));
        assert!(!cells.contains(&[1, 1, 1]) && !cells.contains(&[2, 0, 0]));
        // Half a block off the grid it reaches two blocks along that way.
        let off = reach([1.0, 0.5, 0.5], 1.5);
        assert!(off.contains(&[2, 0, 0]) && off.contains(&[-1, 0, 0]));
        // A larger radius reaches the corners and further; none, its own cell alone.
        let far = reach([0.5, 0.5, 0.5], 2.0);
        assert!(far.contains(&[1, 1, 1]) && far.contains(&[2, 0, 0]) && !far.contains(&[2, 1, 0]));
        assert_eq!(reach([0.5, 0.5, 0.5], 0.0), vec![[0, 0, 0]]);
    }

    #[test]
    fn only_cells_in_front_of_the_bearing_are_cut() {
        let c = [0.5, 0.5, 0.5];
        let up = [0.0, 1.0, 0.0];
        assert!(in_front(c, up, [0, 1, 0]));
        assert!(in_front(c, up, [5, 3, -2]));
        assert!(!in_front(c, up, [1, 0, 0]));
        assert!(!in_front(c, up, [0, -1, 0]));
    }

    #[test]
    fn stone_cuts_as_a_drill_and_more_blocks_cut_slower() {
        // Stone (1.5) at 64 RPM: 0.64 / 15 a tick, so 24 ticks.
        let one = cut_per_tick(64.0, 1.5, 1.0, 1);
        assert!(((1.0 / one).ceil() - 24.0).abs() < 1e-9);
        let four = cut_per_tick(64.0, 1.5, 1.0, 4);
        assert!((four * 4.0 - one).abs() < 1e-12);
        assert_eq!(cut_per_tick(0.0, 1.5, 1.0, 1), 0.0);
        assert_eq!(cut_per_tick(64.0, 0.0, 1.0, 3), 1.0);
        assert!((cut_per_tick(64.0, 3.0, effectiveness(true, false), 1) - one).abs() < 1e-12);
        assert_eq!(effectiveness(true, true), 4.0);
    }

    #[test]
    fn the_head_stands_while_it_cuts_and_turns_after_the_recovery() {
        let s = Settings::of(&AirshipConfig::DEFAULT);
        let mut c = Cutting::default();
        let t = |x| Target { pos: [x, 0, 0], hardness: 1.5, effectiveness: 1.0 };
        let mut ticks = 0;
        loop {
            let cut = c.tick(&[t(0), t(1)], 64.0, false);
            ticks += 1;
            assert!(c.stalled(&s));
            assert!(!c.stalled(&Settings { stalling: false, ..s }));
            if !cut.broken.is_empty() {
                assert_eq!(cut.broken.len(), 2);
                break;
            }
            assert!(ticks < 100);
        }
        assert_eq!(ticks, 47);
        assert!(c.stalled(&Settings { recovery: 0, ..s }), "still while it cuts, with no recovery too");
        for _ in 0..s.recovery - 1 {
            c.tick(&[], 64.0, false);
            assert!(c.stalled(&s));
        }
        c.tick(&[], 64.0, false);
        assert!(!c.stalled(&s));
    }

    #[test]
    fn a_full_storage_cuts_nothing_and_cracks_go_with_their_blocks() {
        let mut c = Cutting::default();
        let t = Target { pos: [0, 0, 0], hardness: 1.5, effectiveness: 1.0 };
        for _ in 0..50 {
            assert!(c.tick(&[t], 64.0, true).broken.is_empty());
        }
        assert!(c.stalled(&Settings::of(&AirshipConfig::DEFAULT)) && full(0) && !full(1));
        c.tick(&[t], 64.0, false);
        let cut = c.tick(&[], 64.0, false);
        assert_eq!(cut.cracks, vec![([0, 0, 0], -1)]);
    }
}
