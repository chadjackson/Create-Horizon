//! Value panels on a flying ship: Create's value boxes (`value_box*.rs`) on a block a ship carries, used as in the world.
//! The messages and checks are `rules::airship_panels`.
//!
//! A flying ship's real blocks are in its storage plot (`plot.rs`), far from the player; the client draws the ship from a
//! copy of its structure without block entity data, and its own ray doesn't see a ship's blocks. So:
//!
//! - **What the panels hold** is sent by the server to each player within the ship's news range
//!   ([`rules::NEWS_CHANNEL`]): each block of the ship that has boxes, with the numbers its boxes keep, read from the plot
//!   every [`READ_EVERY`] ticks and at once after a player sets one. Sent when it changes, and again every [`RESEND`].
//! - **Looking at a panel** (client): the client's ray against its copy of the ship (`structure_click::aimed_structure`,
//!   which gives the face and the point in the ship's frame) finds the box, as `value_box_draw::looked_at` does for a
//!   world block; its outline is drawn through the ship's pose as the client draws the ship, and the label and hint at
//!   the bottom of the screen are the world's (`value_box_draw::{draw_shown, hud_of}`).
//! - **Setting it**: holding the right button opens the same value board (`value_box_screen.rs`), and letting go sends
//!   the answer ([`rules::CHANNEL`]: anchor, cell, box, face, row and value). The server checks the player (not
//!   sneaking, not in adventure or spectator mode, within reach of the ship's block as the ship is now), that the
//!   ship's plot holds that block and that the box is there on that face, then writes it into the block in the plot
//!   through `value_box::store_settings`, exactly as a world panel is written (clamped to the box's range). The
//!   feedback sound plays where the ship has the block.
//! - **The click itself** on a ship's panel is taken by the panel (`structure_click.rs` asks [`takes_click`] first), as
//!   `value_box::right_click` takes it in the world: a burner's panel doesn't light the burner.
//!
//! - **A filter slot** on a ship's block (a Smart Chute's, a Brass Funnel's, a Deployer's) works as in the world: a click
//!   with an item sets it, an empty hand clears it, holding the button sets its amount where it has one. Its item comes
//!   with the news, and is drawn on the ship ([`draw_filters`]).
//!
//! Differences, for the README: the value and filter shown may lag the server's by up to [`READ_EVERY`] ticks when
//! something other than a player's setting changes them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::airship_panels::{self as rules, CellPanels, ShipPanelMessage};
use create_kinetics::rules::airship_plot as plots;
use create_kinetics::rules::contraption::State;
use create_kinetics::rules::contraption_click::Hit as RayHit;
use create_kinetics::rules::value_box::{Props, Vec3};
use create_kinetics::rules::value_box_blocks::{self as table, BoxDef, Kind};
use create_kinetics::rules::value_box_board as board;
use create_kinetics::{Dir, Pos};
use glam::DVec3;

use crate::compat::{
    BlockEntityDraw, Compound, Hooks, Host, HudEvent, NativeScreenKind, NativeServerPlayer, NetFromClientEvent, NetFromServerEvent,
    PlayerTickEvent, Tag, WorldPrimitivesEvent, parse_snbt,
};
use crate::machines::contraption as engine;
use crate::machines::value_box::{self as vb, Hit};
use crate::machines::value_box_draw::{Shown, draw_filter, draw_shown, hud_of};
use crate::util;

use super::{ANCHOR, NEWS_RANGE, SHIPS, latest, lock, to_dquat};

/// `assumed`: ticks between reads of a ship's panels from its plot (a player's own setting is sent at once).
const READ_EVERY: i64 = 10;
/// Ticks before an unchanged ship's panels are sent to a player again.
const RESEND: i64 = 100;

struct Panels;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Panels)
}

// --- the server: what the panels hold --------------------------------------------------------------------------------

struct News {
    dimension: String,
    time: i64,
    /// Empty when the ship has no block with boxes.
    bytes: Vec<u8>,
    hash: u64,
}

/// Each ship's panel news, by its anchor.
static NEWS: LazyLock<Mutex<HashMap<Pos, News>>> = LazyLock::new(Mutex::default);
/// The anchors whose panels a player just set: read again at the next player tick.
static DIRTY: LazyLock<Mutex<HashSet<Pos>>> = LazyLock::new(Mutex::default);
/// What each player was sent last, by anchor: the news's hash and when.
static SENT: LazyLock<Mutex<HashMap<u128, HashMap<Pos, (u64, i64)>>>> = LazyLock::new(Mutex::default);

fn hash_of(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// The keys a block's number and option boxes keep their values under (`ScrollValue` first, then each box's own).
fn keys_of(block: &str) -> Vec<&'static str> {
    let mut keys = vec![vb::SCROLL_VALUE];
    for key in table::boxes(block).iter().filter_map(BoxDef::key) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// Reads the panels of the ship at `anchor` from its plot (at `origin`) and keeps them as news.
fn read_news(host: &dyn Host, dimension: &str, anchor: Pos, origin: Pos, now: i64) {
    // The ship's blocks with boxes, taken out of the ships' table before the plot is read.
    let cells: Vec<(Pos, String)> = {
        let ships = lock(&SHIPS);
        let Some(ship) = ships.values().find(|s| s.dimension == dimension && s.anchor == Some(anchor)) else { return };
        ship.cells.iter().filter(|(_, name)| table::has_boxes(name)).map(|(p, n)| (*p, n.clone())).collect()
    };
    let mut panels: Vec<CellPanels> = Vec::with_capacity(cells.len());
    for (local, name) in cells {
        let at = plots::to_plot(origin, local);
        if host.block(at) != name {
            continue;
        }
        let Some(entity) = host.mod_block_entity(at) else { continue };
        let values = keys_of(&name)
            .into_iter()
            .filter(|key| util::has(&entity.nbt, key))
            .map(|key| (key.to_owned(), crate::int(&entity.nbt, key)))
            .collect();
        let mut cell = CellPanels { local, values, filters: String::new() };
        if table::boxes(&name).iter().any(BoxDef::is_filter) {
            read_filters(host, at, &name, &entity.nbt, &mut cell);
        }
        panels.push(cell);
    }
    panels.sort_by_key(|c| c.local);
    let bytes = if panels.is_empty() { Vec::new() } else { rules::encode_news(anchor, &panels) };
    let hash = hash_of(&bytes);
    let mut news = lock(&NEWS);
    if news.len() > 256 {
        news.retain(|_, n| now - n.time <= 2 * RESEND);
    }
    news.insert(anchor, News { dimension: dimension.to_owned(), time: now, bytes, hash });
}

/// What a block with a filter slot adds to its news: its amount, the facts its boxes ask of its neighbours, its items.
fn read_filters(host: &dyn Host, at: Pos, name: &str, nbt: &Compound, cell: &mut CellPanels) {
    if util::has(nbt, vb::FILTER_AMOUNT) {
        cell.values.push((vb::FILTER_AMOUNT.to_owned(), crate::int(nbt, vb::FILTER_AMOUNT)));
        cell.values.push((vb::UP_TO.to_owned(), i32::from(util::boolean(nbt, vb::UP_TO))));
    }
    vb::with_props(host, at, name, |p, _| {
        cell.values.extend(rules::FACTS.iter().filter(|fact| p.flag(fact)).map(|fact| ((*fact).to_owned(), 1)));
    });
    let mut items = Compound::new();
    for key in [vb::FILTER, vb::FILTERS] {
        if let Some(Tag::Compound(c)) = util::get(nbt, key)
            && !c.is_empty()
        {
            items.insert(key.into(), Tag::Compound(c.clone()));
        }
    }
    if !items.is_empty() {
        cell.filters = crate::machines::display_link_target::to_snbt(&Tag::Compound(items));
    }
}

/// Sends the acting player the panels of the live ships near it that changed (or are due again).
fn send_news(host: &mut dyn Host) {
    let Some(player) = host.acting_player() else { return };
    let dimension = host.dimension();
    // The live ships near the player: their anchor and plot origin (cheap: no block is read).
    let near: Vec<(Pos, Pos)> = {
        let ships = lock(&SHIPS);
        if ships.is_empty() {
            return;
        }
        ships
            .values()
            .filter(|s| s.dimension == dimension)
            .filter_map(|s| {
                let origin = s.plot.as_ref().filter(|p| p.live)?.origin;
                let (position, _) = s.prev?;
                let d = position - DVec3::from_array(player.position);
                (d.length_squared() <= NEWS_RANGE * NEWS_RANGE).then_some((s.anchor?, origin))
            })
            .collect()
    };
    if near.is_empty() {
        return;
    }
    let now = util::game_time(&*host);
    for &(anchor, origin) in &near {
        let dirty = lock(&DIRTY).remove(&anchor);
        let stale = lock(&NEWS).get(&anchor).is_none_or(|n| now - n.time >= READ_EVERY || n.time > now);
        if dirty || stale {
            read_news(&*host, dimension, anchor, origin, now);
        }
    }
    let out: Vec<Vec<u8>> = {
        let news = lock(&NEWS);
        let mut sent = lock(&SENT);
        if sent.len() > 64 {
            sent.clear();
        }
        let seen = sent.entry(player.uuid).or_default();
        seen.retain(|anchor, _| news.contains_key(anchor));
        let mut out = Vec::new();
        for (anchor, _) in &near {
            let Some(n) = news.get(anchor).filter(|n| n.dimension == dimension && !n.bytes.is_empty()) else { continue };
            if seen.get(anchor).is_some_and(|&(h, at)| h == n.hash && now - at < RESEND) {
                continue;
            }
            seen.insert(*anchor, (n.hash, now));
            out.push(n.bytes.clone());
        }
        out
    };
    for bytes in out {
        let _ = host.net_send_to_player(player.uuid, rules::NEWS_CHANNEL, &bytes);
    }
}

// --- the server: a player's setting ----------------------------------------------------------------------------------

/// Messages waiting for their player's tick (`net_from_client` has no player's state swapped in).
static INBOX: Mutex<BTreeMap<u128, Vec<ShipPanelMessage>>> = Mutex::new(BTreeMap::new());

fn inbox() -> std::sync::MutexGuard<'static, BTreeMap<u128, Vec<ShipPanelMessage>>> {
    INBOX.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The ship cell `local` of the live ship at `anchor` in `dimension`: its plot's origin, where the block's middle is in
/// the world now, and the block's name.
fn ship_cell(dimension: &str, anchor: Pos, local: Pos) -> Option<(Pos, [f64; 3], String)> {
    let ships = lock(&SHIPS);
    let ship = ships.values().find(|s| s.dimension == dimension && s.anchor == Some(anchor))?;
    let origin = ship.plot.as_ref().filter(|p| p.live)?.origin;
    let name = ship.cells.get(&local)?.clone();
    let (position, rotation) = ship.prev?;
    let middle = DVec3::new(f64::from(local[0]) + 0.5, f64::from(local[1]) + 0.5, f64::from(local[2]) + 0.5);
    Some((origin, (position + rotation * middle).to_array(), name))
}

fn eye_of(player: &NativeServerPlayer) -> [f64; 3] {
    [player.position[0], player.position[1] + f64::from(player.eye_height), player.position[2]]
}

/// `ValueSettingsPacket.handle` for a ship's block: checked, then written into the block in the plot. `Ok(true)` when
/// it changed the value, `Ok(false)` when it was that already; `Err` says why it was refused.
fn handle(host: &mut dyn Host, player: &NativeServerPlayer, message: ShipPanelMessage) -> Result<bool, &'static str> {
    let (anchor, local, net_id, side, settings) = match message {
        ShipPanelMessage::Short { anchor, local, net_id, side } => (anchor, local, net_id, side, None),
        ShipPanelMessage::Set { anchor, local, net_id, side, row, value } => {
            (anchor, local, net_id, side, Some(board::Settings { row, value }))
        }
    };
    let side = Dir::ALL.get(usize::from(side)).copied().ok_or("no such face")?;
    if !vb::can_interact(player) {
        return Err("sneaking, or in adventure or spectator mode");
    }
    let dimension = host.dimension();
    let (origin, centre, name) = ship_cell(dimension, anchor, local).ok_or("no such block on a live ship")?;
    if !rules::within_reach(eye_of(player), centre, vb::REACH) {
        return Err("out of reach");
    }
    let at = plots::to_plot(origin, local);
    let block = host.block(at);
    if block != name || !table::has_boxes(&block) {
        return Err("the plot doesn't hold that block, or it has no panel");
    }
    let def = vb::with_props(&*host, at, &block, |p, nbt| {
        let nbt = nbt?;
        let def = table::boxes(&block).iter().find(|d| d.net_id == net_id && (d.active)(p) && d.slot.exists(p, side))?;
        Some((def, vb::takes_board(def, p, &vb::values_of(&*host, nbt, def, side))))
    });
    let (def, takes_board) = def.ok_or("no such panel on that face")?;
    let Some(settings) = settings else {
        // A short click: a filter slot's (one with an amount waits for the button to come up); nothing for a number.
        if def.is_filter() {
            vb::short_click(host, player, at, def, side);
            lock(&DIRTY).insert(anchor);
        }
        return Ok(def.is_filter());
    };
    if !takes_board {
        return Err("that filter slot has no amount");
    }
    let changed = vb::store_settings(host, at, &block, def, side, settings);
    if changed {
        vb::feedback_at(host, centre);
        lock(&DIRTY).insert(anchor);
    }
    Ok(changed)
}

/// The numbers the panels of the block at `at` hold now (`key value`, a box's start where it was never set).
fn values_line(host: &dyn Host, at: Pos, block: &str) -> String {
    let Some(entity) = host.mod_block_entity(at) else { return "(no block entity)".to_owned() };
    let mut words: Vec<String> = vb::with_props(host, at, block, |p, _| {
        table::boxes(block)
            .iter()
            .filter(|d| (d.active)(p))
            .flat_map(|d| {
                // A filter slot's items (each of a tunnel's sides) and its amount, where it has one.
                let sides: &[Dir] = if d.slot.sided() { &Dir::ALL } else { &[Dir::Up] };
                sides.iter().filter_map(|&side| {
                    let values = vb::values_of(host, &entity.nbt, d, side);
                    let Some(key) = d.key() else {
                        let item = vb::filter_item(&entity.nbt, d, side)?.item;
                        if !d.shows_count(p) {
                            return Some(format!("filter {item}"));
                        }
                        return Some(format!("filter {item} x{}{}", values.count, if values.up_to { " up to" } else { "" }));
                    };
                    (side == sides[0]).then(|| format!("{key} {}", values.scroll))
                }).collect::<Vec<_>>()
            })
            .collect()
    });
    // A slot on several faces holds one filter.
    words.dedup();
    if words.is_empty() { "(no panel)".to_owned() } else { words.join(", ") }
}

/// `/airship panel <x> <y> <z> [<side> <value> [<box>]]` (operators): what the panels of the block at that cell hold,
/// a flying ship's block there first (as `/airship goggles` finds it), else the world's; with a side and a value, sets
/// it as the player's board would (box `0` unless told, row 0), through the same checks as a client's message
/// (the player must be within reach). For tests: a hold on a panel needs a real mouse.
pub fn command(host: &mut dyn Host, who: u128, rest: &str) -> String {
    const USAGE: &str = "/airship panel <x> <y> <z> [<side> <value> [<box>]]";
    let words: Vec<&str> = rest.split_whitespace().skip(1).collect();
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<i32>().ok());
    let (Some(x), Some(y), Some(z)) = (number(0), number(1), number(2)) else { return USAGE.to_owned() };
    let pos = [x, y, z];
    let set = match (words.get(3), number(4)) {
        (Some(side), Some(value)) => {
            let Some(side) = Dir::from_name(side) else { return USAGE.to_owned() };
            Some((Dir::ALL.iter().position(|d| *d == side).unwrap_or(0) as u8, value, number(5).unwrap_or(0).clamp(0, 255) as u8))
        }
        (None, _) => None,
        _ => return USAGE.to_owned(),
    };
    let Some(player) = host.server_players().into_iter().find(|p| p.uuid == who) else { return "no player".to_owned() };
    let dimension = host.dimension();
    if let Some((anchor, local)) = super::ship_cell_at(dimension, pos) {
        let Some((origin, _, name)) = ship_cell(dimension, anchor, local) else {
            return format!("ship anchor {anchor:?}, local {local:?}: its plot isn't live");
        };
        let at = plots::to_plot(origin, local);
        let head = format!("panel at {pos:?} (ship anchor {anchor:?}, local {local:?}, {name})");
        let outcome = match set {
            None => String::new(),
            Some((side, value, net_id)) => {
                let message = ShipPanelMessage::Set { anchor, local, net_id, side, row: 0, value };
                match handle(host, &player, message) {
                    Ok(true) => "set; ".to_owned(),
                    Ok(false) => "unchanged; ".to_owned(),
                    Err(why) => format!("refused: {why}; "),
                }
            }
        };
        return format!("{head}: {outcome}{}", values_line(&*host, at, &name));
    }
    let block = host.block(pos);
    let head = format!("panel at {pos:?} ({block})");
    let outcome = match set {
        None => String::new(),
        Some((side, value, net_id)) => {
            let side = Dir::ALL[usize::from(side)];
            let centre = util::centre(pos);
            let def = vb::with_props(&*host, pos, &block, |p, nbt| {
                nbt?;
                table::boxes(&block).iter().find(|d| d.net_id == net_id && !d.is_filter() && (d.active)(p) && d.slot.exists(p, side))
            });
            match def {
                _ if !vb::can_interact(&player) => "refused: sneaking, or in adventure or spectator mode; ".to_owned(),
                _ if !rules::within_reach(eye_of(&player), centre, vb::REACH - rules::SHIP_SLACK + 1.5) => {
                    "refused: out of reach; ".to_owned()
                }
                None => "refused: no such panel on that face; ".to_owned(),
                Some(def) => {
                    if vb::store_settings(host, pos, &block, def, side, board::Settings { row: 0, value }) {
                        vb::feedback_at(host, centre);
                        "set; ".to_owned()
                    } else {
                        "unchanged; ".to_owned()
                    }
                }
            }
        }
    };
    format!("{head}: {outcome}{}", values_line(&*host, pos, &block))
}

/// `ValueSettingsInputHandler.onBlockActivated` for a ship's block (server, from `structure_click::handle`): whether the
/// click `hit` on block `name` of the ship at `anchor` lands on one of its boxes, which then takes it: a filter slot
/// with no amount acts at once, any other box waits for what the client says (its board, or a short click). A sneaking
/// player, or one in adventure or spectator mode, clicks the block instead.
pub fn takes_click(host: &mut dyn Host, anchor: Pos, name: &str, hit: &RayHit, who: u128) -> bool {
    if !table::has_boxes(name) {
        return false;
    }
    let Some(player) = host.server_players().into_iter().find(|p| p.uuid == who) else { return false };
    if !vb::can_interact(&player) {
        return false;
    }
    let Some((origin, _, cell)) = ship_cell(host.dimension(), anchor, hit.local) else { return false };
    if cell != name {
        return false;
    }
    let at = plots::to_plot(origin, hit.local);
    let point = rules::in_block(hit.point, hit.local);
    let found = vb::with_props(&*host, at, name, |p, nbt| {
        let def = table::hit_box(name, p, hit.face, point)?;
        Some((def, nbt.is_some_and(|nbt| vb::takes_board(def, p, &vb::values_of(&*host, nbt, def, hit.face)))))
    });
    let Some((def, takes_board)) = found else { return false };
    // A held button sets a filter once: its repeats, the hand empty by then, would clear it.
    if def.is_filter() && !takes_board && !util::held_click(&*host, who, at) {
        vb::short_click(host, &player, at, def, hit.face);
        lock(&DIRTY).insert(anchor);
    }
    true
}

// --- the client ------------------------------------------------------------------------------------------------------

/// Each ship's panel numbers, by anchor and cell, as the server last sent them.
static CLIENT: LazyLock<Mutex<HashMap<Pos, HashMap<Pos, Compound>>>> = LazyLock::new(Mutex::default);

fn received(data: &[u8]) {
    let Some((anchor, cells)) = rules::decode_news(data) else { return };
    let cells: HashMap<Pos, Compound> = cells
        .into_iter()
        .map(|c| {
            let mut nbt = Compound::new();
            for (key, value) in c.values {
                nbt.insert(key.as_str().into(), Tag::Int(value));
            }
            if !c.filters.is_empty()
                && let Ok((Tag::Compound(items), _)) = parse_snbt(&c.filters)
            {
                for (key, value) in items.iter() {
                    nbt.insert(key.clone(), value.clone());
                }
            }
            (c.local, nbt)
        })
        .collect();
    let mut table = lock(&CLIENT);
    if table.len() > 256 {
        table.clear();
    }
    table.insert(anchor, cells);
}

/// A ship's block with boxes under the crosshair.
pub struct ShipLooked {
    pub anchor: Pos,
    pub local: Pos,
    pub block: String,
    pub state: State,
    /// The face and point hit, in the ship's frame (the plot keeps the blocks unturned, so a box is placed by them).
    pub hit: Hit,
    /// What the server says its boxes hold.
    pub nbt: Compound,
}

/// The ship's block with boxes the crosshair is on (nearer than any real block), once its panels' news has come.
pub fn looked(host: &dyn Host) -> Option<ShipLooked> {
    if !crate::solid::registry::client_any() || lock(&CLIENT).is_empty() {
        return None;
    }
    let client = host.client_state()?;
    if client.screen != NativeScreenKind::Playing {
        return None;
    }
    let hit = host.new_client().and_then(crate::machines::structure_click::aimed_structure)?;
    if !table::has_boxes(&hit.name) || host.block(hit.controller) != ANCHOR {
        return None;
    }
    let nbt = lock(&CLIENT).get(&hit.controller)?.get(&hit.local).cloned().unwrap_or_default();
    let entity = host.mod_block_entity(hit.controller)?;
    let parsed = engine::parsed(hit.controller, &entity)?;
    let state = parsed.moving.blocks.iter().find(|b| b.local == hit.local && b.state.name == hit.name)?.state.clone();
    let local = rules::in_block(hit.point, hit.local);
    Some(ShipLooked { anchor: hit.controller, local: hit.local, block: hit.name, state, hit: Hit { side: hit.face, local }, nbt })
}

/// What a box of a ship's block reads of the block: its state's properties from the client's copy, and the `fact:`s the
/// server told (`nbt`).
fn with_state<R>(state: &State, nbt: &Compound, f: impl FnOnce(&Props) -> R) -> R {
    let get = |key: &str| -> Option<String> {
        if key.starts_with("fact:") { Some(util::has(nbt, key).to_string()) } else { state.get(key).map(str::to_owned) }
    };
    f(&Props::new(&state.name, &get))
}

/// The boxes of the ship's block looked at that are there on the face looked at
/// (`value_box_draw::shown` for a ship's block).
pub fn shown(host: &dyn Host, looked: &ShipLooked) -> Vec<Shown> {
    let side = looked.hit.side;
    with_state(&looked.state, &looked.nbt, |p| {
        table::boxes(&looked.block)
            .iter()
            .filter(|def| (def.active)(p) && def.slot.exists(p, side))
            .filter_map(|def| {
                let pose = def.slot.pose(p, side)?;
                let values = vb::values_of(host, &looked.nbt, def, side);
                Some(Shown {
                    def,
                    pose,
                    hovered: def.slot.test_hit(p, side, looked.hit.local),
                    counts: vb::takes_board(def, p, &values),
                    filter: def.is_filter().then(|| vb::filter_item(&looked.nbt, def, side)).flatten(),
                    values,
                })
            })
            .collect()
    })
}

/// The ship's box with a board under the crosshair, for `value_box_screen.rs`: the anchor, the cell, the face and the
/// box as shown.
pub fn board_target(host: &dyn Host) -> Option<(Pos, Pos, Dir, Shown)> {
    let looked = looked(host)?;
    let item = shown(host, &looked).into_iter().find(|s| s.hovered && (s.counts || matches!(s.def.kind, Kind::Value { .. })))?;
    Some((looked.anchor, looked.local, looked.hit.side, item))
}

/// `FilteringRenderer.renderOnBlockEntity` for a ship's blocks: the items on their filter slots, in the ship's frame
/// (`draw.rs`). `blocks` are the ship's blocks with a filter slot.
pub(super) fn draw_filters(host: &dyn Host, draw: &mut BlockEntityDraw, anchor: Pos, blocks: &[(Pos, State)]) {
    let told: Vec<(&(Pos, State), Compound)> = {
        let table = lock(&CLIENT);
        let Some(cells) = table.get(&anchor) else { return };
        let holds = |nbt: &Compound| util::has(nbt, vb::FILTER) || util::has(nbt, vb::FILTERS);
        blocks.iter().filter_map(|b| Some((b, cells.get(&b.0).filter(|nbt| holds(nbt))?.clone()))).collect()
    };
    for ((local, state), nbt) in told {
        for def in table::boxes(&state.name).iter().filter(|def| def.is_filter()) {
            let sides: &[Dir] = if def.slot.sided() { &Dir::ALL } else { &[Dir::Up] };
            for &side in sides {
                let Some(stack) = vb::filter_item(&nbt, def, side) else { continue };
                let pose = with_state(state, &nbt, |p| {
                    if (def.active)(p) && def.slot.exists(p, side) { def.slot.pose(p, side) } else { None }
                });
                let Some(pose) = pose else { continue };
                draw.push();
                draw.translate(local.map(|v| v as f32));
                draw_filter(host, draw, &pose, &stack);
                draw.pop();
            }
        }
    }
}

/// Where a point of the block `local` (its own frame, 0 to 1 across it) of the ship at `anchor` is drawn at time `t`,
/// by the pose the client draws the ship with.
fn to_world(host: &dyn Host, anchor: Pos, local: Pos, t: f64) -> Option<impl Fn(Vec3) -> Vec3> {
    let pose = latest(anchor, &host.mod_block_entity(anchor)?.nbt)?;
    let (position, rotation) = pose.at(t);
    let (position, rotation) = (DVec3::from_array(position), to_dquat(rotation));
    let corner = DVec3::new(f64::from(local[0]), f64::from(local[1]), f64::from(local[2]));
    Some(move |p: Vec3| (position + rotation * (corner + DVec3::from_array(p))).to_array())
}

impl Hooks for Panels {
    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != rules::CHANNEL {
            return;
        }
        if let Some(message) = ShipPanelMessage::decode(event.data) {
            let mut inbox = inbox();
            let queue = inbox.entry(event.player).or_default();
            if queue.len() < 16 {
                queue.push(message);
            }
        }
    }

    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        if host.window() {
            return;
        }
        let Some(player) = host.acting_player() else { return };
        let messages = {
            let mut inbox = inbox();
            if inbox.is_empty() { Vec::new() } else { inbox.remove(&player.uuid).unwrap_or_default() }
        };
        for message in messages {
            let _ = handle(host, &player, message);
        }
        send_news(host);
    }

    fn net_from_server(&self, _: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel == rules::NEWS_CHANNEL {
            received(event.data);
        }
    }

    /// `ScrollValueRenderer.tick` for a ship's block: its boxes, through the ship's pose.
    fn world_primitives(&self, host: &dyn Host, event: &mut WorldPrimitivesEvent<'_>) {
        if !host.window() || host.sneaking() {
            return;
        }
        let Some(looked) = looked(host) else { return };
        let t = crate::solid::registry::client_now().map_or(0.0, |now| now as f64) + f64::from(event.partial);
        let Some(at) = to_world(host, looked.anchor, looked.local, t) else { return };
        for item in shown(host, &looked) {
            draw_shown(host, event.primitives, &item, &at);
        }
    }

    /// `ValueSettingsClient.render` for a ship's block.
    fn hud(&self, host: &mut dyn Host, event: &mut HudEvent<'_>) {
        if !host.window() || host.sneaking() {
            return;
        }
        let Some(client) = host.client_state() else { return };
        if client.screen != NativeScreenKind::Playing || client.gui_hidden {
            return;
        }
        let Some(looked) = looked(&*host) else { return };
        let Some(item) = shown(&*host, &looked).into_iter().find(|item| item.hovered) else { return };
        hud_of(host, event, &item, client.gui_size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_keeps_its_scroll_value_and_its_boxes_own_keys() {
        assert_eq!(keys_of(create_kinetics::rules::airship::BURNER), vec![vb::SCROLL_VALUE]);
        let wheel = keys_of("simulated:steering_wheel");
        assert_eq!(wheel[0], vb::SCROLL_VALUE);
        assert!(wheel.len() >= 2, "{wheel:?}");
        assert_eq!(keys_of("minecraft:stone"), vec![vb::SCROLL_VALUE]);
    }

    #[test]
    fn a_ships_burner_panel_is_found_from_its_state() {
        let state = State::new(create_kinetics::rules::airship::BURNER);
        let looked = |side: Dir, local: Vec3| with_state(&state, &Compound::new(), |p| table::hit_box(&state.name, p, side, local).map(|d| d.net_id));
        // Its four sides, in the middle; not its top.
        assert_eq!(looked(Dir::North, [0.5, 0.5, 0.0]), Some(0));
        assert_eq!(looked(Dir::East, [1.0, 0.5, 0.5]), Some(0));
        assert_eq!(looked(Dir::Up, [0.5, 1.0, 0.5]), None);
    }

    #[test]
    fn a_ships_funnel_shows_its_amount_when_the_server_says_so() {
        let mut state = State::new("create:brass_belt_funnel");
        state.set("facing", "north");
        state.set("shape", "retracted");
        let counts = |nbt: &Compound| {
            with_state(&state, nbt, |p| table::boxes(&state.name).iter().any(|d| d.is_filter() && d.shows_count(p)))
        };
        let mut told = Compound::new();
        assert!(!counts(&told));
        told.insert("fact:belt_below".into(), Tag::Int(1));
        assert!(counts(&told));
    }
}
