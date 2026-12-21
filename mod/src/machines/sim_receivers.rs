//! Simulated's Directional Linked Receiver and Modulating Linked Receiver in the game
//! (`simulated:directional_linked_receiver`, `simulated:modulating_linked_receiver`): receivers on the Redstone Link's
//! two item frequencies (`machines/redstone_link.rs`: the same slots, clicks and items drawn on the front) whose signal
//! depends on where the transmitters are, by angle or by distance. The rules (and what is `assumed`) are
//! `create_kinetics::rules::sim_receivers`.
//!
//! On a flying ship a receiver and the transmitters on ships are measured where they are in the world now (the ship's
//! plot mapped back by `airship::plot_point_in_world`), and a receiver's facing turns with its ship: a Directional
//! receiver on a ship finds a beacon on the ground.
//!
//! Known differences, for the README (`adapted`):
//! - The Modulating receiver has no configuration screen: a Wrench on the front's upper slot (the first) steps its
//!   minimum range, on the other its maximum, through 0, 1, 2, 4 ... 256 blocks (the action bar shows both); a
//!   minimum stepped past the maximum takes it along. Sneaking with the Wrench picks the block up.
//! - Like the Redstone Link here, a receiver falls off when the block it is on goes, its output is kept in a table for
//!   `block_signal`, and one in a freshly loaded chunk gives 0 until it has ticked.
//! - Only Redstone Links and Linked Controllers transmit to them; links on a ship still don't reach the ground's own
//!   receivers (the Redstone Link's network is unchanged).

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::sim_receivers::{
    DEFAULT_MAX, DEFAULT_MIN, directional, modulating, next_range, ordered, rotate, strongest,
};
use create_kinetics::{Dir, Pos};
use crate::compat::{
    BlockEntityEvent, BlockEntitySubmitEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockEntityUpdateTagEvent,
    BlockSignalEvent, BlockStateId, Compound, Flow, Hooks, Host, IsSignalSourceEvent, LevelHost, ModBlockEntity,
    RightClickBlockEvent, ServerTickEvent, ServerTickPhase, StateForPlacementEvent, Tag, UseItemOnEvent,
};

use super::diodes_signal as signal;
use super::redstone_link as link;
use crate::{int, util};

pub const DIRECTIONAL: &str = "simulated:directional_linked_receiver";
pub const MODULATING: &str = "simulated:modulating_linked_receiver";

const RECEIVE: &str = "Receive";
const MIN_RANGE: &str = "MinRange";
const MAX_RANGE: &str = "MaxRange";
/// Ticks a receiver may miss before its table entry counts as gone.
const MAX_AGE: i64 = 3;

static NOW: AtomicI64 = AtomicI64::new(0);
/// What each receiver gives, by level and position, with the tick it last ticked.
static OUT: LazyLock<Mutex<HashMap<(u8, Pos), (i32, i64)>>> = LazyLock::new(Default::default);

fn out() -> std::sync::MutexGuard<'static, HashMap<(u8, Pos), (i32, i64)>> {
    OUT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn mine(id: &str) -> bool {
    id == DIRECTIONAL || id == MODULATING
}

struct SimReceivers;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(SimReceivers)
}

fn new_entity(id: &str) -> Compound {
    let mut nbt = Compound::new();
    link::empty_slots(&mut nbt);
    nbt.insert(RECEIVE.into(), Tag::Int(0));
    if id == MODULATING {
        nbt.insert(MIN_RANGE.into(), Tag::Int(DEFAULT_MIN));
        nbt.insert(MAX_RANGE.into(), Tag::Int(DEFAULT_MAX));
    }
    nbt
}

fn ranges(nbt: &Compound) -> (i32, i32) {
    let min = if util::has(nbt, MIN_RANGE) { int(nbt, MIN_RANGE) } else { DEFAULT_MIN };
    let max = if util::has(nbt, MAX_RANGE) { int(nbt, MAX_RANGE) } else { DEFAULT_MAX };
    ordered(min, max)
}

/// A block's centre where it is in the world now, and the turn of the ship it is on (none on the ground).
fn in_world(dimension: &str, pos: Pos) -> ([f64; 3], Option<[f64; 4]>) {
    let centre = util::centre(pos);
    match super::airship::plot_point_in_world(dimension, centre) {
        Some((at, turn)) => (at, Some(turn)),
        None => (centre, None),
    }
}

fn tick(host: &mut dyn Host, pos: Pos, entity: &mut ModBlockEntity) {
    let dimension = host.dimension();
    let Some(facing) = util::facing(host, pos, "facing") else { return };
    // `RedstoneLinkBlock.canSurvive`, as a link.
    let attached = util::add(pos, facing.opposite().normal());
    if host.chunk_is_loaded(dimension, [pos[0] >> 4, pos[2] >> 4]) && signal::replaceable(&host.block(attached)) {
        host.destroy_block(pos, None, false);
        return;
    }
    let level = signal::host_level(host);
    let key = link::key_of(&entity.nbt);
    let sent = link::transmitters(level, &key);
    let received = if sent.is_empty() {
        0
    } else {
        let (at, turn) = in_world(dimension, pos);
        let placed: Vec<([f64; 3], i32)> = sent.iter().map(|(p, t)| (in_world(dimension, *p).0, *t)).collect();
        if entity.id == DIRECTIONAL {
            let n = facing.normal();
            let mut ahead = [f64::from(n[0]), f64::from(n[1]), f64::from(n[2])];
            if let Some(q) = turn {
                ahead = rotate(q, ahead);
            }
            strongest(&placed, |from, t| directional(at, ahead, from, t))
        } else {
            let (min, max) = ranges(&entity.nbt);
            strongest(&placed, |from, t| modulating(at, min, max, from, t))
        }
    };
    let powered = host.block_property(pos, "powered").as_deref() == Some("true");
    if (received > 0) != powered {
        host.set_block_property(pos, "powered", if received > 0 { "true" } else { "false" });
    }
    if int(&entity.nbt, RECEIVE) != received {
        entity.nbt.insert(RECEIVE.into(), Tag::Int(received));
    }
    let now = NOW.load(Ordering::Relaxed);
    // Let go of the table before the neighbours hear: they read it back.
    let before = out().insert((level, pos), (received, now)).map(|(v, _)| v);
    if before != Some(received) {
        // `updateSelfAndAttached`: the receiver and the block it is on are told.
        host.update_signal_neighbors(dimension, pos);
        host.update_signal_neighbors(dimension, attached);
    }
}

/// Whether `state` is a receiver's (read in a hook that has only a level): a `facing` of six and `powered`, and none
/// of what a link, a diode or a lightning rod also has. Its facing.
fn shape(level: &dyn LevelHost, state: BlockStateId) -> Option<Dir> {
    signal::boolean(level, state, "powered")?;
    for other in ["receiver", "powering", "waterlogged"] {
        if signal::boolean(level, state, other).is_some() {
            return None;
        }
    }
    signal::choice(level, state, "facing", &["north", "south", "west", "east", "up", "down"]).and_then(Dir::from_name)
}

/// The receiver in `state` at `pos`: its facing and what it gives, if it has ticked lately.
fn output(level: &dyn LevelHost, state: BlockStateId, level_index: u8, pos: Pos) -> Option<(Dir, i32)> {
    let value = out().get(&(level_index, pos)).map(|(v, _)| *v)?;
    shape(level, state).map(|facing| (facing, value))
}

impl Hooks for SimReceivers {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        mine(event.block).then(|| (event.block.to_owned(), new_entity(event.block)))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if mine(event.block) {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if mine(&event.entity.id) {
            tick(host, event.pos, event.entity);
        }
    }

    /// Forgets the receivers that stopped ticking.
    fn server_tick(&self, _: &mut dyn Host, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickStart { world_running: true } = event.phase {
            let now = NOW.fetch_add(1, Ordering::Relaxed) + 1;
            let mut table = out();
            if !table.is_empty() {
                table.retain(|_, (_, seen)| now - *seen < MAX_AGE);
            }
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        mine(&event.entity.id).then(|| link::frequency_tag(&event.entity.nbt))
    }

    /// The frequency items on the front, as on a link.
    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        if !mine(event.block) {
            return;
        }
        let Some(facing) = host.block_state_property(event.state, "facing").and_then(Dir::from_name) else { return };
        link::draw_frequencies(host, &mut *event.draw, facing, &event.entity.nbt);
        event.draw.keep();
    }

    /// Facing out of the face clicked, as a link.
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
        let context = event.context;
        if !mine(&context.item) {
            return None;
        }
        level.state_with_property(event.state, "facing", util::dir(context.face).name()).map(Some)
    }

    /// What it receives on every side, and as a direct signal only into the block it is on (as a link).
    fn block_signal(&self, level: &dyn LevelHost, event: &mut BlockSignalEvent) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        if let Some((facing, value)) = output(level, event.state, signal::level_index(event.dimension), pos) {
            event.signal = if !event.direct || event.face == util::direction(facing.opposite()) { value } else { 0 };
        }
        signal::mask(event);
    }

    /// A powered receiver, as a powered link receiver (an observer has the same state and is a source anyway).
    fn is_signal_source(&self, level: &dyn LevelHost, event: &mut IsSignalSourceEvent) {
        if shape(level, event.state).is_some() && signal::boolean(level, event.state, "powered") == Some(true) {
            event.source = true;
        }
    }

    /// A click on the front sets a frequency slot, as on a link.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        if !mine(&host.block(event.pos)) {
            return Flow::Continue;
        }
        link::click_slot(host, event)
    }

    /// The Wrench on a Modulating receiver's front steps a range (its upper slot the minimum, the other the maximum);
    /// sneaking picks either up.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if &*event.stack.item != util::WRENCH {
            return Flow::Continue;
        }
        let pos = event.pos;
        let block = host.block(pos);
        if !mine(&block) {
            return Flow::Continue;
        }
        let face = Dir::from_normal(event.face);
        util::wrench(host, pos, |host| {
            let (Some(facing), Some(player)) = (util::facing(&*host, pos, "facing"), host.acting_player()) else { return };
            if block != MODULATING || face != Some(facing) {
                return;
            }
            let eye = [player.position[0], player.position[1] + f64::from(player.eye_height), player.position[2]];
            let look = create_kinetics::rules::redstone_link::view_vector(player.yaw, player.pitch);
            let Some(local) = create_kinetics::rules::redstone_link::front_hit(facing.normal(), pos, eye, look) else {
                return;
            };
            let first = create_kinetics::rules::redstone_link::first_slot_hit(facing.normal(), local);
            let Some(entity) = host.mod_block_entity(pos) else { return };
            let (min, max) = ranges(&entity.nbt);
            let (min, max) = if first { ordered(next_range(min), max) } else { ordered(min, next_range(max)) };
            host.change_mod_block_entity(pos, &mut |entity| {
                entity.nbt.insert(MIN_RANGE.into(), Tag::Int(min));
                entity.nbt.insert(MAX_RANGE.into(), Tag::Int(max));
            });
            signal::tell(host, &format!("Minimum Range: {min}, Maximum Range: {max}"));
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machines::diodes_signal::fake::Registry;

    const BOOL: &[&str] = &["false", "true"];
    const SIX: &[&str] = &["north", "south", "east", "west", "up", "down"];

    #[test]
    fn a_receiver_state_that_ticked_gives_its_signal_and_links_do_not() {
        let mut level = Registry::default();
        level.block(&[("facing", SIX), ("powered", BOOL)]);
        level.block(&[("facing", SIX), ("powered", BOOL), ("receiver", BOOL)]);
        let receiver = level.find(&[("facing", "up"), ("powered", "true")]);
        let link = level.find(&[("facing", "up"), ("powered", "true"), ("receiver", "true")]);
        let at = [5, 2000, 5];
        assert_eq!(output(&level, receiver, 0, at), None);
        out().insert((0, at), (9, 0));
        assert_eq!(output(&level, receiver, 0, at), Some((Dir::Up, 9)));
        assert_eq!(output(&level, link, 0, at), None);
        out().remove(&(0, at));
    }

    #[test]
    fn a_modulating_receiver_starts_with_its_default_ranges() {
        assert_eq!(ranges(&new_entity(MODULATING)), (DEFAULT_MIN, DEFAULT_MAX));
        let mut nbt = new_entity(MODULATING);
        nbt.insert(MIN_RANGE.into(), Tag::Int(64));
        assert_eq!(ranges(&nbt), (64, 64));
        assert!(mine(DIRECTIONAL) && !mine(link::ID));
    }
}
