//! Offroad's Wheel Mount (`offroad:wheel_mount`) and its four tires (`docs`: it "Mounts wheel-like items to allow for
//! ground travel"; each tire "Places the tire on the mount" when right-clicked on one).
//!
//! Off a ship it is a kinetic block like any other: its shaft comes in at its back (`assumed`: the tire takes the
//! front), it takes a stress impact of 16 (`config`), and it holds one tire. On a ship it is a wheel: the ship's
//! level tick reads it in the ship's plot (`airship/wheels.rs`) and pushes the ship with its suspension, its tyre's
//! grip, the rotation it turns at, and the redstone on its top (brakes) and sides (steering).
//!
//! The tire is kept as the original keeps it (`measured`: the block entity's `CurrentStack`, not a container), with
//! the Suspension Strength `ScrollValue` (10). A tire goes on with a click on the mount's front face; a click on any
//! other face says "Must be placed on the front of a Wheel Mount!" (`docs`). Breaking the mount drops its tire
//! (`assumed`). The tire is drawn as a placeholder: a dark disc that turns with the mount.

use create_kinetics::rules::offroad as rules;
use create_kinetics::{Dir, Kind, Node};

use create_kinetics::rules::fluid_valve::horizontal_direction;
use crate::compat::{
    BlockEntityEvent, BlockEntitySubmitEvent, BlockEntityTickEvent, BlockEntityTicksEvent,
    BlockEntityUpdateTagEvent, BlockStateId, Compound, Flow, Hooks, Host, LevelHost, LootDropsEvent, ModBlockEntity,
    RightClickBlockEvent, StandaloneModelsEvent, StateForPlacementEvent, Tag, Text,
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
    match util::get(nbt, SCROLL_VALUE) {
        Some(Tag::Int(v)) => *v,
        _ => rules::DEFAULT_SUSPENSION,
    }
}

/// The mount's facing at `pos`, one of the four horizontal ones.
pub fn facing_at(host: &dyn Host, pos: [i32; 3]) -> Dir {
    rules::mount_facing(host.block_property(pos, "facing").as_deref())
}

fn say(host: &mut dyn Host, who: u128, key: &str, english: &str) {
    host.action_bar(who, Text::translate_with_fallback(key, english, vec![]));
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
    /// has it, else a placeholder dark disc.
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
        let radius = match tire.as_str() {
            rules::SMALL_TIRE => 0.75,
            rules::LARGE_TIRE => 1.25,
            rules::MONSTROUS_TIRE => 2.0,
            _ => 1.0,
        };
        let n = facing.normal().map(|v| v as f32);
        let axis = facing.axis();
        draw.push();
        draw.translate(n);
        draw.spin(axis.unit(), [0.5; 3], rpm * 0.3, 0.0);
        // The mod's own tire, from the player's art pack, its axle (y in the model) turned onto the mount's axis.
        if let Some(model) = rules::tire_model(&tire) {
            draw.push();
            match axis {
                create_kinetics::Axis::X => draw.rotate_about([0.0, 0.0, 1.0], 90.0, [0.5; 3]),
                create_kinetics::Axis::Z => draw.rotate_about([1.0, 0.0, 0.0], 90.0, [0.5; 3]),
                create_kinetics::Axis::Y => {}
            }
            let drawn = host.draw_model(draw, &model, 0xFF_FFFF);
            draw.pop();
            if drawn {
                draw.pop();
                draw.still();
                return;
            }
        }
        // A disc `2·radius` across and 3/4 of a block wide, about the front cell's centre.
        let across = 2.0 * radius as f32;
        let scale = [0, 1, 2].map(|i| if n[i] != 0.0 { 0.75 } else { across });
        draw.translate([0.5; 3]);
        draw.scale(scale);
        draw.translate([-0.5; 3]);
        host.draw_block(draw, "minecraft:black_concrete", &[]);
        draw.pop();
        draw.still();
    }

    /// A tire goes onto the front of an empty mount (`docs`), from the hand.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        if host.window() || host.block(pos) != ID {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        let Some(held) = host.held_stack(player.uuid) else { return Flow::Continue };
        if !rules::is_tire(&held.item) {
            return Flow::Continue;
        }
        if !util::first_click(&*host, player.uuid, pos) {
            return Flow::Cancel;
        }
        let facing = facing_at(&*host, pos);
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
