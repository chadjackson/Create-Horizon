//! Aeronautics' Mounted Potato Cannon (`aeronautics:mounted_potato_cannon`): "a block version of the Potato Cannon"
//! (`docs`, its ponder). It takes the same ammunition, into one slot that hoppers and funnels fill too ("can be loaded
//! by automated means"); rotation charges it ("Use rotational force to charge up the Cannon"); a redstone signal fires
//! it once charged, and a held signal keeps it firing ("The Cannon can be continuously powered for automatic fire").
//! The shot is the hand-held cannon's (`potato_cannon::fire`), out of the barrel along its `facing`.
//!
//! `assumed`, for the README: it is fully charged once its shaft has turned once (75 ticks at 16 RPM, 5 at 256);
//! its stress impact is 4; a block in front of the barrel (`blocked`) stops it firing; a click with ammunition in the
//! hand puts the stack in. Its shafts are on the two faces across its facing that `axis_along_first` picks, as
//! Create's valve-like blocks have them.

use create_kinetics::rules::fluid_valve::shaft_faces;
use create_kinetics::rules::potato_cannon as ammo;
use create_kinetics::{Kind, Node};
use crate::compat::{
    BlockEntityContainerEvent, BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, Compound, Flow, Hooks,
    Host, ModContainer, RightClickBlockEvent, Tag,
};

use crate::{kinetic, util};

pub const ID: &str = "aeronautics:mounted_potato_cannon";
/// `Charge`: how far it is charged, in turns of its shaft (1 is full).
const CHARGE: &str = "Charge";
const FULL: f64 = 1.0;

struct Cannon;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Cannon)
}

/// One slot, for ammunition, that every side reaches and fills.
fn container() -> ModContainer {
    ModContainer { slots: 1, faces: [(); 6].map(|()| vec![0]), inputs: vec![0], outputs: Vec::new(), menu: None }
}

fn new_entity() -> Compound {
    let mut nbt = kinetic::new_entity();
    util::set_float(&mut nbt, CHARGE, 0.0);
    nbt
}

/// The charge after one tick at `rpm`: a twentieth of a second of turning, up to full.
pub fn charged(charge: f64, rpm: f32) -> f64 {
    let turned = f64::from(rpm.abs()) / 60.0 / 20.0;
    if turned.is_finite() { (charge + turned).clamp(0.0, FULL) } else { charge }
}

impl Hooks for Cannon {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        (event.block == ID).then(|| (ID.to_owned(), new_entity()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == ID {
            event.ticks = true;
        }
    }

    fn block_entity_container(&self, _: &dyn Host, event: &mut BlockEntityContainerEvent<'_>) -> Option<ModContainer> {
        (event.block == ID).then(container)
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id != ID {
            return;
        }
        let pos = event.pos;
        let Some(facing) = util::facing(&*host, pos, "facing") else { return };
        let along_first = host.block_property(pos, "axis_along_first").as_deref() == Some("true");
        // `config`: `kinetics.stressValues.v2.impact.mounted_potato_cannon` (2).
        let node = Node { impact: create_kinetics::rules::airship_config::current().potato_cannon_impact as f32, ..Node::passive(Kind::shafts(&shaft_faces(facing, along_first))) };
        let Some((rpm, changed)) = kinetic::tick(host, pos, event.entity, node) else { return };
        let before = f64::from(util::float(&event.entity.nbt, CHARGE).unwrap_or(0.0));
        let mut charge = charged(before, rpm);
        let dimension = host.dimension().to_owned();
        let powered = host.neighbor_signal(&dimension, pos) > 0;
        if (host.block_property(pos, "powered").as_deref() == Some("true")) != powered {
            host.set_block_property(pos, "powered", if powered { "true" } else { "false" });
        }
        let ahead = util::add(pos, facing.normal());
        let blocked = !host.block_collision(ahead).is_empty();
        if (host.block_property(pos, "blocked").as_deref() == Some("true")) != blocked {
            host.set_block_property(pos, "blocked", if blocked { "true" } else { "false" });
        }
        let mut fired = false;
        if powered && !blocked && charge >= FULL {
            let item = event.entity.items.first().cloned().flatten();
            if let Some(stack) = item.filter(|s| s.count > 0)
                && let Some(kind) = ammo::type_for(&stack.item)
            {
                let n = facing.normal();
                let look = [f64::from(n[0]), f64::from(n[1]), f64::from(n[2])];
                let barrel = [0, 1, 2].map(|i| f64::from(pos[i]) + 0.5 + look[i] * 0.8);
                let now = util::game_time(&*host);
                super::potato_cannon::fire(host, kind, &stack.item, barrel, look, 0, now);
                let mut left = stack.clone();
                left.count -= 1;
                event.entity.items = vec![(left.count > 0).then_some(left)];
                charge = 0.0;
                fired = true;
            }
        }
        if (charge - before).abs() > 1e-9 {
            util::set_float(&mut event.entity.nbt, CHARGE, charge as f32);
        }
        if changed || fired {
            host.block_entity_sync(pos);
        }
    }

    /// A click with ammunition in the hand puts the stack into the cannon (`assumed`), as far as it holds.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        if host.block(pos) != ID {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        let Some(held) = host.held_stack(player.uuid) else { return Flow::Continue };
        if ammo::type_for(&held.item).is_none() || player.sneaking {
            return Flow::Continue;
        }
        if !util::first_click(&*host, player.uuid, pos) {
            return Flow::Cancel;
        }
        let max = host.max_stack_size(&held.item).unwrap_or(64);
        let mut moved = 0;
        host.change_mod_block_entity(pos, &mut |e| {
            let slot = e.items.first().cloned().flatten();
            match slot {
                Some(mut s) if s.item == held.item && s.count < max => {
                    moved = (max - s.count).min(held.count);
                    s.count += moved;
                    e.items = vec![Some(s)];
                }
                None => {
                    moved = held.count.min(max);
                    let mut s = held.clone();
                    s.count = moved;
                    e.items = vec![Some(s)];
                }
                _ => {}
            }
        });
        if moved > 0 {
            if player.game_mode != util::CREATIVE {
                host.take_items(&held.item, moved);
            }
            host.block_entity_sync(pos);
        }
        Flow::Cancel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_turn_of_its_shaft_charges_it() {
        let mut c = 0.0;
        for _ in 0..74 {
            c = charged(c, 16.0);
        }
        assert!(c < FULL);
        c = charged(c, -16.0);
        assert!((c - FULL).abs() < 1e-9);
        assert_eq!(charged(0.0, f32::NAN), 0.0);
        assert_eq!(charged(0.9, 256.0), FULL);
    }
}
