//! What a locked pair of Docking Connectors (`pulls.rs`) does for the blocks round it: items and fluids pass through,
//! and comparators read how far the docking has come. The rules, their evidence and what is `assumed` are
//! `create_kinetics::rules::airship_docking`.
//!
//! - **Items and fluids:** a connector's `ITEMS` and `FLUIDS` capabilities are the ones of the block behind the other
//!   connector (`compat::containers`' `Through`), so hoppers, pipes, pumps, arms and every machine that puts a stack
//!   into the block next to it reach that block's inventory or tanks. Funnels, chutes and packagers read inventories by
//!   position (`chute_inv.rs`), and ask [`reach`] there. A ship's blocks are real blocks in its plot, in the level the
//!   ship flies in, so both ends are positions of one level.
//! - **Nothing is lost or doubled:** the connectors hold nothing. Each move goes from one inventory to the other in the
//!   mover's own step, and the pair is looked up again for each; when it unlocks, or either connector stops ticking
//!   (unloaded, broken), there is nothing to reach.
//! - **Not ported:** energy. No block of this port makes, stores or uses any, so the config's `docking_connector_fe_*`
//!   stay unused. A machine on each side with no inventory (a funnel putting into one connector, a funnel taking from
//!   the other) moves nothing, since the connectors hold nothing: one of the two sides must be an inventory or a tank
//!   behind its connector.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use create_kinetics::rules::airship_docking::{self as rules, Cell};
use create_kinetics::rules::airship_joints::DOCKING;
use create_kinetics::{Dir, Pos};

use crate::compat::{AnalogOutputEvent, BlockStateId, HasAnalogOutputEvent, Host, LevelHost};
use crate::machines::diodes_signal as signal;
use crate::util;

use super::super::lock;
use super::pulls;

/// The block that is reached by touching the one at `pos` on its side `face`, and the side it is reached through: the
/// block itself, or for a Docking Connector what stands behind the one it is locked with. `None` for a connector that
/// leads nowhere (its front, or not locked).
pub(crate) fn reach(host: &dyn Host, pos: Pos, face: Option<Dir>) -> Option<(Pos, Option<Dir>)> {
    rules::reach(pos, face, &mut |at| {
        if host.block(at) != DOCKING {
            return Cell::Other;
        }
        let link = pulls::link(host.dimension(), at, util::game_time(host));
        Cell::Connector(link.filter(|link| host.block(link.partner) == DOCKING))
    })
}

// --- the comparator -----------------------------------------------------------------------------------------------------

/// What comparators read, by level and place (an analog output hook can't read a block entity), as the Torsion
/// Spring's (`torsion_spring.rs`).
static SIGNALS: LazyLock<Mutex<HashMap<(u8, Pos), i32>>> = LazyLock::new(Default::default);
/// The block's default state, to know its states by in the signal hooks (which see a state and nothing else).
static DEFAULT: LazyLock<Mutex<Option<BlockStateId>>> = LazyLock::new(Default::default);

/// A state with every property set the same way: two states of one block give the same one.
fn normalised(level: &dyn LevelHost, state: BlockStateId) -> Option<BlockStateId> {
    let s = level.state_with_property(state, "extended", "false")?;
    let s = level.state_with_property(s, "facing", "north")?;
    level.state_with_property(s, "powered", "false")
}

fn is_connector(level: &dyn LevelHost, state: BlockStateId) -> bool {
    let Some(default) = *lock(&DEFAULT) else { return false };
    let mine = normalised(level, state);
    mine.is_some() && mine == normalised(level, default)
}

/// The connector at `pos` now reads `reading`: when that changed, the comparators round it are told.
pub(super) fn publish(host: &mut dyn Host, dimension: &str, pos: Pos, reading: i32) {
    if lock(&DEFAULT).is_none() {
        let default = host.default_state(DOCKING);
        *lock(&DEFAULT) = default;
    }
    // The table first, then the neighbours: a comparator asks `analog_output`, which reads it.
    let level = signal::host_level(&*host);
    let old = lock(&SIGNALS).insert((level, pos), reading);
    if old != Some(reading) {
        host.update_output_neighbors(dimension, pos);
    }
}

pub(super) fn has_analog_output(level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
    if is_connector(level, event.state) {
        event.output = true;
    }
}

pub(super) fn analog_output(level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
    if !is_connector(level, event.state) {
        return;
    }
    let at = [event.pos.x, event.pos.y, event.pos.z];
    let reading = lock(&SIGNALS).get(&(signal::level_index(event.dimension), at)).copied();
    if let Some(reading) = reading {
        event.output = reading;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compat::{Compound, Direction, ItemStack, Tag};
    use crate::machines::chute_inv as inv;
    use create_kinetics::rules::chute::Mode;

    /// A quay's connector and a ship's, with a barrel behind each.
    const QUAY: Pos = [0, 64, 0];
    const SHIP: Pos = [9000, 100, 0];
    const QUAY_BARREL: Pos = [-1, 64, 0];
    const SHIP_BARREL: Pos = [9001, 100, 0];

    /// A level with one-stack barrels of cobblestone, and what was put in and taken where.
    struct World {
        level: &'static str,
        barrels: HashMap<Pos, u32>,
        connectors: Vec<Pos>,
        touched: Vec<(Pos, Direction)>,
    }

    fn cobblestone(count: u32) -> ItemStack {
        ItemStack { item: "minecraft:cobblestone".into(), count, damage: 0, extra: None }
    }

    impl Host for World {
        fn dimension(&self) -> &'static str {
            self.level
        }
        fn block(&self, pos: Pos) -> String {
            let name = if self.connectors.contains(&pos) {
                DOCKING
            } else if self.barrels.contains_key(&pos) {
                "minecraft:barrel"
            } else {
                "minecraft:air"
            };
            name.to_owned()
        }
        fn block_property(&self, _: Pos, _: &str) -> Option<String> {
            None
        }
        fn max_stack_size(&self, _: &str) -> Option<u32> {
            Some(64)
        }
        fn block_entity_tag(&mut self, _: &str, pos: Pos) -> Option<Tag> {
            let mut items = Vec::new();
            let count = *self.barrels.get(&pos)?;
            if count > 0 {
                let Tag::Compound(mut entry) = util::stack_tag(&cobblestone(count)) else { return None };
                entry.insert("Slot".into(), Tag::Byte(0));
                items.push(Tag::Compound(entry));
            }
            let mut data = Compound::new();
            data.insert("Items".into(), Tag::List(items));
            Some(Tag::Compound(data))
        }
        fn insert_item(&mut self, pos: Pos, face: Direction, stack: ItemStack) -> Option<ItemStack> {
            self.touched.push((pos, face));
            let Some(held) = self.barrels.get_mut(&pos) else { return Some(stack) };
            let moved = stack.count.min(64 - *held);
            *held += moved;
            (moved < stack.count).then(|| cobblestone(stack.count - moved))
        }
        fn extract_item(&mut self, _: &str, pos: Pos, face: Direction, _: usize, count: u32) -> Option<ItemStack> {
            self.touched.push((pos, face));
            let held = self.barrels.get_mut(&pos)?;
            let moved = count.min(*held);
            *held -= moved;
            (moved > 0).then(|| cobblestone(moved))
        }
    }

    /// Each test has a level of its own: the table of pairs is one for all.
    fn world(level: &'static str) -> World {
        World {
            level,
            barrels: HashMap::from([(QUAY_BARREL, 10), (SHIP_BARREL, 60)]),
            connectors: vec![QUAY, SHIP],
            touched: Vec::new(),
        }
    }

    #[test]
    fn a_funnel_on_a_locked_connector_fills_and_empties_what_is_behind_the_other() {
        let mut host = world("test:passing");
        pulls::lock_for_test(host.level, (QUAY, Dir::East), (SHIP, Dir::West));
        // From the quay's side: into the ship's barrel, through its side at the connector.
        let rest = inv::insert(&mut host, QUAY, Dir::Up, &cobblestone(10), false);
        assert_eq!(rest.map(|s| s.count), Some(6));
        assert_eq!(host.touched, [(SHIP_BARREL, Direction::West)]);
        // From the ship's side: out of the quay's.
        assert!(inv::is_inventory(&mut host, SHIP));
        let taken = inv::extract(&mut host, SHIP, Dir::East, Mode::UpTo, 64, &mut |_, _| true);
        assert_eq!(taken.map(|s| s.count), Some(10));
        assert_eq!(host.touched[1], (QUAY_BARREL, Direction::East));
        assert_eq!((host.barrels[&QUAY_BARREL], host.barrels[&SHIP_BARREL]), (0, 64));
        // Its front takes nothing, and leaves the stack as it was.
        assert_eq!(inv::insert(&mut host, QUAY, Dir::East, &cobblestone(1), false), None);
    }

    #[test]
    fn a_connector_with_no_pair_or_whose_other_is_gone_is_no_inventory() {
        let mut host = world("test:unlocked");
        assert!(!inv::is_inventory(&mut host, QUAY));
        assert_eq!(inv::insert(&mut host, QUAY, Dir::Up, &cobblestone(10), false), None);
        // Locked, but the ship's connector was broken this tick (or its plot is not loaded).
        pulls::lock_for_test(host.level, (QUAY, Dir::East), (SHIP, Dir::West));
        host.connectors.pop();
        assert_eq!(inv::insert(&mut host, QUAY, Dir::Up, &cobblestone(10), false), None);
        assert!(inv::extract(&mut host, QUAY, Dir::Up, Mode::UpTo, 64, &mut |_, _| true).is_none());
        assert!(host.touched.is_empty());
        // A block that is no connector is itself.
        assert_eq!(reach(&host, QUAY_BARREL, Some(Dir::Up)), Some((QUAY_BARREL, Some(Dir::Up))));
    }

    #[test]
    fn a_comparator_knows_a_connector_by_its_state_and_reads_what_was_published() {
        use crate::compat::{BlockPos, LevelDimension};
        use crate::machines::diodes_signal::fake::Registry;
        const BOOL: &[&str] = &["false", "true"];
        const ALL: &[&str] = &["north", "south", "west", "east", "up", "down"];
        let mut level = Registry::default();
        level.block(&[("facing", ALL), ("powered", BOOL)]);
        level.block(&[("extended", BOOL), ("facing", ALL), ("powered", BOOL)]);
        let state = level.find(&[("extended", "true"), ("facing", "up"), ("powered", "true")]);
        let default = level.find(&[("extended", "false"), ("facing", "north"), ("powered", "false")]);
        *lock(&DEFAULT) = Some(default);
        let mut asked = HasAnalogOutputEvent { state, output: false };
        has_analog_output(&level, &mut asked);
        assert!(asked.output);
        let magnet = level.find(&[("facing", "up"), ("powered", "true")]);
        let mut asked = HasAnalogOutputEvent { state: magnet, output: false };
        has_analog_output(&level, &mut asked);
        assert!(!asked.output);
        let at: Pos = [77, 64, 77];
        publish(&mut world("minecraft:overworld"), "minecraft:overworld", at, 9);
        let mut event = AnalogOutputEvent {
            dimension: LevelDimension::Overworld,
            pos: BlockPos::new(at[0], at[1], at[2]),
            state,
            face: Direction::Up,
            output: 0,
        };
        analog_output(&level, &mut event);
        assert_eq!(event.output, 9);
    }
}
