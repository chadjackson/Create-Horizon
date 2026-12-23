//! Using a flying ship's blocks: a chest's or a furnace's menu, a water bucket on a cauldron, a dye on a sign, flint and
//! steel, a block placed with its facing, any block's or item's own use. The rules are `rules::airship_use`.
//!
//! A live ship's real blocks are in its plot (`plot.rs`). A right click on one (heard by `structure_click.rs`, which
//! rays the player's look against the ships) is made there by the game's own player path, on the player's behalf:
//!
//! - **A stand-in player** (a connectionless fake of the level, [`FAKE`]) holds the player's main-hand stack and uses it
//!   on the plot cell (`PlayerRef::perform_action_scoped` with `PlayerAction::UseOn`): the block's use with the item,
//!   then without it, then the item's own use, which places a block item with the facing the click gives. It stands
//!   [`rules::EYE_BACK`] blocks back from the point clicked along the player's look turned into the ship's frame,
//!   sneaking when the player sneaks. What it holds afterwards goes back into the player's hand, and anything else it
//!   got (a filled bottle, the empty bucket of a stack) to the player; a creative player's hand is left as it was and
//!   only gets what it doesn't already have, as vanilla's `ItemUtils.createFilledResult`.
//! - **A menu** the use would open (a chest, a barrel, a furnace, a hopper) can't open for the stand-in, which has no
//!   connection: the game says so (`ActionOutcome::EffectBlocked(FakeEffect::Menu)`), and the block entity's menu is
//!   opened for the player instead (`PlayerRef::open_menu`). A view this port opens itself (`Host::open_menu_with_input`:
//!   a Toolbox's, a Frogport's) asked for the stand-in during its use opens for the player too ([`menu_player`]).
//! - **The menu stays open** while the player is within reach of the block where it is on the ship now: the
//!   `block_interaction_range` hook ([`within_reach`]) answers for the plot's blocks from a table the level tick keeps
//!   ([`level_tick`]), the distance from the player's eye to the block's box in the ship's turned frame.
//! - **A use the game refuses as busy** (a player's own packet turn is running: a guest's click) waits for the level
//!   tick, and runs then if the player still holds the same stack.
//!
//! - **A workstation** (a crafting table, an anvil, a stonecutter, a loom, a grindstone, a smithing or cartography
//!   table) has no block entity: the game's blockless one opens for the player ([`open_station`]) and is closed once
//!   they are too far from the block; an anvil on the ship wears as it is used ([`anvil_used`]).
//!
//! `adapted`, for the README: an enchanting table opens nothing, and a station closes when the player's inventory is
//! empty (the game keeps a blockless one open only while they hold something); a sign's editor doesn't open (a dye or
//! glow ink on a sign works); an adventure player uses blocks with an empty hand (no item use). The use's sounds come
//! out at the ship (`leaving.rs`).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::airship_plot as plots;
use create_kinetics::rules::airship_use as rules;
use create_kinetics::rules::collider::StructurePose;
use create_kinetics::rules::contraption_click;
use create_kinetics::{Dir, Pos};

use crate::compat::{Adapter, Host, ItemStack, NativeInventoryKind, events};
use crate::util;

/// The stand-in that uses ships' blocks: `simulated:ship_u` in a uuid.
pub const FAKE: u128 = 0x7369_6d75_6c61_7465_643a_7368_6970_5f75;
const FAKE_NAME: &str = "[Ship]";
/// `GameType.ADVENTURE`.
const ADVENTURE: i32 = 2;
/// The most uses waiting for the level tick, and the most players kept near a ship's block.
const MAX_WAITING: usize = 64;
const MAX_NEAR: usize = 256;
/// `SoundSource.BLOCKS`.
const BLOCKS: usize = 4;

/// One use of a ship's block, in its plot.
#[derive(Clone, Debug)]
struct Use {
    dimension: String,
    who: u128,
    /// The plot cell, and the point clicked and the stand-in's eye in the plot.
    cell: Pos,
    face: Dir,
    point: [f64; 3],
    eye: [f64; 3],
    yaw: f32,
    pitch: f32,
    sneaking: bool,
    creative: bool,
    /// What the player holds in the main hand (checked again before a use that waited), its slot, and what the
    /// stand-in holds (nothing for an adventure player).
    held: Option<ItemStack>,
    slot: u8,
    stack: Option<ItemStack>,
    /// The player's reach and how far the eye is from the block's box: for the menu's still-valid check.
    reach: f64,
    distance: f64,
}

/// A player kept near a block of a ship's plot, for the menu they have open there.
#[derive(Clone, Debug)]
struct Near {
    dimension: String,
    plot: u32,
    cell: Pos,
    reach: f64,
    distance: f64,
    /// The window of the workstation they have open there, to close when they walk away.
    station: Option<i32>,
}

static WAITING: Mutex<Vec<Use>> = Mutex::new(Vec::new());
static NEAR: LazyLock<Mutex<HashMap<u128, Near>>> = LazyLock::new(Mutex::default);
/// The player a use is being made for, while the stand-in makes it.
static ACTING_FOR: Mutex<Option<u128>> = Mutex::new(None);

/// The live plot's origin of the ship drawn by `anchor`.
pub(crate) fn live_origin(host: &dyn Host, anchor: Pos) -> Option<Pos> {
    let id = super::ship_of_anchor(host, anchor)?;
    let ships = super::lock(&super::SHIPS);
    ships.get(&id)?.plot.as_ref().filter(|p| p.live).map(|p| p.origin)
}

/// A right click on block `local` (named `name`) of the ship drawn by `anchor`, at `point` on `face` (the ship's
/// frame), seen through `pose`: used in the ship's plot. True when it was taken (made, or waiting for the level tick).
/// False for a ship with no live plot, for blocks whose click `structure_click.rs` answers itself (levers, doors,
/// seats, Deployers, Controls; not a sneaking click with an item, which places it), and for a use the game refused
/// (out of reach, a refused stack).
#[allow(clippy::too_many_arguments)]
pub fn clicked(
    host: &mut dyn Host,
    anchor: Pos,
    name: &str,
    local: Pos,
    point: [f64; 3],
    face: Dir,
    pose: &StructurePose,
    who: u128,
) -> bool {
    if host.window() {
        return false;
    }
    let Some(origin) = live_origin(&*host, anchor) else { return false };
    let Some(player) = host.server_players().into_iter().find(|p| p.uuid == who) else { return false };
    if player.game_mode == util::SPECTATOR {
        return false;
    }
    let held = host.held_stack(who);
    // A sneaking click with an item skips the block's own use (vanilla's secondary use): the stand-in places it.
    if contraption_click::interaction_of(name).is_some() && !(player.sneaking && held.is_some()) {
        return false;
    }
    let eye = [player.position[0], player.position[1] + f64::from(player.eye_height), player.position[2]];
    let eye = pose.to_local_vector(eye, 1.0, false);
    let view = rules::fake_view(eye, point, face.normal());
    let middle = [0, 1, 2].map(|i| f64::from(local[i]) + 0.5);
    let distance = rules::distance_to_block([0, 1, 2].map(|i| eye[i] - middle[i]));
    let o = origin.map(f64::from);
    let reach = super::super::structure_click::reach_of(&*host.new_server(), who, player.game_mode);
    let made = Use {
        dimension: host.dimension().to_owned(),
        who,
        cell: plots::to_plot(origin, local),
        face,
        point: [0, 1, 2].map(|i| o[i] + point[i]),
        eye: [0, 1, 2].map(|i| o[i] + view.eye[i]),
        yaw: view.yaw,
        pitch: view.pitch,
        sneaking: player.sneaking,
        creative: player.game_mode == util::CREATIVE,
        stack: if player.game_mode == ADVENTURE { None } else { held.clone() },
        held,
        slot: player.selected_slot,
        reach,
        distance,
    };
    match perform(host, &made) {
        Done::Made => true,
        Done::Busy => {
            let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
            if waiting.len() < MAX_WAITING {
                waiting.push(made);
            }
            true
        }
        Done::Refused => false,
    }
}

enum Done {
    Made,
    Busy,
    Refused,
}

/// The stand-in makes the use; its hand goes back to the player, and a menu it couldn't open opens for the player.
fn perform(host: &mut dyn Host, made: &Use) -> Done {
    let server = host.new_server();
    let Some(level) = server.level(&made.dimension) else { return Done::Refused };
    // No stand-in during a player's own packet turn (the game refuses one while a player's state is swapped in): the
    // use waits for the level tick.
    let Some(fake) = server.fake_player(level, FAKE, FAKE_NAME) else { return Done::Busy };
    let stack = match &made.stack {
        Some(stack) => match events::stack_new(&*server, stack) {
            Some(stack) => Some(stack),
            None => return Done::Refused,
        },
        None => None,
    };
    let action = mod_api::PlayerAction::UseOn {
        hand: mod_api::Hand::Main,
        pos: made.cell,
        hit: mod_api::BlockHit::new(made.point, made.face.normal(), false),
    };
    let setup = mod_api::PlayerActionSetup::new(stack, made.eye, made.yaw, made.pitch, made.sneaking);
    // No lock is held while the game runs the use (its hooks reach this mod again).
    *ACTING_FOR.lock().unwrap_or_else(PoisonError::into_inner) = Some(made.who);
    let result = fake.perform_action_scoped(server, action, setup);
    *ACTING_FOR.lock().unwrap_or_else(PoisonError::into_inner) = None;
    let result = match result {
        Ok(result) => result,
        Err(mod_api::ActionRefused::Busy) => return Done::Busy,
        Err(refused) => {
            eprintln!("simulated: a use on a ship at {:?} (eye {:?}) was refused: {refused:?}", made.cell, made.eye);
            return Done::Refused;
        }
    };
    let menu = matches!(result.outcome, mod_api::ActionOutcome::EffectBlocked(mod_api::FakeEffect::Menu));
    let held = result.held.as_ref().and_then(|stack| events::stack_old(&*server, stack));
    let other: Vec<ItemStack> = result.other.iter().filter_map(|stack| events::stack_old(&*server, stack)).collect();
    hand_back(host, made, held, other);
    // A menu the game didn't open for the player (a player without a connection) is refused: from the click, the
    // storage route in `structure_click.rs` opens its own view of the plot's block entity instead.
    if menu && !open_station(host, made) && !open_menu(host, made) {
        return Done::Refused;
    }
    Done::Made
}

/// What the stand-in holds after the use, back to the player: survival, the hand becomes what it holds and the rest
/// is given; creative, the hand stays and only what the player doesn't have yet is given
/// (`ItemUtils.createFilledResult`).
fn hand_back(host: &mut dyn Host, made: &Use, held: Option<ItemStack>, other: Vec<ItemStack>) {
    let (hand, mut gives) = after_use(made.creative, made.stack.as_ref(), held, other);
    if !made.creative && hand.as_ref() != made.held.as_ref() {
        if made.stack.is_some() || made.held.is_none() {
            // A hand that changed meanwhile is refused and left alone (nothing is made twice).
            let _ = host.set_inventory_slot_typed(made.who, NativeInventoryKind::Player, usize::from(made.slot), made.held.as_ref(), hand);
        } else if let Some(hand) = hand {
            // An adventure player's stand-in had an empty hand: what it got is given.
            gives.push(hand);
        }
    }
    let at = host.server_players().into_iter().find(|p| p.uuid == made.who).map(|p| p.position);
    for stack in gives {
        if made.creative && has_item(host, made.who, &stack.item) {
            continue;
        }
        if let Some(rest) = host.give_stack(made.who, stack)
            && let Some(at) = at
        {
            util::spawn_item(host, at, &rest, [0.0; 3], 0);
        }
    }
}

/// The player's hand and what they are given after a use whose stand-in held `before` and now holds `held` and
/// `other`. Creative: the hand stays `before`, and a held stack of another item is given (a water bucket emptied into
/// a cauldron leaves an empty bucket), as are the others, if the player has none (the caller checks).
fn after_use(creative: bool, before: Option<&ItemStack>, held: Option<ItemStack>, other: Vec<ItemStack>) -> (Option<ItemStack>, Vec<ItemStack>) {
    if !creative {
        return (held, other);
    }
    let mut gives = Vec::new();
    if let Some(held) = held
        && before.is_none_or(|b| b.item != held.item)
    {
        gives.push(held);
    }
    gives.extend(other.into_iter().filter(|s| before.is_none_or(|b| b.item != s.item)));
    (before.cloned(), gives)
}

fn has_item(host: &mut dyn Host, who: u128, item: &str) -> bool {
    let server = host.new_server();
    let Some(player) = server.player(who) else { return false };
    player
        .inventory_slots(&*server)
        .unwrap_or_default()
        .iter()
        .filter_map(|(_, stack)| events::stack_old(&*server, stack))
        .any(|stack| &*stack.item == item)
}

/// Opens the menu of the block entity in the plot cell for the player, and keeps them near it. False when it didn't
/// open.
fn open_menu(host: &mut dyn Host, made: &Use) -> bool {
    let Some(plot) = plots::plot_of(made.cell) else { return false };
    // In the table before the menu opens: its still-valid check may come in the same tick.
    {
        let mut near = NEAR.lock().unwrap_or_else(PoisonError::into_inner);
        if near.len() >= MAX_NEAR && !near.contains_key(&made.who) {
            return false;
        }
        let entry = Near { dimension: made.dimension.clone(), plot, cell: made.cell, reach: made.reach, distance: made.distance, station: None };
        near.insert(made.who, entry);
    }
    let server = host.new_server();
    let entity = server.level(&made.dimension).and_then(|level| server.block_entity(level, made.cell));
    let player = server.player(made.who);
    let opened = match (entity, player) {
        (Some(entity), Some(player)) => matches!(player.open_menu(server, entity), Ok(true)),
        _ => false,
    };
    if !opened {
        NEAR.lock().unwrap_or_else(PoisonError::into_inner).remove(&made.who);
    }
    opened
}

/// Opens the workstation in the plot cell for the player, if the block is one the game opens without a block.
fn open_station(host: &mut dyn Host, made: &Use) -> bool {
    let block = host.block(made.cell);
    let (Some(menu), Some(plot)) = (rules::station_menu(&block), plots::plot_of(made.cell)) else { return false };
    let server = host.new_server();
    let Some(player) = server.player(made.who) else { return false };
    let Some(menu) = server.menu_keys().into_iter().find(|key| key.id(&*server) == menu) else { return false };
    // Any item in the inventory keeps it open: walking away closes it (`level_tick`).
    let any = server.item_keys();
    let Ok(Some(window)) = player.open_station(server, menu, Vec::new(), any) else { return false };
    let mut near = NEAR.lock().unwrap_or_else(PoisonError::into_inner);
    if near.len() < MAX_NEAR || near.contains_key(&made.who) {
        let dimension = made.dimension.clone();
        near.insert(made.who, Near { dimension, plot, cell: made.cell, reach: made.reach, distance: made.distance, station: Some(window) });
    }
    true
}

/// Closes the workstation the player has open. The API's `close_menu` closes only a menu that a mod made itself, and
/// `container_menu` knows no workstation, so an empty menu takes its place first, as `ServerPlayer.openMenu` does (the
/// station gives its items back), and is closed at once. False when another mod refused that menu.
fn close_station(host: &mut dyn mod_api::ServerHost, who: u128) -> bool {
    let opened = host.open_menu(who, 1, mod_api::Text::literal(String::new()), Vec::new(), mod_api::MenuReplace::CloseFirst);
    if !matches!(opened, Ok(Some(_))) {
        return false;
    }
    host.close_menu(who);
    true
}

/// The `station_closing` hook: the player's workstation on a ship is closed.
pub fn station_closed(who: u128, window: i32) {
    let mut near = NEAR.lock().unwrap_or_else(PoisonError::into_inner);
    if near.get(&who).is_some_and(|n| n.station == Some(window)) {
        near.remove(&who);
    }
}

/// The `anvil_craft_post` hook: an anvil on a ship wears as `AnvilMenu.onTake` wears one in the world.
pub fn anvil_used(host: &mut dyn mod_api::ServerHost, who: u128) {
    let entry = NEAR.lock().unwrap_or_else(PoisonError::into_inner).get(&who).filter(|n| n.station.is_some()).cloned();
    let Some(entry) = entry else { return };
    let mut adapter = Adapter::Server(&mut *host);
    let block = Host::block(&adapter, entry.cell);
    let creative = Host::server_players(&adapter).iter().any(|p| p.uuid == who && p.game_mode == util::CREATIVE);
    if rules::station_menu(&block) != Some("minecraft:anvil") || Host::dimension(&adapter) != entry.dimension {
        return;
    }
    let at = super::ship_frame(&entry.dimension, entry.cell).map_or(util::centre(entry.cell), |f| f.position);
    if creative || util::random_unit() >= rules::ANVIL_WEAR {
        Host::play_sound(&mut adapter, "minecraft:block.anvil.use", at, BLOCKS, 1.0, 1.0);
        return;
    }
    let facing = util::facing(&adapter, entry.cell, "facing");
    match rules::worn_anvil(&block).and_then(|worn| Host::default_state(&adapter, worn)) {
        Some(state) => {
            Host::set_block(&mut adapter, &entry.dimension, entry.cell, state, 2);
            if let Some(facing) = facing {
                Host::set_block_property(&mut adapter, entry.cell, "facing", facing.name());
            }
            Host::play_sound(&mut adapter, "minecraft:block.anvil.use", at, BLOCKS, 1.0, 1.0);
        }
        None => {
            super::leaving::breaking(Host::new_server(&mut adapter), entry.cell);
            if let Some(air) = Host::default_state(&adapter, "minecraft:air") {
                Host::set_block(&mut adapter, &entry.dimension, entry.cell, air, 3);
            }
            Host::play_sound(&mut adapter, "minecraft:block.anvil.destroy", at, BLOCKS, 1.0, 1.0);
            // Its window closes at the end of the level's tick: the game refuses it in the player's own turn.
        }
    }
}

/// `Host::open_menu_with_input` for the stand-in, during a use it makes for a player: the player's view instead (a
/// Toolbox or a Frogport on a ship). Any other player is themselves.
pub fn menu_player(uuid: u128) -> u128 {
    if uuid != FAKE {
        return uuid;
    }
    ACTING_FOR.lock().unwrap_or_else(PoisonError::into_inner).unwrap_or(uuid)
}

/// The `block_interaction_range` hook (the loop context, so it reads only its own table and never waits): a player
/// with a menu of a ship's block open is within reach of that ship's plot while they are near the block where it is.
pub fn within_reach(event: &mut mod_api::BlockInteractionRangeEvent) {
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    if event.within || !plots::in_plot_strip(pos) {
        return;
    }
    let Ok(near) = NEAR.try_lock() else { return };
    if let Some(entry) = near.get(&event.player)
        && plots::plot_of(pos) == Some(entry.plot)
        && rules::within(entry.distance, entry.reach, event.buffer)
    {
        event.within = true;
    }
}

/// The level tick: the uses that waited for the player's turn to end, then how far each player with a ship's menu open
/// is from its block now (a player gone, a ship set down or a player past the menu's reach is forgotten).
pub fn level_tick(host: &mut dyn mod_api::ServerHost) {
    let waiting = {
        let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting.is_empty() && NEAR.lock().unwrap_or_else(PoisonError::into_inner).is_empty() {
            return;
        }
        let dimension = host.dimension();
        let (now, later): (Vec<Use>, Vec<Use>) = std::mem::take(&mut *waiting).into_iter().partition(|u| u.dimension == dimension);
        *waiting = later;
        now
    };
    let mut adapter = Adapter::Server(&mut *host);
    for made in waiting {
        if Host::held_stack(&adapter, made.who) == made.held
            && !matches!(perform(&mut adapter, &made), Done::Made)
        {
            eprintln!("simulated: a use on a ship at {:?} couldn't be made in the level tick either", made.cell);
        }
    }
    let dimension = Host::dimension(&adapter).to_owned();
    let entries: Vec<(u128, Near)> = NEAR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|(_, n)| n.dimension == dimension)
        .map(|(who, n)| (*who, n.clone()))
        .collect();
    if entries.is_empty() {
        return;
    }
    let players = Host::server_players(&adapter);
    for (who, entry) in entries {
        let player = players.iter().find(|p| p.uuid == who && p.dimension == dimension);
        let frame = super::ship_frame(&dimension, entry.cell);
        let distance = match (player, frame) {
            (Some(p), Some(f)) => {
                let eye = [p.position[0], p.position[1] + f64::from(p.eye_height), p.position[2]];
                let offset = [0, 1, 2].map(|i| eye[i] - f.position[i]);
                let q = f.rotation;
                rules::distance_to_block(super::rotate([-q[0], -q[1], -q[2], q[3]], offset))
            }
            _ => f64::INFINITY,
        };
        // `stillValid` of a workstation asks for its block, too.
        let there = entry.station.is_none() || rules::station_menu(&Host::block(&adapter, entry.cell)).is_some();
        let mut near = NEAR.lock().unwrap_or_else(PoisonError::into_inner);
        if there && rules::within(distance, entry.reach, rules::CONTAINER_BUFFER) {
            if let Some(n) = near.get_mut(&who) {
                n.distance = distance;
            }
        } else {
            drop(near);
            // A refused one stays in the table for the next tick.
            if entry.station.is_none() || close_station(Host::new_server(&mut adapter), who) {
                NEAR.lock().unwrap_or_else(PoisonError::into_inner).remove(&who);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(item: &str, count: u32) -> ItemStack {
        ItemStack::new(item, count)
    }

    #[test]
    fn a_survival_hand_becomes_what_the_stand_in_holds() {
        let (hand, gives) = after_use(false, Some(&stack("minecraft:water_bucket", 1)), Some(stack("minecraft:bucket", 1)), vec![]);
        assert_eq!(hand, Some(stack("minecraft:bucket", 1)));
        assert!(gives.is_empty());
        // A stack of empty buckets on a full cauldron: one fewer, and the filled one given.
        let (hand, gives) =
            after_use(false, Some(&stack("minecraft:bucket", 16)), Some(stack("minecraft:bucket", 15)), vec![stack("minecraft:water_bucket", 1)]);
        assert_eq!(hand, Some(stack("minecraft:bucket", 15)));
        assert_eq!(gives, vec![stack("minecraft:water_bucket", 1)]);
    }

    #[test]
    fn a_creative_hand_stays_and_gets_only_another_item() {
        let before = stack("minecraft:water_bucket", 1);
        let (hand, gives) = after_use(true, Some(&before), Some(stack("minecraft:bucket", 1)), vec![]);
        assert_eq!(hand, Some(before));
        assert_eq!(gives, vec![stack("minecraft:bucket", 1)]);
        // A block placed: the hand keeps its count and nothing is given.
        let stone = stack("minecraft:stone", 64);
        let (hand, gives) = after_use(true, Some(&stone), Some(stack("minecraft:stone", 63)), vec![]);
        assert_eq!(hand, Some(stone));
        assert!(gives.is_empty());
    }

    #[test]
    fn only_the_stand_in_is_redirected_and_only_during_a_use() {
        assert_eq!(menu_player(7), 7);
        assert_eq!(menu_player(FAKE), FAKE);
        *ACTING_FOR.lock().unwrap() = Some(7);
        assert_eq!(menu_player(FAKE), 7);
        assert_eq!(menu_player(8), 8);
        *ACTING_FOR.lock().unwrap() = None;
    }
}
