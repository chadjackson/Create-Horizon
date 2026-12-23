//! Offroad's Wheel Mount (`offroad:wheel_mount`) and its four tires (`docs`: it "Mounts wheel-like items to allow for
//! ground travel"; each tire "Places the tire on the mount" when right-clicked on one).
//!
//! Off a ship it is a kinetic block like any other: its shaft comes in at its back (`assumed`: the tire takes the
//! front), it takes a stress impact of 16 (`config`), and it holds one tire. On a ship it is a wheel: the ship's
//! level tick reads it in the ship's plot (`airship/wheels.rs`) and pushes the ship with its suspension, its tyre's
//! grip, the rotation it turns at, and the redstone on its top (brakes) and sides (steering).
//!
//! The tire is kept as the original keeps it (`measured`: the block entity's `CurrentStack`, not a container), with
//! the Suspension Strength `ScrollValue` (10), its value panel on the mount's top (1 to 50, `rules::sim_panels`). A
//! tire goes on with a click on the mount's front face; a click on any other face says "Must be placed on the front of
//! a Wheel Mount!" (`docs`). An empty-handed click on the front takes the tire off, into the player's hands (`assumed`:
//! the mod's texts say only how one goes on), in the world and on a ship; breaking the mount drops it (`assumed`).
//! The tire is drawn as a placeholder at its radius, a ring of tread round a hub (concrete models scaled to each
//! piece), turning with the mount ([`draw_tire`]; on a ship, `airship/draw.rs` draws it from what the server tells of
//! the plot).

use create_kinetics::rules::airship_draw as draw_rules;
use create_kinetics::rules::offroad as rules;
use create_kinetics::{Dir, Kind, Node};

use create_kinetics::rules::fluid_valve::horizontal_direction;
use crate::compat::{
    BlockEntityDraw, BlockEntityEvent, BlockEntitySubmitEvent, BlockEntityTickEvent, BlockEntityTicksEvent,
    BlockEntityUpdateTagEvent, BlockStateId, Compound, Flow, Hooks, Host, LevelHost, LootDropsEvent, ModBlockEntity,
    NativeServerPlayer, RightClickBlockEvent, StandaloneModelsEvent, StateForPlacementEvent, Tag, Text,
};
use crate::{kinetic, util};

pub const ID: &str = rules::WHEEL_MOUNT;
/// The tire on the mount, as an item stack (an empty compound for none).
pub const CURRENT_STACK: &str = "CurrentStack";
/// Suspension Strength.
pub const SCROLL_VALUE: &str = "ScrollValue";

struct WheelMount;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(WheelMount)
}

fn new_entity() -> Compound {
    let mut nbt = kinetic::new_entity();
    nbt.insert(CURRENT_STACK.into(), Tag::Compound(Compound::new()));
    nbt.insert(SCROLL_VALUE.into(), Tag::Int(rules::DEFAULT_SUSPENSION));
    nbt
}

/// The tire on a mount's block entity, if any.
pub fn tire_of(nbt: &Compound) -> Option<String> {
    let stack = util::stack_of(util::get(nbt, CURRENT_STACK)?)?;
    rules::is_tire(&stack.item).then(|| stack.item.to_string())
}

/// A mount's Suspension Strength.
pub fn suspension_of(nbt: &Compound) -> i32 {
    use create_kinetics::rules::sim_panels as panels;
    let set = match util::get(nbt, SCROLL_VALUE) {
        Some(Tag::Int(v)) => Some(*v),
        _ => None,
    };
    panels::setting(set, panels::SUSPENSION_MIN, panels::SUSPENSION_MAX, rules::DEFAULT_SUSPENSION)
}

/// The mount's facing at `pos`, one of the four horizontal ones.
pub fn facing_at(host: &dyn Host, pos: [i32; 3]) -> Dir {
    rules::mount_facing(host.block_property(pos, "facing").as_deref())
}

/// Where a mount's cell is drawn, for the parts that turn by themselves: the game turns a spinning part about an axis
/// and a pivot given from the drawing block's corner whatever the pose (`BlockEntityDrawContext::spin`), so a mount
/// drawn by a ship's anchor has to say where its cell is in the anchor's frame.
#[derive(Clone, Copy, Debug)]
pub struct CellFrame {
    /// The ship's origin from the drawing block's corner, and its turn.
    pub origin: [f32; 3],
    pub rotation: glam::Quat,
    /// The mount's cell in the ship.
    pub local: [f32; 3],
}

impl CellFrame {
    /// A block drawing itself in the world.
    pub const OWN: CellFrame = CellFrame { origin: [0.0; 3], rotation: glam::Quat::IDENTITY, local: [0.0; 3] };

    /// An axis and a point given in the cell's own frame (the point from its corner), in the drawing block's frame:
    /// what `spin` takes.
    pub fn turning(&self, axis: [f32; 3], at: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        (self.dir(axis), self.point(at))
    }

    fn point(&self, p: [f32; 3]) -> [f32; 3] {
        let at = self.rotation * glam::Vec3::from_array([0, 1, 2].map(|i| self.local[i] + p[i]));
        [0, 1, 2].map(|i| self.origin[i] + at[i])
    }

    fn dir(&self, d: [f32; 3]) -> [f32; 3] {
        (self.rotation * glam::Vec3::from_array(d)).to_array()
    }
}

/// The placeholder tire of `radius` blocks on a mount facing `facing`, drawn from the mount's cell (the pose at its
/// corner; `frame` says where that cell is for the turning, [`CellFrame::OWN`] in the world): a ring of dark tread
/// pieces at the radius, one of them lighter so the turning shows, and a hub, all about the middle of the cell in
/// front, turning about the mount's axis at `rpm` and swung about the vertical by its steering (`steer`, `-1..=1`; 0
/// off a ship). Each piece is a concrete block's model scaled to its box: models turn with `spin` as the shafts do.
pub fn draw_tire(host: &dyn Host, draw: &mut BlockEntityDraw, facing: Dir, radius: f64, rpm: f32, steer: f32, frame: CellFrame) {
    const TREAD: &str = "minecraft:black_concrete";
    const MARK: &str = "minecraft:light_gray_concrete";
    const HUB: &str = "minecraft:gray_concrete";
    let n = facing.normal().map(|v| v as f32);
    let turn = if steer != 0.0 { draw_rules::steer_turn(f64::from(steer)) } else { 0.0 };
    draw.push();
    draw.translate(n);
    if turn != 0.0 {
        draw.rotate_about([0.0, 1.0, 0.0], turn, [0.5; 3]);
    }
    // The axle, turned by the steering, and the tire's middle, in the drawing block's frame.
    let axle = glam::Quat::from_rotation_y(turn.to_radians()) * glam::Vec3::from_array(facing.axis().unit());
    let middle = frame.point([0.5 + n[0], 0.5 + n[1], 0.5 + n[2]]);
    draw.spin(frame.dir(axle.to_array()), middle, draw_rules::degrees_per_tick(rpm), 0.0);
    draw.rotate_about([0.0, 1.0, 0.0], draw_rules::axle_turn(facing), [0.5; 3]);
    let tread_top = 8.0 + (radius.clamp(0.25, 4.0) * 16.0) as f32;
    for piece in &draw_rules::tire_pieces(radius) {
        let block = if piece.marked {
            MARK
        } else if piece.to[1] == tread_top {
            TREAD
        } else {
            HUB
        };
        draw.push();
        if piece.angle != 0.0 {
            draw.rotate_about([1.0, 0.0, 0.0], piece.angle, [0.5; 3]);
        }
        draw.translate(piece.from.map(|v| v / 16.0));
        draw.scale([0, 1, 2].map(|i| (piece.to[i] - piece.from[i]) / 16.0));
        host.draw_block(draw, block, &[]);
        draw.pop();
    }
    draw.pop();
    draw.still();
}

fn say(host: &mut dyn Host, who: u128, key: &str, english: &str) {
    host.action_bar(who, Text::translate_with_fallback(key, english, vec![]));
}

/// An empty-handed click on the mount at `pos`: from its front, its tire comes off into the player's hands. A creative
/// player who carries one like it gets no other, as putting one on costs them none.
fn take_tire(host: &mut dyn Host, player: &NativeServerPlayer, pos: [i32; 3], front: bool) -> Flow {
    let stack = host.mod_block_entity(pos).and_then(|e| util::get(&e.nbt, CURRENT_STACK).and_then(util::stack_of));
    let Some(stack) = stack.filter(|s| front && rules::is_tire(&s.item)) else { return Flow::Continue };
    if util::held_click(&*host, player.uuid, pos) {
        return Flow::Cancel;
    }
    host.change_mod_block_entity(pos, &mut |e: &mut ModBlockEntity| {
        e.nbt.insert(CURRENT_STACK.into(), Tag::Compound(Compound::new()));
    });
    host.block_entity_sync(pos);
    let carried = player.game_mode == util::CREATIVE && host.carried_items().iter().any(|(item, n)| **item == *stack.item && *n > 0);
    if !carried && let Some(left) = host.give_stack(player.uuid, stack) {
        util::spawn_item(host, util::centre(pos), &left, [0.0; 3], 10);
    }
    Flow::Cancel
}

impl Hooks for WheelMount {
    /// The mod's tire models, drawn when the player's art pack has them (`rules::offroad::tire_model`).
    fn standalone_models(&self, event: &mut StandaloneModelsEvent<'_>) {
        event.models.extend(rules::TIRES.iter().filter_map(|t| rules::tire_model(t)));
    }

    /// Facing out of the side it is put against, else the way the player looks (`rules::offroad::placement_facing`).
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
        let context = event.context;
        if context.item != ID {
            return None;
        }
        let facing = rules::placement_facing(util::dir(context.face), horizontal_direction(context.yaw));
        level.state_with_property(event.state, "facing", facing.name()).map(Some)
    }

    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        (event.block == ID).then(|| (ID.to_owned(), new_entity()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == ID {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id != ID {
            return;
        }
        let facing = facing_at(&*host, event.pos);
        let node = Node { impact: create_kinetics::rules::airship_config::current().wheel_mount_impact as f32, ..Node::passive(Kind::shafts(&[facing.opposite()])) };
        let Some((_, changed)) = kinetic::tick(host, event.pos, event.entity, node) else { return };
        if changed {
            host.block_entity_sync(event.pos);
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        if event.entity.id != ID {
            return None;
        }
        let mut tag = kinetic::update_tag(event.entity);
        let stack = util::get(&event.entity.nbt, CURRENT_STACK).cloned().unwrap_or(Tag::Compound(Compound::new()));
        tag.insert(CURRENT_STACK.into(), stack);
        Some(tag)
    }

    /// The shaft out of its back, and its tire in front turning with the mount: the mod's model when the player's art pack
    /// has it, else the placeholder ([`draw_tire`]).
    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        if event.block != ID {
            return;
        }
        let facing = rules::mount_facing(host.block_state_property(event.state, "facing").as_deref());
        let rpm = kinetic::speed(event.entity);
        let pos = event.pos;
        let draw = &mut *event.draw;
        kinetic::draw_shaft_half(host, draw, facing.opposite(), rpm, pos);
        let Some(tire) = tire_of(&event.entity.nbt) else { return };
        // The mod's own tire, from the player's art pack, its axle (y in the model) turned onto the mount's axis.
        if let Some(model) = rules::tire_model(&tire) {
            let n = facing.normal().map(|v| v as f32);
            let axis = facing.axis();
            draw.push();
            draw.translate(n);
            draw.spin(axis.unit(), [0.5; 3], rpm * 0.3, 0.0);
            draw.push();
            match axis {
                create_kinetics::Axis::X => draw.rotate_about([0.0, 0.0, 1.0], 90.0, [0.5; 3]),
                create_kinetics::Axis::Z => draw.rotate_about([1.0, 0.0, 0.0], 90.0, [0.5; 3]),
                create_kinetics::Axis::Y => {}
            }
            let drawn = host.draw_model(draw, &model, 0xFF_FFFF);
            draw.pop();
            draw.pop();
            draw.still();
            if drawn {
                return;
            }
        }
        let Some(radius) = draw_rules::tire_radius(&tire) else { return };
        draw_tire(host, draw, facing, radius, rpm, 0.0, CellFrame::OWN);
    }

    /// A tire goes onto the front of an empty mount (`docs`), from the hand; an empty hand takes it off again (`assumed`).
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        if host.window() || host.block(pos) != ID {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        let facing = facing_at(&*host, pos);
        let Some(held) = host.held_stack(player.uuid).filter(|s| s.count > 0) else {
            return take_tire(host, &player, pos, event.face == facing.normal());
        };
        if !rules::is_tire(&held.item) {
            return Flow::Continue;
        }
        // A held button that has just put the last tire on (its hand empty now) doesn't take it off again.
        if util::held_click(&*host, player.uuid, pos) {
            return Flow::Cancel;
        }
        if event.face != facing.normal() {
            say(host, player.uuid, "item.offroad.tire.placement_error", "Must be placed on the front of a Wheel Mount!");
            return Flow::Cancel;
        }
        let empty = host.mod_block_entity(pos).is_some_and(|e| tire_of(&e.nbt).is_none());
        if !empty {
            return Flow::Cancel;
        }
        let mut one = held.clone();
        one.count = 1;
        let tag = util::stack_tag(&one);
        host.change_mod_block_entity(pos, &mut |e: &mut ModBlockEntity| {
            e.nbt.insert(CURRENT_STACK.into(), tag.clone());
        });
        if player.game_mode != util::CREATIVE {
            host.take_items(&held.item, 1);
        }
        host.block_entity_sync(pos);
        Flow::Cancel
    }

    /// A broken mount drops its tire with itself (`assumed`).
    fn loot_drops(&self, host: &mut dyn Host, event: &mut LootDropsEvent<'_>) {
        let Some((pos, _)) = event.context.block else { return };
        if host.block(pos) != ID {
            return;
        }
        let Some(entity) = host.mod_block_entity(pos) else { return };
        if let Some(stack) = util::get(&entity.nbt, CURRENT_STACK).and_then(util::stack_of)
            && rules::is_tire(&stack.item)
        {
            event.drops.push(stack);
        }
    }
}
