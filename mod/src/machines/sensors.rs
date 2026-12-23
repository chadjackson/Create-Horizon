//! Simulated's sensors in the game: the Altitude, Velocity, Gimbal, Optical and Laser Sensors, and the Laser Pointer.
//! The rules (ranges, scales, sides) are `create_kinetics::rules::sensors`.
//!
//! Each sensor's block entity ticks, senses and publishes what it gives on each side to a table (`OUTPUTS`): the
//! signal hooks (`block_signal`, `analog_output`) can read only the level, not a block entity. The table's lock is let
//! go before the neighbours are told of a change, since they read it back (as the Steering Wheel's comparator does).
//!
//! **On a flying ship** a sensor's block is kept in the ship's plot, far away and unturned. It reads its ship's real
//! pose through `airship::ship_frame`: its altitude, its speed, its tilt, and for the beams where it looks in the
//! world. A beam is cast twice there: in the plot, along the block's own axis (the ship's own blocks), and in the
//! world from where the block really is, turned with the ship; the nearer hit counts. Off a ship a sensor is a still,
//! level block.
//!
//! **Value panels** (`rules::sim_panels`, placed by `rules::value_box_blocks`): the Altitude Sensor's lowest and highest
//! heights (its sides, left and right) and which way its signal rises (its top), which the original sets in a screen
//! (`adapted`); the Velocity Sensor's speed of full signal and its output side (round its axis); the Gimbal Sensor's
//! angle of full signal (its sides) and its direction (its top); the Optical Sensor's reach (its back); the Laser
//! Pointer's reach (its back). The two reaches go up to what the config allows; one set higher before counts as that.
//!
//! Differences, for the README: the filters aren't ported; the goggle readout of the Altitude Sensor is given on the
//! action bar when it's clicked with a Wrench; a laser from the world doesn't reach a sensor on a flying ship (the
//! world's ray doesn't meet ships). The beam is drawn by `airship/draw.rs`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use create_kinetics::rules::airship_config;
use create_kinetics::rules::analog_lever::connected_direction;
use create_kinetics::rules::sensors::{self as rules, Frame};
use create_kinetics::{Axis, Dir, Pos, looking};
use crate::compat::{
    AnalogOutputEvent, BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockSignalEvent, BlockStateId,
    ClipBlock, ClipFluid, Compound, Flow, HasAnalogOutputEvent, Hooks, Host, IsSignalSourceEvent, LevelHost,
    RightClickBlockEvent, ServerTickEvent, ServerTickPhase, StateForPlacementEvent, Text,
};

use create_kinetics::rules::sim_panels as panels;

use super::diodes_signal as signal;
use crate::util;

/// `Towards`: a Velocity Sensor switched to give its signal towards its motion (its side panel, 1 for towards).
const TOWARDS: &str = panels::VELOCITY_TOWARDS;

/// A panel's number from the sensor's block entity, kept in `min..=max`, `default` when never set.
fn panel(nbt: &Compound, key: &str, min: i32, max: i32, default: i32) -> i32 {
    panels::setting(util::has(nbt, key).then(|| crate::int(nbt, key)), min, max, default)
}

/// The longest a Laser Pointer with block entity `nbt` casts its beam (its panel on its back).
pub fn laser_range(nbt: &Compound) -> f64 {
    f64::from(panel(nbt, panels::SCROLL, panels::LASER_MIN, airship_config::current().laser_top(), panels::LASER_DEFAULT))
}

/// How far an Optical Sensor with block entity `nbt` sees (its panel on its back).
pub fn optical_range(nbt: &Compound) -> f64 {
    f64::from(panel(nbt, panels::SCROLL, panels::OPTICAL_MIN, airship_config::current().optical_top(), panels::OPTICAL_DEFAULT))
}

/// Ticks a sensor may miss before its entry counts as gone; a laser's hit lasts as long.
const MAX_AGE: i64 = 3;

/// A server tick counter, for the entries' ages.
static NOW: AtomicI64 = AtomicI64::new(0);

/// What a sensor gives towards each side (`Dir::ALL` order: the direction from the sensor to the reader), the strong
/// signal into its support where it has one, and when it last ticked, by level and position.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Output {
    sides: [i32; 6],
    strong: Option<Dir>,
    seen: i64,
}

static OUTPUTS: LazyLock<Mutex<HashMap<(u8, Pos), Output>>> = LazyLock::new(Default::default);
/// How many entries `OUTPUTS` holds: the signal hooks return at once while it is 0.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// The lasers that reached a Laser Sensor: its level and position, to the strongest power and the tick it came.
static LASER_HITS: LazyLock<Mutex<HashMap<(u8, Pos), (i32, i64)>>> = LazyLock::new(Default::default);

fn lock<T>(m: &'static LazyLock<Mutex<T>>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn index(dir: Dir) -> usize {
    Dir::ALL.iter().position(|&d| d == dir).unwrap_or(0)
}

struct Sensors;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Sensors)
}

/// Publishes a sensor's output. True when it differs from what was published before (a new entry giving nothing is
/// no change).
fn publish(level: u8, pos: Pos, sides: [i32; 6], strong: Option<Dir>) -> bool {
    let seen = NOW.load(Ordering::Relaxed);
    let mut table = lock(&OUTPUTS);
    let old = table.insert((level, pos), Output { sides, strong, seen });
    COUNT.store(table.len(), Ordering::Relaxed);
    match old {
        Some(o) => o.sides != sides || o.strong != strong,
        None => sides.iter().any(|&s| s != 0),
    }
}

/// Publishes and, when it changed, tells the neighbours (with the table's lock let go: they read it back).
fn give(host: &mut dyn Host, pos: Pos, sides: [i32; 6], strong: Option<Dir>) {
    let level = signal::host_level(host);
    if publish(level, pos, sides, strong) {
        let dimension = host.dimension().to_owned();
        host.update_signal_neighbors(&dimension, pos);
    }
}

/// Sets a state property when it differs.
fn set_property(host: &mut dyn Host, pos: Pos, key: &str, value: &str) {
    if host.block_property(pos, key).as_deref() != Some(value) {
        host.set_block_property(pos, key, value);
    }
}

/// Where the sensor at `pos` is: on a flying ship, the ship's pose at it; otherwise its block, still and level.
fn frame_of(host: &dyn Host, pos: Pos) -> (Frame, bool) {
    match super::airship::ship_frame(host.dimension(), pos) {
        Some(f) => (Frame { position: f.position, rotation: f.rotation, velocity: f.velocity }, true),
        None => (Frame::still(pos), false),
    }
}

/// Whether a cell stops a beam: anything with a collision shape.
fn blocks_beam(host: &dyn Host, at: Pos) -> bool {
    let name = host.block(at);
    !(name.is_empty() || name == "minecraft:air" || name == "minecraft:cave_air" || name == "minecraft:void_air")
        && !host.block_collision(at).is_empty()
}

/// A beam from the block at `pos` along its own direction `dir`, up to `range` blocks: the first cell that stops it
/// and how far it is from the block's face. In the level the block is in (off a ship, the world; on one, its plot).
fn beam_in_place(host: &dyn Host, pos: Pos, dir: Dir, range: f64) -> Option<(Pos, f64)> {
    rules::beam_cells(pos, dir, range).find(|(at, _)| blocks_beam(host, *at))
}

/// The same beam in the world from where a ship's block really is, turned with the ship: the cell hit and its
/// distance from the block's face.
fn beam_in_world(host: &mut dyn Host, frame: &Frame, dir: Dir, range: f64) -> Option<(Pos, f64)> {
    if host.window() {
        return None;
    }
    let d = frame.world_dir(dir);
    let from = rules::face_point(frame.position, d);
    let to = [0, 1, 2].map(|i| from[i] + d[i] * range);
    let dimension = host.dimension().to_owned();
    let server = host.new_server();
    let level = server.level(&dimension)?;
    let hit = level.clip(&*server, from, to, ClipBlock::Collider, ClipFluid::None)?;
    if hit.miss {
        return None;
    }
    let dist = (0..3).map(|i| (hit.location[i] - from[i]).powi(2)).sum::<f64>().sqrt();
    Some((hit.block, dist))
}

/// The nearer of the beam's hits in its plot and in the world (for a block on a flying ship), or the one in place.
fn beam(host: &mut dyn Host, pos: Pos, frame: &Frame, on_ship: bool, dir: Dir, range: f64) -> Option<(Pos, f64)> {
    let here = beam_in_place(&*host, pos, dir, range);
    if !on_ship {
        return here;
    }
    let there = beam_in_world(host, frame, dir, range);
    match (here, there) {
        (Some(a), Some(b)) => Some(if a.1 <= b.1 { a } else { b }),
        (a, b) => a.or(b),
    }
}

fn tick(host: &mut dyn Host, pos: Pos, id: &str, nbt: &Compound) {
    match id {
        rules::ALTITUDE => {
            let (frame, _) = frame_of(&*host, pos);
            let (floor, ceiling) = (panels::ALTITUDE_FLOOR, panels::ALTITUDE_CEILING);
            let low = panel(nbt, panels::ALTITUDE_LOW, floor, ceiling, floor);
            let high = panel(nbt, panels::ALTITUDE_HIGH, floor, ceiling, ceiling);
            let falling = util::boolean(nbt, panels::ALTITUDE_FALLING);
            let level = rules::altitude_signal_in(frame.position[1] - 0.5, f64::from(low), f64::from(high), falling);
            // Into the block it stands on as well (strongly), as a lever does.
            let face = host.block_property(pos, "face").unwrap_or_else(|| "floor".into());
            let facing = host.block_property(pos, "facing").unwrap_or_else(|| "north".into());
            let support = Dir::from_name(connected_direction(&face, &facing)).map(Dir::opposite);
            give(host, pos, [level; 6], support);
        }
        rules::VELOCITY => {
            let Some(facing) = util::facing(&*host, pos, "facing") else { return };
            let (frame, _) = frame_of(&*host, pos);
            let along = frame.speed_along(facing);
            let max = f64::from(panel(nbt, panels::SCROLL, panels::VELOCITY_MIN, panels::VELOCITY_MAX, panels::VELOCITY_DEFAULT));
            let level = rules::speed_signal_at(along, max);
            let powered = rules::velocity_powered_at(along, util::boolean(nbt, TOWARDS), max);
            set_property(host, pos, "powered", &powered.to_string());
            give(host, pos, Dir::ALL.map(|side| rules::velocity_side_signal(facing, powered, level, side)), None);
        }
        rules::GIMBAL => {
            let (frame, _) = frame_of(&*host, pos);
            let max = f64::from(panel(nbt, panels::SCROLL, panels::GIMBAL_MIN, panels::GIMBAL_MAX, panels::GIMBAL_DEFAULT));
            let inverted = util::boolean(nbt, panels::GIMBAL_INVERTED);
            give(host, pos, rules::gimbal_signals_with(frame.rotation, max, inverted), None);
        }
        rules::OPTICAL => {
            let Some(look) = look_of(&*host, pos) else { return };
            let (frame, on_ship) = frame_of(&*host, pos);
            let range = optical_range(nbt);
            let hit = beam(host, pos, &frame, on_ship, look, range);
            let level = rules::optical_signal_in(hit.map(|(_, d)| d), range);
            set_property(host, pos, "powered", if level > 0 { "true" } else { "false" });
            give(host, pos, [level; 6], None);
        }
        rules::LASER_SENSOR => {
            let key = (signal::host_level(host), pos);
            let now = NOW.load(Ordering::Relaxed);
            let level = lock(&LASER_HITS)
                .get(&key)
                .filter(|(_, seen)| now - seen < MAX_AGE)
                .map_or(0, |&(power, _)| rules::laser_sensor_signal([power]));
            set_property(host, pos, "powered", if level > 0 { "true" } else { "false" });
            give(host, pos, [level; 6], None);
        }
        rules::LASER_POINTER => {
            let Some(facing) = util::facing(&*host, pos, "facing") else { return };
            let dimension = host.dimension().to_owned();
            let input = host.neighbor_signal(&dimension, pos);
            let inverted = host.block_property(pos, "inverted").as_deref() == Some("true");
            let power = rules::laser_power(input, inverted);
            set_property(host, pos, "powered", if power > 0 { "true" } else { "false" });
            if power == 0 {
                return;
            }
            let (frame, on_ship) = frame_of(&*host, pos);
            if let Some((at, _)) = beam(host, pos, &frame, on_ship, facing, laser_range(nbt))
                && host.block(at) == rules::LASER_SENSOR
            {
                let key = (signal::host_level(host), at);
                let now = NOW.load(Ordering::Relaxed);
                let mut hits = lock(&LASER_HITS);
                let entry = hits.entry(key).or_insert((0, now));
                // The strongest laser this tick; an older one gives way.
                if entry.1 != now || entry.0 < power {
                    *entry = (power, now);
                }
            }
        }
        _ => {}
    }
}

/// Where an Optical or Laser Sensor at `pos` looks.
fn look_of(host: &dyn Host, pos: Pos) -> Option<Dir> {
    let facing = util::facing(host, pos, "facing")?;
    let target = host.block_property(pos, "target").unwrap_or_else(|| "wall".into());
    Some(rules::look_of(&target, facing))
}

const SIDES4: &[&str] = &["north", "south", "west", "east"];
const SIDES6: &[&str] = &["down", "up", "north", "south", "west", "east"];
const BOOL: &[&str] = &["false", "true"];
const LOOKS: &[&str] = &["floor", "wall", "ceiling"];
type Props = &'static [(&'static str, &'static [&'static str])];
/// Each block's state properties (`tools/content_airship.py`), in [`rules::ALL`] order.
const PROPS: [Props; 6] = [
    &[("dial", &["linear", "radial"]), ("face", LOOKS), ("facing", SIDES4)],
    &[("axis_along_first", BOOL), ("facing", SIDES6), ("powered", &["0", "1", "2"])],
    &[("axis", &["x", "z"])],
    &[("facing", SIDES4), ("powered", BOOL), ("target", LOOKS)],
    &[("facing", SIDES4), ("powered", BOOL), ("target", LOOKS)],
    &[("facing", SIDES6), ("inverted", BOOL), ("powered", BOOL)],
];

/// Each sensor's default state, learnt from the first tick of any of them (a signal hook's level can't name a state's
/// block, only change its properties).
static DEFAULTS: Mutex<[Option<BlockStateId>; 6]> = Mutex::new([None; 6]);
/// States already looked at: a state never changes.
static KNOWN: LazyLock<Mutex<HashMap<u32, Option<&'static str>>>> = LazyLock::new(Default::default);

fn learn_defaults(host: &dyn Host) {
    let mut defaults = DEFAULTS.lock().unwrap_or_else(PoisonError::into_inner);
    if defaults.iter().all(Option::is_some) {
        return;
    }
    for (i, name) in rules::ALL.into_iter().enumerate() {
        if defaults[i].is_none() {
            defaults[i] = host.default_state(name);
        }
    }
}

/// The sensor a state belongs to, if any: the one whose default state, given this state's values of its properties,
/// is this state.
fn sensor_of(level: &dyn LevelHost, state: BlockStateId) -> Option<&'static str> {
    if let Some(known) = lock(&KNOWN).get(&state.0) {
        return *known;
    }
    let defaults = *DEFAULTS.lock().unwrap_or_else(PoisonError::into_inner);
    let found = rules::ALL.into_iter().enumerate().find_map(|(i, name)| {
        let mut built = defaults[i]?;
        for &(key, values) in PROPS[i] {
            let value = signal::choice(level, state, key, values)?;
            built = level.state_with_property(built, key, value)?;
        }
        (built == state).then_some(name)
    });
    // An answer is final once every default is known (before that, a sensor's state may not be recognised yet).
    if found.is_some() || defaults.iter().all(Option::is_some) {
        lock(&KNOWN).insert(state.0, found);
    }
    found
}

/// What the sensor at `pos` publishes, if it is ticking.
fn output_at(dimension: crate::compat::LevelDimension, pos: Pos) -> Option<Output> {
    if COUNT.load(Ordering::Relaxed) == 0 {
        return None;
    }
    lock(&OUTPUTS).get(&(signal::level_index(dimension), pos)).copied()
}

/// A Wrench on a sensor: the Altitude Sensor turns its dial and tells its height and air pressure (its goggle
/// lines); the Laser Pointer inverts its redstone. (The Velocity Sensor's side is its panel now.)
fn wrenched(host: &mut dyn Host, pos: Pos, block: &str) {
    let who = host.acting_player().map(|p| p.uuid);
    match block {
        rules::ALTITUDE => {
            let radial = host.block_property(pos, "dial").as_deref() == Some("radial");
            host.set_block_property(pos, "dial", if radial { "linear" } else { "radial" });
            let (frame, _) = frame_of(&*host, pos);
            let y = frame.position[1] - 0.5;
            if let Some(who) = who {
                let line = format!("Height: {y:.1} | Air Pressure: {}%", rules::air_pressure_percent(y));
                host.action_bar(who, Text::literal(line));
            }
        }
        rules::LASER_POINTER => {
            let inverted = host.block_property(pos, "inverted").as_deref() == Some("true");
            host.set_block_property(pos, "inverted", if inverted { "false" } else { "true" });
        }
        _ => {}
    }
}

/// `/sensor <x> <y> <z>` (operators, for test worlds): what the sensor there gives on each side, also one kept in a
/// flying ship's plot, which a player can't see.
fn command(host: &mut dyn Host, who: u128, rest: &str) {
    let coords: Vec<i32> = rest.split_whitespace().filter_map(|v| v.parse().ok()).collect();
    let line = match coords.as_slice() {
        &[x, y, z] => {
            let pos = [x, y, z];
            let block = host.block(pos);
            let level = signal::host_level(host);
            match lock(&OUTPUTS).get(&(level, pos)).copied() {
                Some(o) => format!(
                    "{block} at {pos:?}: down {} up {} north {} south {} west {} east {}, strongest {}",
                    o.sides[0],
                    o.sides[1],
                    o.sides[2],
                    o.sides[3],
                    o.sides[4],
                    o.sides[5],
                    o.sides.iter().max().copied().unwrap_or(0)
                ),
                None => format!("{block} at {pos:?}: no sensor ticking there"),
            }
        }
        _ => "/sensor <x> <y> <z>".to_owned(),
    };
    host.tell(who, Text::literal(line));
}

impl Hooks for Sensors {
    fn register_commands(&self, _: &mut dyn Host, event: &mut crate::compat::RegisterCommandsEvent<'_>) {
        let mut c = crate::compat::NativeCommand::new("sensor <text:text>");
        c.level = 2;
        event.commands.push(c);
    }

    fn perform_command(&self, host: &mut dyn Host, event: &mut crate::compat::PerformCommandEvent<'_>) -> Flow {
        let Some(rest) = event.command.trim().strip_prefix("sensor ") else { return Flow::Continue };
        if event.player.permission < 2 {
            return Flow::Continue;
        }
        command(host, event.player.uuid, rest);
        Flow::Cancel
    }

    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        rules::is_any(event.block).then(|| (event.block.to_owned(), Compound::new()))
    }

    /// The client draws the panels from it (`value_box::decorate` adds their keys), and the Laser Pointer's beam.
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        create_kinetics::rules::value_box_blocks::has_boxes(&event.entity.id).then(Compound::new)
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if rules::is_any(event.block) {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if !rules::is_any(&event.entity.id) || host.window() {
            return;
        }
        learn_defaults(&*host);
        let id = event.entity.id.clone();
        tick(host, event.pos, &id, &event.entity.nbt);
    }

    /// The entries of sensors that stopped ticking (their chunk unloaded, or the block went) and old laser hits go.
    fn server_tick(&self, _: &mut dyn Host, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickStart { world_running: true } = event.phase {
            let now = NOW.fetch_add(1, Ordering::Relaxed) + 1;
            if COUNT.load(Ordering::Relaxed) > 0 {
                let mut table = lock(&OUTPUTS);
                table.retain(|_, o| now - o.seen < MAX_AGE);
                COUNT.store(table.len(), Ordering::Relaxed);
            }
            let mut hits = lock(&LASER_HITS);
            if !hits.is_empty() {
                hits.retain(|_, (_, seen)| now - *seen < MAX_AGE);
            }
        }
    }

    fn block_signal(&self, level: &dyn LevelHost, event: &mut BlockSignalEvent) {
        if COUNT.load(Ordering::Relaxed) == 0 {
            return;
        }
        let Some(sensor) = sensor_of(level, event.state) else { return };
        if !rules::is_sensor(sensor) {
            return;
        }
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let Some(out) = output_at(event.dimension, pos) else { return };
        let side = util::dir(event.face);
        event.signal = if event.direct {
            if out.strong == Some(side) { out.sides[index(side)] } else { 0 }
        } else {
            out.sides[index(side)]
        };
        signal::mask(event);
    }

    fn is_signal_source(&self, level: &dyn LevelHost, event: &mut IsSignalSourceEvent) {
        if sensor_of(level, event.state).is_some_and(rules::is_sensor) {
            event.source = true;
        }
    }

    /// A comparator reads a sensor's strongest side (`assumed`).
    fn has_analog_output(&self, level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        if sensor_of(level, event.state).is_some_and(rules::is_sensor) {
            event.output = true;
        }
    }

    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        if COUNT.load(Ordering::Relaxed) == 0 || !sensor_of(level, event.state).is_some_and(rules::is_sensor) {
            return;
        }
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        if let Some(out) = output_at(event.dimension, pos) {
            event.output = out.sides.iter().copied().max().unwrap_or(0);
        }
    }

    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        let block = host.block(pos);
        if !rules::is_any(&block) || !signal::holds_wrench(&*host) {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if player.sneaking {
            return util::wrench(host, pos, |_| {});
        }
        if util::click_repeated(&*host, player.uuid, pos) {
            return Flow::Cancel;
        }
        wrenched(host, pos, &block);
        util::click_taken(&*host, player.uuid, pos);
        Flow::Cancel
    }

    /// How each is placed (`assumed`, from their states): the Altitude Sensor as a lever; the Velocity Sensor and the
    /// Laser Pointer pointing away from the face clicked; the Gimbal Sensor along the player's look; the Optical and
    /// Laser Sensors looking away from the face clicked.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockStateId>> {
        let context = event.context;
        let block = context.item.as_str();
        if !rules::is_any(block) {
            return None;
        }
        let clicked = util::dir(context.face);
        let look = looking(context.yaw, 0.0);
        let state = event.state;
        let placed = match block {
            rules::ALTITUDE => {
                let (face, facing) = match clicked {
                    Dir::Up => ("floor", look),
                    Dir::Down => ("ceiling", look),
                    wall => ("wall", wall),
                };
                level.state_with_property(state, "face", face).and_then(|s| level.state_with_property(s, "facing", facing.name()))
            }
            rules::VELOCITY | rules::LASER_POINTER => level.state_with_property(state, "facing", clicked.name()),
            rules::GIMBAL => {
                let axis = if look.axis() == Axis::X { "x" } else { "z" };
                level.state_with_property(state, "axis", axis)
            }
            _ => {
                let (target, facing) = rules::placed_look(clicked, look);
                level.state_with_property(state, "target", target).and_then(|s| level.state_with_property(s, "facing", facing.name()))
            }
        };
        placed.map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_published_output_is_a_change_once_and_a_quiet_new_sensor_is_none() {
        let pos = [1, 2, 3];
        assert!(!publish(9, pos, [0; 6], None));
        assert!(publish(9, pos, [4; 6], None));
        assert!(!publish(9, pos, [4; 6], None));
        assert!(publish(9, pos, [4; 6], Some(Dir::Down)));
        assert_eq!(lock(&OUTPUTS).get(&(9, pos)).map(|o| o.sides[0]), Some(4));
        assert!(COUNT.load(Ordering::Relaxed) > 0);
        assert_eq!(index(Dir::East), 5);
    }

    #[test]
    fn a_sensors_states_are_told_from_other_blocks_by_its_default_state() {
        use crate::machines::diodes_signal::fake::Registry;
        let mut level = Registry::default();
        // A lever-like block first (a `face` and a `facing`), then the Altitude and Gimbal Sensors.
        level.block(&[("face", LOOKS), ("facing", SIDES4)]);
        level.block(PROPS[0]);
        level.block(PROPS[2]);
        {
            let mut defaults = DEFAULTS.lock().unwrap();
            defaults[0] = Some(level.find(&[("dial", "linear"), ("face", "floor"), ("facing", "north")]));
            defaults[2] = Some(level.find(&[("axis", "x")]));
        }
        let altitude = level.find(&[("dial", "radial"), ("face", "wall"), ("facing", "east")]);
        assert_eq!(sensor_of(&level, altitude), Some(rules::ALTITUDE));
        assert_eq!(sensor_of(&level, level.find(&[("axis", "z")])), Some(rules::GIMBAL));
        assert_eq!(sensor_of(&level, level.find(&[("face", "wall"), ("facing", "east")])), None);
    }
}
