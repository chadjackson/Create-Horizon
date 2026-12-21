//! Simulated's Torsion Spring (`simulated:torsion_spring`): a kinetic block that relays rotation from its back to its
//! front within an angle either way, lets go of its output at the limit, springs back to the start when its input
//! stops (unless powered), and is read by comparators. The rules are `create_kinetics::rules::torsion_spring`.
//!
//! Each tick it is one of four nodes of the kinetic network ([`rules::Mode`]): a shaft through it (relaying, stress
//! impact 16, `config`), a disengaged clutch along its axis (at the limit), a generator on its front face only
//! (springing back, capacity 8, `config`), or a passive shaft end on its front (held by redstone). Its angle is kept
//! in its block entity (`SpringAngle`). Its limit is its value panel on the sides round its axis ("Max Angle",
//! `ScrollValue`, 1 to 360 degrees, 90 to start: `rules::sim_panels`). `assumed`: it springs back at up to 32 RPM, and
//! the input's speed is read from the kinetic block right behind it.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::torsion_spring::{self as rules, Mode};
use create_kinetics::{Kind, Node};

use super::diodes_signal as signal;
use crate::compat::{
    AnalogOutputEvent, BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockEntityUpdateTagEvent,
    BlockStateId, Compound, HasAnalogOutputEvent, Hooks, Host, LevelHost,
};
use crate::{kinetic, util};

pub const ID: &str = rules::ID;
/// The angle from the start, degrees.
const ANGLE: &str = "SpringAngle";
/// The output's turning sign for the input's (+1 or -1), learnt while it relays.
const SIGN: &str = "SpringSign";

struct TorsionSprings;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(TorsionSprings)
}

/// What comparators read, by level and place (an analog output hook can't read a block entity), as the Steering
/// Wheel's (`fluid_valve_handle.rs`).
static SIGNALS: LazyLock<Mutex<HashMap<(u8, [i32; 3]), i32>>> = LazyLock::new(Default::default);
/// The block's default state, to know its states by in the signal hooks (which see a state and nothing else).
static DEFAULT: Mutex<Option<BlockStateId>> = Mutex::new(None);

/// A state with every property set the same way: two states of one block give the same one.
fn normalised(level: &dyn LevelHost, state: BlockStateId) -> Option<BlockStateId> {
    let s = level.state_with_property(state, "facing", "north")?;
    level.state_with_property(s, "powered", "false")
}

/// Whether `state` is a Torsion Spring's (its properties are only `facing` and `powered`, as an observer's, so it is
/// told by its block's default state).
fn is_spring(level: &dyn LevelHost, state: BlockStateId) -> bool {
    let Some(default) = *DEFAULT.lock().unwrap_or_else(PoisonError::into_inner) else { return false };
    let mine = normalised(level, state);
    mine.is_some() && mine == normalised(level, default)
}

fn new_entity() -> Compound {
    let mut nbt = kinetic::new_entity();
    util::set_float(&mut nbt, ANGLE, 0.0);
    util::set_float(&mut nbt, SIGN, 1.0);
    nbt
}

/// The spring's limit, degrees either way: its value panel's setting.
fn limit_of(nbt: &Compound) -> f32 {
    use create_kinetics::rules::sim_panels as panels;
    let set = util::has(nbt, panels::SCROLL).then(|| crate::int(nbt, panels::SCROLL));
    panels::setting(set, panels::TORSION_MIN, panels::TORSION_MAX, panels::TORSION_DEFAULT) as f32
}

fn tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    let Some(facing) = util::facing(&*host, pos, "facing") else { return };
    let back = facing.opposite();
    let angle = util::float(&event.entity.nbt, ANGLE).unwrap_or(0.0);
    let sign = util::float(&event.entity.nbt, SIGN).unwrap_or(1.0);
    let limit = limit_of(&event.entity.nbt);
    let server = !host.window();
    let dimension = host.dimension().to_owned();
    let powered = server && host.neighbor_signal(&dimension, pos) > 0;
    if server && (host.block_property(pos, "powered").as_deref() == Some("true")) != powered {
        host.set_block_property(pos, "powered", if powered { "true" } else { "false" });
    }
    // The input: the kinetic block right behind it.
    let behind = util::add(pos, back.normal());
    let input = host.mod_block_entity(behind).map_or(0.0, |e| kinetic::speed(&e));
    let mode = rules::mode(angle, input, sign, powered, limit);
    let node = match mode {
        Mode::Pass => Node { impact: create_kinetics::rules::airship_config::current().torsion_spring_impact as f32, ..Node::passive(Kind::shafts(&[back, facing])) },
        Mode::Limit => Node::passive(Kind::clutch(facing.axis())),
        Mode::Return(rpm) => {
            Node { generated: rpm, capacity: create_kinetics::rules::airship_config::current().torsion_spring_capacity as f32, ..Node::passive(Kind::shafts(&[facing])) }
        }
        Mode::Hold => Node::passive(Kind::shafts(&[facing])),
    };
    let Some((own, changed)) = kinetic::tick(host, pos, event.entity, node) else { return };
    if changed {
        host.block_entity_sync(pos);
    }
    if !server {
        return;
    }
    let next = rules::advance(angle, mode, own, limit);
    if next != angle {
        util::set_float(&mut event.entity.nbt, ANGLE, next);
    }
    if mode == Mode::Pass {
        let learnt = rules::learnt_sign(sign, own, input);
        if learnt != sign {
            util::set_float(&mut event.entity.nbt, SIGN, learnt);
        }
    }
    {
        let mut default = DEFAULT.lock().unwrap_or_else(PoisonError::into_inner);
        if default.is_none() {
            *default = host.default_state(ID);
        }
    }
    // The table first, then the neighbours: a comparator asks `analog_output`, which reads it.
    let level = signal::host_level(&*host);
    let reading = rules::comparator(next, limit);
    let old = SIGNALS.lock().unwrap_or_else(PoisonError::into_inner).insert((level, pos), reading);
    if old != Some(reading) {
        host.update_signal_neighbors(&dimension, pos);
    }
}

impl Hooks for TorsionSprings {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        (event.block == ID).then(|| (ID.to_owned(), new_entity()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == ID {
            event.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id == ID {
            tick(host, event);
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        if event.entity.id != ID {
            return None;
        }
        let mut tag = kinetic::update_tag(event.entity);
        util::set_float(&mut tag, ANGLE, util::float(&event.entity.nbt, ANGLE).unwrap_or(0.0));
        Some(tag)
    }

    /// `docs`: "Redstone Comparators can be used to read the current angle of the spring".
    fn has_analog_output(&self, level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        if is_spring(level, event.state) {
            event.output = true;
        }
    }

    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        if !is_spring(level, event.state) {
            return;
        }
        let at = [event.pos.x, event.pos.y, event.pos.z];
        let level_index = signal::level_index(event.dimension);
        if let Some(reading) = SIGNALS.lock().unwrap_or_else(PoisonError::into_inner).get(&(level_index, at)).copied() {
            event.output = reading;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_spring_starts_at_its_start_turning_with_its_input() {
        let nbt = new_entity();
        assert_eq!(util::float(&nbt, ANGLE), Some(0.0));
        assert_eq!(util::float(&nbt, SIGN), Some(1.0));
        assert_eq!(ID, "simulated:torsion_spring");
        assert_eq!(limit_of(&nbt), rules::DEFAULT_LIMIT);
        let mut set = nbt.clone();
        set.insert("ScrollValue".into(), crate::compat::Tag::Int(30));
        assert_eq!(limit_of(&set), 30.0);
    }
}
