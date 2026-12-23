//! The physical properties of a ship's blocks, and what water does to a ship: no game types, so tested in milliseconds.
//! The glue is `machines/airship/mod.rs` (the body's colliders) and `machines/airship/water.rs`.
//!
//! **Block properties** come from data, `airship_physics_data.rs`, which `tools/airship_physics_data.py` writes from
//! Simulated's and Aeronautics' `physics_block_properties` and `floating_materials` (MIT, the player's jar) and Sable's
//! own rules and tags as the Cogtopia port's Java oracle captured them (MIT): mass, volume, friction, restitution,
//! "fragile", and a floating material with its scale, with their per-state overrides (a double slab weighs twice a
//! slab). Where the Cogtopia lab *weighed* a block and got another number than the data, the measurement wins
//! ([`super::airship::measured_mass`]; the doc lists the disagreements).
//!
//! **Water** (`assumed` throughout, as nothing published measures it): a block in water is pushed up by the weight of
//! the water it displaces, its `sable:volume` (the oracle: volume is not used for mass, "it serves fluid
//! displacement"), with water weighing one mass unit a block, so a block lighter than its volume floats (planks 0.5,
//! wool 0.25) and a heavier one sinks (stone 2). Water also brakes it, as the Cogtopia aeronautics core's `Float`
//! surface does (quadratic, its `SUBMERGED_DRAG_COEFF` of 1).

use super::airship::GRAVITY;
pub use super::airship_physics_data::{BLOCKS, FLOATING, WITH_SABLE};

// --- the data's shape (the generated table uses these) ---------------------------------------------------------------

/// Which property a per-state override sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Mass,
    Volume,
    FloatingScale,
}

/// A per-state value (`overrides` in a rule: `"type=double": {"sable:mass": 4.0}`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Over {
    pub key: &'static str,
    pub value: &'static str,
    pub what: What,
    pub to: f64,
}

/// What the rules set for one block; `None` keeps Sable's default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockData {
    pub id: &'static str,
    pub mass: Option<f64>,
    pub volume: Option<f64>,
    pub friction: Option<f64>,
    pub restitution: Option<f64>,
    pub fragile: bool,
    pub floating: Option<&'static str>,
    pub floating_scale: Option<f64>,
    pub overrides: &'static [Over],
}

/// The empty row the generated table fills in (`..D`).
pub const D: BlockData = BlockData {
    id: "",
    mass: None,
    volume: None,
    friction: None,
    restitution: None,
    fragile: false,
    floating: None,
    floating_scale: None,
    overrides: &[],
};

/// A floating material (`floating_materials/*.json`): blocks of it hold a ship up and resist its motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floating {
    pub id: &'static str,
    /// What one block holds up, in mass units (`docs`: the mod shows both as "kpg", `simulated.unit.floating` and
    /// `simulated.unit.mass`).
    pub lift_strength: Option<f64>,
    /// The speed, in blocks a second, at which the resistance goes from its slow to its fast values.
    pub transition_speed: Option<f64>,
    pub slow_vertical_friction: Option<f64>,
    pub fast_vertical_friction: Option<f64>,
    pub slow_horizontal_friction: Option<f64>,
    pub fast_horizontal_friction: Option<f64>,
    /// A ship can't climb on it alone (`docs`, levitite's ponder).
    pub prevent_self_lift: bool,
    pub scale_friction_with_gravity: bool,
    pub scale_with_pressure: bool,
}

// --- defaults ---------------------------------------------------------------------------------------------------------

/// `data` (the oracle: Sable's resources set no default, and the runtime weighs an untagged block, dirt or glass, at
/// 1.0, `measured`).
pub const DEFAULT_MASS: f64 = 1.0;
/// `data`, as [`DEFAULT_MASS`]: a block displaces one block of volume unless a rule says less.
pub const DEFAULT_VOLUME: f64 = 1.0;
/// `measured`: the oracle's sliding test gives μ ≈ 0.64 for stone; Rapier's 0.6 is kept, as before.
pub const DEFAULT_FRICTION: f64 = 0.6;
/// `measured`: a block not `#sable:bouncy` doesn't bounce.
pub const DEFAULT_RESTITUTION: f64 = 0.0;

/// Blocks 26.3 renamed since the 1.21.1 tags the data was captured from.
const RENAMED: &[(&str, &str)] = &[("minecraft:iron_chain", "minecraft:chain")];

/// The data's row for a block id, if a rule sets anything for it.
pub fn data_of(id: &str) -> Option<&'static BlockData> {
    let id = RENAMED.iter().find(|(new, _)| *new == id).map_or(id, |(_, old)| *old);
    let found = BLOCKS.binary_search_by(|b| b.id.cmp(id)).ok().map(|i| &BLOCKS[i]);
    // `assumed`: Pale Oak came after the capture; its blocks take Oak's values, as Sable's wood tags would give them.
    found.or_else(|| {
        let rest = id.strip_prefix("minecraft:pale_oak_")?;
        BLOCKS.iter().find(|b| b.id.strip_prefix("minecraft:oak_") == Some(rest))
    })
}

/// A floating material by id.
pub fn floating(id: &str) -> Option<&'static Floating> {
    FLOATING.iter().find(|f| f.id == id)
}

/// A block's physical properties, worked out for its state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Physics {
    pub mass: f64,
    pub volume: f64,
    pub friction: f64,
    pub restitution: f64,
    pub fragile: bool,
    pub floating: Option<&'static Floating>,
    pub floating_scale: f64,
}

/// The properties of block `id` in a state whose properties `get` reads: the data, its overrides for that state, and
/// Sable's defaults. Mass: what the lab weighed first ([`super::airship::measured_mass`]).
pub fn physics_of(id: &str, get: &dyn Fn(&str) -> Option<String>) -> Physics {
    let data = data_of(id);
    let mut out = Physics {
        mass: data.and_then(|d| d.mass).unwrap_or(DEFAULT_MASS),
        volume: data.and_then(|d| d.volume).unwrap_or(DEFAULT_VOLUME),
        friction: data.and_then(|d| d.friction).unwrap_or(DEFAULT_FRICTION),
        restitution: data.and_then(|d| d.restitution).unwrap_or(DEFAULT_RESTITUTION),
        fragile: data.is_some_and(|d| d.fragile),
        floating: data.and_then(|d| d.floating).and_then(floating),
        floating_scale: data.and_then(|d| d.floating_scale).unwrap_or(1.0),
    };
    // The lab weighed blocks in their placed state: its number stands for that, a state override for the others.
    if let Some(measured) = super::airship::measured_mass(id) {
        out.mass = measured;
    }
    for o in data.map_or(&[][..], |d| d.overrides) {
        if get(o.key).as_deref() == Some(o.value) {
            match o.what {
                What::Mass => out.mass = o.to,
                What::Volume => out.volume = o.to,
                What::FloatingScale => out.floating_scale = o.to,
            }
        }
    }
    out
}

/// [`physics_of`] for a block in its default state.
pub fn physics_of_name(id: &str) -> Physics {
    physics_of(id, &|_| None)
}

// --- floating materials ----------------------------------------------------------------------------------------------

/// Whether a block's floating material holds anything up (levitite, end stone; not the envelopes' `simple_drag`, whose
/// drag is measured and kept in `airship::drag`).
pub fn lifts(p: &Physics) -> bool {
    p.floating.is_some_and(|f| f.lift_strength.unwrap_or(0.0) > 0.0)
}

/// A block's lifting floating material and its scale, in its default state: one lookup in the table, for the tick's
/// walk over a ship's blocks.
pub fn lift_of(id: &str) -> Option<(&'static Floating, f64)> {
    let d = data_of(id)?;
    let f = floating(d.floating?)?;
    (f.lift_strength.unwrap_or(0.0) > 0.0).then(|| (f, d.floating_scale.unwrap_or(1.0)))
}

/// The force floating blocks put on a ship of mass `mass` moving at `velocity`: `held` is, for each lifting material
/// aboard, the material and its blocks' count (each times its `floating_scale`). Up, `lift_strength` mass units a block
/// (`assumed`: kpg is the mass unit; a material that `prevent_self_lift`s never holds more than the ship's weight), and
/// against the motion, strongly when slow (the `slow_*` frictions below `transition_speed`, the `fast_*` above it,
/// blended linearly between), in the share of the weight each material holds (`assumed`: a deceleration of that many
/// times the speed per second, scaled by gravity against standard 9.81 as `scale_friction_with_gravity` says).
pub fn floating_force(held: &[(&Floating, f64)], mass: f64, velocity: [f64; 3]) -> [f64; 3] {
    if held.is_empty() || !mass.is_finite() || mass <= 0.0 || !velocity.iter().all(|v| v.is_finite()) {
        return [0.0; 3];
    }
    let wanted: Vec<f64> = held.iter().map(|(f, n)| n.max(0.0) * f.lift_strength.unwrap_or(0.0).max(0.0)).collect();
    let capped: f64 = held.iter().zip(&wanted).filter(|((f, _), _)| f.prevent_self_lift).map(|(_, w)| w).sum();
    let scale = if capped > mass { mass / capped } else { 1.0 };
    let horizontal = (velocity[0] * velocity[0] + velocity[2] * velocity[2]).sqrt();
    let mut out = [0.0; 3];
    for ((f, _), wanted) in held.iter().zip(wanted) {
        let held = if f.prevent_self_lift { wanted * scale } else { wanted };
        if held <= 0.0 {
            continue;
        }
        let g = if f.scale_friction_with_gravity { GRAVITY / 9.81 } else { 1.0 };
        let transition = f.transition_speed.unwrap_or(1.0).max(1e-6);
        let resistance = |slow: Option<f64>, fast: Option<f64>, speed: f64| {
            let fast = fast.unwrap_or(0.0);
            let slow = slow.unwrap_or(fast);
            let k = (speed.abs() / transition).clamp(0.0, 1.0);
            (slow + (fast - slow) * k) * g
        };
        let kv = resistance(f.slow_vertical_friction, f.fast_vertical_friction, velocity[1]);
        let kh = resistance(f.slow_horizontal_friction, f.fast_horizontal_friction, horizontal);
        out[0] -= held * kh * velocity[0];
        out[1] += held * GRAVITY - held * kv * velocity[1];
        out[2] -= held * kh * velocity[2];
    }
    out
}

// --- water ---------------------------------------------------------------------------------------------------------

/// `assumed`: water weighs one mass unit a block (a `#sable:normal` block's mass, Sable's default), so a block floats
/// when it weighs less than its volume.
pub const WATER_DENSITY: f64 = 1.0;
/// `assumed`: the Cogtopia aeronautics core's `SUBMERGED_DRAG_COEFF`, the quadratic drag coefficient of a float.
pub const WATER_DRAG_COEFF: f64 = 1.0;
/// `assumed`: also a little drag linear in speed (per second, times the displaced water's mass), so a floating ship
/// settles instead of bobbing for ever at the speeds where the quadratic drag is nothing.
pub const WATER_LINEAR_DRAG: f64 = 0.5;
/// Vanilla: the surface of a water source with air above it is 8/9 of the way up its block (`FluidState.getOwnHeight`
/// of a full amount).
pub const WATER_TOP: f64 = 8.0 / 9.0;

/// A cell's fluid as the world reports it (`Level.getFluidState`), reduced to what the water rules read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellFluid {
    /// The fluid is in `#minecraft:water`: still or flowing water, a waterlogged block, kelp, seagrass, a bubble
    /// column, a mod's fluid tagged as water. Lava and other fluids are not (`assumed`: they don't buoy a ship).
    pub water: bool,
    /// `FluidState.getAmount`: 0 for no fluid, 8 for a source or falling fluid, 1 to 7 for flowing.
    pub amount: u8,
    /// `FluidState.getHeight(level, pos)` when the world gave it: a full block under the same fluid, else
    /// [`own_height`].
    pub height: Option<f32>,
}

/// `FluidState.getOwnHeight`: a fluid's amount over 9, so a source stands [`WATER_TOP`] high and flowing water of
/// amount 4 four ninths.
pub fn own_height(amount: u8) -> f64 {
    f64::from(amount.min(8)) / 9.0
}

/// The water surface in a cell at height `cell_y`: its bottom plus the fluid's height in it; `None` when the cell
/// holds no water.
pub fn water_surface(cell_y: i32, fluid: CellFluid) -> Option<f64> {
    if !fluid.water || fluid.amount == 0 {
        return None;
    }
    let height = match fluid.height.map(f64::from) {
        Some(h) if h.is_finite() => h.clamp(0.0, 1.0),
        _ => own_height(fluid.amount),
    };
    (height > 0.0).then(|| f64::from(cell_y) + height)
}

/// How much of a block whose centre is at height `centre_y` is under a water surface at `top` (`None`: no water there):
/// 0 to 1, the block taken as a unit cube kept upright (`assumed`: a turned block's submersion by its centre's height).
pub fn submerged(centre_y: f64, top: Option<f64>) -> f64 {
    match top {
        Some(top) if top.is_finite() && centre_y.is_finite() => (top - (centre_y - 0.5)).clamp(0.0, 1.0),
        _ => 0.0,
    }
}

/// The water's push on a block of `volume` with `fraction` of it under water: up, in newtons.
pub fn buoyancy(volume: f64, fraction: f64) -> f64 {
    let v = if volume.is_finite() { volume.max(0.0) } else { 0.0 };
    GRAVITY * WATER_DENSITY * v * fraction.clamp(0.0, 1.0)
}

/// The water's drag on a block of `volume`, `fraction` under water, moving at `velocity` through still water: against
/// the motion, `0.5 · ρ · Cd · V^(2/3) · |v|² · fraction` (the Cogtopia core's float drag) plus [`WATER_LINEAR_DRAG`].
pub fn water_drag(volume: f64, fraction: f64, velocity: [f64; 3]) -> [f64; 3] {
    let speed = (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2]).sqrt();
    let f = fraction.clamp(0.0, 1.0);
    if !speed.is_finite() || speed < 1e-9 || f == 0.0 || !volume.is_finite() || volume <= 0.0 {
        return [0.0; 3];
    }
    let area = volume.powf(2.0 / 3.0);
    let k = 0.5 * WATER_DENSITY * WATER_DRAG_COEFF * area * speed * f + WATER_LINEAR_DRAG * WATER_DENSITY * volume * f;
    velocity.map(|v| -k * v)
}

/// The depth at which a lone block of `mass` and `volume` floats: the share of it under water when its weight and
/// the water's push balance, or `None` when it sinks (heavier than the water it can displace).
pub fn floating_depth(mass: f64, volume: f64) -> Option<f64> {
    if volume <= 0.0 || mass < 0.0 {
        return None;
    }
    let share = mass / (WATER_DENSITY * volume);
    (share < 1.0).then_some(share)
}

// --- fragile ---------------------------------------------------------------------------------------------------------

/// `assumed`: the change of speed in one tick, in blocks a second, that breaks a ship's fragile blocks (`data`: leaves,
/// ice, melons, pumpkins, cactus, bamboo, lily pads are `#sable:fragile`): a hard landing or a crash, not a bump.
pub const FRAGILE_IMPACT: f64 = 6.0;

/// Whether a ship whose velocity went from `before` to `after` in one tick hit something hard enough to break its
/// fragile blocks.
pub fn breaks_fragile(before: [f64; 3], after: [f64; 3]) -> bool {
    let d: f64 = (0..3).map(|i| (after[i] - before[i]).powi(2)).sum::<f64>().sqrt();
    d.is_finite() && d >= FRAGILE_IMPACT
}

// --- the mod's tooltip words -------------------------------------------------------------------------------------------

/// The mass words of the mod's block tooltip (`simulated.tooltip.mass.*`, `docs`): by the data's mass steps.
pub fn mass_word(mass: f64) -> Option<&'static str> {
    Some(match mass {
        m if m <= 0.0 => "none",
        m if m <= 0.25 => "super_light",
        m if m <= 0.5 => "light",
        m if m < 2.0 => return None,
        m if m < 4.0 => "heavy",
        m if m < 1000.0 => "super_heavy",
        _ => "absurdly_heavy",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| pairs.iter().find(|(key, _)| *key == k).map(|(_, v)| (*v).to_owned())
    }

    #[test]
    fn the_table_is_sorted_and_every_floating_material_it_names_exists() {
        assert!(BLOCKS.windows(2).all(|w| w[0].id < w[1].id), "the generated table must stay sorted");
        for b in BLOCKS {
            if let Some(f) = b.floating {
                assert!(floating(f).is_some(), "{} names {f}", b.id);
            }
        }
        assert!(BLOCKS.len() > if WITH_SABLE { 500 } else { 40 });
    }

    #[test]
    fn masses_come_from_the_data_with_their_state_overrides_and_the_lab_wins() {
        // The data and the lab agree.
        assert_eq!(physics_of_name("minecraft:stone").mass, 2.0);
        assert_eq!(physics_of_name("minecraft:oak_planks").mass, 0.5);
        assert_eq!(physics_of_name("minecraft:iron_block").mass, 4.0);
        assert_eq!(physics_of_name("minecraft:white_wool").mass, 0.25);
        assert_eq!(physics_of_name("minecraft:oak_fence").mass, 0.25);
        assert_eq!(physics_of_name("minecraft:bedrock").mass, 1000.0);
        // Untagged blocks weigh Sable's default, as the lab weighed dirt and glass.
        assert_eq!(physics_of_name("minecraft:dirt").mass, 1.0);
        assert_eq!(physics_of_name("minecraft:glass").mass, 1.0);
        // Simulated's own rules (1.3.3): a docking connector weighs half when extended.
        assert_eq!(physics_of("simulated:docking_connector", &state(&[("extended", "true")])).mass, 0.5);
        assert_eq!(physics_of_name("minecraft:iron_chain").mass, physics_of_name("minecraft:chain").mass);
        assert_eq!(physics_of_name("aeronautics:adjustable_burner").mass, 4.0);
        assert_eq!(physics_of_name("minecraft:redstone_block").mass, 0.5);
        if !WITH_SABLE {
            // Only the mods' own rules: the rest keeps Sable's defaults (and the lab's weights above).
            assert_eq!(physics_of_name("minecraft:spruce_planks").mass, DEFAULT_MASS);
            return;
        }
        // A double slab weighs and displaces twice a slab.
        let slab = physics_of("minecraft:stone_slab", &state(&[("type", "bottom")]));
        let double = physics_of("minecraft:stone_slab", &state(&[("type", "double")]));
        assert_eq!((slab.mass, slab.volume), (1.0, 0.5));
        assert_eq!((double.mass, double.volume), (2.0, 1.0));
        // Where the lab weighed another number than the data, the lab wins.
        assert_eq!(data_of("minecraft:redstone_block").and_then(|d| d.mass), Some(4.0));
        // Simulated's entries in Sable's tags (1.3.3): handles and nameplates are super light.
        assert_eq!(physics_of_name("simulated:iron_handle").mass, 0.25);
        // Newer blocks.
        assert_eq!(physics_of_name("minecraft:pale_oak_planks").mass, 0.5);
    }

    #[test]
    fn slippery_sticky_bouncy_and_fragile_blocks_are_the_datas() {
        assert_eq!(physics_of_name("minecraft:stone").friction, DEFAULT_FRICTION);
        if !WITH_SABLE {
            assert!(!physics_of_name("minecraft:ice").fragile && physics_of_name("minecraft:ice").friction == DEFAULT_FRICTION);
            return;
        }
        assert_eq!(physics_of_name("minecraft:ice").friction, 0.0);
        assert_eq!(physics_of_name("minecraft:blue_ice").friction, 0.0);
        assert_eq!(physics_of_name("minecraft:honey_block").friction, 1.65);
        assert_eq!(physics_of_name("minecraft:stone").friction, DEFAULT_FRICTION);
        assert_eq!(physics_of_name("minecraft:slime_block").restitution, 0.5);
        assert_eq!(physics_of_name("aeronautics:white_envelope").restitution, 0.5);
        assert_eq!(physics_of_name("minecraft:stone").restitution, 0.0);
        assert!(physics_of_name("minecraft:oak_leaves").fragile && physics_of_name("minecraft:ice").fragile);
        assert!(!physics_of_name("minecraft:stone").fragile);
    }

    #[test]
    fn levitite_and_end_stone_float_and_the_envelopes_only_drag() {
        let lev = physics_of_name("aeronautics:levitite");
        assert!(lifts(&lev) && lev.floating.unwrap().lift_strength == Some(10.0));
        assert_eq!(lifts(&physics_of_name("minecraft:end_stone_bricks")), WITH_SABLE);
        let env = physics_of_name("aeronautics:white_envelope");
        assert!(!lifts(&env) && env.floating.map(|f| f.id) == Some("aeronautics:simple_drag") && env.floating_scale == 0.33);
        assert!(!lifts(&physics_of_name("minecraft:stone")));
        assert_eq!(lift_of("aeronautics:pearlescent_levitite").map(|(f, s)| (f.id, s)), Some(("aeronautics:levitite", 1.0)));
        assert!(lift_of("aeronautics:white_envelope").is_none() && lift_of("minecraft:stone").is_none());
    }

    #[test]
    fn floating_holds_its_lift_never_more_than_the_weight_and_resists_slow_motion() {
        let lev = floating("aeronautics:levitite").unwrap();
        let still = floating_force(&[(lev, 3.0)], 20.0, [0.0; 3]);
        assert!((still[1] - 20.0 * GRAVITY).abs() < 1e-9);
        assert!((floating_force(&[(lev, 1.0)], 20.0, [0.0; 3])[1] - 10.0 * GRAVITY).abs() < 1e-9);
        // Two materials share the cap.
        let end = Floating { id: "test:other", lift_strength: Some(2.0), ..*lev };
        let both = floating_force(&[(lev, 1.0), (&end, 100.0)], 20.0, [0.0; 3]);
        assert!((both[1] - 20.0 * GRAVITY).abs() < 1e-9);
        let slow = floating_force(&[(lev, 3.0)], 20.0, [0.5, 0.0, 0.0])[0] / 0.5;
        let fast = floating_force(&[(lev, 3.0)], 20.0, [6.0, 0.0, 0.0])[0] / 6.0;
        assert!(slow < 0.0 && fast < 0.0 && slow / fast > 10.0);
        assert_eq!(floating_force(&[], 20.0, [1.0; 3]), [0.0; 3]);
    }

    #[test]
    fn a_plank_floats_half_under_and_stone_sinks() {
        let plank = physics_of_name("minecraft:oak_planks");
        assert_eq!(floating_depth(plank.mass, plank.volume), Some(0.5));
        let stone = physics_of_name("minecraft:stone");
        assert_eq!(floating_depth(stone.mass, stone.volume), None);
        // At half depth the push holds the plank's weight.
        let top = water_surface(62, still(None)).unwrap();
        let centre = top - 0.5 + 0.5; // its bottom half under the surface
        let f = submerged(centre, Some(top));
        assert!((f - 0.5).abs() < 1e-12);
        assert!((buoyancy(plank.volume, f) - plank.mass * GRAVITY).abs() < 1e-9);
        // A whole stone under water is pushed up by one unit of water, half its weight.
        assert!((buoyancy(stone.volume, 1.0) - stone.mass * GRAVITY / 2.0).abs() < 1e-9);
        assert_eq!(submerged(70.0, None), 0.0);
        assert_eq!(submerged(60.0, Some(top)), 1.0);
        assert_eq!(submerged(70.0, Some(top)), 0.0);
    }

    fn still(height: Option<f32>) -> CellFluid {
        CellFluid { water: true, amount: 8, height }
    }

    fn flowing(amount: u8) -> CellFluid {
        CellFluid { water: true, amount, height: None }
    }

    #[test]
    fn the_water_surface_is_the_fluids_own_height_in_its_cell() {
        // A source with air above: 8/9 up its block; under more water: the whole block.
        assert_eq!(water_surface(62, still(None)), Some(62.0 + WATER_TOP));
        assert_eq!(water_surface(62, still(Some(1.0))), Some(63.0));
        // Flowing water stands lower the further it has run: amount 4 is 4/9 of a block.
        assert_eq!(water_surface(62, flowing(4)), Some(62.0 + 4.0 / 9.0));
        assert_eq!(water_surface(62, flowing(1)), Some(62.0 + 1.0 / 9.0));
        // The world's height wins over the amount when it gave one.
        assert_eq!(water_surface(62, CellFluid { water: true, amount: 4, height: Some(1.0) }), Some(63.0));
        // No fluid, lava (not in `#minecraft:water`) and a nonsense height.
        assert_eq!(water_surface(62, CellFluid { water: true, amount: 0, height: None }), None);
        assert_eq!(water_surface(62, CellFluid { water: false, amount: 8, height: Some(8.0 / 9.0) }), None);
        assert_eq!(water_surface(62, CellFluid { water: true, amount: 8, height: Some(f32::NAN) }), Some(62.0 + WATER_TOP));
        assert_eq!(own_height(8), WATER_TOP);
    }

    #[test]
    fn a_plank_floats_lower_in_flowing_water_than_in_still_water() {
        // The floor of a plank raft floats half under the surface (its weight is half its volume's water), so it sits
        // where the surface is, less half a block: in a source cell at 62 and in flowing water of amount 4 there.
        let plank = physics_of_name("minecraft:oak_planks");
        let depth = floating_depth(plank.mass, plank.volume).unwrap();
        let floor = |surface: f64| surface - depth;
        let still_top = water_surface(62, still(None)).unwrap();
        let flowing_top = water_surface(62, flowing(4)).unwrap();
        assert!(floor(still_top) > floor(flowing_top));
        assert!((floor(still_top) - floor(flowing_top) - 4.0 / 9.0).abs() < 1e-12);
        // At those floors the push holds the plank's weight in both.
        for top in [still_top, flowing_top] {
            let centre = floor(top) + 0.5;
            assert!((buoyancy(plank.volume, submerged(centre, Some(top))) - plank.mass * GRAVITY).abs() < 1e-9);
        }
    }

    #[test]
    fn water_drag_opposes_motion_and_grows_with_speed() {
        let d1 = water_drag(1.0, 1.0, [0.0, -1.0, 0.0]);
        let d2 = water_drag(1.0, 1.0, [0.0, -2.0, 0.0]);
        assert!(d1[1] > 0.0 && d2[1] > 2.0 * d1[1]);
        assert_eq!(water_drag(1.0, 0.0, [1.0; 3]), [0.0; 3]);
        assert_eq!(water_drag(1.0, 1.0, [0.0; 3]), [0.0; 3]);
    }

    #[test]
    fn a_hard_crash_breaks_fragile_blocks_and_a_bump_does_not() {
        assert!(breaks_fragile([0.0, -8.0, 0.0], [0.0, 0.0, 0.0]));
        assert!(!breaks_fragile([0.0, -2.0, 0.0], [0.0, 0.0, 0.0]));
        assert!(!breaks_fragile([f64::NAN; 3], [0.0; 3]));
    }

    #[test]
    fn the_mass_words_follow_the_steps() {
        assert_eq!(mass_word(0.25), Some("super_light"));
        assert_eq!(mass_word(0.5), Some("light"));
        assert_eq!(mass_word(1.0), None);
        assert_eq!(mass_word(2.0), Some("heavy"));
        assert_eq!(mass_word(4.0), Some("super_heavy"));
        assert_eq!(mass_word(1000.0), Some("absurdly_heavy"));
        assert_eq!(mass_word(0.0), Some("none"));
    }
}
