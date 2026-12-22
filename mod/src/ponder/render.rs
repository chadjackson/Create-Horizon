//! Resolve storyboard blocks and draw a scene through Horizon's GUI renderer.

use std::collections::{BTreeMap, BTreeSet};

use crate::compat::{
    BlockEntitySubmitEvent, BlockStateId, CubeFace, DisplayContext, Host, HudBatch, ItemStack,
    ModBlockEntity, NativeSceneBlock, NativeSceneView, Tag,
};

use super::scene::{Frame, Scene, State};
use super::screen::Showing;

pub(crate) const ANGLE: &str = "CreatePonderAngle";
pub(crate) const PRESS_PROGRESS: &str = "CreatePonderPressProgress";
pub(crate) const PRESS_MODE: &str = "CreatePonderPressMode";
pub(crate) const TICK: &str = "CreatePonderTick";
/// A number a scene instruction moved: a bearing's angle, a pulley's rope offset, a deployer's hand offset.
pub(crate) const ANIMATED: &str = "CreatePonderAnimated";
/// What a scene's `setAnimatedSpeed` set on a Mechanical Harvester or Roller (`HarvesterBlockEntity.manuallyAnimatedSpeed`).
pub(crate) const ANIMATED_SPEED: &str = "CreatePonderAnimatedSpeed";
/// The stage (0 to 9) of the breaking texture drawn over a block (`incrementBlockBreakingProgress`).
pub(crate) const CRACK: &str = "CreatePonderCrack";
/// The four angles of a Mechanical Arm a scene instructed (`rules::ponder_arm`).
pub(crate) const ARM_ANGLES: &str = "CreatePonderArmAngles";
pub(crate) const BASIN_ABOVE: &str = "CreatePonderBasinAbove";
/// What a Train Station's renderer reads in a scene: the shape of its track, whether it assembles and its flag's chase.
pub(crate) const STATION: &str = "CreatePonderStation";
pub(super) const DRAW_STATE: &str = "CreatePonderDrawState";
const ITEM: &str = "CreatePonderItem";
const CART: &str = "CreatePonderCart";
const CART_POS: [&str; 3] = ["X", "Y", "Z"];
const MODELS: &str = "CreatePonderModels";
const GEOMETRY: &str = "CreatePonderGeometry";
const POSE: &str = "CreatePonderPose";
const POSE_KEYS: [&str; 6] = ["X", "Y", "Z", "Pitch", "Yaw", "Roll"];
const ITEM_POS: [&str; 3] = [
    "CreatePonderItemX",
    "CreatePonderItemY",
    "CreatePonderItemZ",
];
/// The block that stands in for one a scene draws itself. Its baked model has to be empty (every state of the belt is
/// `belt/particle`), and it has to be one of ours: the game asks only the parts attached to a scene block's own state to
/// draw its block entity (`block_entity_submit`), and it refuses a mod's part on a vanilla block such as the barrier.
pub(super) const PROXY: &str = crate::belt::ID;
/// Marks the block entity of a stand-in, which a belt in the world never has.
const STAND_IN: &str = "CreatePonderStandIn";
const BASE: State = ("minecraft:polished_andesite", &[]);

pub type Resolved = BTreeMap<State, BlockStateId>;

/// Whether this block entity belongs to a scene's stand-in: only `submit` below draws it.
pub(crate) fn is_stand_in(nbt: &crate::Compound) -> bool {
    nbt.contains_key(&STAND_IN.into())
}

pub(super) fn mark_stand_in(entity: &mut ModBlockEntity) {
    entity.nbt.insert(STAND_IN.into(), Tag::Byte(1));
}

/// The block entity of a stand-in with nothing under it: an item in the air, a minecart.
pub(super) fn stand_in() -> ModBlockEntity {
    let mut entity = ModBlockEntity::default();
    // The game takes a scene's block entity only with an id.
    entity.id = PROXY.to_owned();
    mark_stand_in(&mut entity);
    entity
}

/// The block entity a stand-in stands for, without what `submit` draws for the stand-in itself.
fn without_stand_in(entity: &ModBlockEntity) -> ModBlockEntity {
    let mut own = entity.clone();
    for key in [STAND_IN, POSE, GEOMETRY, ITEM, CRACK] {
        own.nbt.remove(&key.into());
    }
    own
}

/// A state as `/setblock` writes it (`create:shaft[axis=x]`), which `Host::default_state` reads back.
pub(super) fn state_text<'a>(id: &str, properties: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let properties: Vec<_> = properties.into_iter().map(|(key, value)| format!("{key}={value}")).collect();
    if properties.is_empty() { id.to_owned() } else { format!("{id}[{}]", properties.join(",")) }
}

/// The properties `accepts` takes, in order: a structure saved by Create can hold a value the port's block doesn't have,
/// and one of those must not lose the block's other properties.
pub(super) fn accepted<'a>(
    id: &str,
    properties: impl IntoIterator<Item = (&'a str, &'a str)>,
    accepts: impl Fn(&str) -> bool,
) -> Vec<(&'a str, &'a str)> {
    let mut kept = Vec::new();
    for property in properties {
        kept.push(property);
        if !accepts(&state_text(id, kept.iter().copied())) {
            kept.pop();
        }
    }
    kept
}

pub(super) fn store_models<'a>(
    entity: &mut ModBlockEntity,
    models: impl Iterator<Item = (&'a str, f32, f32)>,
) {
    let models = models
        .map(|(name, x, y)| {
            let mut nbt = crate::Compound::new();
            nbt.insert(
                "Name".into(),
                Tag::String(format!("create:{name}").as_str().into()),
            );
            crate::set_float(&mut nbt, "X", x);
            crate::set_float(&mut nbt, "Y", y);
            Tag::Compound(nbt)
        })
        .collect();
    entity.nbt.insert(MODELS.into(), Tag::List(models));
}

/// The arm's angles, and the item in its claw (`HeldItem`, as the arm saves it).
pub(super) fn store_arm(entity: &mut ModBlockEntity, angles: [f32; 4], held: Option<&str>) {
    entity.nbt.insert(
        ARM_ANGLES.into(),
        Tag::List(angles.iter().map(|angle| Tag::Float(angle.to_bits())).collect()),
    );
    if let Some(item) = held {
        entity
            .nbt
            .insert("HeldItem".into(), crate::util::stack_tag(&ItemStack::new(item, 1)));
    }
}

pub(super) fn store_item(entity: &mut ModBlockEntity, id: &str, offset: [f32; 3]) {
    entity.nbt.insert(ITEM.into(), Tag::String(id.into()));
    for (key, value) in ITEM_POS.into_iter().zip(offset) {
        crate::set_float(&mut entity.nbt, key, value);
    }
}

/// A minecart a scene made (`createCart`): where it stands in the block the entity is on, its yaw and its kind
/// (`minecart`, `chest`, `furnace`). A vanilla minecart is not a living entity, so the scene's entity layer cannot draw it:
/// the block entity draws its shape out of boxes.
pub(super) fn store_cart(entity: &mut ModBlockEntity, offset: [f32; 3], yaw: f32, kind: &str) {
    let mut cart = crate::Compound::new();
    for (key, value) in CART_POS.into_iter().zip(offset) {
        crate::set_float(&mut cart, key, value);
    }
    crate::set_float(&mut cart, "Yaw", yaw);
    cart.insert("Kind".into(), Tag::String(kind.into()));
    entity.nbt.insert(CART.into(), Tag::Compound(cart));
}

pub(super) fn store_geometry(
    entity: &mut ModBlockEntity,
    id: &str,
    properties: &[(String, String)],
) {
    let mut geometry = crate::Compound::new();
    geometry.insert("Name".into(), Tag::String(id.into()));
    geometry.insert(
        "Properties".into(),
        Tag::Compound(
            properties
                .iter()
                .map(|(key, value)| (key.as_str().into(), Tag::String(value.as_str().into())))
                .collect(),
        ),
    );
    entity.nbt.insert(GEOMETRY.into(), Tag::Compound(geometry));
}

pub(super) fn store_pose(entity: &mut ModBlockEntity, translation: [f32; 3], rotation: [f32; 3]) {
    let mut pose = crate::Compound::new();
    for (key, value) in POSE_KEYS
        .into_iter()
        .zip(translation.into_iter().chain(rotation))
    {
        crate::set_float(&mut pose, key, value);
    }
    entity.nbt.insert(POSE.into(), Tag::Compound(pose));
}

pub fn resolve(host: &dyn Host, scene: &Scene) -> Resolved {
    let mut resolved = BTreeMap::new();
    let states: BTreeSet<_> = scene
        .steps
        .iter()
        .flat_map(|step| step.blocks)
        .map(|block| block.state)
        .chain([BASE, (PROXY, &[][..])])
        .collect();
    for spec @ (id, props) in states {
        if id == "minecraft:air" {
            continue;
        }
        if let Some(state) = host.default_state(&state_text(id, props.iter().copied())) {
            resolved.insert(spec, state);
        }
    }
    resolved
}

pub fn draw(
    host: &dyn Host,
    batch: &mut HudBatch,
    rect: [f32; 4],
    showing: Showing,
    frame: Frame<'_>,
    tick: f32,
    resolved: &Resolved,
) {
    let mut models = Vec::new();
    if let Some(&state) = resolved.get(&BASE) {
        for x in 0..5 {
            for z in 0..5 {
                models.push(([x, 0, z], state, None));
            }
        }
    }
    for (&pos, &(block, angle)) in &frame.blocks {
        let Some(&state) = resolved.get(&block.state) else {
            continue;
        };
        let id = block.state.0;
        let item = frame.step.item.as_ref().filter(|item| item.anchor == pos);
        let mut entity = if block.rpm.is_some() || item.is_some() {
            let mut entity = ModBlockEntity::default();
            entity.id = id.to_owned();
            crate::set_float(&mut entity.nbt, TICK, tick);
            if let Some(rpm) = block.rpm {
                crate::set_float(&mut entity.nbt, crate::SPEED, rpm);
                crate::set_float(&mut entity.nbt, ANGLE, angle);
            }
            if frame.step.press == Some(pos) {
                crate::set_float(&mut entity.nbt, PRESS_PROGRESS, frame.progress);
            }
            let [x, y, z] = pos;
            if id == "create:blaze_burner"
                && frame
                    .blocks
                    .get(&[x, y + 1, z])
                    .is_some_and(|(b, _)| b.state.0 == "create:basin")
            {
                entity.nbt.insert(BASIN_ABOVE.into(), Tag::Byte(1));
            }
            if let Some(item) = item {
                let offset = std::array::from_fn(|i| {
                    (item.to[i] - item.from[i]).mul_add(frame.progress, item.from[i])
                });
                store_item(&mut entity, item.id, offset);
            }
            Some(entity)
        } else {
            None
        };

        // Horizon submits a block's baked model before its block entity, even
        // for ENTITYBLOCK_ANIMATED. These Create renderers already draw the
        // whole block. Use a stand-in with an empty baked model for those positions
        // to avoid a second, static copy in the scene.
        let mut scene_state = state;
        let draws_whole_block = id == crate::belt::ID
            || crate::Block::of(id).is_some_and(|block| block != crate::Block::Press);
        if draws_whole_block
            && let (Some(entity), Some(proxy)) = (entity.as_mut(), resolved.get(&(PROXY, &[][..])))
        {
            scene_state = *proxy;
            mark_stand_in(entity);
            entity
                .nbt
                .insert(DRAW_STATE.into(), Tag::Int(state.0 as i32));
        }
        models.push((pos, scene_state, entity));
    }

    let blocks: Vec<_> = models
        .iter()
        .map(|(pos, state, entity)| NativeSceneBlock {
            pos: *pos,
            state: *state,
            entity: entity.as_ref(),
        })
        .collect();
    let width = rect[2] - rect[0];
    let height = rect[3] - rect[1];
    host.draw_scene(
        batch,
        rect,
        &blocks,
        NativeSceneView {
            center: [2.5, 1.95, 2.5],
            yaw: showing.yaw,
            pitch: showing.pitch,
            // Imported scenes draw a 5 x 5 base at 30 pixels a block: keep these the same size.
            scale: (width / 8.0).min(height / 6.2).min(30.0) * showing.zoom,
        },
    );
}

pub fn submit(host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
    let nbt = &event.entity.nbt;
    let stand_in = is_stand_in(nbt);
    let posed = stand_in && matches!(nbt.get(&POSE.into()), Some(Tag::Compound(_)));
    if posed && let Some(Tag::Compound(pose)) = nbt.get(&POSE.into()) {
        let [x, y, z, pitch, yaw, roll] =
            POSE_KEYS.map(|key| crate::float(pose, key).unwrap_or(0.0));
        let draw = &mut *event.draw;
        draw.scene_pose = Some(create_kinetics::rules::ponder_pose::Pose { shift: [x, y, z], pitch, yaw, roll });
        draw.push();
        draw.translate([x, y, z]);
        for (axis, angle) in [
            ([0.0, 0.0, 1.0], roll),
            ([0.0, 1.0, 0.0], yaw),
            ([1.0, 0.0, 0.0], pitch),
        ] {
            draw.rotate_about(axis, angle, [0.5; 3]);
        }
    }
    if stand_in
        && let Some(geometry) = nbt.get(&GEOMETRY.into())
        && let (Some(Tag::String(name)), Some(Tag::Compound(properties))) =
            (geometry.get("Name"), geometry.get("Properties"))
    {
        let pairs: Vec<_> = properties
            .iter()
            .filter_map(|(key, value)| match value {
                Tag::String(value) => Some((key.to_string_lossy(), value.to_string_lossy())),
                _ => None,
            })
            .collect();
        let properties: Vec<_> = pairs
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let name = name.to_string_lossy();
        host.draw_block(event.draw, name.as_str(), &properties);
        // One of our machines in a section that moves draws its own parts too (a Hose Pulley's shaft, coil and hose), as
        // it does where the scene leaves it in its place.
        if event.entity.id == name.as_str()
            && name.starts_with("create:")
            && let Some(state) = host.default_state(&state_text(&name, properties.iter().copied()))
        {
            let entity = without_stand_in(event.entity);
            crate::create().block_entity_submit(
                host,
                &mut BlockEntitySubmitEvent {
                    pos: event.pos,
                    block: name.as_str(),
                    state,
                    entity: &entity,
                    draw: &mut *event.draw,
                },
            );
        }
    }
    if stand_in
        && let Some(Tag::List(models)) = nbt.get(&MODELS.into())
    {
        let draw = &mut *event.draw;
        for model in models {
            if let Tag::Compound(values) = model
                && let Some(Tag::String(name)) = model.get("Name")
            {
                draw.push();
                draw.rotate_about(
                    [0.0, 1.0, 0.0],
                    -crate::float(values, "Y").unwrap_or(0.0),
                    [0.5; 3],
                );
                draw.rotate_about(
                    [1.0, 0.0, 0.0],
                    -crate::float(values, "X").unwrap_or(0.0),
                    [0.5; 3],
                );
                host.draw_model(draw, name.to_string_lossy().as_str(), 0xFF_FFFF);
                draw.pop();
            }
        }
    }
    if stand_in
        && let Some(Tag::Int(state)) = nbt.get(&DRAW_STATE.into())
    {
        crate::Core::draw_entity(
            host,
            event.draw,
            &event.entity.id,
            event.pos,
            BlockStateId(*state as u32),
            event.entity,
        );
    }
    if let Some(Tag::Compound(cart)) = nbt.get(&CART.into()) {
        draw_cart(host, &mut *event.draw, cart);
    }
    if let Some(Tag::String(item)) = nbt.get(&ITEM.into()) {
        let draw = &mut *event.draw;
        draw.push();
        draw.translate(ITEM_POS.map(|key| crate::float(nbt, key).unwrap_or_default()));
        draw.rotate_about([1.0, 0.0, 0.0], 90.0, [0.0; 3]);
        draw.scale([0.9; 3]);
        host.draw_item(
            draw,
            &ItemStack::new(item.to_string_lossy().as_str(), 1),
            DisplayContext::Ground,
            None,
            0,
        );
        draw.pop();
    }
    // `WorldSectionElementImpl`: the breaking texture of the stage (`DESTROY_TYPES`) over the block.
    if let Some(Tag::Int(stage)) = nbt.get(&CRACK.into())
        && (0..10).contains(stage)
    {
        let sprite = format!("minecraft:block/destroy_stage_{stage}");
        let face = || Some(CubeFace::new(&sprite));
        host.draw_cube(
            event.draw,
            [-0.01; 3],
            [16.01; 3],
            [face(), face(), face(), face(), face(), face()],
            0xFF_FFFF,
        );
    }
    if posed {
        event.draw.scene_pose = None;
        event.draw.pop();
    }
}

/// A scene's minecart (`store_cart`): `rules::ponder_entities::cart_boxes` turned to its yaw, at its place in the block.
fn draw_cart(host: &dyn Host, draw: &mut crate::compat::BlockEntityDraw, cart: &crate::Compound) {
    let [x, y, z] = CART_POS.map(|key| crate::float(cart, key).unwrap_or_default());
    let yaw = crate::float(cart, "Yaw").unwrap_or_default();
    let kind = match cart.get(&"Kind".into()) {
        Some(Tag::String(kind)) => kind.to_string_lossy(),
        _ => String::new(),
    };
    draw.push();
    // The boxes are laid out around (1, 0, 1) of a two-block frame, which a cube can't leave below 0.
    draw.translate([x - 1.0, y, z - 1.0]);
    draw.rotate_about([0.0, 1.0, 0.0], yaw, [1.0, 0.0, 1.0]);
    for part in create_kinetics::rules::ponder_entities::cart_boxes(&kind) {
        let face = || Some(CubeFace::new(part.sprite));
        host.draw_cube(draw, part.from, part.to, [face(), face(), face(), face(), face(), face()], part.tint);
    }
    draw.pop();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_in_is_a_block_the_game_asks_us_to_draw() {
        // Only blocks with a `CreateEntity` part reach `submit`.
        let name = PROXY.strip_prefix("create:").expect("one of our own blocks");
        assert!(crate::parts_gen::BLOCK_ENTITIES.contains(&name));
    }

    #[test]
    fn only_a_scene_marks_a_stand_in() {
        assert!(is_stand_in(&stand_in().nbt));
        assert!(!stand_in().id.is_empty());
        assert!(!is_stand_in(&ModBlockEntity::default().nbt));
        let (_, belt) = crate::belt::new_entity();
        assert!(!is_stand_in(&belt));
    }

    #[test]
    fn a_moved_machine_draws_itself_once_and_keeps_its_data() {
        let mut moved = stand_in();
        moved.id = "create:hose_pulley".to_owned();
        crate::set_float(&mut moved.nbt, crate::SPEED, 32.0);
        store_pose(&mut moved, [0.0, -1.0, 0.0], [0.0; 3]);
        store_geometry(&mut moved, "create:hose_pulley", &[]);
        moved.nbt.insert(CRACK.into(), Tag::Int(3));
        let own = without_stand_in(&moved);
        // Marked, it would come back to `submit`'s stand-in drawing without end.
        assert!(!is_stand_in(&own.nbt));
        assert!(own.nbt.get(&POSE.into()).is_none() && own.nbt.get(&CRACK.into()).is_none());
        assert_eq!(crate::float(&own.nbt, crate::SPEED), Some(32.0));
        assert_eq!(own.id, "create:hose_pulley");
    }

    #[test]
    fn a_state_is_written_as_setblock_reads_it() {
        assert_eq!(state_text("create:shaft", []), "create:shaft");
        assert_eq!(
            state_text("create:belt", [("facing", "east"), ("slope", "upward")]),
            "create:belt[facing=east,slope=upward]"
        );
    }

    #[test]
    fn a_property_the_block_lacks_does_not_lose_the_others() {
        let accepts = |text: &str| !text.contains("waterlogged") && !text.contains("axis=w");
        assert_eq!(
            accepted("create:shaft", [("waterlogged", "false"), ("axis", "x")], accepts),
            [("axis", "x")]
        );
        assert!(accepted("create:shaft", [("axis", "w")], accepts).is_empty());
    }
}
