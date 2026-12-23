//! Live ships, the rules (`machines/airship/plot.rs` is the glue): where a ship's real blocks are kept while it flies,
//! and how a ship falls apart when a block that held it together goes.
//!
//! A ship's blocks are kept as ordinary blocks in a **plot**, a square of chunks in a strip of the dimension near the
//! world border that nobody walks to, held loaded and ticking by the mod's own chunk tickets. They tick there as any
//! block does, so machines, redstone and chests keep working while the ship is drawn and collided where it flies.
//! This is how Sable keeps its "sub-levels" interactive (`docs`: "Simulated Contraptions have physics, and remain
//! completely interactable when assembled"); the layout below is this port's (`assumed`).

use std::collections::{HashSet, VecDeque};

use crate::Pos;

/// `assumed`: the plots' strip starts here on the X axis, inside vanilla's world border (29 999 984) and far from
/// anywhere a player builds. Plots run along +Z from `PLOT_Z0`, in rows of [`PLOTS_PER_ROW`] along +X.
pub const PLOT_X0: i32 = 29_000_000;
pub const PLOT_Z0: i32 = -29_000_000;
/// `assumed`: a plot is 256 × 256 blocks (16 × 16 chunks): a ship may reach 128 blocks each way from its origin.
pub const PLOT_SIZE: i32 = 256;
/// How far from its plot's origin a ship's block may be, on X and Z.
pub const PLOT_REACH: i32 = PLOT_SIZE / 2 - 8;
/// Plots in one row along +Z before the next row starts one plot further along +X.
pub const PLOTS_PER_ROW: u32 = 200_000;

/// `assumed`: a ship's lowest block is kept at least this high in its plot. The strip is ordinary land with hills and
/// seas, and a ship kept among them took their blocks for its own as it grew.
pub const PLOT_SKY: i32 = 200;
/// The room left over a ship in its plot, for what is built on top of it.
const PLOT_HEADROOM: i32 = 16;

/// The height of a plot's origin for a ship built at height `built` whose local cells reach from `min_y` to `max_y`,
/// in a dimension whose highest block is `top`: over the land where the ship fits there, never lower than it was built.
pub fn plot_height(built: i32, min_y: i32, max_y: i32, top: i32) -> i32 {
    built.max((PLOT_SKY - min_y).min(top - PLOT_HEADROOM - max_y))
}

/// The highest block a dimension takes: the Overworld's 319, the other dimensions' 255.
pub fn top_of(dimension: &str) -> i32 {
    if dimension == "minecraft:overworld" { 319 } else { 255 }
}

/// Whether a block that forms is the weather's doing: snow that settles, water that freezes.
pub fn of_the_weather(block: &str) -> bool {
    matches!(block, "minecraft:snow" | "minecraft:ice")
}

/// Whether an entity that appears in a plot leaves it for its ship: all but players and what hangs on a block.
pub fn leaves(kind: &str) -> bool {
    !matches!(
        kind,
        "minecraft:player" | "minecraft:item_frame" | "minecraft:glow_item_frame" | "minecraft:painting" | "minecraft:leash_knot"
    )
}

/// `assumed`: the ticks an item over a block that takes items in has to go in before it leaves the plot (a Hopper takes
/// one stack every 8 ticks).
pub const CATCH_TICKS: u32 = 40;
/// How many blocks an item may be over such a block.
pub const CATCH_DEPTH: i32 = 2;

/// Whether a block takes in items that lie in it or on it.
pub fn takes_items(block: &str) -> bool {
    let Some(name) = block.strip_prefix("create:") else { return block == "minecraft:hopper" };
    matches!(
        name,
        "belt" | "depot" | "weighted_ejector" | "chute" | "smart_chute" | "basin" | "millstone" | "crushing_wheel"
            | "crushing_wheel_controller" | "mechanical_saw" | "item_drain"
    ) || name.ends_with("_funnel")
}

/// Whether an item this far from the middle of a block that takes items in (the block's own frame) lies in it or on it.
pub fn lies_on(from_middle: [f64; 3]) -> bool {
    from_middle[0].abs() <= 0.5 && from_middle[2].abs() <= 0.5 && (-0.5..=1.0).contains(&from_middle[1])
}

/// The cells that come into the room kept clear round a ship (one block each way) when its box grows from `old` to
/// `new` (local cells, lowest and highest): those within one block of `new` that weren't within one of `old`.
pub fn new_room(old: (Pos, Pos), new: (Pos, Pos)) -> Vec<Pos> {
    let near = |b: (Pos, Pos), c: Pos| (0..3).all(|i| b.0[i] - 1 <= c[i] && c[i] <= b.1[i] + 1);
    let mut out = Vec::new();
    if (0..3).all(|i| old.0[i] <= new.0[i] && new.1[i] <= old.1[i]) {
        return out;
    }
    for x in new.0[0] - 1..=new.1[0] + 1 {
        for y in new.0[1] - 1..=new.1[1] + 1 {
            for z in new.0[2] - 1..=new.1[2] + 1 {
                if !near(old, [x, y, z]) {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

/// The world cell a plot's origin is at: the middle of plot `index`, at height `y` ([`plot_height`]).
pub fn plot_origin(index: u32, y: i32) -> Pos {
    let row = (index / PLOTS_PER_ROW) as i32;
    let column = (index % PLOTS_PER_ROW) as i32;
    [PLOT_X0 + row * PLOT_SIZE + PLOT_SIZE / 2, y, PLOT_Z0 + column * PLOT_SIZE + PLOT_SIZE / 2]
}

/// Whether a ship whose local cells reach from `min` to `max` fits in a plot.
pub fn fits(min: Pos, max: Pos) -> bool {
    (0..3).step_by(2).all(|i| min[i] >= -PLOT_REACH && max[i] <= PLOT_REACH)
}

/// The world cell of local cell `local` of a ship kept at plot origin `origin`.
pub fn to_plot(origin: Pos, local: Pos) -> Pos {
    [origin[0] + local[0], origin[1] + local[1], origin[2] + local[2]]
}

/// The local cell of plot cell `world`, if it lies in the plot of `origin`.
pub fn from_plot(origin: Pos, world: Pos) -> Option<Pos> {
    let local = [world[0] - origin[0], world[1] - origin[1], world[2] - origin[2]];
    (local[0].abs() <= PLOT_SIZE / 2 && local[2].abs() <= PLOT_SIZE / 2).then_some(local)
}

/// Whether a world cell lies in the plots' strip at all (a cheap test for the block-change hook).
pub fn in_plot_strip(world: Pos) -> bool {
    world[0] >= PLOT_X0 && world[2] >= PLOT_Z0 && world[2] < PLOT_Z0 + PLOTS_PER_ROW as i32 * PLOT_SIZE
}

/// The plot index whose square holds a world cell of the strip.
pub fn plot_of(world: Pos) -> Option<u32> {
    if !in_plot_strip(world) {
        return None;
    }
    let row = (world[0] - PLOT_X0) / PLOT_SIZE;
    let column = (world[2] - PLOT_Z0) / PLOT_SIZE;
    u32::try_from(row).ok().and_then(|r| u32::try_from(column).ok().map(|c| r * PLOTS_PER_ROW + c))
}

/// The chunks (x, z) a ship's cells need loaded in its plot, one ring wider so neighbour updates at the edge land.
pub fn plot_chunks(origin: Pos, min: Pos, max: Pos) -> Vec<(i32, i32)> {
    let lo = [(origin[0] + min[0] - 1).div_euclid(16), (origin[2] + min[2] - 1).div_euclid(16)];
    let hi = [(origin[0] + max[0] + 1).div_euclid(16), (origin[2] + max[2] + 1).div_euclid(16)];
    let mut out = Vec::new();
    for x in lo[0]..=hi[0] {
        for z in lo[1]..=hi[1] {
            out.push((x, z));
        }
    }
    out
}

/// The plots the held chunks `chunks` (x, z) lie in. A plot's chunks are held, and the hold saved with the world, for as
/// long as its ship is in it: they tell which plots are taken by ships that aren't loaded.
pub fn plots_held(chunks: impl IntoIterator<Item = [i32; 2]>) -> HashSet<u32> {
    chunks.into_iter().filter_map(|c| plot_of([c[0].checked_mul(16)?, 0, c[1].checked_mul(16)?])).collect()
}

/// The first plot index no ship in `used` holds.
pub fn free_plot(used: &HashSet<u32>) -> u32 {
    (0..).find(|i| !used.contains(i)).unwrap_or(0)
}

// --- splitting -------------------------------------------------------------------------------------------------

/// `docs`: "Disconnected sections of Simulated Contraptions will split off". The cells of a ship in groups that touch
/// face to face, largest first (ties by the smallest cell, so the order is stable). `assumed`: face contact holds blocks
/// together, as Create's glue search does; diagonals don't.
pub fn connected_parts(cells: &[Pos]) -> Vec<Vec<Pos>> {
    let all: HashSet<Pos> = cells.iter().copied().collect();
    let mut seen: HashSet<Pos> = HashSet::new();
    let mut parts = Vec::new();
    let mut sorted: Vec<Pos> = all.iter().copied().collect();
    sorted.sort();
    for start in sorted {
        if !seen.insert(start) {
            continue;
        }
        let mut part = vec![start];
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
                let next = [at[0] + d[0], at[1] + d[1], at[2] + d[2]];
                if all.contains(&next) && seen.insert(next) {
                    part.push(next);
                    queue.push_back(next);
                }
            }
        }
        part.sort();
        parts.push(part);
    }
    parts.sort_by(|a, b| b.len().cmp(&a.len()).then(a[0].cmp(&b[0])));
    parts
}

/// Whether a ship's saved data, last written at `at` (`i64::MIN`: write it now), is to be written again.
pub fn data_due(now: i64, at: i64, every: i64) -> bool {
    now.saturating_sub(at) >= every
}

/// Whether a plot of which `held` of the ship's `blocks` cells hold the ship's own block is that ship's, still filled:
/// most of them, as a player may have changed some since the ship was saved.
pub fn holds_its_ship(held: usize, blocks: usize) -> bool {
    blocks > 0 && held * 2 > blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_ships_blocks_throw_out_leaves_the_plot_but_what_hangs_there_stays() {
        assert!(["minecraft:item", "minecraft:experience_orb", "minecraft:arrow", "minecraft:falling_block"].iter().all(|k| leaves(k)));
        assert!(["minecraft:player", "minecraft:painting", "minecraft:item_frame"].iter().all(|k| !leaves(k)));
    }

    #[test]
    fn hoppers_belts_and_funnels_take_items_in() {
        assert!(["minecraft:hopper", "create:belt", "create:depot", "create:brass_funnel", "create:andesite_belt_funnel"].iter().all(|b| takes_items(b)));
        assert!(lies_on([0.4, 0.6, -0.4]) && !lies_on([0.7, 0.6, 0.0]) && !lies_on([0.0, 1.4, 0.0]));
        assert!(["minecraft:oak_planks", "minecraft:chest", "create:shaft", "create:fluid_tank"].iter().all(|b| !takes_items(b)));
    }

    #[test]
    fn data_marked_for_writing_is_due_at_any_time() {
        // `now - i64::MIN` wrapped round to a negative number, and a ship standing still was never saved again.
        assert!(data_due(24_680, i64::MIN, 40) && data_due(0, i64::MIN, 40));
        assert!(data_due(140, 100, 40) && !data_due(139, 100, 40));
    }

    #[test]
    fn a_ship_is_kept_over_the_land_where_it_fits() {
        // Built at sea level, reaching 3 down and 10 up: its lowest block at 200.
        assert_eq!(plot_height(64, -3, 10, 319), 203);
        // Built higher than that: as built.
        assert_eq!(plot_height(250, 0, 10, 319), 250);
        // Too tall for the sky over 200: as high as leaves it its headroom, and never lower than it was built.
        assert_eq!(plot_height(64, 0, 150, 319), 153);
        assert_eq!(plot_height(64, 0, 250, 319), 64);
        assert_eq!(top_of("minecraft:the_nether"), 255);
        // Up there it snows in cool biomes; lava and water still make stone.
        assert!(of_the_weather("minecraft:snow") && of_the_weather("minecraft:ice") && !of_the_weather("minecraft:cobblestone"));
    }

    #[test]
    fn the_room_new_to_a_grown_ship_is_what_its_old_room_didnt_reach() {
        let old = ([0, 0, 0], [2, 0, 2]);
        assert!(new_room(old, old).is_empty());
        assert!(new_room(old, ([0, 0, 0], [1, 0, 2])).is_empty());
        // One block longer: one slab of 3 x 5 cells, two out from the old end.
        let grown = new_room(old, ([0, 0, 0], [3, 0, 2]));
        assert_eq!(grown.len(), 15);
        assert!(grown.iter().all(|c| c[0] == 4));
    }

    #[test]
    fn a_plot_with_most_of_a_ships_blocks_is_still_that_ships() {
        assert!(holds_its_ship(12, 12) && holds_its_ship(7, 12));
        assert!(!holds_its_ship(6, 12) && !holds_its_ship(0, 12) && !holds_its_ship(0, 0));
    }

    #[test]
    fn plots_sit_inside_the_world_border_apart_from_each_other_and_map_back() {
        let a = plot_origin(0, 100);
        let b = plot_origin(1, 100);
        assert!(a[0] < 29_999_984 && a[2] > -29_999_984);
        assert_eq!(b[2] - a[2], PLOT_SIZE);
        assert_eq!(plot_of(a), Some(0));
        assert_eq!(plot_of(to_plot(b, [-100, 0, 100])), Some(1));
        assert_eq!(from_plot(a, to_plot(a, [3, -2, -7])), Some([3, -2, -7]));
        assert!(!in_plot_strip([0, 64, 0]));
        let far = plot_origin(PLOTS_PER_ROW + 5, 64);
        assert_eq!(plot_of(far), Some(PLOTS_PER_ROW + 5));
        assert!(far[0] < 29_999_984);
    }

    #[test]
    fn a_plot_holds_ships_within_its_reach_and_its_chunks_cover_them_and_a_ring() {
        assert!(fits([-10, -5, -10], [10, 20, 10]));
        assert!(!fits([-200, 0, 0], [0, 0, 0]));
        let o = plot_origin(0, 64);
        let chunks = plot_chunks(o, [0, 0, 0], [15, 3, 0]);
        let cx = o[0].div_euclid(16);
        assert!(chunks.contains(&(cx, o[2].div_euclid(16))));
        assert!(chunks.contains(&((o[0] + 16).div_euclid(16), o[2].div_euclid(16))));
        assert!(chunks.contains(&((o[0] - 1).div_euclid(16), (o[2] - 1).div_euclid(16))));
        let used: HashSet<u32> = [0, 1, 3].into_iter().collect();
        assert_eq!(free_plot(&used), 2);
    }

    #[test]
    fn a_plots_held_chunks_name_it_and_no_other_however_wide_its_ship() {
        // After a restart a new ship was given the plot of one whose anchor hadn't loaded, and overwrote its blocks.
        for index in [0, 1, 7, PLOTS_PER_ROW - 1, PLOTS_PER_ROW + 5] {
            let widest = plot_chunks(plot_origin(index, 64), [-PLOT_REACH, 0, -PLOT_REACH], [PLOT_REACH, 0, PLOT_REACH]);
            assert_eq!(plots_held(widest.into_iter().map(|(x, z)| [x, z])), HashSet::from([index]));
        }
        assert!(plots_held([[0, 0], [i32::MAX, i32::MIN]]).is_empty());
        let both = [plot_origin(0, 64), plot_origin(1, 90)].map(|o| [o[0].div_euclid(16), o[2].div_euclid(16)]);
        assert_eq!(free_plot(&plots_held(both)), 2);
    }

    #[test]
    fn a_ship_cut_in_two_falls_into_its_two_parts_largest_first() {
        // A beam of five with its middle gone, and a lone block above one end.
        let cells = [[0, 0, 0], [1, 0, 0], [3, 0, 0], [4, 0, 0], [4, 1, 0], [4, 3, 0]];
        let parts = connected_parts(&cells);
        assert_eq!(parts, vec![vec![[3, 0, 0], [4, 0, 0], [4, 1, 0]], vec![[0, 0, 0], [1, 0, 0]], vec![[4, 3, 0]]]);
        assert_eq!(connected_parts(&[[0, 0, 0], [0, 1, 0]]).len(), 1);
        // Diagonal neighbours don't hold together.
        assert_eq!(connected_parts(&[[0, 0, 0], [1, 1, 0]]).len(), 2);
    }
}
