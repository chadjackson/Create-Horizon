//! Simulated's smaller blocks (Create Simulated 1.3.3): the Auger Shaft and Auger Cogwheel, the Navigation Table, the
//! Nameplates and the Handles. The rules, with no game types; the glue is `machines/simulated_parts.rs`.
//!
//! Where each rule comes from, as in `rules/airship.rs`: `docs` (the mod's ponder scenes, tooltips and advancements),
//! `data` (its block states, tags and config defaults, as the Cogtopia lab captured them) or `assumed` (chosen here,
//! each saying why). No code of the mod was read.

use crate::{Axis, Dir, Pos};

pub const COLOURS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple", "blue",
    "brown", "green", "red", "black",
];

// --- the Auger Shaft and Auger Cogwheel ---------------------------------------------------------------------------

pub const AUGER_SHAFT: &str = "simulated:auger_shaft";
pub const AUGER_COG: &str = "simulated:auger_cog";
/// `docs` (its ponder): "Using Industrial Iron Blocks, Auger Shafts can be encased".
pub const CASING: &str = "create:industrial_iron_block";
/// `config`: `kinetics.stressValues.v2.impact` of `auger_shaft` and `auger_cog`.
pub const AUGER_IMPACT: f32 = 0.5;
/// `assumed`: an item travels one block along the auger for every 32 RPM each second (2 blocks a second at 64 RPM):
/// the mod says only that powered augers move items ("Moving N stacks / second" on goggles).
pub const AUGER_BLOCKS_PER_SECOND_PER_RPM: f64 = 1.0 / 32.0;

pub fn is_auger(block: &str) -> bool {
    block == AUGER_SHAFT || block == AUGER_COG
}

/// `docs`: "Using a Wrench, you can cycle between the Auger Shaft and Auger Cog".
pub fn wrench_cycle(block: &str) -> Option<&'static str> {
    match block {
        AUGER_SHAFT => Some(AUGER_COG),
        AUGER_COG => Some(AUGER_SHAFT),
        _ => None,
    }
}

/// The auger's `section`: `single` alone, `middle` with augers on both sides along its axis, and at the ends `front`
/// (the end on the positive side of the axis) or `end` (the negative side). `data`: the values `single`, `front` and
/// `end` are in its block states; `assumed`: `middle` for the blocks between (no model part names it), and which end is
/// which.
pub fn section(towards_negative: bool, towards_positive: bool) -> &'static str {
    match (towards_negative, towards_positive) {
        (false, false) => "single",
        (true, true) => "middle",
        (true, false) => "front",
        (false, true) => "end",
    }
}

/// `docs`: "Items cannot be inserted or extracted from the Auger Cog... or either end of the Auger". So only an Auger
/// Shaft in the middle of a line takes items in.
pub fn takes_items(block: &str, section: &str) -> bool {
    block == AUGER_SHAFT && section == "middle"
}

/// The same text for taking out: only an Auger Shaft in the middle of a line gives its stack to a hopper, funnel or
/// chute; a cog and either end (and a lone shaft, which is both ends) keep theirs for the line.
pub fn gives_items(block: &str, section: &str) -> bool {
    takes_items(block, section)
}

/// Which way along its axis an auger turning at `rpm` moves items: `assumed`, +1 (towards the positive side) for a
/// positive speed, -1 for a negative one, 0 at rest.
pub fn flow(rpm: f32) -> i32 {
    if !rpm.is_finite() || rpm == 0.0 {
        0
    } else if rpm > 0.0 {
        1
    } else {
        -1
    }
}

/// An item's progress through one auger block after a tick at `rpm` (1 is the next block).
pub fn advance(progress: f64, rpm: f32) -> f64 {
    let step = f64::from(rpm.abs()) * AUGER_BLOCKS_PER_SECOND_PER_RPM / 20.0;
    if step.is_finite() { (progress.max(0.0) + step).min(1.0) } else { progress }
}

/// The cell `steps` blocks from `pos` along `axis`.
pub fn along(pos: Pos, axis: Axis, steps: i32) -> Pos {
    let mut p = pos;
    p[axis.index()] += steps;
    p
}

/// The face an item leaves an auger through when it moves `flow` along `axis`.
pub fn exit_face(axis: Axis, flow: i32) -> Option<Dir> {
    let dir = match (axis, flow.signum()) {
        (Axis::X, 1) => Dir::East,
        (Axis::X, -1) => Dir::West,
        (Axis::Y, 1) => Dir::Up,
        (Axis::Y, -1) => Dir::Down,
        (Axis::Z, 1) => Dir::South,
        (Axis::Z, -1) => Dir::North,
        _ => return None,
    };
    Some(dir)
}

// --- the Navigation Table -----------------------------------------------------------------------------------------

pub const NAVIGATION_TABLE: &str = "simulated:navigation_table";

/// `data` (`#simulated:rotate_with_nav_arrow`): the items a Navigation Table points with (`docs`: "Different
/// Navigation Items provide unique targets"). The Redstone Magnet is Simulated's and isn't ported.
pub fn is_navigation_item(item: &str) -> bool {
    matches!(item, "minecraft:compass" | "minecraft:recovery_compass" | "simulated:redstone_magnet")
}

/// The signal the table at `from` (its cell's middle), set with its top towards `facing`, gives out of each of its
/// six faces (indexed as [`Dir::ALL`]) for a target at `target`. `docs`: "it will emit a Redstone signal towards the
/// destination"; "The Redstone signal is weaker when not directly facing the destination". `assumed`: the four faces
/// round its `facing` give `15 × cos` of the angle between the face and the way to the target, seen across that
/// face plane (so a target straight ahead of a face gives 15 there, one at 90° gives nothing), rounded; its top and
/// bottom give nothing; a target within half a block gives nothing anywhere.
pub fn table_signals(facing: Dir, from: [f64; 3], target: [f64; 3]) -> [i32; 6] {
    let mut d = [target[0] - from[0], target[1] - from[1], target[2] - from[2]];
    d[facing.axis().index()] = 0.0;
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let mut out = [0; 6];
    if !length.is_finite() || length < 0.5 {
        return out;
    }
    for (i, side) in Dir::ALL.iter().enumerate() {
        if side.axis() == facing.axis() {
            continue;
        }
        let n = side.normal();
        let cos = (d[0] * f64::from(n[0]) + d[1] * f64::from(n[1]) + d[2] * f64::from(n[2])) / length;
        out[i] = (15.0 * cos.max(0.0)).round().clamp(0.0, 15.0) as i32;
    }
    out
}

// --- Nameplates ---------------------------------------------------------------------------------------------------

/// `data` (`#simulated:nameplate_blocks`): `simulated:<colour>_nameplate`.
pub fn nameplate_colour(block: &str) -> Option<&'static str> {
    let name = block.strip_prefix("simulated:")?.strip_suffix("_nameplate")?;
    COLOURS.iter().copied().find(|c| *c == name)
}

pub fn is_nameplate(block: &str) -> bool {
    nameplate_colour(block).is_some()
}

/// The way along a row of nameplates that is the left of someone reading the plate that faces `facing` (they look
/// the other way).
pub fn reader_left(facing: Dir) -> Dir {
    match facing {
        Dir::South => Dir::West,
        Dir::North => Dir::East,
        Dir::West => Dir::North,
        Dir::East => Dir::South,
        other => other,
    }
}

/// The plate's `position` in its row (`data`: `left`, `middle`, `right` and `single` in its block states): `assumed`,
/// nameplates side by side with the same facing make one row, as a reader sees it.
pub fn plate_position(plate_on_left: bool, plate_on_right: bool) -> &'static str {
    match (plate_on_left, plate_on_right) {
        (false, false) => "single",
        (true, true) => "middle",
        (false, true) => "left",
        (true, false) => "right",
    }
}

/// `assumed`: the most nameplates a row reads as one (the walk along it stops there).
pub const MAX_ROW: usize = 32;

/// The row of plates `start` is in, from the reader's left to their right, given which cells hold a plate of the same
/// row (`same`).
pub fn row(start: Pos, facing: Dir, same: impl Fn(Pos) -> bool) -> Vec<Pos> {
    let left = reader_left(facing).normal();
    let step = |p: Pos, k: i32| [p[0] + left[0] * k, p[1] + left[1] * k, p[2] + left[2] * k];
    let mut first = start;
    for _ in 0..MAX_ROW {
        let next = step(first, 1);
        if !same(next) {
            break;
        }
        first = next;
    }
    let mut out = vec![first];
    while out.len() < MAX_ROW {
        let next = step(*out.last().unwrap_or(&first), -1);
        if !same(next) {
            break;
        }
        out.push(next);
    }
    out
}

/// The colour a dye writes a name in (`DyeColor.getTextColor`). `docs`: "Changes the color of the name on the
/// Nameplate" when right-clicked with dye.
pub fn text_colour(dye: &str) -> Option<u32> {
    Some(match dye {
        "white" => 0xFFFFFF,
        "orange" => 0xFF681F,
        "magenta" => 0xFF00FF,
        "light_blue" => 0x9AC0CD,
        "yellow" => 0xFFFF00,
        "lime" => 0xBFFF00,
        "pink" => 0xFF69B4,
        "gray" => 0x808080,
        "light_gray" => 0xD3D3D3,
        "cyan" => 0x00FFFF,
        "purple" => 0xA020F0,
        "blue" => 0x0000FF,
        "brown" => 0x8B4513,
        "green" => 0x00FF00,
        "red" => 0xFF0000,
        "black" => 0x000000,
        _ => return None,
    })
}

/// `assumed`: a name is written in black until a dye says otherwise, as on a sign.
pub const DEFAULT_TEXT_COLOUR: u32 = 0x000000;
/// `assumed`: the longest name a plate keeps (a name tag's, 50 characters).
pub const MAX_NAME: usize = 50;

/// The name a plate takes: trimmed and cut to [`MAX_NAME`] characters; `None` for an empty one.
pub fn clean_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    (!name.is_empty()).then_some(name)
}

// --- Handles ------------------------------------------------------------------------------------------------------

/// `data` (`#simulated:handles`): the Iron and Copper Handles and the 16 dyed ones.
pub fn is_handle(block: &str) -> bool {
    let Some(name) = block.strip_prefix("simulated:").and_then(|n| n.strip_suffix("_handle")) else { return false };
    name == "iron" || name == "copper" || COLOURS.contains(&name)
}

/// `assumed`: a grab lasts this many ticks after the last right-click heard on the handle (a held use button repeats
/// every 4 ticks).
pub const GRAB_TICKS: i64 = 6;
/// `assumed`: how far from the handle's middle a player can hang on, in blocks.
pub const GRAB_REACH: f64 = 3.0;
/// `assumed`: the share of the gap to the point they grabbed at that a hanging player is pulled back each tick.
pub const GRAB_PULL: f64 = 0.4;

/// The velocity (blocks a tick) that keeps a player who holds a handle at `hold` while they are at `at`: `docs`,
/// "Grabs the handle, moving yourself around it"; "Break a very long fall by grabbing on to a Handle". `assumed`:
/// pulled back towards the point where they grabbed it, which cancels their fall.
pub fn hold_velocity(at: [f64; 3], hold: [f64; 3]) -> [f64; 3] {
    let v = [0, 1, 2].map(|i| (hold[i] - at[i]) * GRAB_PULL);
    if v.iter().all(|c| c.is_finite()) { v.map(|c| c.clamp(-1.0, 1.0)) } else { [0.0; 3] }
}

/// Whether a grab still holds: heard within [`GRAB_TICKS`] and within [`GRAB_REACH`] of the handle.
pub fn still_grabbing(last_heard: i64, now: i64, at: [f64; 3], handle: Pos) -> bool {
    let d = [0, 1, 2].map(|i| at[i] - (f64::from(handle[i]) + 0.5));
    now - last_heard <= GRAB_TICKS && (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= GRAB_REACH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn augers_cycle_with_the_wrench_and_take_items_only_in_the_middle() {
        assert_eq!(wrench_cycle(AUGER_SHAFT), Some(AUGER_COG));
        assert_eq!(wrench_cycle(AUGER_COG), Some(AUGER_SHAFT));
        assert_eq!(wrench_cycle("create:shaft"), None);
        assert_eq!(section(false, false), "single");
        assert_eq!(section(true, true), "middle");
        assert_eq!(section(true, false), "front");
        assert_eq!(section(false, true), "end");
        assert!(takes_items(AUGER_SHAFT, "middle"));
        assert!(!takes_items(AUGER_SHAFT, "front"));
        assert!(!takes_items(AUGER_SHAFT, "single"));
        assert!(!takes_items(AUGER_COG, "middle"));
        // Taking out: the middle of a line only, never an end, a lone shaft or a cog.
        assert!(gives_items(AUGER_SHAFT, "middle"));
        for end in ["front", "end", "single"] {
            assert!(!gives_items(AUGER_SHAFT, end), "{end}");
        }
        assert!(!gives_items(AUGER_COG, "middle"));
    }

    #[test]
    fn items_move_with_the_spin_and_faster_at_higher_speed() {
        assert_eq!(flow(64.0), 1);
        assert_eq!(flow(-8.0), -1);
        assert_eq!(flow(0.0), 0);
        assert_eq!(flow(f32::NAN), 0);
        // 64 RPM: 2 blocks a second, so a block in 10 ticks.
        let mut p = 0.0;
        for _ in 0..9 {
            p = advance(p, 64.0);
        }
        assert!(p < 1.0);
        assert!((advance(p, -64.0) - 1.0).abs() < 1e-9);
        assert_eq!(advance(0.5, 0.0), 0.5);
        assert_eq!(exit_face(Axis::X, 1), Some(Dir::East));
        assert_eq!(exit_face(Axis::Z, -1), Some(Dir::North));
        assert_eq!(exit_face(Axis::Y, 0), None);
        assert_eq!(along([0, 0, 0], Axis::Y, -2), [0, -2, 0]);
    }

    #[test]
    fn a_table_signals_strongest_on_the_face_towards_its_target() {
        let from = [0.5, 64.5, 0.5];
        // Target due north of a table on the floor: 15 north, nothing east, west or south, nothing up or down.
        let s = table_signals(Dir::Up, from, [0.5, 64.5, -100.0]);
        assert_eq!(s, [0, 0, 15, 0, 0, 0]);
        // North-east, 45°: both faces 11 (15 × 0.707).
        let s = table_signals(Dir::Up, from, [100.5, 80.0, -99.5]);
        assert_eq!((s[2], s[5], s[3], s[4]), (11, 11, 0, 0));
        // On a wall facing north, its faces are up, down, east and west: a target above gives 15 up.
        let s = table_signals(Dir::North, from, [0.5, 200.0, -50.0]);
        assert_eq!(s[1], 15);
        assert_eq!(s[2] + s[3], 0);
        // Too close: nothing.
        assert_eq!(table_signals(Dir::Up, from, [0.6, 90.0, 0.6]), [0; 6]);
        assert!(is_navigation_item("minecraft:compass"));
        assert!(!is_navigation_item("minecraft:clock"));
    }

    #[test]
    fn nameplates_make_rows_and_dyes_colour_their_names() {
        assert_eq!(nameplate_colour("simulated:light_blue_nameplate"), Some("light_blue"));
        assert_eq!(nameplate_colour("simulated:nameplate"), None);
        assert_eq!(reader_left(Dir::South), Dir::West);
        assert_eq!(reader_left(Dir::East), Dir::South);
        assert_eq!(plate_position(false, true), "left");
        assert_eq!(plate_position(true, false), "right");
        assert_eq!(plate_position(true, true), "middle");
        assert_eq!(plate_position(false, false), "single");
        // Three plates facing south along x: read west to east.
        let cells = [[0, 0, 0], [1, 0, 0], [2, 0, 0]];
        let same = |p: Pos| cells.contains(&p);
        assert_eq!(row([1, 0, 0], Dir::South, same), vec![[0, 0, 0], [1, 0, 0], [2, 0, 0]]);
        assert_eq!(row([2, 0, 0], Dir::North, same), vec![[2, 0, 0], [1, 0, 0], [0, 0, 0]]);
        assert_eq!(text_colour("red"), Some(0xFF0000));
        assert_eq!(text_colour("teal"), None);
        assert_eq!(clean_name("  Skyhook  ").as_deref(), Some("Skyhook"));
        assert_eq!(clean_name("   "), None);
        assert_eq!(clean_name(&"x".repeat(80)).map(|n| n.len()), Some(MAX_NAME));
    }

    #[test]
    fn a_held_handle_pulls_its_player_back_and_lets_go_when_released_or_far() {
        assert!(is_handle("simulated:iron_handle"));
        assert!(is_handle("simulated:copper_handle"));
        assert!(is_handle("simulated:black_handle"));
        assert!(!is_handle("simulated:gold_handle"));
        let v = hold_velocity([0.0, 9.0, 0.0], [0.0, 10.0, 0.0]);
        assert!(v[1] > 0.0 && v[0] == 0.0);
        assert_eq!(hold_velocity([0.0; 3], [f64::NAN, 0.0, 0.0]), [0.0; 3]);
        assert!(still_grabbing(100, 104, [0.5, 63.0, 0.5], [0, 64, 0]));
        assert!(!still_grabbing(100, 110, [0.5, 63.0, 0.5], [0, 64, 0]));
        assert!(!still_grabbing(100, 101, [0.5, 50.0, 0.5], [0, 64, 0]));
    }
}
