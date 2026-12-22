//! Live ships: where a ship's real blocks are kept while it flies, and the chunks held for it.
//!
//! The rules (the plot layout, the chunks a plot needs, how a ship falls apart) are `rules::airship_plot`. This is the
//! glue to the world's chunk tickets:
//!
//! - **A plot's chunks** are asked for with `level_request_chunk` (it loads and generates a chunk nobody has visited),
//!   and once they are ready they are held with `ChunkRef::set_mod_forced`: loaded, entity ticking and saved with the
//!   world (under this mod's ticket controller, `simulated:ship_plots`), so the blocks in them run as any block does,
//!   and a restart brings them back loaded.
//! - **The chunks under a flying ship** are held with requests too, released when it has left them: its anchor can
//!   follow it and the world's blocks under it can be read for its collision, wherever it flies.
//! - **What changed in a plot** is noted from the `block_changed` hook (`changed`), so a ship reads its blocks again
//!   only when they changed (and every few seconds, for block entities that change without a block change).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

use create_kinetics::Pos;
use create_kinetics::rules::airship_plot as rules;
use mod_api::{ChunkRequestTicket, TicketController, TicketOwner};

use crate::compat::Host;

static CONTROLLER: OnceLock<TicketController> = OnceLock::new();

/// The ticket controller `lib.rs` registers at startup.
pub fn set_controller(controller: TicketController) {
    let _ = CONTROLLER.set(controller);
}

fn controller() -> Option<TicketController> {
    CONTROLLER.get().copied()
}

/// A chunk asked for: loaded over the next ticks, held until released.
pub fn request(host: &mut dyn Host, chunk: (i32, i32), generate: bool) -> Option<ChunkRequestTicket> {
    if host.window() {
        return None;
    }
    let controller = controller()?;
    let dimension = host.dimension();
    let server = host.new_server();
    let level = server.level(dimension)?;
    level.request_chunk(server, [chunk.0, chunk.1], controller, generate)
}

pub fn release(host: &mut dyn Host, ticket: ChunkRequestTicket) {
    if !host.window() {
        ticket.release(host.new_server());
    }
}

/// Whether a chunk is loaded.
fn loaded(host: &mut dyn Host, chunk: (i32, i32)) -> bool {
    if host.window() {
        return false;
    }
    let dimension = host.dimension();
    let server = host.new_server();
    server.level(dimension).and_then(|level| server.chunk(level, [chunk.0, chunk.1])).is_some()
}

/// Holds (or lets go of) a loaded chunk for the plot whose origin is `origin`: forced, entity ticking and saved.
pub fn force(host: &mut dyn Host, chunk: (i32, i32), origin: Pos, on: bool) -> bool {
    if host.window() {
        return false;
    }
    let Some(controller) = controller() else { return false };
    let dimension = host.dimension();
    let server = host.new_server();
    let Some(level) = server.level(dimension) else { return false };
    let Some(handle) = server.chunk(level, [chunk.0, chunk.1]) else { return false };
    handle.set_mod_forced(server, controller, TicketOwner::Block(origin), on, false)
}

/// The chunks this mod holds for plots in the host's dimension, with whom each is held for: saved with the world, so
/// ships whose anchors aren't loaded count. `None` when the game doesn't say.
fn held_chunks(host: &mut dyn Host) -> Option<Vec<(TicketOwner, [i32; 2])>> {
    if host.window() {
        return None;
    }
    let controller = controller()?;
    let dimension = host.dimension();
    let server = host.new_server();
    let level = server.level(dimension)?;
    Some(level.mod_forced_chunks(server, controller)?.into_iter().map(|(owner, chunk, _)| (owner, chunk)).collect())
}

/// The plots of the host's dimension that hold a ship, loaded or not.
pub fn taken(host: &mut dyn Host) -> Option<HashSet<u32>> {
    Some(rules::plots_held(held_chunks(host)?.into_iter().map(|(_, chunk)| chunk)))
}

/// Lets go of every chunk held for the plot `index`: also those its ship reached before it shrank, which would keep
/// the plot taken for good.
pub fn let_go(host: &mut dyn Host, index: u32) {
    for (owner, chunk) in held_chunks(host).unwrap_or_default() {
        if rules::plots_held([chunk]).contains(&index)
            && let TicketOwner::Block(origin) = owner
        {
            force(host, (chunk[0], chunk[1]), origin, false);
        }
    }
}

/// A ship's plot.
#[derive(Clone, Debug, Default)]
pub struct Plot {
    pub index: u32,
    pub origin: Pos,
    /// The blocks are in the plot and run there.
    pub live: bool,
    /// Named by a saved anchor, not newly handed out: blocks found in it are the ship's own.
    pub read_back: bool,
    /// The chunks asked for while the plot loads.
    pub requests: Vec<ChunkRequestTicket>,
    /// The chunks `requests` asks for.
    pub asked: HashSet<(i32, i32)>,
    /// The chunks known to be held for the plot (forced).
    pub forced: HashSet<(i32, i32)>,
    /// The box (local cells) all of whose chunks are held: what is read or put within it is really there.
    pub covered: Option<(Pos, Pos)>,
    /// The ship grew from this box (local cells): the room round what it grew into is still to be cleared.
    pub room: Option<(Pos, Pos)>,
}

impl Plot {
    /// Whether the chunks of the box `min` to `max` are held and loaded, so far as this plot has seen to it.
    pub fn covers(&self, min: Pos, max: Pos) -> bool {
        self.covered.is_some_and(|(lo, hi)| (0..3).all(|i| lo[i] <= min[i] && max[i] <= hi[i]))
    }

    /// Sees to it that the chunks of the box `min` to `max` are loaded and held, over as many ticks as they take to
    /// load: a ship grows, or another joins it, past the chunks it was assembled over. True once they all are.
    pub fn cover(&mut self, host: &mut dyn Host, min: Pos, max: Pos) -> bool {
        if self.covers(min, max) {
            return true;
        }
        let missing: Vec<(i32, i32)> =
            rules::plot_chunks(self.origin, min, max).into_iter().filter(|c| !self.forced.contains(c)).collect();
        let mut waiting = Vec::new();
        for c in missing {
            if loaded(host, c) {
                // Not told whether it changed: a chunk held since the world opened doesn't.
                force(host, c, self.origin, true);
                self.forced.insert(c);
            } else {
                waiting.push(c);
            }
        }
        if waiting.is_empty() {
            for t in self.requests.drain(..) {
                release(host, t);
            }
            self.asked.clear();
            self.covered = Some((min, max));
            return true;
        }
        for c in waiting {
            if self.asked.insert(c)
                && let Some(t) = request(host, c, true)
            {
                self.requests.push(t);
            }
        }
        false
    }
}

/// The chunks held round each flying ship, by ship.
pub type Held = HashMap<(i32, i32), ChunkRequestTicket>;

/// Holds the chunks `wanted` (asked for when new) and lets go of the others in `held`.
pub fn hold(host: &mut dyn Host, held: &mut Held, wanted: &HashSet<(i32, i32)>) {
    let gone: Vec<(i32, i32)> = held.keys().filter(|c| !wanted.contains(c)).copied().collect();
    for chunk in gone {
        if let Some(ticket) = held.remove(&chunk) {
            release(host, ticket);
        }
    }
    for chunk in wanted {
        if !held.contains_key(chunk)
            && let Some(ticket) = request(host, *chunk, true)
        {
            held.insert(*chunk, ticket);
        }
    }
}

/// The chunks (x, z) a world box covers, at most `cap` of them (the nearest to its middle first).
pub fn chunks_of_box(b: [i32; 6], cap: usize) -> HashSet<(i32, i32)> {
    let (x0, x1) = (b[0].div_euclid(16), b[3].div_euclid(16));
    let (z0, z1) = (b[2].div_euclid(16), b[5].div_euclid(16));
    let mid = ((x0 + x1) / 2, (z0 + z1) / 2);
    let mut all: Vec<(i32, i32)> = (x0..=x1).flat_map(|x| (z0..=z1).map(move |z| (x, z))).collect();
    all.sort_by_key(|(x, z)| (x - mid.0).abs() + (z - mid.1).abs());
    all.into_iter().take(cap).collect()
}

// --- what changed ------------------------------------------------------------------------------------------------

static DIRTY: LazyLock<Mutex<HashSet<(String, u32)>>> = LazyLock::new(Mutex::default);

/// The `block_changed` hook: a block of a plot changed.
pub fn changed(dimension: &str, pos: Pos) {
    if !rules::in_plot_strip(pos) {
        return;
    }
    if let Some(index) = rules::plot_of(pos) {
        let key = (dimension.to_owned(), index);
        let mut touched = TOUCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let cells = touched.entry(key.clone()).or_default();
        if cells.len() < TOUCHED_MAX {
            cells.insert(pos);
        }
        drop(touched);
        DIRTY.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(key);
    }
}

/// The cells of each plot whose block changed and that its ship hasn't reached yet: somebody put something there, so
/// they aren't the land's.
static TOUCHED: LazyLock<Mutex<HashMap<(String, u32), HashSet<Pos>>>> = LazyLock::new(Mutex::default);
/// More changed cells than this in one plot aren't told apart from the land's: nothing is cleared then.
const TOUCHED_MAX: usize = 100_000;

/// Which of `cells` (world cells of plot `index`) nobody changed; none when too many changed to say.
pub fn untouched(dimension: &str, index: u32, cells: Vec<Pos>) -> Vec<Pos> {
    let touched = TOUCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match touched.get(&(dimension.to_owned(), index)) {
        Some(t) if t.len() >= TOUCHED_MAX => Vec::new(),
        Some(t) => cells.into_iter().filter(|c| !t.contains(c)).collect(),
        None => cells,
    }
}

/// Forgets the changed cells of plot `index` that `reached` holds for (its ship has read them), or all of them.
pub fn forget_touched(dimension: &str, index: u32, reached: &dyn Fn(Pos) -> bool) {
    let mut touched = TOUCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let key = (dimension.to_owned(), index);
    if let Some(cells) = touched.get_mut(&key) {
        cells.retain(|c| !reached(*c));
        if cells.is_empty() {
            touched.remove(&key);
        }
    }
}

/// Marks a plot changed in every dimension (a ship read back from its anchor reads its plot again).
pub fn changed_index(index: u32) {
    for dimension in ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end"] {
        DIRTY.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert((dimension.to_owned(), index));
    }
}

/// Whether the plot `index` of `dimension` changed since the last ask (and forgets it).
pub fn take_dirty(dimension: &str, index: u32) -> bool {
    DIRTY.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&(dimension.to_owned(), index))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_covers_its_chunks_nearest_first_up_to_the_cap() {
        // Blocks -1 to 16 reach into chunks -1, 0 and 1 on each axis.
        let all = chunks_of_box([-1, 60, -1, 16, 70, 16], 100);
        assert_eq!(all.len(), 9);
        assert!(all.contains(&(-1, -1)) && all.contains(&(1, 1)) && !all.contains(&(2, 2)));
        let capped = chunks_of_box([0, 0, 0, 160, 0, 160], 9);
        assert_eq!(capped.len(), 9);
        assert!(capped.contains(&(5, 5)));
    }

    #[test]
    fn a_change_in_a_plot_marks_that_plot_once() {
        let o = rules::plot_origin(7, 64);
        changed("minecraft:overworld", [o[0] + 3, 64, o[2] - 2]);
        changed("minecraft:overworld", [0, 64, 0]);
        assert!(take_dirty("minecraft:overworld", 7));
        assert!(!take_dirty("minecraft:overworld", 7));
        assert!(!take_dirty("minecraft:the_nether", 7));
    }

    #[test]
    fn what_somebody_put_in_a_plot_is_told_from_the_land_until_the_ship_has_read_it() {
        let o = rules::plot_origin(9, 64);
        let (put, land) = ([o[0] + 5, 64, o[2]], [o[0] + 6, 64, o[2]]);
        changed("minecraft:overworld", put);
        assert_eq!(untouched("minecraft:overworld", 9, vec![put, land]), vec![land]);
        assert_eq!(untouched("minecraft:the_nether", 9, vec![put, land]), vec![put, land]);
        forget_touched("minecraft:overworld", 9, &|c| c == land);
        assert_eq!(untouched("minecraft:overworld", 9, vec![put]), Vec::<Pos>::new());
        forget_touched("minecraft:overworld", 9, &|c| c == put);
        assert_eq!(untouched("minecraft:overworld", 9, vec![put]), vec![put]);
    }
}
