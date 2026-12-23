//! Simulated's smaller blocks in the game: the Auger Shaft and Auger Cogwheel, the Navigation Table, the 16
//! Nameplates and the 18 Handles. The rules are `create_kinetics::rules::simulated_parts`.
//!
//! - **Auger Shaft / Auger Cogwheel** (`docs`, its ponders): kinetic blocks along their `axis` (a shaft, and a cogwheel
//!   that meshes with cogs), stress impact 0.5 (`config`). Powered, a line of them carries items along its axis, the
//!   way its spin says, and puts them into the block past its far end. Hoppers and funnels put items into the shafts
//!   in the middle of the line, never into a cog or either end ("Items cannot be inserted or extracted from the Auger
//!   Cog... or either end of the Auger"). A wrench swaps a shaft for a cog and back; an Industrial Iron Block encases a
//!   shaft. Hoppers, funnels and chutes take items out of the middle shafts too, never out of a cog or an end (the
//!   port's `container_gives`, asked per face and slot by the container's `ITEMS` handler). `assumed`: the speed of
//!   the items and which way a spin carries them.
//! - **Navigation Table** (`docs`): it holds one Navigation Item (`#simulated:rotate_with_nav_arrow`, a click puts it in
//!   and an empty-handed click takes it out; hoppers too) and gives a redstone signal out of the face towards the item's
//!   target, weaker the further a face turns away. A compass points at its lodestone, or at the world spawn in the
//!   Overworld. `assumed`: the cosine law (`rules::table_signals`) and that the table is read where it stands (on a
//!   flying ship it would be read in its plot: see the README).
//! - **Nameplates** (`docs`, their tooltip): side by side with the same facing they read as one row (their `position`).
//!   A name tag writes its name along the row (`adapted`: the original opens an editor on a click); a dye colours the
//!   name; honeycomb locks it (a locked row refuses a new name). The name is drawn across the row.
//! - **Handles** (`docs`, their tooltip): holding the use button on one hangs the player on it, pulled back to where
//!   they grabbed it, which breaks a fall (`assumed`: the pull and the reach).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use create_kinetics::rules::copper_weathering::{HONEYCOMB, WAX_ON_SOUND};
use create_kinetics::rules::nixie_tube::dye_of_item;
use create_kinetics::rules::simulated_parts::{self as rules, AUGER_COG, AUGER_SHAFT, NAVIGATION_TABLE};
use create_kinetics::rules::steam_engine::horizontal_angle;
use create_kinetics::{Axis, Dir, Kind, Node, Pos, looking};
use crate::compat::{
    BlockEntityContainerEvent, BlockEntityEvent, BlockEntityRenderBoundingBoxEvent, BlockEntitySubmitEvent,
    BlockEntityTickEvent, BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockSignalEvent, BlockStateId, Compound,
    ContainerAcceptsEvent, Flow, Hooks, Host, IsSignalSourceEvent, ItemStack, LevelHost, ModBlockEntity, ModContainer,
    PlayerTickEvent, RightClickBlockEvent, StateForPlacementEvent, Tag, Text, UseItemOnEvent,
};

use super::diodes_signal as signal;
use super::encased;
use crate::{int, kinetic, util};

const NAME_TAG: &str = "minecraft:name_tag";
const PROGRESS: &str = "Progress";
const NAME: &str = "Name";
const COLOUR: &str = "Colour";
const WAXED: &str = "Waxed";
const ROW: &str = "RowLength";
const FIRST: &str = "First";
/// Ticks between a Navigation Table's looks at its target, and a nameplate's at its row.
const POLL: i64 = 10;
const CENTRE: [f32; 3] = [0.5; 3];

struct Parts;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Parts)
}

fn lock<T>(m: &'static LazyLock<Mutex<T>>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn axis_at(host: &dyn Host, pos: Pos) -> Axis {
    host.block_property(pos, "axis").as_deref().and_then(Axis::from_name).unwrap_or(Axis::Y)
}

fn first_item(entity: &ModBlockEntity) -> Option<ItemStack> {
    entity.items.first().cloned().flatten().filter(|s| s.count > 0)
}

// --- augers -------------------------------------------------------------------------------------------------------

/// Whether `at` holds an auger along `axis`: the next block of the same line.
fn same_line(host: &dyn Host, at: Pos, axis: Axis) -> bool {
    rules::is_auger(&host.block(at)) && axis_at(host, at) == axis
}

fn auger_tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    let cog = event.entity.id == AUGER_COG;
    let axis = axis_at(&*host, pos);
    let kind = if cog { Kind::Cogwheel(axis) } else { Kind::Shaft(axis) };
    let impact = if cog { create_kinetics::rules::airship_config::current().auger_cog_impact } else { create_kinetics::rules::airship_config::current().auger_shaft_impact };
    let node = Node { impact: impact as f32, ..Node::passive(kind) };
    let Some((rpm, changed)) = kinetic::tick(host, pos, event.entity, node) else { return };
    // Its place in the line.
    let section =
        rules::section(same_line(&*host, rules::along(pos, axis, -1), axis), same_line(&*host, rules::along(pos, axis, 1), axis));
    if host.block_property(pos, "section").as_deref() != Some(section) {
        host.set_block_property(pos, "section", section);
    }
    // The item it holds moves on.
    let flow = rules::flow(rpm);
    let Some(stack) = first_item(event.entity).filter(|_| flow != 0) else {
        if util::float(&event.entity.nbt, PROGRESS).is_some_and(|p| p != 0.0) {
            util::set_float(&mut event.entity.nbt, PROGRESS, 0.0);
        }
        if changed {
            host.block_entity_sync(pos);
        }
        return;
    };
    let progress = rules::advance(f64::from(util::float(&event.entity.nbt, PROGRESS).unwrap_or(0.0)), rpm);
    let mut left = Some(stack.clone());
    let mut done = progress;
    if progress >= 1.0 {
        let next = rules::along(pos, axis, flow);
        if same_line(&*host, next, axis) {
            // Into the next auger, when it has room (it starts the item from its own beginning).
            let free = host.mod_block_entity(next).is_some_and(|e| first_item(&e).is_none());
            if free {
                host.change_mod_block_entity(next, &mut |e| {
                    e.items = vec![Some(stack.clone())];
                    util::set_float(&mut e.nbt, PROGRESS, 0.0);
                });
                left = None;
                done = 0.0;
            }
        } else if let Some(out) = rules::exit_face(axis, flow) {
            // Past the far end: into whatever takes items there, through its face towards the auger.
            left = host.insert_item(next, util::direction(out.opposite()), stack.clone()).filter(|s| s.count > 0);
            if left.is_none() {
                done = 0.0;
            }
        }
    }
    let moved = left.as_ref().map(|s| s.count) != Some(stack.count);
    if moved {
        event.entity.items = vec![left];
    }
    util::set_float(&mut event.entity.nbt, PROGRESS, done as f32);
    if changed || moved {
        host.block_entity_sync(pos);
    }
}

/// The other auger in this one's place (`docs`: a wrench cycles them), with its axis, casing and items.
fn swap_auger(host: &mut dyn Host, pos: Pos, to: &str) {
    let axis = axis_at(&*host, pos);
    let encased = host.block_property(pos, "encased").unwrap_or_else(|| "false".into());
    let items = host.mod_block_entity(pos).map(|e| e.items.clone());
    if !encased::switch_block(host, pos, to, &[("axis", axis.name()), ("encased", &encased)]) {
        return;
    }
    if let Some(items) = items {
        host.change_mod_block_entity(pos, &mut |e| e.items = items.clone());
    }
}

// --- the Navigation Table ----------------------------------------------------------------------------------------

/// What each table gives out of its six faces, by level and position.
static SIGNALS: LazyLock<Mutex<HashMap<(u8, Pos), [i32; 6]>>> = LazyLock::new(Default::default);
/// The block states that are Navigation Tables (learned as tables tick), for `is_signal_source`.
static TABLE_STATES: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(Default::default);

/// The block position of a lodestone a compass is bound to (`minecraft:lodestone_tracker`), with its dimension.
fn lodestone_of(host: &dyn Host, stack: &ItemStack) -> Option<(String, Pos)> {
    let Ok(Some(Tag::Compound(tracker))) = host.component(stack, "minecraft:lodestone_tracker") else { return None };
    let Some(Tag::Compound(target)) = util::get(&tracker, "target") else { return None };
    let dimension = match util::get(target, "dimension") {
        Some(Tag::String(s)) => s.to_string_lossy(),
        _ => return None,
    };
    let pos = match util::get(target, "pos") {
        Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
        _ => return None,
    };
    Some((dimension, pos))
}

/// Where a navigation item points from this level: a compass at its lodestone in the same level, else at the world
/// spawn in the Overworld (vanilla's compass spins elsewhere). The Recovery Compass needs its holder's last death and
/// the Redstone Magnet isn't ported: no target.
fn target_of(host: &dyn Host, stack: &ItemStack) -> Option<[f64; 3]> {
    if &*stack.item != "minecraft:compass" {
        return None;
    }
    let here = host.dimension();
    if let Some((dimension, pos)) = lodestone_of(host, stack) {
        return (dimension == here).then(|| util::centre(pos));
    }
    if here != "minecraft:overworld" {
        return None;
    }
    let level = host.level(here)?;
    let spawn = level.respawn_data(host.new_host())?;
    Some(util::centre(spawn.pos))
}

fn table_tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    if util::game_time(&*host).rem_euclid(POLL) != 0 {
        return;
    }
    let dimension = host.dimension().to_owned();
    if let Some(level) = host.level(&dimension)
        && let Some(state) = level.block_state(host.new_host(), pos)
    {
        lock(&TABLE_STATES).insert(BlockStateId::from(state).0);
    }
    let facing = util::facing(&*host, pos, "facing").unwrap_or(Dir::Up);
    let target = first_item(event.entity).and_then(|s| target_of(&*host, &s));
    let signals = target.map_or([0; 6], |t| rules::table_signals(facing, util::centre(pos), t));
    let key = (signal::host_level(&*host), pos);
    let before = lock(&SIGNALS).insert(key, signals);
    // The table lock is let go before the neighbours read it back.
    if before != Some(signals) {
        host.update_signal_neighbors(&dimension, pos);
    }
}

/// A navigation item in the hand goes into an empty table (`assumed`: one of it).
fn table_insert(host: &mut dyn Host, pos: Pos, stack: &ItemStack) -> Flow {
    let Some(player) = host.acting_player() else { return Flow::Continue };
    if player.sneaking || player.game_mode == util::SPECTATOR {
        return Flow::Continue;
    }
    if host.mod_block_entity(pos).is_none_or(|e| first_item(&e).is_some()) {
        return Flow::Continue;
    }
    if !util::first_click(&*host, player.uuid, pos) {
        return Flow::Cancel;
    }
    if player.game_mode != util::CREATIVE && host.take_items(&stack.item, 1) != 1 {
        return Flow::Cancel;
    }
    let mut one = stack.clone();
    one.count = 1;
    host.change_mod_block_entity(pos, &mut |e| e.items = vec![Some(one.clone())]);
    host.block_entity_sync(pos);
    util::create_sound_at(host, "depot_slide", pos, 0.5, 1.0);
    Flow::Cancel
}

// --- nameplates --------------------------------------------------------------------------------------------------

fn plate_facing(host: &dyn Host, pos: Pos) -> Option<Dir> {
    util::facing(host, pos, "facing").filter(|d| d.axis() != Axis::Y)
}

fn plate_row(host: &dyn Host, pos: Pos) -> Vec<Pos> {
    let Some(facing) = plate_facing(host, pos) else { return vec![pos] };
    rules::row(pos, facing, |at| rules::is_nameplate(&host.block(at)) && plate_facing(host, at) == Some(facing))
}

fn plate_name(nbt: &Compound) -> Option<String> {
    match util::get(nbt, NAME) {
        Some(Tag::String(s)) => Some(s.to_string_lossy()).filter(|s| !s.is_empty()),
        _ => None,
    }
}

fn plate_tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    if util::game_time(&*host).rem_euclid(POLL) != 0 {
        return;
    }
    let row = plate_row(&*host, pos);
    let index = row.iter().position(|p| *p == pos).unwrap_or(0);
    let position = rules::plate_position(index > 0, index + 1 < row.len());
    if host.block_property(pos, "position").as_deref() != Some(position) {
        host.set_block_property(pos, "position", position);
    }
    let first = i32::from(index == 0);
    let length = row.len() as i32;
    if int(&event.entity.nbt, FIRST) != first || int(&event.entity.nbt, ROW) != length {
        event.entity.nbt.insert(FIRST.into(), Tag::Int(first));
        event.entity.nbt.insert(ROW.into(), Tag::Int(length));
        host.block_entity_sync(pos);
    }
}

/// A name tag, a dye or honeycomb on a plate: for its whole row.
fn plate_use(host: &mut dyn Host, pos: Pos, stack: &ItemStack) -> Flow {
    let name = (&*stack.item == NAME_TAG)
        .then(|| stack.extra.as_ref().and_then(|d| d.custom_name_plain()))
        .flatten()
        .and_then(|n| rules::clean_name(&n));
    let colour = dye_of_item(&stack.item).and_then(rules::text_colour);
    let wax = &*stack.item == HONEYCOMB;
    if name.is_none() && colour.is_none() && !wax {
        return Flow::Continue;
    }
    let Some(player) = host.acting_player() else { return Flow::Continue };
    if player.sneaking || player.game_mode == util::SPECTATOR {
        return Flow::Continue;
    }
    if !util::first_click(&*host, player.uuid, pos) {
        return Flow::Cancel;
    }
    let row = plate_row(&*host, pos);
    let waxed = row.iter().any(|p| host.mod_block_entity(*p).is_some_and(|e| util::boolean(&e.nbt, WAXED)));
    if name.is_some() && waxed {
        host.action_bar(player.uuid, Text::translate_with_fallback("simulated.nameplate.waxed", "The Nameplate is locked", vec![]));
        return Flow::Cancel;
    }
    if wax && waxed {
        return Flow::Cancel;
    }
    for p in &row {
        host.change_mod_block_entity(*p, &mut |e| {
            if let Some(name) = &name {
                e.nbt.insert(NAME.into(), Tag::String(name.as_str().into()));
            }
            if let Some(colour) = colour {
                e.nbt.insert(COLOUR.into(), Tag::Int(colour as i32));
            }
            if wax {
                e.nbt.insert(WAXED.into(), Tag::Byte(1));
            }
        });
        host.block_entity_sync(*p);
    }
    // A name tag is kept (it names the row, as a Nixie Tube's does); dye and honeycomb are used up (`assumed`).
    if (colour.is_some() || wax) && player.game_mode != util::CREATIVE {
        host.take_items(&stack.item, 1);
    }
    if wax {
        host.play_sound(WAX_ON_SOUND, util::centre(pos), signal::BLOCKS, 1.0, 1.0);
    }
    Flow::Cancel
}

/// The row's name, drawn by its leftmost plate across the row, on the front of the plates.
fn plate_submit(host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
    let nbt = &event.entity.nbt;
    if int(nbt, FIRST) == 0 {
        return;
    }
    let Some(name) = plate_name(nbt) else { return };
    let Some(facing) = host.block_state_property(event.state, "facing").and_then(Dir::from_name) else { return };
    let length = int(nbt, ROW).max(1) as f32;
    let colour = if crate::util::has(nbt, COLOUR) { int(nbt, COLOUR) as u32 } else { rules::DEFAULT_TEXT_COLOUR };
    let width = host.text_width(&name).max(1.0);
    // `assumed`: letters 0.4 block tall, shrunk to fit the row with a little margin.
    let scale = (0.4_f32 / 9.0).min(length * 0.9 / width);
    let draw = &mut *event.draw;
    draw.push();
    draw.rotate_about([0.0, 1.0, 0.0], horizontal_angle(facing), CENTRE);
    // Facing south, the plate is against the north side of its cell; the row runs east, to the reader's right.
    draw.translate([0.5 + (length - 1.0) / 2.0, 0.5, PLATE_DEPTH + 0.005]);
    draw.scale([scale, -scale, scale]);
    draw.translate([-width / 2.0, -4.5, 0.0]);
    host.draw_text(draw, &Text::literal(name), [0.0, 0.0], colour | 0xFF00_0000, false, 0);
    draw.pop();
}

/// `assumed` (as `content_airship.py` draws it): how far a plate stands off the wall it hangs on.
const PLATE_DEPTH: f32 = 2.0 / 16.0;

// --- handles -----------------------------------------------------------------------------------------------------

struct Grab {
    dimension: String,
    handle: Pos,
    hold: [f64; 3],
    heard: i64,
}

static GRABS: LazyLock<Mutex<HashMap<u128, Grab>>> = LazyLock::new(Default::default);

fn handle_click(host: &mut dyn Host, pos: Pos) -> Flow {
    let Some(player) = host.acting_player() else { return Flow::Continue };
    if player.sneaking || player.game_mode == util::SPECTATOR {
        return Flow::Continue;
    }
    let now = util::game_time(&*host);
    let dimension = host.dimension().to_owned();
    let mut grabs = lock(&GRABS);
    let grab = grabs.entry(player.uuid).or_insert_with(|| Grab { dimension: dimension.clone(), handle: pos, hold: player.position, heard: now });
    if grab.handle != pos || grab.dimension != dimension {
        *grab = Grab { dimension, handle: pos, hold: player.position, heard: now };
    }
    grab.heard = now;
    Flow::Cancel
}

fn hang(host: &mut dyn Host) {
    let Some(player) = host.acting_player() else { return };
    let now = util::game_time(&*host);
    let hold = {
        let mut grabs = lock(&GRABS);
        let Some(grab) = grabs.get(&player.uuid) else { return };
        let holding = grab.dimension == player.dimension
            && rules::is_handle(&host.block(grab.handle))
            && rules::still_grabbing(grab.heard, now, player.position, grab.handle);
        let hold = grab.hold;
        if !holding {
            grabs.remove(&player.uuid);
            return;
        }
        hold
    };
    let velocity = rules::hold_velocity(player.position, hold);
    let server = host.new_server();
    if let Some(p) = server.player(player.uuid) {
        p.set_velocity(server, velocity);
        p.entity().reset_fall_distance(server);
    }
}

// --- placement ---------------------------------------------------------------------------------------------------

fn placed(level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
    let context = event.context;
    let item = context.item.as_str();
    let clicked = util::dir(context.face);
    if rules::is_auger(item) {
        return level.state_with_property(event.state, "axis", clicked.axis().name()).map(Some);
    }
    if item == NAVIGATION_TABLE || rules::is_handle(item) {
        return level.state_with_property(event.state, "facing", clicked.name()).map(Some);
    }
    if rules::is_nameplate(item) {
        let facing = if clicked.axis() == Axis::Y { looking(context.yaw, 0.0).opposite() } else { clicked };
        return level.state_with_property(event.state, "facing", facing.name()).map(Some);
    }
    None
}

impl Hooks for Parts {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        if rules::is_auger(event.block) {
            return Some((event.block.to_owned(), kinetic::new_entity()));
        }
        (event.block == NAVIGATION_TABLE || rules::is_nameplate(event.block)).then(|| (event.block.to_owned(), Compound::new()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if rules::is_auger(event.block) || event.block == NAVIGATION_TABLE || rules::is_nameplate(event.block) {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        let id = event.entity.id.as_str();
        if rules::is_auger(id) {
            auger_tick(host, event);
        } else if id == NAVIGATION_TABLE {
            table_tick(host, event);
        } else if rules::is_nameplate(id) {
            plate_tick(host, event);
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let id = event.entity.id.as_str();
        if rules::is_auger(id) {
            return Some(kinetic::update_tag(event.entity));
        }
        if !rules::is_nameplate(id) {
            return None;
        }
        let nbt = &event.entity.nbt;
        let mut tag = Compound::new();
        tag.insert(NAME.into(), Tag::String(plate_name(nbt).unwrap_or_default().as_str().into()));
        for key in [COLOUR, ROW, FIRST] {
            if let Some(v) = util::get(nbt, key) {
                tag.insert(key.into(), v.clone());
            }
        }
        tag.insert(WAXED.into(), Tag::Byte(i8::from(util::boolean(nbt, WAXED))));
        Some(tag)
    }

    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        if rules::is_auger(event.block) {
            if host.block_state_property(event.state, "encased") == Some("true") {
                return;
            }
            let axis = host.block_state_property(event.state, "axis").and_then(Axis::from_name).unwrap_or(Axis::Y);
            let rpm = kinetic::speed(event.entity);
            kinetic::draw_shaft(host, event.draw, axis, rpm, event.pos);
        } else if rules::is_nameplate(event.block) {
            plate_submit(host, event);
        }
    }

    fn block_entity_render_bounding_box(&self, _: &dyn Host, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
        if !rules::is_nameplate(event.block) {
            return;
        }
        let reach = int(&event.entity.nbt, ROW).clamp(1, rules::MAX_ROW as i32) as f32;
        for i in 0..3 {
            event.bounds[i] = event.bounds[i].min(-reach);
            event.bounds[i + 3] = event.bounds[i + 3].max(1.0 + reach);
        }
    }

    fn block_entity_container(&self, _: &dyn Host, event: &mut BlockEntityContainerEvent<'_>) -> Option<ModContainer> {
        match event.block {
            // One stack in transit, reached from every face; `container_accepts` and `container_gives` let it in and out
            // only in the middle of a line (the section is the block's state, so it is asked per position).
            AUGER_SHAFT => Some(ModContainer { slots: 1, faces: [(); 6].map(|()| vec![0]), inputs: vec![0], outputs: vec![0], menu: None }),
            AUGER_COG => Some(ModContainer { slots: 1, faces: [(); 6].map(|()| Vec::new()), inputs: Vec::new(), outputs: Vec::new(), menu: None }),
            NAVIGATION_TABLE => Some(ModContainer { slots: 1, faces: [(); 6].map(|()| vec![0]), inputs: vec![0], outputs: vec![0], menu: None }),
            _ => None,
        }
    }

    fn container_accepts(&self, host: &dyn Host, event: &mut ContainerAcceptsEvent<'_>) -> Flow {
        match event.entity.id.as_str() {
            AUGER_SHAFT | AUGER_COG => {
                let section = host.block_property(event.pos, "section").unwrap_or_default();
                // `docs` ("Moving %s stacks / second"): an auger carries a stack, so a shaft in the middle takes items
                // while it is empty or holds the same item (the slot's own size caps it).
                let joins = first_item(event.entity).is_none_or(|held| util::same_item(&held, event.stack));
                if rules::takes_items(&event.entity.id, &section) && joins {
                    Flow::Continue
                } else {
                    Flow::Cancel
                }
            }
            NAVIGATION_TABLE => {
                if rules::is_navigation_item(&event.stack.item) && first_item(event.entity).is_none() {
                    Flow::Continue
                } else {
                    Flow::Cancel
                }
            }
            _ => Flow::Continue,
        }
    }

    /// `docs` ("Items cannot be inserted or extracted from the Auger Cog... or either end of the Auger"): hoppers,
    /// funnels and chutes take the stack in transit out of a shaft in the middle of a line only.
    fn container_gives(&self, host: &dyn Host, event: &mut ContainerAcceptsEvent<'_>) -> Flow {
        match event.entity.id.as_str() {
            AUGER_SHAFT | AUGER_COG => {
                let section = host.block_property(event.pos, "section").unwrap_or_default();
                if rules::gives_items(&event.entity.id, &section) { Flow::Continue } else { Flow::Cancel }
            }
            _ => Flow::Continue,
        }
    }

    fn block_signal(&self, _: &dyn LevelHost, event: &mut BlockSignalEvent) {
        if event.direct || !lock(&TABLE_STATES).contains(&event.state.0) {
            return;
        }
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let level = signal::level_index(event.dimension);
        let face = util::dir(event.face);
        let Some(i) = Dir::ALL.iter().position(|d| *d == face) else { return };
        if let Some(out) = lock(&SIGNALS).get(&(level, pos)) {
            event.signal = event.signal.max(out[i]);
        }
        signal::mask(event);
    }

    fn is_signal_source(&self, _: &dyn LevelHost, event: &mut IsSignalSourceEvent) {
        if lock(&TABLE_STATES).contains(&event.state.0) {
            event.source = true;
        }
    }

    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
        placed(level, event)
    }

    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        let pos = event.pos;
        let block = host.block(pos);
        let stack = event.stack;
        if rules::is_auger(&block) {
            if &*stack.item == util::WRENCH {
                let Some(to) = rules::wrench_cycle(&block) else { return Flow::Continue };
                return util::wrench(host, pos, |h| swap_auger(h, pos, to));
            }
            if &*stack.item == rules::CASING && host.block_property(pos, "encased").as_deref() == Some("false") {
                let Some(player) = host.acting_player() else { return Flow::Continue };
                if player.sneaking || !util::first_click(&*host, player.uuid, pos) {
                    return Flow::Cancel;
                }
                host.set_block_property(pos, "encased", "true");
                host.play_sound("minecraft:block.netherite_block.place", util::centre(pos), signal::BLOCKS, 1.0, 1.0);
                return Flow::Cancel;
            }
            return Flow::Continue;
        }
        if block == NAVIGATION_TABLE && rules::is_navigation_item(&stack.item) {
            return table_insert(host, pos, stack);
        }
        if rules::is_nameplate(&block) {
            return plate_use(host, pos, stack);
        }
        Flow::Continue
    }

    /// An empty-handed click takes a table's item back; one on a handle grabs it.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        let block = host.block(pos);
        if rules::is_handle(&block) {
            return handle_click(host, pos);
        }
        if block != NAVIGATION_TABLE || !signal::hands_empty(&*host) {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        let Some(stack) = host.mod_block_entity(pos).and_then(|e| first_item(&e)) else { return Flow::Continue };
        if player.sneaking || !util::first_click(&*host, player.uuid, pos) {
            return Flow::Cancel;
        }
        host.change_mod_block_entity(pos, &mut |e| e.items = vec![None]);
        host.block_entity_sync(pos);
        if let Some(left) = host.give_stack(player.uuid, stack) {
            util::spawn_item(host, util::centre(pos), &left, [0.0; 3], 10);
        }
        Flow::Cancel
    }

    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        if host.window() || lock(&GRABS).is_empty() {
            return;
        }
        hang(host);
    }
}
