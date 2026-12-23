//! Offroad's Borehead Bearing and Rock Cutting Wheel (`offroad:borehead_bearing`, `offroad:rockcutting_wheel`), on
//! the Mechanical Bearing's contraption engine (`bearing.rs`, `contraption.rs`); the rules, with every number and
//! where it comes from, are `create_kinetics::rules::borehead`.
//!
//! The bearing takes the block in front of it and what sticks to that (Rock Cutting Wheels stick to everything,
//! `rules::contraption::can_stick_to`) when it starts turning or an empty hand clicks it, if the structure has an
//! inventory and at least one wheel (else its two lines, on the goggles and the action bar). Its shaft goes through it
//! across its facing (`axis_along_first`, as Create's Deployer); the structure turns at a quarter of that, reversed
//! (`config`: the divisor in force when the bearing took the structure, which its clients are told).
//! Each tick it runs, every wheel cuts the blocks in front of the bearing within 1.5 blocks of its centre (`config`),
//! sharing the cut among them, the drops going into the structure's storage; while anything is in reach the head stands
//! still, and it turns again 10 ticks after the last block went (`config`, stalling can be off). With no empty slot in
//! the storage it cuts nothing and says it "is unable to excavate". The bearing has one output slot that hoppers and
//! funnels take from: it keeps it filled from the structure's storage (`adapted`: the original lets them pull from the
//! storage through the bearing).
//!
//! On a flying ship the bearing ticks in its ship's plot; its wheels are then mapped to where they really are in the
//! world (`airship::ship_frame`), and it cuts the world there, turned with the ship.
//!
//! Known differences: those of the Mechanical Bearing (always `ROTATE_PLACE`, no collision with entities: the
//! structure is not a solid for players), plus the `assumed` rules of `rules::borehead`. The wheels are drawn as
//! their placeholder block, not turning on their own.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::airship_config::AirshipConfig;
use create_kinetics::rules::bearing as bearing_rules;
use create_kinetics::rules::borehead::{self as rules, Cutting, Settings, Target};
use create_kinetics::rules::collider::quat_rotate;
use create_kinetics::rules::contraption::{Fail, Transform, add};
use create_kinetics::rules::deployer as deployer_rules;
use create_kinetics::rules::drill as drill_rules;
use create_kinetics::rules::portable_interface::slots_of_block;
use create_kinetics::{Dir, Kind, Node, Pos, looking};
use crate::compat::{
    BlockEntityContainerEvent, BlockEntityEvent, BlockEntityRenderBoundingBoxEvent, BlockEntitySubmitEvent,
    BlockEntityTickEvent, BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockStateId, Compound, DestroyBlockEvent,
    Flow, Hooks, Host, ItemStack, LevelHost, ModBlockEntity, ModContainer, RightClickBlockEvent,
    StateForPlacementEvent, Tag, UseItemOnEvent,
};

use super::actor;
use super::actor_draw;
use super::contraption::{self as engine, ASSEMBLE, CONTRAPTION, HostWorld, LAST_EXCEPTION, Moving, RUNNING, SYNC_TIME};
use super::portable_interface_motion as psi_motion;
use super::portable_interface_storage as storage;
use create_kinetics::rules::actor::{Carrier, Structure};
use crate::{kinetic, util};

pub const BEARING: &str = rules::BEARING;
pub const WHEEL: &str = rules::WHEEL;
/// Create's bearing top, as the Mechanical Bearing draws it (`bearing.rs` registers the model).
const TOP: &str = "create:block/bearing/top";
const CENTRE: [f32; 3] = [0.5; 3];

const ANGLE: &str = "Angle";
const DISASSEMBLE: &str = "Disassemble";
/// The number of wheels on the running structure, for the stress impact.
const WHEELS: &str = "Wheels";
/// What the running structure's speed is the input's over (`Settings::divisor` when it was taken).
const DIVISOR: &str = "RotationDivisor";
/// How often the output slot is filled from the storage, in ticks.
const REFILL_EVERY: i64 = 10;

struct Borehead;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Borehead)
}

/// Each running bearing's cutting (`(dimension, pos)`): in memory, so a reload starts its cracks afresh.
static CUTTING: LazyLock<Mutex<HashMap<(String, Pos), Cutting>>> = LazyLock::new(Mutex::default);

fn take_cutting(dimension: &str, pos: Pos) -> Cutting {
    CUTTING.lock().unwrap_or_else(PoisonError::into_inner).remove(&(dimension.to_owned(), pos)).unwrap_or_default()
}

fn put_cutting(dimension: &str, pos: Pos, cutting: Cutting) {
    CUTTING.lock().unwrap_or_else(PoisonError::into_inner).insert((dimension.to_owned(), pos), cutting);
}

fn flag(value: bool) -> Tag {
    Tag::Byte(i8::from(value))
}

fn put(entity: &mut ModBlockEntity, key: &str, value: Tag) {
    if util::differs(&entity.nbt, key, &value) {
        entity.nbt.insert(key.into(), value);
    }
}

fn bool_name(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

struct Saved {
    running: bool,
    angle: f32,
    time: i64,
    assemble: bool,
    disassemble: bool,
}

fn saved(entity: &ModBlockEntity) -> Saved {
    Saved {
        running: util::boolean(&entity.nbt, RUNNING),
        angle: util::float(&entity.nbt, ANGLE).unwrap_or(0.0),
        time: util::long(&entity.nbt, SYNC_TIME),
        assemble: util::boolean(&entity.nbt, ASSEMBLE),
        disassemble: util::boolean(&entity.nbt, DISASSEMBLE),
    }
}

/// The structure's angle at `now` from the snapshot, turning at `spin` (the structure's own speed).
fn angle_at(angle: f32, time: i64, spin: f32, now: f64) -> f32 {
    let turned = f64::from(bearing_rules::convert_to_angular(spin)) * (now - time as f64);
    ((f64::from(angle) + turned) % 360.0) as f32
}

/// The structure's speed for the input `rpm`, held at 0 while it stalls.
fn spin_of(entity: &ModBlockEntity, rpm: f32) -> f32 {
    psi_motion::moving_rpm(entity, rules::structure_rpm(rpm, divisor(&entity.nbt)))
}

/// The running structure's divisor; the default for one taken before it was kept.
fn divisor(nbt: &Compound) -> f32 {
    util::float(nbt, DIVISOR).filter(|d| *d > 0.0).unwrap_or(AirshipConfig::DEFAULT.borehead_divisor as f32)
}

/// `(facing, axis_along_first)` of the block at `pos`.
fn state_of(host: &dyn Host, pos: Pos) -> Option<(Dir, bool)> {
    let facing = util::facing(host, pos, "facing")?;
    Some((facing, host.block_property(pos, "axis_along_first").as_deref() == Some("true")))
}

fn new_entity() -> Compound {
    let mut nbt = kinetic::new_entity();
    nbt.insert(RUNNING.into(), flag(false));
    nbt.insert(ASSEMBLE.into(), flag(false));
    nbt.insert(DISASSEMBLE.into(), flag(false));
    nbt.insert(SYNC_TIME.into(), Tag::Long(0));
    nbt.insert(LAST_EXCEPTION.into(), Tag::String("".into()));
    nbt.insert(WHEELS.into(), Tag::Int(0));
    util::set_float(&mut nbt, ANGLE, 0.0);
    nbt
}

/// One slot that hoppers and funnels take from on every side; nothing goes in.
fn container() -> ModContainer {
    ModContainer { slots: 1, faces: [(); 6].map(|()| vec![0]), inputs: Vec::new(), outputs: vec![0], menu: None }
}

fn fail(host: &mut dyn Host, pos: Pos, entity: &mut ModBlockEntity, fail: &Fail, manual: bool) {
    let changed = engine::store_exception(entity, Some(fail));
    if manual {
        engine::tell_near(host, pos, fail);
    }
    if changed {
        host.block_entity_sync(pos);
    }
}

/// `BearingContraption.assemble` with the Borehead's checks. Whether it runs now.
fn assemble(host: &mut dyn Host, pos: Pos, entity: &mut ModBlockEntity, facing: Dir, now: i64, manual: bool) -> bool {
    let dimension = host.dimension().to_owned();
    engine::prepare(host);
    let assembled = {
        let Some(world) = HostWorld::new(&*host) else { return false };
        bearing_rules::assemble(&world, pos, facing)
    };
    let (anchor, found) = match assembled {
        Ok(done) => done,
        Err(f) => {
            fail(host, pos, entity, &f, manual);
            return false;
        }
    };
    if found.blocks.is_empty() {
        return false;
    }
    let wheels = match rules::check(found.blocks.iter().map(|(_, s)| s), &|name| slots_of_block(name).is_some()) {
        Ok(n) => n,
        Err(f) => {
            fail(host, pos, entity, &f, manual);
            return false;
        }
    };
    let moving = engine::capture(host, anchor, &found.blocks, &[], &|p| [p[0] - anchor[0], p[1] - anchor[1], p[2] - anchor[2]]);
    engine::remove_from_world(host, &moving, &|local| add(local, anchor), &mut |_, _, _| false);
    engine::set_live(&dimension, pos, moving.clone());
    entity.nbt.insert(CONTRAPTION.into(), Tag::Compound(moving.to_nbt(false)));
    entity.nbt.insert(RUNNING.into(), flag(true));
    entity.nbt.insert(WHEELS.into(), Tag::Int(i32::try_from(wheels).unwrap_or(i32::MAX)));
    util::set_float(&mut entity.nbt, DIVISOR, Settings::current().divisor);
    util::set_float(&mut entity.nbt, ANGLE, 0.0);
    entity.nbt.insert(SYNC_TIME.into(), Tag::Long(now));
    engine::store_exception(entity, None);
    host.block_entity_sync(pos);
    util::create_sound_at(host, "contraption_assemble", pos, 1.0, 1.0);
    true
}

/// Clears the cracks of the bearing at `pos` and forgets its cutting.
fn forget_cutting(host: &mut dyn Host, pos: Pos) {
    let dimension = host.dimension().to_owned();
    let cutting = take_cutting(&dimension, pos);
    for cell in cutting.progress.keys() {
        host.set_break_progress(drill_rules::breaker_id(*cell), *cell, -1);
    }
}

/// Sets the structure down turned by `angle` (`ControlledContraptionEntity.disassemble`).
fn set_down(host: &mut dyn Host, pos: Pos, nbt: &Compound, facing: Dir, angle: f32) {
    let dimension = host.dimension().to_owned();
    forget_cutting(host, pos);
    actor::stop(host, pos, nbt);
    util::create_sound_at(host, "contraption_disassemble", pos, 1.0, 1.0);
    if let Some(live) = engine::live(&dimension, pos, nbt) {
        let transform: Transform = bearing_rules::disassembly(live.moving.anchor, facing, angle);
        engine::place_in_world(host, &live.moving, &transform, &mut |_, _, _| false);
    }
    engine::forget_live(&dimension, pos);
}

fn stop(entity: &mut ModBlockEntity, now: i64) {
    entity.nbt.insert(RUNNING.into(), flag(false));
    entity.nbt.remove(&psi_motion::STALLED.into());
    entity.nbt.remove(&CONTRAPTION.into());
    entity.nbt.insert(WHEELS.into(), Tag::Int(0));
    util::set_float(&mut entity.nbt, ANGLE, 0.0);
    entity.nbt.insert(SYNC_TIME.into(), Tag::Long(now));
    put(entity, ASSEMBLE, flag(false));
    put(entity, DISASSEMBLE, flag(false));
}

// --- cutting -------------------------------------------------------------------------------------------------------

/// Where the bearing really is: on a flying ship, the ship's pose at its block (centre, turn); otherwise its block.
fn frame_of(host: &dyn Host, pos: Pos) -> Option<([f64; 3], create_kinetics::rules::collider::Quat)> {
    super::airship::ship_frame(host.dimension(), pos).map(|f| (f.position, f.rotation))
}

/// Whether the wheels may cut the block at `cell` of the world.
fn cuttable(host: &dyn Host, cell: Pos) -> Option<Target> {
    let block = host.block(cell);
    if block.is_empty() || block == super::airship::ANCHOR || block == BEARING {
        return None;
    }
    let hardness = drill_rules::hardness(&block);
    let tag = |t: &str| host.block_name_in_tag(&block, t).unwrap_or(false);
    if !drill_rules::is_breakable(&block, hardness, tag("create:non_breakable")) || host.block_collision(cell).is_empty() {
        return None;
    }
    let effectiveness = rules::effectiveness(tag(rules::EFFECTIVE_TAG), tag(rules::SUPER_EFFECTIVE_TAG));
    Some(Target { pos: cell, hardness, effectiveness })
}

/// The blocks the structure's wheels reach now: each wheel's centre (`pose`, in the level the bearing is in) mapped
/// to the world when the bearing is on a ship.
fn targets(host: &dyn Host, pos: Pos, facing: Dir, moving: &Moving, pose: &psi_motion::Pose<'_>, now: i64) -> Vec<Target> {
    let here = util::centre(pos);
    let n = facing.normal().map(f64::from);
    let frame = frame_of(host, pos);
    let (origin, normal) = match frame {
        Some((at, q)) => (at, quat_rotate(q, n)),
        None => (here, n),
    };
    let radius = Settings::current().radius;
    let mut seen: HashSet<Pos> = HashSet::new();
    let mut out: Vec<Target> = Vec::new();
    for wheel in moving.blocks.iter().filter(|b| rules::is_wheel(&b.state)) {
        let c = pose.centre(now as f64, wheel.local);
        let c = match frame {
            Some((at, q)) => {
                let d = quat_rotate(q, [c[0] - here[0], c[1] - here[1], c[2] - here[2]]);
                [at[0] + d[0], at[1] + d[1], at[2] + d[2]]
            }
            None => c,
        };
        for cell in rules::reach(c, radius) {
            if !rules::in_front(origin, normal, cell) || !seen.insert(cell) {
                continue;
            }
            if let Some(t) = cuttable(host, cell) {
                out.push(t);
            }
        }
    }
    out
}

/// One tick of the wheels: cuts what they reach, the drops into the structure's storage (what doesn't fit is thrown
/// out where the block was). Whether the head is to stand still.
fn cut(host: &mut dyn Host, pos: Pos, facing: Dir, entity: &mut ModBlockEntity, rpm: f32, pose: &psi_motion::Pose<'_>, now: i64) -> bool {
    let dimension = host.dimension().to_owned();
    let Some(live) = engine::live(&dimension, pos, &entity.nbt) else { return false };
    let found = targets(&*host, pos, facing, &live.moving, pose, now);
    let mut items = (!found.is_empty()).then(|| storage::items_of(&*host, &live.moving));
    let empty = items.as_ref().map_or(1, |i| i.inventory.slots.iter().filter(|s| s.stack.as_ref().is_none_or(|s| s.count <= 0)).count());
    let full = !found.is_empty() && rules::full(empty);
    if engine::store_exception(entity, full.then_some(&Fail::BoreheadFull)) {
        host.block_entity_sync(pos);
    }
    let mut cutting = take_cutting(&dimension, pos);
    let step = cutting.tick(&found, rpm, full);
    let stalled = cutting.stalled(&Settings::current());
    put_cutting(&dimension, pos, cutting);
    for (cell, stage) in &step.cracks {
        host.set_break_progress(drill_rules::breaker_id(*cell), *cell, *stage);
    }
    if step.broken.is_empty() {
        return stalled;
    }
    let Some(items) = items.as_mut() else { return stalled };
    let mut changed = false;
    for cell in &step.broken {
        let drops = host.destroy_block(*cell, None, true).unwrap_or_default();
        for stack in drops {
            let rules_stack = items.from_stack(&*host, &stack);
            let left = items.inventory.insert_stacked(&rules_stack, false);
            changed |= left != rules_stack.count;
            if left > 0 {
                let mut rest: ItemStack = stack.clone();
                rest.count = u32::try_from(left).unwrap_or(0);
                util::spawn_item(host, util::centre(*cell), &rest, [0.0; 3], 0);
            }
        }
    }
    if changed {
        let mut moving = live.moving.clone();
        storage::apply_items(&mut moving, items);
        entity.nbt.insert(CONTRAPTION.into(), Tag::Compound(moving.to_nbt(false)));
        engine::set_live(&dimension, pos, moving);
    }
    stalled
}

/// Keeps the output slot filled from the structure's storage: a stack taken from its first filled slot when empty.
fn refill(host: &mut dyn Host, pos: Pos, entity: &mut ModBlockEntity) -> bool {
    if entity.items.first().cloned().flatten().is_some_and(|s| s.count > 0) {
        return false;
    }
    let dimension = host.dimension().to_owned();
    let Some(live) = engine::live(&dimension, pos, &entity.nbt) else { return false };
    let mut items = storage::items_of(&*host, &live.moving);
    let Some(at) = items.inventory.slots.iter().position(|s| s.stack.as_ref().is_some_and(|s| s.count > 0)) else {
        return false;
    };
    let Some(taken) = items.inventory.extract(at, i32::MAX, false) else { return false };
    let Some(stack) = items.to_stack(&taken) else { return false };
    let mut moving = live.moving.clone();
    storage::apply_items(&mut moving, &items);
    entity.nbt.insert(CONTRAPTION.into(), Tag::Compound(moving.to_nbt(false)));
    engine::set_live(&dimension, pos, moving);
    entity.items = vec![Some(stack)];
    true
}

impl Hooks for Borehead {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        (event.block == BEARING).then(|| (BEARING.to_owned(), new_entity()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == BEARING {
            event.ticks = true;
        }
    }

    fn block_entity_container(&self, _: &dyn Host, event: &mut BlockEntityContainerEvent<'_>) -> Option<ModContainer> {
        (event.block == BEARING).then(container)
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id != BEARING {
            return;
        }
        let pos = event.pos;
        let Some((facing, along_first)) = state_of(&*host, pos) else { return };
        let wheels = usize::try_from(util::int(&event.entity.nbt, WHEELS)).unwrap_or(0);
        let node = Node {
            impact: rules::impact(wheels, Settings::current().impact),
            ..Node::passive(Kind::shafts(&rules::shaft_faces(facing, along_first)))
        };
        let previous = kinetic::speed(event.entity);
        let Some((rpm, changed)) = kinetic::tick(host, pos, event.entity, node) else { return };
        let now = util::game_time(host);
        let dimension = host.dimension().to_owned();
        let entity = &mut *event.entity;
        let mut state = saved(entity);
        let quiet = engine::quiet_ticks(&dimension, pos, rpm);
        let manual = util::int(&entity.nbt, ASSEMBLE) == i32::from(engine::ASKED);

        if changed {
            if state.running {
                let angle = angle_at(state.angle, state.time, spin_of(entity, previous), now as f64);
                util::set_float(&mut entity.nbt, ANGLE, angle);
                entity.nbt.insert(SYNC_TIME.into(), Tag::Long(now));
                state.angle = angle;
                state.time = now;
            }
            if !state.assemble {
                entity.nbt.insert(ASSEMBLE.into(), flag(true));
            }
            state.assemble = true;
            host.block_entity_sync(pos);
        }

        if state.running && state.disassemble {
            let angle = angle_at(state.angle, state.time, spin_of(entity, rpm), now as f64);
            set_down(host, pos, &entity.nbt.clone(), facing, angle);
            stop(entity, now);
            host.block_entity_sync(pos);
            return;
        }

        if state.assemble {
            if state.running {
                if rpm != 0.0 {
                    put(entity, ASSEMBLE, flag(false));
                } else if quiet >= engine::QUIET_TICKS {
                    let angle = angle_at(state.angle, state.time, 0.0, now as f64);
                    set_down(host, pos, &entity.nbt.clone(), facing, angle);
                    stop(entity, now);
                    host.block_entity_sync(pos);
                }
            } else {
                put(entity, ASSEMBLE, flag(false));
                if rpm != 0.0 {
                    assemble(host, pos, entity, facing, now, manual);
                }
            }
        }

        if !util::boolean(&entity.nbt, RUNNING) {
            return;
        }
        if now.rem_euclid(REFILL_EVERY) == 0 && refill(host, pos, entity) {
            host.block_entity_sync(pos);
        }
        if rpm == 0.0 {
            return;
        }
        let Some(live) = engine::live(&dimension, pos, &entity.nbt) else { return };
        let snapshot = saved(entity);
        let held = psi_motion::is_stalled(&entity.nbt);
        let spin = spin_of(entity, rpm);
        let angle = |t: f64| f64::from(angle_at(snapshot.angle, snapshot.time, spin, t));
        let pose = psi_motion::Pose::Turning { anchor: live.moving.anchor, axis: facing.axis(), angle: &angle };
        let acted = actor::tick(host, pos, entity, &pose, now, Carrier::Controlled, Structure::Other);
        let interface = psi_motion::tick(host, pos, &live.moving, &pose, now);
        let cutting = cut(host, pos, facing, entity, rpm, &pose, now);
        let want = acted | interface | cutting;
        if want != held {
            let at = angle_at(snapshot.angle, snapshot.time, spin, now as f64);
            util::set_float(&mut entity.nbt, ANGLE, at);
            entity.nbt.insert(SYNC_TIME.into(), Tag::Long(now));
            psi_motion::set_stalled(entity, want);
            host.block_entity_sync(pos);
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let entity = event.entity;
        if entity.id != BEARING {
            return None;
        }
        let state = saved(entity);
        let mut tag = kinetic::update_tag(entity);
        tag.insert(RUNNING.into(), flag(state.running));
        util::set_float(&mut tag, ANGLE, state.angle);
        util::set_float(&mut tag, DIVISOR, divisor(&entity.nbt));
        tag.insert(SYNC_TIME.into(), Tag::Long(state.time));
        let line = match util::get(&entity.nbt, LAST_EXCEPTION) {
            Some(Tag::String(s)) => s.to_string_lossy(),
            _ => String::new(),
        };
        tag.insert(LAST_EXCEPTION.into(), Tag::String(line.as_str().into()));
        tag.insert(CONTRAPTION.into(), engine::client_contraption(entity));
        tag.insert(psi_motion::STALLED.into(), psi_motion::tag_value(&entity.nbt));
        Some(tag)
    }

    /// The shaft through it, Create's bearing top and the structure, the last two turning about the facing's axis.
    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        if event.block != BEARING {
            return;
        }
        let Some(facing) = host.block_state_property(event.state, "facing").and_then(Dir::from_name) else { return };
        let along_first = host.block_state_property(event.state, "axis_along_first") == Some("true");
        let rpm = kinetic::speed(event.entity);
        let state = saved(event.entity);
        let draw = &mut *event.draw;
        kinetic::draw_shaft(host, draw, rules::rotation_axis(facing, along_first), rpm, event.pos);

        let axis = facing.axis().unit();
        let parsed = engine::parsed(event.pos, event.entity);
        let rate = f64::from(bearing_rules::convert_to_angular(spin_of(event.entity, rpm)));
        let turning = parsed.is_some() && rate != 0.0;
        let phase = if parsed.is_some() { (f64::from(state.angle) - rate * state.time as f64).rem_euclid(360.0) as f32 } else { 0.0 };
        let still_angle = if parsed.is_some() { state.angle } else { 0.0 };
        if turning {
            draw.spin(axis, CENTRE, rate as f32, phase);
        } else if still_angle != 0.0 {
            draw.rotate_about(axis, still_angle, CENTRE);
        }
        draw.push();
        let (up_axis, degrees) = bearing_rules::up_to(facing);
        if degrees != 0.0 {
            draw.rotate_about(up_axis.unit(), degrees, CENTRE);
        }
        host.draw_model(draw, TOP, 0xFF_FFFF);
        draw.pop();
        draw.still();

        if let Some(parsed) = parsed {
            let n = facing.normal();
            let pivot = [0, 1, 2].map(|i| n[i] as f32 + 0.5);
            if turning {
                draw.spin(axis, pivot, rate as f32, phase);
            } else if still_angle != 0.0 {
                draw.rotate_about(axis, still_angle, pivot);
            }
            let anchor = parsed.moving.anchor;
            let base = [0, 1, 2].map(|i| (anchor[i] - event.pos[i]) as f32);
            actor_draw::set_motion(if psi_motion::is_stalled(&event.entity.nbt) {
                actor_draw::Motion::Stalled
            } else {
                actor_draw::Motion::Turn { axis: facing.axis(), radians: (rate as f32).to_radians() }
            });
            engine::draw_blocks(host, draw, &parsed, base);
            draw.still();
        }
        draw.keep();
    }

    fn block_entity_render_bounding_box(&self, _: &dyn Host, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
        if event.block != BEARING {
            return;
        }
        let Some(parsed) = engine::parsed(event.pos, event.entity) else { return };
        let e = parsed.extent;
        let reach = (0..6).map(|i| e[i].abs()).max().unwrap_or(0) + 2;
        for i in 0..3 {
            let rel = parsed.moving.anchor[i] - event.pos[i];
            event.bounds[i] = event.bounds[i].min((rel - reach) as f32);
            event.bounds[i + 3] = event.bounds[i + 3].max((rel + reach) as f32);
        }
    }

    /// Both blocks are placed as Create's Deployer (`DirectionalAxisKineticBlock`).
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
        let context = event.context;
        if &*context.item != BEARING && &*context.item != WHEEL {
            return None;
        }
        let look = looking(context.yaw, context.pitch);
        let horizontal = deployer_rules::horizontal_direction(context.yaw);
        let (facing, along_first) = deployer_rules::placement(look, horizontal, context.sneaking);
        let state = level.state_with_property(event.state, "facing", facing.name())?;
        level.state_with_property(state, "axis_along_first", bool_name(along_first)).map(Some)
    }

    /// The Wrench turns either block about the face clicked; a running bearing is set down first.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        let block = host.block(event.pos);
        if &*event.stack.item != util::WRENCH || (block != BEARING && block != WHEEL) {
            return Flow::Continue;
        }
        let (pos, clicked) = (event.pos, Dir::from_normal(event.face));
        util::wrench(host, pos, |host| {
            let (Some((facing, along_first)), Some(clicked)) = (state_of(&*host, pos), clicked) else { return };
            let mut running = false;
            if block == BEARING {
                host.change_mod_block_entity(pos, &mut |entity| {
                    running = util::boolean(&entity.nbt, RUNNING);
                    if running {
                        put(entity, DISASSEMBLE, flag(true));
                    }
                });
            }
            if running {
                return;
            }
            let (next, next_along) = deployer_rules::wrench(facing, along_first, clicked);
            if next != facing {
                host.set_block_property(pos, "facing", next.name());
            }
            if next_along != along_first {
                host.set_block_property(pos, "axis_along_first", bool_name(next_along));
            }
        })
    }

    /// An empty hand starts or ends the assembly, as on the Mechanical Bearing.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        if host.block(pos) != BEARING {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if player.sneaking || player.game_mode == util::SPECTATOR || player.game_mode == 2 {
            return Flow::Continue;
        }
        if host.held_stack(player.uuid).is_some_and(|stack| stack.count > 0) {
            return Flow::Continue;
        }
        if !util::first_click(host, player.uuid, pos) {
            return Flow::Cancel;
        }
        host.change_mod_block_entity(pos, &mut |entity| {
            if util::boolean(&entity.nbt, RUNNING) {
                put(entity, DISASSEMBLE, flag(true));
            } else {
                entity.nbt.insert(ASSEMBLE.into(), Tag::Byte(engine::ASKED));
            }
        });
        Flow::Cancel
    }

    /// A bearing broken while it runs sets its structure down first.
    fn destroy_block(&self, host: &mut dyn Host, event: &mut DestroyBlockEvent) -> Flow {
        let pos = event.pos;
        if host.block(pos) != BEARING {
            return Flow::Continue;
        }
        let Some(entity) = host.mod_block_entity(pos) else { return Flow::Continue };
        let state = saved(&entity);
        if !state.running {
            return Flow::Continue;
        }
        let Some(facing) = util::facing(host, pos, "facing") else { return Flow::Continue };
        let now = util::game_time(host);
        let angle = angle_at(state.angle, state.time, spin_of(&entity, kinetic::speed(&entity)), now as f64);
        set_down(host, pos, &entity.nbt, facing, angle);
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_slot_only_gives() {
        let c = container();
        assert_eq!(c.slots, 1);
        assert!(c.inputs.is_empty());
        assert_eq!(c.outputs, vec![0]);
        assert!(c.faces.iter().all(|f| f == &vec![0]));
    }

    #[test]
    fn the_structure_turns_a_quarter_reversed_from_its_snapshot() {
        // 64 RPM in: the structure at -16 RPM, -4.8 degrees a tick.
        let spin = rules::structure_rpm(64.0, divisor(&new_entity()));
        assert!((angle_at(0.0, 0, spin, 10.0) + 48.0).abs() < 1e-4);
        assert!((angle_at(90.0, 100, spin, 100.0) - 90.0).abs() < 1e-6);
        // The divisor it was taken with is kept.
        let mut nbt = new_entity();
        util::set_float(&mut nbt, DIVISOR, 2.0);
        assert_eq!(rules::structure_rpm(64.0, divisor(&nbt)), -32.0);
    }
}
