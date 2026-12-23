//! What comes out of a flying ship's blocks comes out at the ship: a ship's real blocks are in its plot (`plot.rs`),
//! so what the game or a machine makes there is moved to the same place on the ship as it flies.
//!
//! - **Entities** (`entity_join_level`): a broken block's drops, a chest's contents, what a Dropper or Dispenser throws,
//!   experience, a boat or armor stand put down, sand that falls. Each is moved at the end of the level tick with its
//!   motion turned with the ship and the ship's own added. An item over a block of the ship that takes items in (a
//!   Hopper, a belt, a Depot) is given [`rules::CATCH_TICKS`] ticks to go in first, so a ship's machines still feed one
//!   another. `assumed`: the mods' texts say only that a ship's blocks "remain completely interactable".
//! - **Items lying on such a block** where the ship is go into it ([`taken_in`]): they are moved into the plot, and come
//!   back out if the block doesn't take them.
//! - **Sounds**: a mod's (`play_level_sound_at_position`) are played again at the ship instead of in the plot. The
//!   game's own blocks' are told from the game events they send ([`heard`], `rules/ship_sounds.rs`), as the pinned
//!   nightly sends those sounds without asking the mods.
//! - **A block breaking** on a ship is heard and seen there ([`breaking`]): the game's own event for it plays in the
//!   plot, where nobody is.
//! - **A Dispenser or Dropper** clicks and smokes there ([`acts`], [`joined`]).
//! - **Particles** this port sends ([`shown_at`]). `adapted`, for the README: what else the game sends as a level event
//!   in a plot (a record in a Jukebox, a Composter, a Brewing Stand) has no hook and stays there.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::Dir;
use create_kinetics::rules::airship_plot as rules;
use create_kinetics::rules::ship_sounds;

use crate::util;
use crate::compat::{Adapter, Host, ParticleOptions, ParticleType};

/// The most entities and sounds waiting for the end of the tick.
const MAX_LEAVING: usize = 4096;
const MAX_SOUNDS: usize = 256;
/// Ticks an entity waits for its ship to be read back (a world just opened) before it is left where it is.
const LOST_TICKS: u32 = 200;

/// The bits of a block broken on a ship (`assumed`: as many as vanilla's 4 x 4 x 4 would be too many to send).
const BREAK_BITS: i32 = 30;
/// `LevelEventHandler` 2000's puffs.
const SMOKE: i32 = 10;

/// Ticks between two looks for items lying on ships' blocks, and how long one a block didn't take is left alone.
const LOOK_EVERY: i64 = 10;
const REFUSED_TICKS: i64 = 400;

/// The items a ship's block didn't take, by entity, and the game time each may be tried again.
static REFUSED: LazyLock<Mutex<HashMap<u32, i64>>> = LazyLock::new(Mutex::default);

struct Leaving {
    dimension: String,
    entity: u32,
    item: bool,
    waited: u32,
}

struct Heard {
    dimension: String,
    sound: String,
    at: [f64; 3],
    source: mod_api::SoundSource,
    volume: f32,
    pitch: f32,
}

static LEAVING: Mutex<Vec<Leaving>> = Mutex::new(Vec::new());
static SOUNDS: Mutex<Vec<Heard>> = Mutex::new(Vec::new());
/// The blocks broken since the last tick whose sound and bits [`breaking`] sent already.
static BROKEN: Mutex<Vec<(String, [i32; 3])>> = Mutex::new(Vec::new());

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn cell_of(at: [f64; 3]) -> [i32; 3] {
    at.map(|c| c.floor() as i32)
}

/// The `entity_join_level` hook: an entity that appears in a plot leaves it at the end of the tick.
pub fn joined(host: &mut dyn mod_api::ServerHost, event: &mod_api::EntityJoinLevelEvent<'_>) {
    if event.cancelled || !rules::in_plot_strip(cell_of(event.pos)) || !rules::leaves(event.kind) {
        return;
    }
    let mut leaving = lock(&LEAVING);
    if leaving.len() < MAX_LEAVING {
        let item = event.kind == "minecraft:item";
        leaving.push(Leaving { dimension: event.dimension.to_owned(), entity: event.entity, item, waited: 0 });
    }
    drop(leaving);
    // A Dropper tells no hook that it drops: its item appears at one spot right before it.
    if event.kind == "minecraft:item" && !event.loaded_from_disk && event.dimension == host.dimension() {
        let adapter = Adapter::Server(&mut *host);
        let cell = cell_of(event.pos);
        let dropper = Dir::ALL.into_iter().find_map(|facing| {
            let step = step(facing);
            let pos = [0, 1, 2].map(|i| cell[i] - step[i]);
            let thrown = Host::block(&adapter, pos) == "minecraft:dropper"
                && util::facing(&adapter, pos, "facing") == Some(facing)
                && ship_sounds::thrown_by(event.pos, util::centre(pos), step);
            thrown.then_some((pos, facing))
        });
        if let Some((pos, facing)) = dropper {
            dispenses(host, event.dimension, pos, facing, ship_sounds::dispensed("minecraft:dirt"));
        }
    }
}

fn step(facing: Dir) -> [i32; 3] {
    let mut step = [0; 3];
    step[facing.axis() as usize] = facing.sign();
    step
}

/// Keeps a sound of the block in the plot cell `pos` for the ship.
fn keep(dimension: &str, pos: [i32; 3], sound: ship_sounds::Sound) {
    let Some(there) = super::ship_frame(dimension, pos) else { return };
    kept(Heard {
        dimension: dimension.to_owned(),
        sound: sound.event,
        at: there.position,
        source: mod_api::SoundSource::Blocks,
        volume: sound.volume,
        pitch: sound.pitch.0 + sound.pitch.1 * util::random_unit(),
    });
}

/// Adds a sound to those waiting, unless it waits already: what a stand-in does (a block placed, a button pressed) is
/// told by both hooks, [`heard`]'s and [`sounded`]'s.
fn kept(sound: Heard) {
    let mut sounds = lock(&SOUNDS);
    let same = |s: &Heard| s.sound == sound.sound && s.dimension == sound.dimension && (0..3).all(|i| (s.at[i] - sound.at[i]).abs() < 0.1);
    if sounds.len() < MAX_SOUNDS && !sounds.iter().any(same) {
        sounds.push(sound);
    }
}

/// The `vanilla_game_event` hook: what a block of a flying ship does (a door opened, a piston pushing, a block placed)
/// is heard at the ship.
pub fn heard(host: &mut dyn mod_api::ServerHost, event: &mod_api::VanillaGameEventEvent<'_>) {
    let pos = cell_of(event.pos);
    if event.cancelled || !rules::in_plot_strip(pos) || event.dimension != host.dimension() {
        return;
    }
    use mod_api::HostBlockStates as _;
    let state = event.affected_state.or_else(|| host.level(event.dimension)?.block_state(&*host, pos));
    match event.event {
        "minecraft:block_place" => {
            // `BlockItem.place`'s volume and pitch.
            let Some(sound) = state.and_then(|state| host.block_states().sound(state)) else { return };
            let (volume, pitch) = ((sound.volume + 1.0) / 2.0, sound.pitch * 0.8);
            keep(event.dimension, pos, ship_sounds::Sound { event: sound.place.to_string(), volume, pitch: (pitch, 0.0) });
        }
        "minecraft:block_destroy" => {
            let told = lock(&BROKEN).iter().any(|(d, p)| d == event.dimension && *p == pos);
            if let Some(state) = state.filter(|_| !told) {
                broken(host, pos, state);
            }
        }
        _ => {
            let adapter = Adapter::Server(&mut *host);
            let block = Host::block(&adapter, pos);
            if let Some(sound) = ship_sounds::of_event(event.event, &block, |key| Host::block_property(&adapter, pos, key)) {
                keep(event.dimension, pos, sound);
            }
        }
    }
}

/// The `dispenser_acts` hook (it answers nothing): a Dispenser's sound for the item, and its smoke.
pub fn acts(host: &mut dyn mod_api::ServerHost, event: &mod_api::DispenserActsEvent<'_>) {
    if !rules::in_plot_strip(event.pos) || event.dimension != host.dimension() {
        return;
    }
    let item = event.stack.item().id(&*host);
    let Some(facing) = util::facing(&Adapter::Server(&mut *host), event.pos, "facing") else { return };
    dispenses(host, event.dimension, event.pos, facing, ship_sounds::dispensed(&item));
}

/// The `block_failed_dispense` hook: the item could do nothing, so the sound kept for it is the failure's instead.
pub fn failed(event: &mod_api::BlockFailedDispenseEvent<'_>) {
    if !rules::in_plot_strip(event.pos) {
        return;
    }
    let Some(there) = super::ship_frame(event.dimension, event.pos) else { return };
    let made = |s: &Heard| s.dimension == event.dimension && s.at == there.position && s.source == mod_api::SoundSource::Blocks;
    let mut sounds = lock(&SOUNDS);
    if let Some(last) = sounds.iter().rposition(made) {
        sounds.remove(last);
    }
    drop(sounds);
    keep(event.dimension, event.pos, ship_sounds::failed());
}

/// `DefaultDispenseItemBehavior`'s `playSound` and `playAnimation` at the ship.
fn dispenses(host: &mut dyn mod_api::ServerHost, dimension: &str, pos: [i32; 3], facing: Dir, sound: ship_sounds::Sound) {
    keep(dimension, pos, sound);
    let (centre, step) = (util::centre(pos), step(facing));
    // The adapter shows them at the ship ([`shown_at`]).
    let front = [0, 1, 2].map(|i| centre[i] + f64::from(step[i]) * 0.6);
    let smoke = ParticleOptions::simple(ParticleType::Smoke);
    Host::send_particles(&mut Adapter::Server(host), &smoke, None, front, [0.1; 3], 0.02, SMOKE);
}

/// The `play_level_sound_at_position` hook: a sound in a flying ship's plot is kept for the ship.
pub fn sounded(host: &dyn mod_api::ServerHost, event: &mod_api::PlayLevelSoundAtPositionEvent<'_>) -> mod_api::Flow {
    if event.cancelled || !rules::in_plot_strip(cell_of(event.position)) {
        return mod_api::Flow::Continue;
    }
    let Some(dimension) = event.level.dimension().id(host) else { return mod_api::Flow::Continue };
    let Some(there) = super::frame_at(&dimension, event.position) else { return mod_api::Flow::Continue };
    kept(Heard {
        dimension,
        sound: event.sound.to_string(),
        at: there.position,
        source: *event.source,
        volume: event.volume,
        pitch: event.pitch,
    });
    mod_api::Flow::Cancel
}

/// Where particles sent at `at` are seen, and `along` (their spread, or one particle's motion) turned the same way.
pub fn shown_at(dimension: &str, at: [f64; 3], along: [f64; 3], motion: bool) -> ([f64; 3], [f64; 3]) {
    match super::frame_at(dimension, at) {
        Some(there) if motion => (there.position, super::rotate(there.rotation, along)),
        Some(there) => (there.position, along),
        None => (at, along),
    }
}

/// Before a block at `pos` is broken: its sound and its bits at the ship, when it is on a flying one.
pub fn breaking(host: &mut dyn mod_api::ServerHost, pos: [i32; 3]) {
    let dimension = host.dimension();
    if super::ship_frame(dimension, pos).is_none() {
        return;
    }
    let Some(state) = host.level(dimension).and_then(|level| level.block_state(&*host, pos)) else { return };
    lock(&BROKEN).push((dimension.to_owned(), pos));
    broken(host, pos, state);
}

/// The sound and the bits of a broken `state` in the plot cell `pos`, at the ship.
fn broken(host: &mut dyn mod_api::ServerHost, pos: [i32; 3], state: mod_api::BlockState) {
    let dimension = host.dimension();
    let Some(there) = super::ship_frame(dimension, pos) else { return };
    use mod_api::HostBlockStates as _;
    let Some(level) = host.level(dimension) else { return };
    if let Some(sound) = host.block_states().sound(state) {
        // `LevelRenderer.levelEvent` 2001's volume and pitch.
        let (volume, pitch) = ((sound.volume + 1.0) / 2.0, sound.pitch * 0.8);
        let _ = level.play_sound(host, &sound.break_sound, there.position, mod_api::SoundSource::Blocks, volume, pitch);
    }
    let bits = ParticleOptions::simple(ParticleType::Block);
    Host::send_particles(&mut Adapter::Server(host), &bits, Some(state.into()), there.position, [0.25; 3], 0.05, BREAK_BITS);
}

/// The end of the level tick: what waits in this level's plots goes to its ships.
pub fn level_tick(host: &mut dyn mod_api::ServerHost) {
    let dimension = host.dimension();
    lock(&BROKEN).retain(|(d, _)| d != dimension);
    let sounds = take(&SOUNDS, |s| s.dimension == dimension);
    if let Some(level) = host.level(dimension).filter(|_| !sounds.is_empty()) {
        for s in sounds {
            let _ = level.play_sound(host, &s.sound, s.at, s.source, s.volume, s.pitch);
        }
    }
    let now = util::game_time(&Adapter::Server(&mut *host));
    if now % LOOK_EVERY == 0 {
        taken_in(host, dimension, now);
    }
    for mut left in take(&LEAVING, |l| l.dimension == dimension) {
        // Gone already: picked up, or taken in by a block.
        let Some(entity) = host.entity(left.entity) else { continue };
        let Some(at) = entity.position(&*host) else { continue };
        if !rules::in_plot_strip(cell_of(at)) {
            continue;
        }
        left.waited += 1;
        let there = super::frame_at(dimension, at);
        let caught = left.item && left.waited <= rules::CATCH_TICKS && caught(host, cell_of(at));
        if caught || (there.is_none() && left.waited < LOST_TICKS) {
            lock(&LEAVING).push(left);
            continue;
        }
        let Some(there) = there else { continue };
        if left.waited > rules::CATCH_TICKS {
            REFUSED.lock().unwrap_or_else(PoisonError::into_inner).insert(left.entity, now + REFUSED_TICKS);
        }
        let motion = super::rotate(there.rotation, entity.velocity(&*host).unwrap_or_default());
        if entity.teleport_to(host, there.position, None) {
            // The ship's velocity is in blocks a second, an entity's in blocks a tick.
            let _ = entity.set_velocity(host, [0, 1, 2].map(|i| motion[i] + there.velocity[i] / 20.0));
        }
    }
}

/// Items lying on a ship's block that takes items in are moved to that block in the plot.
fn taken_in(host: &mut dyn mod_api::ServerHost, dimension: &str, now: i64) {
    let refused: Vec<u32> = {
        let mut refused = REFUSED.lock().unwrap_or_else(PoisonError::into_inner);
        refused.retain(|_, until| *until > now);
        refused.keys().copied().collect()
    };
    for cell in super::cells_where(dimension, rules::takes_items) {
        let Some(there) = super::ship_frame(dimension, cell) else { continue };
        let back = [-there.rotation[0], -there.rotation[1], -there.rotation[2], there.rotation[3]];
        // A box round the block and what lies on it, however the ship is turned.
        let (min, max) = (there.position.map(|c| c - 1.5), there.position.map(|c| c + 1.5));
        for item in Host::item_entities(&Adapter::Server(&mut *host), dimension, min, max) {
            let from_middle = super::rotate(back, [0, 1, 2].map(|i| item.position[i] - there.position[i]));
            if refused.contains(&item.id) || !rules::lies_on(from_middle) {
                continue;
            }
            let Some(entity) = host.entity(item.id) else { continue };
            let motion = entity.velocity(&*host).unwrap_or_default();
            let motion = super::rotate(back, [0, 1, 2].map(|i| motion[i] - there.velocity[i] / 20.0));
            let at = [0, 1, 2].map(|i| f64::from(cell[i]) + 0.5 + from_middle[i]);
            if entity.teleport_to(host, at, None) {
                let _ = entity.set_velocity(host, motion);
                lock(&LEAVING).push(Leaving { dimension: dimension.to_owned(), entity: item.id, item: true, waited: 0 });
            }
        }
    }
}

/// Takes out of `list` what `pick` picks.
fn take<T>(list: &'static Mutex<Vec<T>>, pick: impl Fn(&T) -> bool) -> Vec<T> {
    let mut list = lock(list);
    if list.is_empty() {
        return Vec::new();
    }
    let (now, later) = std::mem::take(&mut *list).into_iter().partition(pick);
    *list = later;
    now
}

/// Whether an item in `cell` lies in or over a block of the ship that takes items in.
fn caught(host: &mut dyn mod_api::ServerHost, cell: [i32; 3]) -> bool {
    let adapter = Adapter::Server(host);
    (0..=rules::CATCH_DEPTH)
        .map(|down| Host::block(&adapter, [cell[0], cell[1] - down, cell[2]]))
        .find(|block| !super::is_air(block))
        .is_some_and(|block| rules::takes_items(&block))
}
