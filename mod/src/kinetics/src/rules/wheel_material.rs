//! A Water Wheel's material (`WaterWheelBlockEntity.material`, `applyMaterialIfValid`, `WaterWheelRenderer.generateModel`, Create
//! 6.0.10). No game types.
//!
//! Create draws a wheel by swapping the oak template sprites of its model for those of the plank block it is made of (and of
//! that wood's log). Horizon cannot swap a model's sprites, so the content build writes one model of each wheel for every
//! vanilla wood (`tools/build_content.py`, its list the same as [`WOODS`]): Create's model as its parent, with only that wood's
//! sprites, so the geometry comes from Create's own jar. The wheel draws the one its `Material` names. A wheel with no material
//! is spruce, as Create's is, and any plank block that isn't a vanilla one draws as that too.

/// The woods that have a wheel model of their own (all of vanilla's `minecraft:<wood>_planks`, spruce being the default).
pub const WOODS: [&str; 12] =
    ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "pale_oak", "bamboo", "crimson", "warped"];

/// The wood a plank block is made of: `minecraft:crimson_planks` is `crimson`. `None` for any block that is not one of the woods.
pub fn wood_of(planks: &str) -> Option<&'static str> {
    let name = planks.strip_prefix("minecraft:").unwrap_or(planks);
    let wood = name.strip_suffix("_planks")?;
    WOODS.into_iter().find(|known| *known == wood)
}

/// `applyMaterialIfValid`: the material a wheel made of `now` (none: spruce) takes from the item `held` clicked on it. `None`
/// when the click isn't one: the wheel is that wood already, or the item is no plank block. Create takes any block tagged
/// `create:water_wheel_planks`; here a wood without a wheel model of its own would show no change, so it isn't taken.
pub fn applied(now: Option<&str>, held: &str) -> Option<String> {
    let wood = wood_of(held)?;
    (now.and_then(wood_of).unwrap_or("spruce") != wood).then(|| format!("minecraft:{wood}_planks"))
}

/// The break sound of a wood's planks (`SoundType` of the plank block), which the click plays with its break particles
/// (`LevelEvent.PARTICLES_DESTROY_BLOCK`).
pub fn break_sound(planks: &str) -> &'static str {
    match wood_of(planks) {
        Some("bamboo") => "minecraft:block.bamboo_wood.break",
        Some("cherry") => "minecraft:block.cherry_wood.break",
        Some("crimson" | "warped") => "minecraft:block.nether_wood.break",
        _ => "minecraft:block.wood.break",
    }
}

/// The model to draw: `<base>_<wood>`, spruce for no material or an unknown one (`create:block/water_wheel/wheel` becomes
/// `create:block/water_wheel/wheel_crimson`, or `..._spruce`).
pub fn model(base: &str, material: Option<&str>) -> String {
    format!("{base}_{}", material.and_then(wood_of).unwrap_or("spruce"))
}

/// Every model a wheel model `base` loads: Create's own (the parent, which the block states name) and one for each wood.
pub fn models(base: &str) -> Vec<String> {
    std::iter::once(base.to_owned()).chain(WOODS.into_iter().map(|wood| format!("{base}_{wood}"))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plank_block_names_its_wood() {
        assert_eq!(wood_of("minecraft:crimson_planks"), Some("crimson"));
        assert_eq!(wood_of("minecraft:dark_oak_planks"), Some("dark_oak"));
        assert_eq!(wood_of("minecraft:bamboo_planks"), Some("bamboo"));
        assert_eq!(wood_of("minecraft:stone"), None);
        assert_eq!(wood_of("minecraft:oak_stairs"), None);
        assert_eq!(wood_of("minecraft:fancy_planks"), None);
    }

    #[test]
    fn a_wheel_without_a_material_is_spruce() {
        assert_eq!(model("create:block/water_wheel/wheel", None), "create:block/water_wheel/wheel_spruce");
        assert_eq!(model("create:block/water_wheel/wheel", Some("minecraft:spruce_planks")), "create:block/water_wheel/wheel_spruce");
        assert_eq!(model("create:block/water_wheel/wheel", Some("minecraft:stone")), "create:block/water_wheel/wheel_spruce");
    }

    #[test]
    fn planks_change_the_wheel_once() {
        assert_eq!(applied(None, "minecraft:oak_planks").as_deref(), Some("minecraft:oak_planks"));
        assert_eq!(applied(Some("minecraft:oak_planks"), "minecraft:oak_planks"), None);
        assert_eq!(applied(Some("minecraft:oak_planks"), "minecraft:spruce_planks").as_deref(), Some("minecraft:spruce_planks"));
        // A new wheel is spruce.
        assert_eq!(applied(None, "minecraft:spruce_planks"), None);
        for other in ["minecraft:oak_log", "minecraft:air", "create:wrench", "other:fancy_planks"] {
            assert_eq!(applied(None, other), None, "{other}");
        }
    }

    #[test]
    fn woods_break_with_their_own_sound() {
        assert_eq!(break_sound("minecraft:oak_planks"), "minecraft:block.wood.break");
        assert_eq!(break_sound("minecraft:warped_planks"), "minecraft:block.nether_wood.break");
        assert_eq!(break_sound("minecraft:bamboo_planks"), "minecraft:block.bamboo_wood.break");
    }

    #[test]
    fn another_wood_draws_its_own_model() {
        assert_eq!(model("create:block/large_water_wheel/block", Some("minecraft:birch_planks")), "create:block/large_water_wheel/block_birch");
        assert_eq!(model("create:block/large_water_wheel/block_extension", Some("minecraft:jungle_planks")), "create:block/large_water_wheel/block_extension_jungle");
    }

    #[test]
    fn every_model_that_can_be_drawn_is_listed_for_loading() {
        let all = models("create:block/water_wheel/wheel");
        assert_eq!(all.len(), WOODS.len() + 1);
        for wood in WOODS {
            assert!(all.contains(&model("create:block/water_wheel/wheel", Some(&format!("minecraft:{wood}_planks")))));
        }
    }
}
