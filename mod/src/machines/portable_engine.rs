//! Simulated's Portable Engines (`simulated:<colour>_portable_engine`): a kinetic source that burns fuel. The rules
//! (speeds, the cake, the creative cake, the times) are `create_kinetics::rules::portable_engine`; this is the glue.
//!
//! - Two slots: fuel (furnace fuels and Blaze Cakes; hoppers and funnels put them in from any side, a click with one
//!   in hand puts the stack in) and byproduct (what a fuel leaves, a lava bucket's bucket; hoppers take it out). The
//!   engine takes the next item when the last burnt out; a fuel whose byproduct has no room waits. A Blaze Cake clicked
//!   in goes straight into the superheat when the engine has none, so a burning engine (its slot full of its fuel)
//!   takes one too.
//! - Its shaft is out of its back, the face away from its front (`assumed`); it is placed with its front to the player
//!   (`assumed`, from its `facing`); `lit` while it burns (`data`).
//! - A Wrench reverses it (`adapted`: the ponder says it "can be configured to run in either direction"); a click with
//!   an empty hand tells its fuel, burn time, superheat and byproduct on the action bar, in the mod's own lines
//!   (`adapted`: the original shows them to goggles).
//! - Not ported: its display sources, sounds, statistic and advancements.

use create_kinetics::rules::portable_engine::{self as rules, Engine, Fuel};
use create_kinetics::{Kind, Node, looking};
use crate::compat::{
    BlockEntityContainerEvent, BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockEntityUpdateTagEvent,
    BlockStateId, Compound, ContainerAcceptsEvent, Flow, Hooks, Host, ItemStack, LevelHost, ModBlockEntity,
    ModContainer, RightClickBlockEvent, StateForPlacementEvent, Tag, Text,
};

use crate::{kinetic, util};

const BURN: &str = "BurnTime";
const SUPERHEAT: &str = "Superheat";
const CREATIVE: &str = "Creative";
const REVERSED: &str = "Reversed";
const FUEL_SLOT: usize = 0;
const BYPRODUCT_SLOT: usize = 1;

/// The sixteen ids, white first.
pub static IDS: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| {
    rules::COLOURS.iter().map(|c| &*Box::leak(format!("simulated:{c}_portable_engine").into_boxed_str())).collect()
});

struct Engines;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Engines)
}

fn container() -> ModContainer {
    let both = || vec![FUEL_SLOT, BYPRODUCT_SLOT];
    ModContainer {
        slots: 2,
        faces: [both(), both(), both(), both(), both(), both()],
        inputs: vec![FUEL_SLOT],
        outputs: vec![BYPRODUCT_SLOT],
        menu: None,
    }
}

fn new_entity() -> Compound {
    let mut nbt = kinetic::new_entity();
    write(&mut nbt, &Engine::default());
    nbt
}

fn read(nbt: &Compound) -> Engine {
    Engine {
        burn: util::int(nbt, BURN),
        superheat: util::int(nbt, SUPERHEAT),
        creative: util::boolean(nbt, CREATIVE),
        reversed: util::boolean(nbt, REVERSED),
    }
}

fn write(nbt: &mut Compound, engine: &Engine) {
    nbt.insert(BURN.into(), Tag::Int(engine.burn));
    nbt.insert(SUPERHEAT.into(), Tag::Int(engine.superheat));
    nbt.insert(CREATIVE.into(), Tag::Byte(i8::from(engine.creative)));
    nbt.insert(REVERSED.into(), Tag::Byte(i8::from(engine.reversed)));
}

/// What `stack` is to an engine, `None` for no fuel.
fn fuel_of(host: &dyn Host, stack: &ItemStack) -> Option<Fuel> {
    match &*stack.item {
        rules::CREATIVE_CAKE => Some(Fuel::Creative),
        rules::BLAZE_CAKE => Some(Fuel::Cake),
        _ => super::burner::furnace_burn_time(host, stack).filter(|t| *t > 0).map(Fuel::Normal),
    }
}

fn slot(entity: &ModBlockEntity, index: usize) -> Option<ItemStack> {
    entity.items.get(index).cloned().flatten().filter(|s| s.count > 0)
}

fn set_slot(entity: &mut ModBlockEntity, index: usize, stack: Option<ItemStack>) {
    if entity.items.len() < 2 {
        entity.items.resize(2, None);
    }
    entity.items[index] = stack.filter(|s| s.count > 0);
}

/// Takes the next item from the fuel slot if the engine wants it and its byproduct has room. True when taken.
fn refuel(host: &dyn Host, entity: &mut ModBlockEntity, engine: &mut Engine) -> bool {
    let Some(stack) = slot(entity, FUEL_SLOT) else { return false };
    let Some(fuel) = fuel_of(host, &stack) else { return false };
    if !engine.wants(fuel) {
        return false;
    }
    let left = super::burner::fuel_remainder(&stack.item);
    let byproduct = slot(entity, BYPRODUCT_SLOT);
    let output = match (left, byproduct) {
        (None, b) => b,
        (Some(item), None) => Some(ItemStack { item: item.into(), count: 1, damage: 0, extra: None }),
        (Some(item), Some(mut b)) => {
            let max = host.max_stack_size(item).unwrap_or(64);
            if &*b.item != item || b.count >= max {
                return false;
            }
            b.count += 1;
            Some(b)
        }
    };
    engine.take(fuel);
    // A creative cake isn't used up.
    if fuel != Fuel::Creative {
        let mut rest = stack;
        rest.count -= 1;
        set_slot(entity, FUEL_SLOT, Some(rest));
    }
    set_slot(entity, BYPRODUCT_SLOT, output);
    true
}

fn tick(host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
    let pos = event.pos;
    let Some(facing) = util::facing(&*host, pos, "facing") else { return };
    let before = read(&event.entity.nbt);
    let mut engine = before;
    let server = !host.window();
    let mut taken = false;
    if server {
        // A cake and a fuel can both be due; the slot holds one kind, so one try a tick is enough.
        taken = refuel(&*host, event.entity, &mut engine);
        engine.tick();
    }
    let node = Node {
        generated: engine.speed(),
        capacity: create_kinetics::rules::airship_config::current().engine_capacity(&event.entity.id),
        ..Node::passive(Kind::shafts(&[facing.opposite()]))
    };
    let Some((_, changed)) = kinetic::tick(host, pos, event.entity, node) else { return };
    if !server {
        return;
    }
    if engine != before {
        write(&mut event.entity.nbt, &engine);
    }
    let lit = engine.lit();
    if (host.block_property(pos, "lit").as_deref() == Some("true")) != lit {
        host.set_block_property(pos, "lit", if lit { "true" } else { "false" });
    }
    if changed || taken || engine.lit() != before.lit() || engine.superheated() != before.superheated() {
        host.block_entity_sync(pos);
    }
}

fn line(key: &str, english: &str, args: Vec<Text>) -> Text {
    Text::translate_with_fallback(key, english, args)
}

fn item_text(item: &str) -> Text {
    let (namespace, path) = item.split_once(':').unwrap_or(("minecraft", item));
    Text::translate_with_fallback(&format!("item.{namespace}.{path}"), item, vec![])
}

/// The engine's state, as the mod's lines word it.
fn status(host: &dyn Host, entity: &ModBlockEntity) -> Text {
    let engine = read(&entity.nbt);
    let fuel = slot(entity, FUEL_SLOT);
    let fuel_text = match &fuel {
        _ if engine.creative => line("simulated.portable_engine.infinite", "Infinite", vec![]),
        Some(stack) => item_text(&stack.item),
        None => line("simulated.portable_engine.none", "None", vec![]),
    };
    let each = fuel.as_ref().and_then(|s| super::burner::furnace_burn_time(host, s)).unwrap_or(0);
    let waiting = fuel.as_ref().filter(|s| matches!(fuel_of(host, s), Some(Fuel::Normal(_)))).map_or(0, |s| i64::from(s.count));
    let time = if engine.creative {
        line("simulated.portable_engine.infinite", "Infinite", vec![])
    } else {
        Text::literal(rules::time_text(rules::total_burn(&engine, waiting, each)))
    };
    let mut parts = vec![
        line("simulated.portable_engine.fuel", "Fuel: %s", vec![fuel_text]),
        line("simulated.portable_engine.time", "Burn time: %s", vec![time]),
    ];
    if engine.creative {
        parts.push(line("simulated.portable_engine.superheated", "Superheated", vec![]));
    } else if engine.superheat > 0 {
        parts.push(line(
            "simulated.portable_engine.superheated_time",
            "Superheated (%s)",
            vec![Text::literal(rules::time_text(i64::from(engine.superheat)))],
        ));
    }
    if let Some(b) = slot(entity, BYPRODUCT_SLOT) {
        parts.push(line("simulated.portable_engine.byproduct", "Byproduct: %s", vec![item_text(&b.item)]));
    }
    let format = vec!["%s"; parts.len()].join(" | ");
    Text::translate_with_fallback("simulated.portable_engine.status", &format, parts)
}

/// A click with a fuel in hand: the stack goes into the fuel slot, as far as it holds. Moved count.
fn insert(host: &mut dyn Host, pos: [i32; 3], held: &ItemStack) -> u32 {
    let max = host.max_stack_size(&held.item).unwrap_or(64);
    let mut moved = 0;
    host.change_mod_block_entity(pos, &mut |e| {
        match slot(e, FUEL_SLOT) {
            Some(mut s) if util::same_item(&s, held) && s.count < max => {
                moved = (max - s.count).min(held.count);
                s.count += moved;
                set_slot(e, FUEL_SLOT, Some(s));
            }
            None => {
                moved = held.count.min(max);
                let mut s = held.clone();
                s.count = moved;
                set_slot(e, FUEL_SLOT, Some(s));
            }
            _ => {}
        }
    });
    moved
}

impl Hooks for Engines {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        rules::is_engine(event.block).then(|| (event.block.to_owned(), new_entity()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if rules::is_engine(event.block) {
            event.ticks = true;
        }
    }

    fn block_entity_container(&self, _: &dyn Host, event: &mut BlockEntityContainerEvent<'_>) -> Option<ModContainer> {
        rules::is_engine(event.block).then(container)
    }

    /// Only fuels go into the fuel slot; nothing goes into the byproduct slot from outside.
    fn container_accepts(&self, host: &dyn Host, event: &mut ContainerAcceptsEvent<'_>) -> Flow {
        if !rules::is_engine(&event.entity.id) {
            return Flow::Continue;
        }
        if event.slot == FUEL_SLOT && fuel_of(host, event.stack).is_some() { Flow::Continue } else { Flow::Cancel }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if rules::is_engine(&event.entity.id) {
            tick(host, event);
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        if !rules::is_engine(&event.entity.id) {
            return None;
        }
        let mut tag = kinetic::update_tag(event.entity);
        write(&mut tag, &read(&event.entity.nbt));
        Some(tag)
    }

    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        if !rules::is_engine(&host.block(pos)) {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        let held = host.held_stack(player.uuid);
        let wrench = held.as_ref().is_some_and(|s| &*s.item == util::WRENCH);
        if wrench {
            if player.sneaking {
                return util::wrench(host, pos, |_| {});
            }
            if util::held_click(&*host, player.uuid, pos) {
                return Flow::Cancel;
            }
            host.change_mod_block_entity(pos, &mut |e| {
                let mut engine = read(&e.nbt);
                engine.reversed = !engine.reversed;
                write(&mut e.nbt, &engine);
            });
            util::wrench_rotate_sound(host, pos);
            host.block_entity_sync(pos);
            return Flow::Cancel;
        }
        if player.sneaking && held.is_some() {
            return Flow::Continue;
        }
        let fuel = held.as_ref().and_then(|s| fuel_of(&*host, s).map(|f| (s.clone(), f)));
        if held.is_some() && fuel.is_none() {
            return Flow::Continue;
        }
        if util::held_click(&*host, player.uuid, pos) {
            return Flow::Cancel;
        }
        match fuel {
            // `assumed`: a creative cake in hand turns the engine creative or back, and isn't used up.
            Some((_, Fuel::Creative)) => {
                host.change_mod_block_entity(pos, &mut |e| {
                    let mut engine = read(&e.nbt);
                    engine.creative = !engine.creative;
                    write(&mut e.nbt, &engine);
                });
                host.block_entity_sync(pos);
            }
            // A cake in hand goes straight into the superheat when it has none (the fuel slot may hold the fuel
            // burning, and holds one kind of item); otherwise it waits in the slot like any fuel.
            Some((stack, Fuel::Cake)) if host.mod_block_entity(pos).is_some_and(|e| read(&e.nbt).wants(Fuel::Cake)) => {
                host.change_mod_block_entity(pos, &mut |e| {
                    let mut engine = read(&e.nbt);
                    engine.take(Fuel::Cake);
                    write(&mut e.nbt, &engine);
                });
                if player.game_mode != util::CREATIVE {
                    host.take_items(&stack.item, 1);
                }
                host.block_entity_sync(pos);
            }
            Some((stack, _)) => {
                let moved = insert(host, pos, &stack);
                if moved > 0 {
                    if player.game_mode != util::CREATIVE {
                        host.take_items(&stack.item, moved);
                    }
                    host.block_entity_sync(pos);
                }
            }
            None => {}
        }
        if let Some(entity) = host.mod_block_entity(pos) {
            let text = status(&*host, &entity);
            host.action_bar(player.uuid, text);
        }
        Flow::Cancel
    }

    /// `assumed`: placed with its front (its fire door) to the player.
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockStateId>> {
        if !rules::is_engine(&event.context.item) {
            return None;
        }
        let facing = looking(event.context.yaw, 0.0).opposite();
        level.state_with_property(event.state, "facing", facing.name()).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_engine_is_cold_and_saves_its_state() {
        let nbt = new_entity();
        assert_eq!(read(&nbt), Engine::default());
        let mut nbt = Compound::new();
        let e = Engine { burn: 7, superheat: 3, creative: true, reversed: true };
        write(&mut nbt, &e);
        assert_eq!(read(&nbt), e);
        assert_eq!(IDS.len(), 16);
        assert_eq!(IDS[14], "simulated:red_portable_engine");
        assert!(IDS.iter().all(|id| rules::is_engine(id)));
    }
}
