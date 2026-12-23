//! Simulated's Directional Gearshift and Analog Transmission in the game (`simulated:directional_gearshift`,
//! `simulated:analog_transmission`). The rules (and what is `assumed`) are `create_kinetics::rules::sim_gearshift`;
//! they reuse the Gearshift's and Clutch's network kinds (`machines/gearshift.rs`) and the Encased Cogwheel's look
//! (`machines/encased.rs`).
//!
//! - Directional Gearshift: a casing facing out (`facing`) with a shaft across it (`axis_along_first`). Unpowered it
//!   relays nothing (a powered clutch); with its left side powered it relays (a shaft); with its right side powered
//!   it reverses (a powered gearshift); with both it relays nothing. `left_powered` and `right_powered` follow.
//! - Analog Transmission: a shaft through an encased cogwheel; its signal strength gears the cogwheel down against
//!   the shaft by sixteenths, and a full signal, or a network through it that would turn too fast, lets them go.
//!
//! Known differences, for the README (`adapted`):
//! - A transmission's cogwheel that has let go stands still and meshes with nothing, where the original's turns on
//!   with whatever drives it; its shaft turns on.
//! - The redstone signal is read from the block entity's tick, asked of the world only after a neighbour update
//!   (`signals.rs`) or on a heartbeat, as for Create's gearshift.

use create_kinetics::rules::fluid_valve as placing;
use create_kinetics::rules::gearshift::{Split, clutch_input, ends, half_speed};
use create_kinetics::rules::sim_gearshift::{
    Relay, cog_speed, gearshift_kind, relay, shaft_axis, sides, transmission_kind,
};
use create_kinetics::{Axis, Dir, Node, Pos, looking};
use crate::compat::{
    BlockEntityEvent, BlockEntitySubmitEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockEntityUpdateTagEvent,
    BlockStateId, Compound, Flow, Hooks, Host, LevelHost, PlaceBlockEvent, StateForPlacementEvent, Tag, UseItemOnEvent,
};

use super::diodes_signal as signal;
use super::{encased, gearshift};
use crate::{int, kinetic, util};

pub const DIRECTIONAL_GEARSHIFT: &str = "simulated:directional_gearshift";
pub const ANALOG_TRANSMISSION: &str = "simulated:analog_transmission";

/// The end a cut gearshift takes its rotation from, for the drawing (as the Clutch's).
const INPUT: &str = "InputFace";
/// The transmission's signal strength, for the drawing.
const SIGNAL: &str = "Signal";
/// The transmission let go for speed ("Too Fast").
const TOO_FAST: &str = "TooFast";

const CENTRE: [f32; 3] = [0.5; 3];
const SHAFTLESS_COGWHEEL: &str = "create:block/cogwheel_shaftless";

struct SimGearshift;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(SimGearshift)
}

fn mine(id: &str) -> bool {
    id == DIRECTIONAL_GEARSHIFT || id == ANALOG_TRANSMISSION
}

fn bool_name(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn set(host: &mut dyn Host, pos: Pos, key: &str, value: bool) {
    if (host.block_property(pos, key).as_deref() == Some("true")) != value {
        host.set_block_property(pos, key, bool_name(value));
    }
}

/// `(facing, axis_along_first)` of the gearshift at `pos`.
fn gearshift_state(host: &dyn Host, pos: Pos) -> Option<(Dir, bool)> {
    let facing = util::facing(host, pos, "facing")?;
    Some((facing, host.block_property(pos, "axis_along_first").as_deref() == Some("true")))
}

fn input_of(nbt: &Compound) -> Option<Dir> {
    match util::get(nbt, INPUT) {
        Some(Tag::String(name)) => Dir::from_name(&name.to_string_lossy()),
        _ => None,
    }
}

fn tick_gearshift(host: &mut dyn Host, pos: Pos, entity: &mut crate::compat::ModBlockEntity) {
    let Some((facing, along_first)) = gearshift_state(host, pos) else { return };
    let axis = shaft_axis(facing, along_first);
    let (left, right) = sides(facing, along_first);
    let any = crate::signals::read(host, &mut entity.nbt, pos) > 0;
    let left_powered = any && signal::read_sides(host, pos, &[left]) > 0;
    let right_powered = any && signal::read_sides(host, pos, &[right]) > 0;
    set(host, pos, "left_powered", left_powered);
    set(host, pos, "right_powered", right_powered);
    let relay = relay(left_powered, right_powered);
    let Some((speed, mut changed)) = kinetic::tick(host, pos, entity, Node::passive(gearshift_kind(axis, relay))) else {
        return;
    };
    // The end a cut gearshift turns with, as a clutch's.
    let before = input_of(&entity.nbt);
    let input = if relay == Relay::Cut {
        clutch_input(axis, speed, before, |side| gearshift::neighbour_speed(host, pos, side))
    } else {
        None
    };
    if input != before {
        entity.nbt.insert(INPUT.into(), Tag::String(input.map_or("", Dir::name).into()));
        changed = true;
    }
    if changed {
        host.block_entity_sync(pos);
    }
}

fn tick_transmission(host: &mut dyn Host, pos: Pos, entity: &mut crate::compat::ModBlockEntity) {
    let Some(axis) = host.block_property(pos, "axis").as_deref().and_then(Axis::from_name) else { return };
    let strength = crate::signals::read(host, &mut entity.nbt, pos).clamp(0, 15);
    set(host, pos, "powered", strength > 0);
    let Some((_, mut changed)) = kinetic::tick(host, pos, entity, Node::passive(transmission_kind(axis, strength))) else {
        return;
    };
    let too_fast = kinetic::networks().slipped_at(host.dimension(), pos);
    if int(&entity.nbt, SIGNAL) != strength || !util::has(&entity.nbt, SIGNAL) {
        entity.nbt.insert(SIGNAL.into(), Tag::Int(strength));
        changed = true;
    }
    if util::boolean(&entity.nbt, TOO_FAST) != too_fast {
        entity.nbt.insert(TOO_FAST.into(), Tag::Byte(i8::from(too_fast)));
        changed = true;
    }
    if changed {
        host.block_entity_sync(pos);
    }
}

impl Hooks for SimGearshift {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        mine(event.block).then(|| (event.block.to_owned(), kinetic::new_entity()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if mine(event.block) {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        match event.entity.id.as_str() {
            DIRECTIONAL_GEARSHIFT => tick_gearshift(host, event.pos, event.entity),
            ANALOG_TRANSMISSION => tick_transmission(host, event.pos, event.entity),
            _ => {}
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        if !mine(&event.entity.id) {
            return None;
        }
        let mut tag = kinetic::update_tag(event.entity);
        tag.insert(INPUT.into(), Tag::String(input_of(&event.entity.nbt).map_or("", Dir::name).into()));
        tag.insert(SIGNAL.into(), Tag::Int(int(&event.entity.nbt, SIGNAL)));
        tag.insert(TOO_FAST.into(), Tag::Byte(i8::from(util::boolean(&event.entity.nbt, TOO_FAST))));
        Some(tag)
    }

    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        if !mine(event.block) {
            return;
        }
        let rpm = kinetic::speed(event.entity);
        let pos = event.pos;
        let draw = &mut *event.draw;
        if event.block == DIRECTIONAL_GEARSHIFT {
            let Some(facing) = host.block_state_property(event.state, "facing").and_then(Dir::from_name) else { return };
            let along_first = host.block_state_property(event.state, "axis_along_first") == Some("true");
            let on = |key| host.block_state_property(event.state, key) == Some("true");
            let axis = shaft_axis(facing, along_first);
            let input = input_of(&event.entity.nbt);
            for face in ends(axis) {
                let speed = match relay(on("left_powered"), on("right_powered")) {
                    Relay::Straight => rpm,
                    Relay::Reverse => half_speed(Split::Gearshift, true, rpm, face, None),
                    Relay::Cut => half_speed(Split::Clutch, true, rpm, face, input),
                };
                encased::draw_half(host, draw, face, speed, encased::shaft_phase(axis, pos));
            }
        } else {
            let Some(axis) = host.block_state_property(event.state, "axis").and_then(Axis::from_name) else { return };
            // The cogwheel at its share of the shaft (`EncasedCogRenderer`'s drawing), then the shaft's two halves.
            let cog = cog_speed(rpm, int(&event.entity.nbt, SIGNAL), util::boolean(&event.entity.nbt, TOO_FAST));
            draw.spin(axis.unit(), CENTRE, cog * 0.3, encased::shaft_phase(axis, pos));
            draw.push();
            match axis {
                Axis::X => draw.rotate_about(Axis::Z.unit(), -90.0, CENTRE),
                Axis::Z => draw.rotate_about(Axis::X.unit(), 90.0, CENTRE),
                Axis::Y => {}
            }
            host.draw_model(draw, SHAFTLESS_COGWHEEL, 0xFF_FFFF);
            draw.pop();
            draw.still();
            for face in ends(axis) {
                encased::draw_half(host, draw, face, rpm, encased::shaft_phase(axis, pos));
            }
        }
        draw.keep();
    }

    /// The gearshift is placed as Create's valve-like blocks are (its front towards the player, the shaft across);
    /// the transmission as an encased cogwheel (its axis where the player looks, then lined up with a shaft beside).
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
        let context = event.context;
        match context.item.as_str() {
            DIRECTIONAL_GEARSHIFT => {
                let look = looking(context.yaw, context.pitch);
                let horizontal = placing::horizontal_direction(context.yaw);
                let (facing, along_first) = placing::placement(look, horizontal, context.sneaking);
                let state = level.state_with_property(event.state, "facing", facing.name())?;
                level.state_with_property(state, "axis_along_first", bool_name(along_first)).map(Some)
            }
            ANALOG_TRANSMISSION => encased::placement_state(level, event, &[ANALOG_TRANSMISSION]),
            _ => None,
        }
    }

    fn place_block(&self, host: &mut dyn Host, event: &mut PlaceBlockEvent<'_>) {
        encased::align_axis(host, event, &[ANALOG_TRANSMISSION]);
    }

    /// The Wrench turns either about the face clicked; sneaking picks it up.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if &*event.stack.item != util::WRENCH {
            return Flow::Continue;
        }
        let pos = event.pos;
        let block = host.block(pos);
        if !mine(&block) {
            return Flow::Continue;
        }
        let Some(clicked) = Dir::from_normal(event.face) else { return Flow::Continue };
        util::wrench(host, pos, |host| {
            if block == ANALOG_TRANSMISSION {
                encased::rotate_block(host, pos, clicked);
                return;
            }
            let Some((facing, along_first)) = gearshift_state(&*host, pos) else { return };
            let (next_facing, next_along) = placing::wrench(facing, along_first, clicked);
            if next_facing != facing {
                host.set_block_property(pos, "facing", next_facing.name());
            }
            if next_along != along_first {
                host.set_block_property(pos, "axis_along_first", bool_name(next_along));
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_input_end_is_read_back() {
        let mut nbt = Compound::new();
        assert_eq!(input_of(&nbt), None);
        nbt.insert(INPUT.into(), Tag::String("west".into()));
        assert_eq!(input_of(&nbt), Some(Dir::West));
        assert!(mine(DIRECTIONAL_GEARSHIFT) && mine(ANALOG_TRANSMISSION) && !mine("create:gearshift"));
    }
}
