//! Simulated's Redstone Accumulator and Redstone Inductor in the game (`simulated:redstone_accumulator`,
//! `simulated:redstone_inductor`): diodes that hold an analog signal, 0 to 15, and step it a level at a time. The
//! rules (and what is `assumed`) are `create_kinetics::rules::sim_diodes`; the signal helpers are `diodes_signal.rs`.
//!
//! - Accumulator: a signal at its back raises its output a level each interval, one at a side lowers it, and it keeps
//!   its level when neither is there. Its states follow: `powered` (the back), `side_powered`, `powering`.
//! - Inductor: its output steps towards its input (or 15 less it, `inverted`) a level each interval; a click switches
//!   between copying and inverting, as a brass diode's click does. `powered` shows an output above 0.
//!
//! Known differences, for the README (`adapted`):
//! - There is no value panel: a Wrench clicked on a side steps the interval through the Pulse Repeater's steps (2 ticks
//!   to an hour, as the original's panel ranges "up to an hour"), as this port's brass diodes do; the action bar
//!   shows it. A Wrench on the top turns the block; sneaking with it picks the block up.
//! - The output is kept in a table for the `block_signal` hook (which can't read block entities): a block in a
//!   freshly loaded chunk gives 0 until it has ticked once (it keeps its level in its block entity).

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::diodes;
use create_kinetics::rules::sim_diodes::{
    DEFAULT_DELAY, accumulator_direction, inductor_direction, inductor_target, sides, step,
};
use create_kinetics::{Axis, Dir, Pos, looking};
use crate::compat::{
    AnalogOutputEvent, BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockSignalEvent, BlockStateId,
    Compound, Flow, HasAnalogOutputEvent, Hooks, Host, IsSignalSourceEvent, LevelHost, ModBlockEntity, PlaceBlockEvent,
    RightClickBlockEvent, ServerTickEvent, ServerTickPhase, StateForPlacementEvent, Tag, UseItemOnEvent,
};

use super::diodes_signal as signal;
use crate::{int, util};

pub const ACCUMULATOR: &str = "simulated:redstone_accumulator";
pub const INDUCTOR: &str = "simulated:redstone_inductor";

/// The level it holds, 0 to 15.
const VALUE: &str = "Value";
/// Ticks the present wish has lasted.
const COUNT: &str = "Count";
/// The interval in ticks (the value panel's "Input Delay").
const DELAY: &str = "ScrollValue";
/// Ticks a block may miss before its table entry counts as gone.
const MAX_AGE: i64 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Accumulator,
    Inductor,
}

fn kind_of(id: &str) -> Option<Kind> {
    match id {
        ACCUMULATOR => Some(Kind::Accumulator),
        INDUCTOR => Some(Kind::Inductor),
        _ => None,
    }
}

static NOW: AtomicI64 = AtomicI64::new(0);
/// What each block gives out of its front, by level and position, with the tick it last ticked.
static OUT: LazyLock<Mutex<HashMap<(u8, Pos), (i32, i64)>>> = LazyLock::new(Default::default);

fn out() -> std::sync::MutexGuard<'static, HashMap<(u8, Pos), (i32, i64)>> {
    OUT.lock().unwrap_or_else(PoisonError::into_inner)
}

struct SimDiodes;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(SimDiodes)
}

fn new_entity() -> Compound {
    let mut nbt = Compound::new();
    nbt.insert(VALUE.into(), Tag::Int(0));
    nbt.insert(COUNT.into(), Tag::Int(0));
    nbt.insert(DELAY.into(), Tag::Int(DEFAULT_DELAY));
    nbt
}

fn delay_of(nbt: &Compound) -> i32 {
    if util::has(nbt, DELAY) { int(nbt, DELAY).clamp(diodes::MIN_VALUE, diodes::MAX_VALUE) } else { DEFAULT_DELAY }
}

fn flag(host: &dyn Host, pos: Pos, key: &str) -> bool {
    host.block_property(pos, key).as_deref() == Some("true")
}

fn set(host: &mut dyn Host, pos: Pos, key: &str, value: bool) {
    if flag(host, pos, key) != value {
        host.set_block_property(pos, key, if value { "true" } else { "false" });
    }
}

fn tick(host: &mut dyn Host, pos: Pos, entity: &mut ModBlockEntity, kind: Kind) {
    let dimension = host.dimension();
    // `DiodeBlock.canSurvive`: it stands on something.
    if host.chunk_is_loaded(dimension, [pos[0] >> 4, pos[2] >> 4])
        && signal::replaceable(&host.block(util::add(pos, [0, -1, 0])))
    {
        host.destroy_block(pos, None, false);
        return;
    }
    let Some(facing) = util::facing(host, pos, "facing") else { return };
    let level = signal::host_level(host);
    let value = int(&entity.nbt, VALUE).clamp(0, 15);
    let count = int(&entity.nbt, COUNT);
    let delay = delay_of(&entity.nbt);
    // Nothing beside it at all (the cheap read, asked again only after a neighbour update): no side is read.
    let any = crate::signals::read(host, &mut entity.nbt, pos) > 0;
    let back = if any { signal::read_sides(host, pos, &[facing]) } else { 0 };
    let direction = match kind {
        Kind::Accumulator => {
            let side = any && signal::read_sides(host, pos, &sides(facing)) > 0;
            set(host, pos, "powered", back > 0);
            set(host, pos, "side_powered", side);
            accumulator_direction(back > 0, side)
        }
        Kind::Inductor => inductor_direction(value, inductor_target(back, flag(host, pos, "inverted"))),
    };
    let (next, count_next) = step(value, count, direction, delay);
    if count_next != count {
        entity.nbt.insert(COUNT.into(), Tag::Int(count_next));
    }
    if next != value {
        entity.nbt.insert(VALUE.into(), Tag::Int(next));
    }
    match kind {
        Kind::Accumulator => set(host, pos, "powering", next > 0),
        Kind::Inductor => set(host, pos, "powered", next > 0),
    }
    let now = NOW.load(Ordering::Relaxed);
    // The table is let go before the neighbours hear: they read it back.
    let before = out().insert((level, pos), (next, now)).map(|(v, _)| v);
    if before != Some(next) {
        host.update_signal_neighbors(dimension, pos);
    }
}

/// Whether `state` is one of these blocks' (read in a hook that has only a level): a horizontal `facing`, `powered`,
/// and the accumulator's `side_powered` or the inductor's `inverted` without `powering`. Its facing.
fn shape(level: &dyn LevelHost, state: BlockStateId) -> Option<Dir> {
    let facing = signal::horizontal_facing(level, state)?;
    signal::boolean(level, state, "powered")?;
    let accumulator = signal::boolean(level, state, "side_powered").is_some();
    let inductor = signal::boolean(level, state, "inverted").is_some() && signal::boolean(level, state, "powering").is_none();
    (accumulator || inductor).then_some(facing)
}

/// The output of the block in `state` at `pos`, if it is one of these and has ticked lately.
fn output(level: &dyn LevelHost, state: BlockStateId, level_index: u8, pos: Pos) -> Option<(Dir, i32)> {
    let value = out().get(&(level_index, pos)).map(|(v, _)| *v)?;
    shape(level, state).map(|facing| (facing, value))
}

impl Hooks for SimDiodes {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        kind_of(event.block).map(|_| (event.block.to_owned(), new_entity()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if kind_of(event.block).is_some() {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if let Some(kind) = kind_of(&event.entity.id) {
            tick(host, event.pos, event.entity, kind);
        }
    }

    /// Forgets the blocks that stopped ticking.
    fn server_tick(&self, _: &mut dyn Host, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickStart { world_running: true } = event.phase {
            let now = NOW.fetch_add(1, Ordering::Relaxed) + 1;
            let mut table = out();
            if !table.is_empty() {
                table.retain(|_, (_, seen)| now - *seen < MAX_AGE);
            }
        }
    }

    /// Placed like a repeater: the output faces where the player looks.
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
        let context = event.context;
        kind_of(&context.item)?;
        let facing = looking(context.yaw, 0.0).opposite();
        level.state_with_property(event.state, "facing", facing.name()).map(Some)
    }

    fn place_block(&self, host: &mut dyn Host, event: &mut PlaceBlockEvent<'_>) {
        if kind_of(&event.stack.item).is_some() {
            host.update_signal_neighbors(host.dimension(), event.pos);
        }
    }

    /// Out of the front only, the level it holds.
    fn block_signal(&self, level: &dyn LevelHost, event: &mut BlockSignalEvent) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        if let Some((facing, value)) = output(level, event.state, signal::level_index(event.dimension), pos) {
            let front = util::direction(diodes::output_side(facing));
            event.signal = if event.face == front { value } else { 0 };
        }
        signal::mask(event);
    }

    fn is_signal_source(&self, level: &dyn LevelHost, event: &mut IsSignalSourceEvent) {
        if shape(level, event.state).is_some() {
            event.source = true;
        }
    }

    fn has_analog_output(&self, level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        if shape(level, event.state).is_some() {
            event.output = true;
        }
    }

    /// A comparator reads the level it holds.
    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        if let Some((_, value)) = output(level, event.state, signal::level_index(event.dimension), pos) {
            event.output = value;
        }
    }

    /// A click on an Inductor switches it between copying and inverting (`Copy`, `Invert`).
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        if kind_of(&host.block(pos)) != Some(Kind::Inductor) {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if !signal::may_build(player.game_mode) || player.sneaking || signal::holds_wrench(host) {
            return Flow::Continue;
        }
        if !util::first_click(host, player.uuid, pos) {
            return Flow::Cancel;
        }
        let inverted = !flag(host, pos, "inverted");
        set(host, pos, "inverted", inverted);
        signal::lever_click(host, pos, 0.3, diodes::click_pitch(!inverted));
        signal::tell(host, if inverted { "Invert" } else { "Copy" });
        Flow::Cancel
    }

    /// The Wrench: on the top it turns the block; on a side it steps the interval. Sneaking picks it up.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if &*event.stack.item != util::WRENCH || kind_of(&host.block(event.pos)).is_none() {
            return Flow::Continue;
        }
        let pos = event.pos;
        let face = Dir::from_normal(event.face);
        util::wrench(host, pos, |host| {
            if face.is_some_and(|f| f.axis() == Axis::Y) {
                if let Some(facing) = util::facing(host, pos, "facing") {
                    host.set_block_property(pos, "facing", diodes::clockwise(facing).name());
                }
                return;
            }
            let Some(entity) = host.mod_block_entity(pos) else { return };
            let next = diodes::next_step(delay_of(&entity.nbt));
            host.change_mod_block_entity(pos, &mut |entity| {
                entity.nbt.insert(DELAY.into(), Tag::Int(next));
                entity.nbt.insert(COUNT.into(), Tag::Int(0));
            });
            signal::tell(host, &format!("Input Delay: {}", diodes::format(next)));
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machines::diodes_signal::fake::Registry;

    const BOOL: &[&str] = &["false", "true"];
    const FACING: &[&str] = &["north", "south", "west", "east"];

    #[test]
    fn only_these_states_with_a_ticking_block_give_a_signal() {
        let mut level = Registry::default();
        level.block(&[("facing", FACING), ("powered", BOOL), ("side_powered", BOOL), ("powering", BOOL)]);
        level.block(&[("facing", FACING), ("inverted", BOOL), ("powered", BOOL)]);
        // A brass diode (`powering` and `inverted`) and a toggle latch are not these.
        level.block(&[("facing", FACING), ("powered", BOOL), ("powering", BOOL), ("inverted", BOOL)]);
        level.block(&[("facing", FACING), ("powered", BOOL), ("powering", BOOL)]);
        let accumulator =
            level.find(&[("facing", "east"), ("powered", "true"), ("side_powered", "false"), ("powering", "true")]);
        let inductor = level.find(&[("facing", "south"), ("inverted", "true"), ("powered", "false")]);
        let brass = level.find(&[("facing", "south"), ("powered", "true"), ("powering", "true"), ("inverted", "false")]);
        let latch = level.find(&[("facing", "south"), ("powered", "true"), ("powering", "true")]);
        let (a, b) = ([9, 1000, 9], [9, 1001, 9]);
        // Nothing until the block has ticked.
        assert_eq!(output(&level, accumulator, 0, a), None);
        out().insert((0, a), (7, 0));
        out().insert((0, b), (3, 0));
        assert_eq!(output(&level, accumulator, 0, a), Some((Dir::East, 7)));
        assert_eq!(output(&level, inductor, 0, b), Some((Dir::South, 3)));
        assert_eq!(output(&level, brass, 0, b), None);
        assert_eq!(output(&level, latch, 0, b), None);
        assert_eq!(output(&level, inductor, 1, b), None);
        out().remove(&(0, a));
        out().remove(&(0, b));
    }

    #[test]
    fn the_kinds_are_told_apart_by_id() {
        assert_eq!(kind_of(ACCUMULATOR), Some(Kind::Accumulator));
        assert_eq!(kind_of(INDUCTOR), Some(Kind::Inductor));
        assert_eq!(kind_of("create:pulse_repeater"), None);
        assert_eq!(delay_of(&new_entity()), DEFAULT_DELAY);
    }
}
