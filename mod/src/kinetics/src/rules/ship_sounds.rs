//! What a vanilla block sounds like when it does something on a flying ship. No game types: the glue is
//! `machines/airship/leaving.rs`.
//!
//! A ship's blocks work in a plot far away, where nobody hears them. Horizon tells mods of a level's sounds
//! (`play_level_sound_at_position`), but on the pinned nightly not of those its own blocks make, so the sound is told
//! from the game event such a block sends with it (`minecraft:block_open`, ...).
//!
//! Evidence: vanilla's sound types (the wood's, stone's or metal's own sounds), volumes and pitches.

/// A sound event, its volume and its pitch: the lowest, and what a random 0 to 1 adds.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub event: String,
    pub volume: f32,
    pub pitch: (f32, f32),
}

fn sound(event: impl Into<String>, volume: f32, pitch: (f32, f32)) -> Option<Sound> {
    Some(Sound { event: event.into(), volume, pitch })
}

/// The prefix of a wooden block's own sounds: the newer woods have theirs, the others share one.
fn wood(name: &str) -> &'static str {
    match name.split('_').next() {
        Some("cherry") => "cherry_wood_",
        Some("bamboo") => "bamboo_wood_",
        Some("crimson" | "warped") => "nether_wood_",
        _ => "",
    }
}

/// `BlockSetType`'s sounds of a door, trapdoor, button or pressure plate, without what it does.
fn set_type(name: &str, kind: &str) -> String {
    let set = match kind {
        "button" | "pressure_plate" if name.starts_with("stone_") || name.starts_with("polished_blackstone_") => "stone_",
        "pressure_plate" if name.ends_with("_weighted_pressure_plate") => "metal_",
        "door" | "trapdoor" if name.starts_with("iron_") => "iron_",
        "door" | "trapdoor" if name.contains("copper_") => "copper_",
        _ => match wood(name) {
            "" => "wooden_",
            wood => wood,
        },
    };
    format!("minecraft:block.{set}{kind}")
}

/// `NoteBlock.triggerEvent`: a head above plays its mob, any other instrument its note.
fn note(property: impl Fn(&str) -> Option<String>) -> Option<Sound> {
    let instrument = property("instrument")?;
    let imitated = match instrument.as_str() {
        "custom_head" => return None,
        "dragon" => Some("ender_dragon"),
        "zombie" | "skeleton" | "creeper" | "wither_skeleton" | "piglin" => Some(instrument.as_str()),
        _ => None,
    };
    if let Some(mob) = imitated {
        return sound(format!("minecraft:block.note_block.imitate.{mob}"), 3.0, (1.0, 0.0));
    }
    let note: f32 = property("note")?.parse().ok()?;
    sound(format!("minecraft:block.note_block.{instrument}"), 3.0, (2f32.powf((note - 12.0) / 12.0), 0.0))
}

/// The sound of a vanilla block (`minecraft:oak_door`, with its state's properties) that sends `event`. None for one
/// this doesn't know, and for a mod's own block, whose sounds the game does tell of.
pub fn of_event(event: &str, block: &str, property: impl Fn(&str) -> Option<String>) -> Option<Sound> {
    let (event, name) = (event.strip_prefix("minecraft:")?, block.strip_prefix("minecraft:")?);
    const VARIED: (f32, f32) = (0.9, 0.1);
    match event {
        "block_open" | "block_close" => {
            let what = &event["block_".len()..];
            let kind = if name.ends_with("_trapdoor") {
                set_type(name, "trapdoor")
            } else if name.ends_with("_door") {
                set_type(name, "door")
            } else if name.ends_with("_fence_gate") {
                format!("minecraft:block.{}fence_gate", wood(name))
            } else {
                return None;
            };
            sound(format!("{kind}.{what}"), 1.0, VARIED)
        }
        "container_open" | "container_close" => {
            let what = &event["container_".len()..];
            let kind = match name.strip_prefix("waxed_").unwrap_or(name) {
                "barrel" | "ender_chest" => name,
                n if n.ends_with("shulker_box") => "shulker_box",
                "weathered_copper_chest" => "copper_chest_weathered",
                "oxidized_copper_chest" => "copper_chest_oxidized",
                n if n.ends_with("copper_chest") => "copper_chest",
                "chest" | "trapped_chest" => "chest",
                _ => return None,
            };
            sound(format!("minecraft:block.{kind}.{what}"), 0.5, VARIED)
        }
        "block_activate" | "block_deactivate" => {
            let on = event == "block_activate";
            let click = if on { "click_on" } else { "click_off" };
            match name {
                "lever" => sound("minecraft:block.lever.click", 0.3, (if on { 0.6 } else { 0.5 }, 0.0)),
                "tripwire_hook" => sound(format!("minecraft:block.tripwire.{click}"), 0.4, (if on { 0.6 } else { 0.5 }, 0.0)),
                "piston" | "sticky_piston" if on => sound("minecraft:block.piston.extend", 0.5, (0.6, 0.25)),
                // A retracting piston is a moving one by the time it tells.
                "piston" | "sticky_piston" | "moving_piston" => sound("minecraft:block.piston.contract", 0.5, (0.6, 0.15)),
                // An empty one.
                "dispenser" if on => Some(failed()),
                n if n.ends_with("_button") => sound(format!("{}.{click}", set_type(n, "button")), 1.0, (1.0, 0.0)),
                n if n.ends_with("_pressure_plate") => sound(format!("{}.{click}", set_type(n, "pressure_plate")), 1.0, (1.0, 0.0)),
                _ => None,
            }
        }
        "note_block_play" if name == "note_block" => note(property),
        "block_change" if name == "bell" => sound("minecraft:block.bell.use", 2.0, (1.0, 0.0)),
        "prime_fuse" => sound("minecraft:entity.tnt.primed", 1.0, (1.0, 0.0)),
        "fluid_place" => match name {
            "lava" | "lava_cauldron" => sound("minecraft:item.bucket.empty_lava", 1.0, (1.0, 0.0)),
            "powder_snow_cauldron" => sound("minecraft:item.bucket.empty_powder_snow", 1.0, (1.0, 0.0)),
            _ => sound("minecraft:item.bucket.empty", 1.0, (1.0, 0.0)),
        },
        "fluid_pickup" => sound("minecraft:item.bucket.fill", 1.0, (1.0, 0.0)),
        _ => None,
    }
}

/// A Dispenser with nothing to dispense, or whose item could do nothing (level event 1001).
pub fn failed() -> Sound {
    Sound { event: "minecraft:block.dispenser.fail".into(), volume: 1.0, pitch: (1.2, 0.0) }
}

/// A Dispenser or Dropper that dispenses `item`: the projectiles' own sounds, else its click (level event 1000).
pub fn dispensed(item: &str) -> Sound {
    let (event, volume, pitch) = match item.strip_prefix("minecraft:").unwrap_or(item) {
        "arrow" | "tipped_arrow" | "spectral_arrow" | "egg" | "blue_egg" | "brown_egg" | "snowball" | "experience_bottle"
        | "splash_potion" | "lingering_potion" => ("minecraft:block.dispenser.launch", 1.0, (1.2, 0.0)),
        "firework_rocket" => ("minecraft:entity.firework_rocket.shoot", 1.0, (1.2, 0.0)),
        "fire_charge" => ("minecraft:entity.blaze.shoot", 2.0, (0.8, 0.4)),
        "wind_charge" => ("minecraft:entity.wind_charge.throw", 0.5, (0.33, 0.17)),
        _ => ("minecraft:block.dispenser.dispense", 1.0, (1.0, 0.0)),
    };
    Sound { event: event.into(), volume, pitch }
}

/// `DefaultDispenseItemBehavior.spawnItem`: whether an item that appears at `at` was thrown by a dropper whose middle is
/// `middle` and which faces `facing`.
pub fn thrown_by(at: [f64; 3], middle: [f64; 3], facing: [i32; 3]) -> bool {
    let down = if facing[1] != 0 { 0.125 } else { 0.156_25 };
    (0..3).all(|i| {
        let want = middle[i] + 0.7 * f64::from(facing[i]) - if i == 1 { down } else { 0.0 };
        (at[i] - want).abs() < 1e-3
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(event: &str, block: &str) -> Option<String> {
        of_event(&format!("minecraft:{event}"), &format!("minecraft:{block}"), |_| None).map(|s| s.event.replace("minecraft:", ""))
    }

    #[test]
    fn doors_gates_and_chests_sound_like_their_material() {
        for (event, block, want) in [
            ("block_open", "iron_door", "block.iron_door.open"),
            ("block_close", "oak_door", "block.wooden_door.close"),
            ("block_open", "waxed_exposed_copper_door", "block.copper_door.open"),
            ("block_open", "warped_trapdoor", "block.nether_wood_trapdoor.open"),
            ("block_close", "iron_trapdoor", "block.iron_trapdoor.close"),
            ("block_open", "birch_fence_gate", "block.fence_gate.open"),
            ("block_open", "cherry_fence_gate", "block.cherry_wood_fence_gate.open"),
            ("container_open", "trapped_chest", "block.chest.open"),
            ("container_close", "waxed_oxidized_copper_chest", "block.copper_chest_oxidized.close"),
            ("container_open", "red_shulker_box", "block.shulker_box.open"),
            ("container_close", "barrel", "block.barrel.close"),
        ] {
            assert_eq!(of(event, block).as_deref(), Some(want), "{event} {block}");
        }
    }

    #[test]
    fn redstone_parts_click() {
        for (event, block, want) in [
            ("block_activate", "stone_button", "block.stone_button.click_on"),
            ("block_deactivate", "polished_blackstone_button", "block.stone_button.click_off"),
            ("block_activate", "bamboo_button", "block.bamboo_wood_button.click_on"),
            ("block_activate", "spruce_pressure_plate", "block.wooden_pressure_plate.click_on"),
            ("block_deactivate", "light_weighted_pressure_plate", "block.metal_pressure_plate.click_off"),
            ("block_activate", "piston", "block.piston.extend"),
            ("block_deactivate", "moving_piston", "block.piston.contract"),
            ("block_activate", "dispenser", "block.dispenser.fail"),
            ("block_change", "bell", "block.bell.use"),
        ] {
            assert_eq!(of(event, block).as_deref(), Some(want), "{event} {block}");
        }
        let lever = |event| of_event(event, "minecraft:lever", |_| None).unwrap();
        assert_eq!((lever("minecraft:block_activate").pitch.0, lever("minecraft:block_deactivate").pitch.0), (0.6, 0.5));
    }

    #[test]
    fn what_is_not_known_is_silent() {
        assert_eq!(of("block_change", "cauldron"), None);
        assert_eq!(of("block_open", "stone"), None);
        assert_eq!(of("step", "oak_door"), None);
        assert_eq!(of_event("minecraft:block_open", "create:brass_door", |_| None), None);
    }

    #[test]
    fn a_note_block_plays_its_note_or_the_head_above_it() {
        let play = |instrument: &str, note: &str| {
            of_event("minecraft:note_block_play", "minecraft:note_block", |k| {
                Some(if k == "note" { note } else { instrument }.to_owned())
            })
        };
        let harp = play("harp", "24").unwrap();
        assert_eq!((harp.event.as_str(), harp.volume, harp.pitch.0), ("minecraft:block.note_block.harp", 3.0, 2.0));
        assert_eq!(play("bass", "0").unwrap().pitch.0, 0.5);
        assert_eq!(play("dragon", "3").unwrap().event, "minecraft:block.note_block.imitate.ender_dragon");
        assert_eq!(play("custom_head", "3"), None);
    }

    #[test]
    fn a_dispenser_launches_projectiles_and_clicks_for_the_rest() {
        assert_eq!(dispensed("minecraft:arrow").event, "minecraft:block.dispenser.launch");
        assert_eq!(dispensed("minecraft:dirt").event, "minecraft:block.dispenser.dispense");
        assert_eq!(dispensed("minecraft:dirt").pitch.0, 1.0);
    }

    #[test]
    fn a_droppers_item_appears_right_before_it() {
        let middle = [10.5, 64.5, 10.5];
        assert!(thrown_by([10.5, 64.343_75, 9.8], middle, [0, 0, -1]));
        assert!(thrown_by([10.5, 63.675, 10.5], middle, [0, -1, 0]));
        assert!(!thrown_by([10.5, 64.343_75, 9.8], middle, [0, 0, 1]));
        assert!(!thrown_by([10.4, 64.3, 9.7], middle, [0, 0, -1]));
    }
}
