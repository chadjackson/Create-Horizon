//! Simulated's Linked Typewriter (`simulated:linked_typewriter`): a keyboard of Redstone Link frequencies. The binds
//! table, the client's modes and the messages are `create_kinetics::rules::linked_typewriter`; this is the glue, on
//! the Lectern Controller's session (`lectern_controller.rs`: the range) and the Linked Controller's transmitters
//! (`linked_controller.rs`, `redstone_link.rs`'s `controller_*`).
//!
//! Using it (`docs`, its tooltip):
//! - right-click it: typing starts (within the lectern's range of it) or stops ("Now controlling %s"); while it
//!   runs the movement keys are taken over and every bound key held down transmits its pair of frequencies at 15,
//!   from the typewriter's position (`assumed`); walking away, a screen opening or the block breaking ends it;
//!   `powered` shows a player typing on it (`assumed`);
//! - right-click it with a Linked Controller: the controller's six pairs go to W, S, A, D, Space and Left Shift;
//! - right-click a Redstone Link with the typewriter item: bind mode; the next keyboard key pressed is bound to that
//!   link's two frequency items, on the item (written on the next inventory tick, as the controller's binds);
//! - placing the item puts its binds into the block, and breaking the block puts them on the dropped item;
//! - sneaking right-click with an empty hand: `adapted`, the original's manual Configuration Interface isn't ported:
//!   it tells the number of keys bound and asks to confirm; a second one within 3 s (`assumed`) clears every bind.
//!   A Wrench sneak-click picks the block up.
//!
//! While typing, a press of a bound key is taken from the game (`key_mapping_pre`): E bound to a frequency transmits
//! and doesn't open the inventory. Escape can't be bound, so it still pauses, which ends typing.
//!
//! Known differences, for the README:
//! - Only keys bound to a vanilla mapping are taken (`key_mapping_pre` names vanilla's mappings): another mod's own
//!   key mapping on a bound key still acts.
//! - Not usable on a flying ship (clicks there go through `structure_click.rs`, which doesn't route it).
//! - Sessions are kept in memory: a restart ends them. No sounds, no advancement or statistic, no display source.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use create_kinetics::rules::lectern_controller::in_range;
use create_kinetics::rules::linked_controller::{self as controller_rules, Effect, Server};
use create_kinetics::rules::linked_typewriter::{self as rules, Binds, Client, Message, Mode, Reply, SneakClick};
use create_kinetics::rules::redstone_link::Key;
use crate::compat::{
    BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockStateId, Compound, ComponentTypesEvent,
    DestroyBlockEvent, Flow, Hooks, Host, HudEvent, InventoryTickEvent, ItemStack, KeyEvent, LevelHost,
    LootDropsEvent, MovementInputEvent, NativeScreenKind, NetFromClientEvent, NetFromServerEvent, PlaceBlockEvent,
    PlayerTickEvent, RightClickBlockEvent, StateForPlacementEvent, Tag, Text, UseItemOnEvent,
};

use super::diodes_signal as signal;
use super::linked_controller;
use super::redstone_link as link;
use crate::util;

pub const ID: &str = rules::BLOCK;
const LINK: &str = "create:redstone_link";
/// The saved binds, in the block entity and in the item's component.
const KEYS: &str = "Keys";
/// Ticks a typist's own tick may be missing before the typewriter lets them go (the lectern's).
const SEEN_MAX_AGE: i64 = 5;
/// `Player.getEyeHeight`.
const EYE: f64 = 1.62;
const EYE_SNEAKING: f64 = 1.27;

struct Typewriter;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Typewriter)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

type Pair = [Option<ItemStack>; 2];

// ---- the binds, saved --------------------------------------------------------------------------------------------

/// The binds under `Keys`: each `{Key, First, Last}`, the frequency items as stacks.
fn binds_of(nbt: &Compound) -> Binds<Pair> {
    let mut binds = Binds::default();
    if let Some(Tag::List(list)) = util::get(nbt, KEYS) {
        for entry in list {
            let Some(Tag::String(key)) = entry.get("Key") else { continue };
            let first = entry.get("First").and_then(util::stack_of);
            let last = entry.get("Last").and_then(util::stack_of);
            binds.set(&key.to_string_lossy(), [first, last]);
        }
    }
    binds
}

fn binds_tag(binds: &Binds<Pair>) -> Tag {
    let list = binds
        .keys
        .iter()
        .map(|(key, [first, last])| {
            let mut entry = Compound::new();
            entry.insert("Key".into(), Tag::String(key.as_str().into()));
            if let Some(first) = first {
                entry.insert("First".into(), util::stack_tag(first));
            }
            if let Some(last) = last {
                entry.insert("Last".into(), util::stack_tag(last));
            }
            Tag::Compound(entry)
        })
        .collect();
    Tag::List(list)
}

fn set_binds(nbt: &mut Compound, binds: &Binds<Pair>) {
    nbt.insert(KEYS.into(), binds_tag(binds));
}

/// The item's binds (its component, the same `Keys` layout).
fn item_binds(stack: &ItemStack) -> Binds<Pair> {
    match stack.data().and_then(|d| d.other(rules::COMPONENT)) {
        Some(Tag::Compound(tag)) => binds_of(tag),
        _ => Binds::default(),
    }
}

fn item_tag(binds: &Binds<Pair>) -> Tag {
    let mut tag = Compound::new();
    set_binds(&mut tag, binds);
    Tag::Compound(tag)
}

fn key_of(pair: &Pair) -> Key {
    link::controller_key(pair[0].as_ref(), pair[1].as_ref())
}

fn is_typewriter(stack: &ItemStack) -> bool {
    &*stack.item == ID
}

// ---- memory --------------------------------------------------------------------------------------------------------

/// A player typing: where, and where their eyes were when their own tick last ran.
#[derive(Clone, Copy)]
struct Typing {
    dimension: &'static str,
    pos: [i32; 3],
    seen: i64,
    eye: [f64; 3],
}

/// The players typing, by UUID.
static TYPING: LazyLock<Mutex<HashMap<u128, Typing>>> = LazyLock::new(Default::default);
/// Each typist's open transmitters and the level index they are in.
static SERVERS: Mutex<BTreeMap<u128, (Server<Key>, u8)>> = Mutex::new(BTreeMap::new());
/// Messages from clients, by player, waiting for that player's tick.
static INBOX: Mutex<BTreeMap<u128, Vec<Message>>> = Mutex::new(BTreeMap::new());
/// A bind waiting for the next inventory tick: the key and the link's two frequency items.
static BINDS: Mutex<BTreeMap<u128, (String, Pair)>> = Mutex::new(BTreeMap::new());
static BIND_COUNT: AtomicUsize = AtomicUsize::new(0);
/// The last sneaking click with an empty hand, by player: where and when (the "click again to confirm").
static ASKED: LazyLock<Mutex<HashMap<u128, (&'static str, [i32; 3], i64)>>> = LazyLock::new(Default::default);
/// The binds of a typewriter being broken, for its drop (its block entity may be gone by then).
static BROKEN: LazyLock<Mutex<HashMap<(&'static str, [i32; 3]), Tag>>> = LazyLock::new(Default::default);
/// The client's own state.
static CLIENT: LazyLock<Mutex<Client>> = LazyLock::new(Default::default);

fn eye_of(position: [f64; 3], sneaking: bool) -> [f64; 3] {
    [position[0], position[1] + if sneaking { EYE_SNEAKING } else { EYE }, position[2]]
}

fn say(host: &mut dyn Host, who: u128, key: &str, english: &str, args: Vec<Text>) {
    host.action_bar(who, Text::translate_with_fallback(key, english, args));
}

fn name() -> Text {
    Text::translate_with_fallback("block.simulated.linked_typewriter", "Linked Typewriter", vec![])
}

fn tell(host: &mut dyn Host, who: u128, reply: &Reply) {
    let _ = host.net_send_to_player(who, rules::CHANNEL, &rules::encode_reply(reply));
}

fn apply(level: u8, effects: Vec<Effect<Key>>) {
    for effect in effects {
        match effect {
            Effect::Add { key, pos } => link::controller_add(level, &key, pos),
            Effect::Move { key, from, to } => {
                link::controller_remove(level, &key, from);
                link::controller_add(level, &key, to);
            }
            Effect::Remove { key, pos } => link::controller_remove(level, &key, pos),
        }
    }
}

/// Every transmitter of the player goes.
fn release(uuid: u128) {
    let gone = lock(&SERVERS).remove(&uuid);
    if let Some((mut server, level)) = gone {
        apply(level, server.clear());
    }
}

/// The player stops typing (`tell`: their client is told, with the line).
fn stop(host: &mut dyn Host, uuid: u128, tell_them: bool) {
    if lock(&TYPING).remove(&uuid).is_none() {
        return;
    }
    release(uuid);
    if tell_them {
        tell(host, uuid, &Reply::End);
        say(host, uuid, "simulated.linked_typewriter.stop_controlling", "Stopped controlling %s", vec![name()]);
    }
}

/// The player starts typing on the typewriter at `pos`, if they are near and nobody else types on it.
fn start(host: &mut dyn Host, uuid: u128, pos: [i32; 3], eye: [f64; 3]) {
    let dimension = host.dimension();
    if !in_range(eye, pos) {
        return;
    }
    let taken = lock(&TYPING).iter().any(|(who, t)| *who != uuid && t.dimension == dimension && t.pos == pos);
    if taken {
        return;
    }
    let Some(entity) = host.mod_block_entity(pos) else { return };
    let keys = binds_of(&entity.nbt).names();
    // One typewriter at a time.
    stop(host, uuid, false);
    let seen = util::game_time(&*host);
    lock(&TYPING).insert(uuid, Typing { dimension, pos, seen, eye });
    tell(host, uuid, &Reply::Start { pos, keys });
    say(host, uuid, "simulated.linked_typewriter.start_controlling", "Now controlling %s", vec![name()]);
}

/// The typists' pressed keys, by the typewriter's binds, opened or kept alive at the typewriter's position.
fn receive(host: &mut dyn Host, uuid: u128, level: u8, pos: [i32; 3], keys: &[String], pressed: bool) -> Vec<Effect<Key>> {
    let Some(entity) = host.mod_block_entity(pos) else { return Vec::new() };
    let binds = binds_of(&entity.nbt);
    let keyed: Vec<(usize, Key)> =
        keys.iter().filter_map(|k| Some((binds.index(k)?, key_of(binds.get(k)?)))).collect();
    let mut servers = lock(&SERVERS);
    let entry = servers.entry(uuid).or_insert_with(|| (Server::default(), level));
    entry.1 = level;
    entry.0.receive(pos, &keyed, pressed)
}

/// The typewriter item used on the Redstone Link at `link`: the server tells the client, which then waits for the
/// next key (a click the control socket makes reaches no client mouse hook, so the server's side of it decides).
/// Heard once for both hands, both hooks and a held use button.
fn bind_click(host: &mut dyn Host, who: u128, link: [i32; 3]) {
    if util::held_click(&*host, who, link) {
        return;
    }
    tell(host, who, &Reply::Bind { link });
    say(host, who, "simulated.linked_typewriter.bind_item", "Press any key to bind this frequency to the respective key",
        vec![]);
}

/// `key_mapping_pre` (client): while typing, a press of a key the typewriter has bound is taken from the game, so E
/// bound to a frequency doesn't also open the inventory (which would end typing); in bind mode the key pressed is the
/// bind's alone. The hook names the vanilla mapping, not the key: the key is the one that mapping is bound to now.
/// Only presses are taken; the release always reaches the game, and a press it never saw leaves nothing held. The
/// typewriter itself still hears the key through `input_key` (`key` above), which comes after.
pub fn key_mapping_pre(host: &mut dyn mod_api::ClientHost, event: &mut mod_api::KeyMappingPreEvent) -> mod_api::Flow {
    // Cheapest first: a release, or no session on this client.
    if !event.pressed || lock(&CLIENT).mode == Mode::Idle {
        return mod_api::Flow::Continue;
    }
    let mapping: &str = &event.mapping;
    let Some(key) = host.all_keybinds().into_iter().find(|bind| bind.owner.is_empty() && bind.id == mapping).map(|bind| bind.key)
    else {
        return mod_api::Flow::Continue;
    };
    if lock(&CLIENT).consumes(&key) { mod_api::Flow::Cancel } else { mod_api::Flow::Continue }
}

fn playing(host: &dyn Host) -> bool {
    host.client_state().is_some_and(|client| client.screen == NativeScreenKind::Playing)
}

fn send(host: &mut dyn Host, messages: Vec<Message>) {
    for message in messages {
        let _ = host.net_send_to_server(rules::CHANNEL, &rules::encode(&message));
    }
}

/// Whether `state` is a typewriter's, read from its properties alone (only it has `facing`, `powered` and nothing
/// else among the blocks a placement hook sees with this item: the item says which block it is).
fn with_facing(level: &dyn LevelHost, state: BlockStateId, facing: &str) -> Option<BlockStateId> {
    level.state_with_property(state, "facing", facing)
}

impl Hooks for Typewriter {
    fn component_types(&self, event: &mut ComponentTypesEvent<'_>) {
        if !event.types.iter().any(|t| t == rules::COMPONENT) {
            event.types.push(rules::COMPONENT.to_owned());
        }
    }

    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        (event.block == ID).then(|| {
            let mut nbt = Compound::new();
            set_binds(&mut nbt, &Binds::default());
            (ID.to_owned(), nbt)
        })
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == ID {
            event.ticks = true;
        }
    }

    /// `powered` follows whether a player types on it; a typist whose own tick stopped (they left) is let go.
    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id != ID || host.window() {
            return;
        }
        let dimension = host.dimension();
        let now = util::game_time(&*host);
        let (used, stale) = {
            let typing = lock(&TYPING);
            let here = typing.iter().find(|(_, t)| t.dimension == dimension && t.pos == event.pos);
            match here {
                Some((who, t)) if now - t.seen > SEEN_MAX_AGE => (false, Some(*who)),
                Some(_) => (true, None),
                None => (false, None),
            }
        };
        if let Some(who) = stale {
            lock(&TYPING).remove(&who);
            release(who);
        }
        if (host.block_property(event.pos, "powered").as_deref() == Some("true")) != used {
            host.set_block_property(event.pos, "powered", if used { "true" } else { "false" });
        }
    }

    /// Placed facing the player (`assumed`, as a lectern).
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockStateId>> {
        if event.context.item != ID {
            return None;
        }
        let facing = create_kinetics::looking(event.context.yaw, 0.0).opposite();
        with_facing(level, event.state, facing.name()).map(Some)
    }

    /// The item's binds go into the block.
    fn place_block(&self, host: &mut dyn Host, event: &mut PlaceBlockEvent<'_>) {
        if !is_typewriter(event.stack) {
            return;
        }
        let binds = item_binds(event.stack);
        if binds.is_empty() {
            return;
        }
        host.change_mod_block_entity(event.pos, &mut |e| set_binds(&mut e.nbt, &binds));
    }

    /// Breaking it ends its session and keeps its binds for the drop.
    fn destroy_block(&self, host: &mut dyn Host, event: &mut DestroyBlockEvent) -> Flow {
        if host.block(event.pos) != ID {
            return Flow::Continue;
        }
        let dimension = host.dimension();
        if let Some(entity) = host.mod_block_entity(event.pos) {
            lock(&BROKEN).insert((dimension, event.pos), binds_tag(&binds_of(&entity.nbt)));
        }
        let user = lock(&TYPING).iter().find(|(_, t)| t.dimension == dimension && t.pos == event.pos).map(|(w, _)| *w);
        if let Some(user) = user {
            stop(host, user, true);
        }
        Flow::Continue
    }

    /// `docs`: "Frequencies are _saved_ when the Linked Typewriter is _broken_": the drop carries the binds.
    fn loot_drops(&self, host: &mut dyn Host, event: &mut LootDropsEvent<'_>) {
        let Some((pos, _)) = event.context.block else { return };
        if !event.drops.iter().any(is_typewriter) {
            return;
        }
        let dimension = host.dimension();
        let saved = lock(&BROKEN).remove(&(dimension, pos));
        let binds = match host.mod_block_entity(pos).filter(|e| e.id == ID) {
            Some(entity) => binds_of(&entity.nbt),
            None => match saved {
                Some(Tag::List(list)) => {
                    let mut nbt = Compound::new();
                    nbt.insert(KEYS.into(), Tag::List(list));
                    binds_of(&nbt)
                }
                _ => return,
            },
        };
        if binds.is_empty() {
            return;
        }
        for drop in event.drops.iter_mut().filter(|d| is_typewriter(d)) {
            let _ = host.set_component(drop, rules::COMPONENT, item_tag(&binds));
        }
    }

    /// A click toggles typing; with a Linked Controller its keys are taken; sneaking tells the count or clears.
    /// The typewriter item on a Redstone Link is bind mode (the client's): the link's own click is held back.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        let block = host.block(pos);
        if block == LINK {
            let Some(player) = host.acting_player() else { return Flow::Continue };
            let holds = host.held_stack(player.uuid).is_some_and(|s| is_typewriter(&s));
            if !holds || player.sneaking {
                return Flow::Continue;
            }
            bind_click(host, player.uuid, pos);
            return Flow::Cancel;
        }
        if block != ID {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        let held = host.held_stack(player.uuid);
        if player.sneaking {
            if signal::holds_wrench(&*host) {
                return util::wrench(host, pos, |_| {});
            }
            if !signal::hands_empty(host) {
                return Flow::Continue;
            }
            if util::held_click(&*host, player.uuid, pos) {
                return Flow::Cancel;
            }
            let dimension = host.dimension();
            let now = util::game_time(&*host);
            let last = lock(&ASKED).remove(&player.uuid).filter(|(d, p, _)| *d == dimension && *p == pos).map(|(_, _, t)| t);
            match rules::sneak_click(last, now) {
                SneakClick::Clear => {
                    host.change_mod_block_entity(pos, &mut |e| set_binds(&mut e.nbt, &Binds::default()));
                    host.block_entity_sync(pos);
                    say(host, player.uuid, "simulated.linked_typewriter.key_count", "%1$s configured keys",
                        vec![Text::literal("0".to_owned())]);
                }
                SneakClick::Ask => {
                    let count = host.mod_block_entity(pos).map_or(0, |e| binds_of(&e.nbt).len());
                    lock(&ASKED).insert(player.uuid, (dimension, pos, now));
                    let who = player.uuid;
                    host.tell(who, Text::translate_with_fallback(
                        "simulated.linked_typewriter.confirm_delete_all",
                        "This will delete all current keybinds. Click again to confirm.",
                        vec![],
                    ));
                    say(host, who, "simulated.linked_typewriter.key_count", "%1$s configured keys",
                        vec![Text::literal(count.to_string())]);
                }
            }
            return Flow::Cancel;
        }
        if util::held_click(&*host, player.uuid, pos) {
            return Flow::Cancel;
        }
        if let Some(controller) = held.filter(|s| &*s.item == controller_rules::CONTROLLER) {
            let items = linked_controller::items_of(&controller);
            let pairs: [Pair; 6] = std::array::from_fn(|k| {
                [
                    items[controller_rules::frequency_slot(k, true)].clone(),
                    items[controller_rules::frequency_slot(k, false)].clone(),
                ]
            });
            let mut binds = host.mod_block_entity(pos).map(|e| binds_of(&e.nbt)).unwrap_or_default();
            binds.take_controller(&pairs, |p| p[0].is_none() && p[1].is_none());
            host.change_mod_block_entity(pos, &mut |e| set_binds(&mut e.nbt, &binds));
            host.block_entity_sync(pos);
            say(host, player.uuid, "simulated.linked_typewriter.controller_bound", "Controller frequencies bound", vec![]);
            return Flow::Cancel;
        }
        let dimension = host.dimension();
        let mine = lock(&TYPING).get(&player.uuid).is_some_and(|t| t.dimension == dimension && t.pos == pos);
        if mine {
            stop(host, player.uuid, true);
        } else {
            start(host, player.uuid, pos, eye_of(player.position, player.sneaking));
        }
        Flow::Cancel
    }

    /// The typewriter item on a Redstone Link isn't placed (bind mode is the client's).
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if is_typewriter(event.stack) && host.block(event.pos) == LINK {
            // Whichever of the two hooks hears the click first starts bind mode.
            if let Some(player) = host.acting_player()
                && !player.sneaking
            {
                bind_click(host, player.uuid, event.pos);
            }
            return Flow::Cancel;
        }
        Flow::Continue
    }

    // ---- the client ----------------------------------------------------------------------------------------------

    fn key(&self, host: &mut dyn Host, event: &mut KeyEvent<'_>) {
        if !host.window() {
            return;
        }
        let idle = lock(&CLIENT).mode == Mode::Idle;
        if idle {
            return;
        }
        let messages = lock(&CLIENT).key(event.key, event.pressed);
        send(host, messages);
    }

    fn client_tick_post(&self, host: &mut dyn Host, _: &mut crate::compat::ClientTickPostEvent) {
        if !host.window() || lock(&CLIENT).mode == Mode::Idle {
            return;
        }
        let blocked = !playing(&*host);
        let messages = lock(&CLIENT).tick(blocked);
        send(host, messages);
    }

    /// The movement keys are the typewriter's while typing.
    fn movement_input(&self, host: &dyn Host, event: &mut MovementInputEvent) {
        if host.window() && lock(&CLIENT).captures_movement() {
            event.forward = 0.0;
            event.strafe = 0.0;
            event.jump = false;
            event.sneak = false;
        }
    }

    /// Bind mode's hint.
    fn hud(&self, host: &mut dyn Host, event: &mut HudEvent<'_>) {
        if !matches!(lock(&CLIENT).mode, Mode::Bind(_)) {
            return;
        }
        let Some(client) = host.client_state() else { return };
        if client.screen != NativeScreenKind::Playing || client.gui_hidden {
            return;
        }
        let line = super::goggles::lang(&*host)
            .get("simulated.linked_typewriter.bind_item")
            .unwrap_or_else(|| "Press any key to bind this frequency to the respective key".to_owned());
        let width = host.text_width(&line);
        let (w, h) = (client.gui_size[0] as f32, client.gui_size[1] as f32);
        host.text(event.batch, &line, [(w - width) / 2.0, h - 60.0], 0xFF_AA00, true);
    }

    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != rules::CHANNEL {
            return;
        }
        match rules::decode_reply(event.data) {
            Some(Reply::Start { pos, keys }) => lock(&CLIENT).start(pos, keys),
            Some(Reply::End) => {
                let messages = lock(&CLIENT).end();
                send(host, messages);
            }
            Some(Reply::Bind { link }) => lock(&CLIENT).toggle_bind(link),
            None => {}
        }
    }

    // ---- the server ----------------------------------------------------------------------------------------------

    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != rules::CHANNEL {
            return;
        }
        if let Some(message) = rules::decode(event.data) {
            let mut inbox = lock(&INBOX);
            let queue = inbox.entry(event.player).or_default();
            if queue.len() < 64 {
                queue.push(message);
            }
        }
    }

    /// A typist's own tick: where their eyes are (they are let go out of range or when the block is gone), their
    /// messages, and their transmitters' ageing.
    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        let Some(player) = host.acting_player() else { return };
        let uuid = player.uuid;
        let messages = lock(&INBOX).remove(&uuid).unwrap_or_default();
        let typing = lock(&TYPING).get(&uuid).copied();
        let has_server = lock(&SERVERS).contains_key(&uuid);
        if messages.is_empty() && typing.is_none() && !has_server {
            return;
        }
        let dimension = host.dimension();
        let level = signal::host_level(&*host);
        let eye = eye_of(player.position, player.sneaking);
        if let Some(t) = typing {
            let gone = t.dimension != dimension || host.block(t.pos) != ID || !in_range(eye, t.pos);
            if gone {
                stop(host, uuid, true);
            } else {
                let now = util::game_time(&*host);
                if let Some(t) = lock(&TYPING).get_mut(&uuid) {
                    t.seen = now;
                    t.eye = eye;
                }
            }
        }
        let typing = lock(&TYPING).get(&uuid).copied();
        let mut effects = Vec::new();
        for message in messages {
            match message {
                Message::Input { pos, keys, pressed } => {
                    if player.game_mode == util::SPECTATOR && pressed {
                        continue;
                    }
                    // A release still goes through after the session ended, so nothing stays on.
                    let ours = typing.is_some_and(|t| t.pos == pos && t.dimension == dimension);
                    if !ours && pressed {
                        continue;
                    }
                    effects.extend(receive(host, uuid, level, pos, &keys, pressed));
                }
                Message::Stop { pos } => {
                    if typing.is_some_and(|t| t.pos == pos) {
                        stop(host, uuid, false);
                    }
                }
                Message::Bind { key, link: at } => {
                    if player.game_mode == util::SPECTATOR {
                        continue;
                    }
                    if !host.held_stack(uuid).is_some_and(|s| is_typewriter(&s)) || host.block(at) != LINK {
                        continue;
                    }
                    let Some(entity) = host.mod_block_entity(at) else { continue };
                    let stacks = link::link_stacks(&entity.nbt);
                    {
                        let mut binds = lock(&BINDS);
                        binds.insert(uuid, (key.clone(), stacks));
                        BIND_COUNT.store(binds.len(), Ordering::Relaxed);
                    }
                    say(host, uuid, "simulated.linked_typewriter.key_bound", "Frequency bound to %1$s",
                        vec![Text::literal(rules::label(&key))]);
                }
            }
        }
        {
            let mut servers = lock(&SERVERS);
            if let Some((server, at)) = servers.get_mut(&uuid) {
                effects.extend(server.tick());
                for (key, pos) in server.alive() {
                    link::controller_touch(*at, key, pos);
                }
                if server.is_empty() {
                    servers.remove(&uuid);
                }
            }
        }
        apply(level, effects);
    }

    /// A bind is written to the held typewriter item.
    fn inventory_tick(&self, host: &mut dyn Host, event: &mut InventoryTickEvent) {
        if !event.selected || BIND_COUNT.load(Ordering::Relaxed) == 0 {
            return;
        }
        let Some(player) = host.acting_player() else { return };
        let Some((key, stacks)) = lock(&BINDS).get(&player.uuid).cloned() else { return };
        let Some(mut stack) = host.carried_stack(event.slot).map(|s| s.clone()) else { return };
        if !is_typewriter(&stack) {
            return;
        }
        let mut binds = item_binds(&stack);
        if !binds.set(&key, stacks) {
            say(host, player.uuid, "simulated.linked_typewriter.full", "No more keys can be bound", vec![]);
        }
        let _ = host.set_component(&mut stack, rules::COMPONENT, item_tag(&binds));
        if let Some(slot) = host.carried_stack(event.slot) {
            *slot = stack;
        }
        let mut pending = lock(&BINDS);
        pending.remove(&player.uuid);
        BIND_COUNT.store(pending.len(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(item: &str) -> ItemStack {
        ItemStack { item: item.into(), count: 1, damage: 0, extra: None }
    }

    #[test]
    fn binds_round_trip_through_their_tag() {
        let mut binds: Binds<Pair> = Binds::default();
        binds.set("key.keyboard.a", [Some(stack("minecraft:stone")), None]);
        binds.set("key.keyboard.left.shift", [None, Some(stack("minecraft:dirt"))]);
        let mut nbt = Compound::new();
        set_binds(&mut nbt, &binds);
        let back = binds_of(&nbt);
        assert_eq!(back.names(), vec!["key.keyboard.a".to_owned(), "key.keyboard.left.shift".to_owned()]);
        assert_eq!(back.get("key.keyboard.a").and_then(|p| p[0].as_ref()).map(|s| s.item.to_string()),
                   Some("minecraft:stone".to_owned()));
        assert!(back.get("key.keyboard.a").is_some_and(|p| p[1].is_none()));
        assert!(binds_of(&Compound::new()).is_empty());
    }

    #[test]
    fn the_eye_follows_the_pose() {
        assert!((eye_of([0.0, 64.0, 0.0], false)[1] - 65.62).abs() < 1e-9);
        assert_eq!(ID, "simulated:linked_typewriter");
    }
}
