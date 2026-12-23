//! Aeronautics' Levitite Blend (`aeronautics:levitite_blend`): the fluid that crystallises into Levitite.
//!
//! From its ponder (`docs`): "Levitite Blend can be crystallized into Levitite"; "This process requires heat"; "Nearby
//! heat sources can also start the crystallization process"; "After the reaction is started, the crystal will spread
//! throughout the entire fluid"; "When certain blocks are used to cast Levitite... they will be destroyed during the
//! crystallization process". The heat sources and the mould blocks are the mod's tags (`data`):
//! `#aeronautics:levitite_catalyzer` (lit campfire, magma, torches, a lit blaze burner, fire),
//! `#aeronautics:levitite_adjacent_catalyzer` (netherrack, coal blocks), their soul twins (which make Pearlescent
//! Levitite, the advancement "Crystallize Levitite Blend into Pearlescent Levitite"), `#aeronautics:levitite_breakable`
//! (clay, mud, packed mud, coarse dirt) and the item catalysts (`#aeronautics:levitite_catalyzer`, the ones not used
//! up: `#aeronautics:levitite_catalyzer_no_consume`).
//!
//! The blend is read as the game holds the fluid (`Level.getFluidState`): its source and its flowing form
//! (`aeronautics:flowing_levitite_blend`), told apart by the fluid's own source flag.
//!
//! `assumed`, for the README: a heat source starts it within [`NEARBY`] blocks (any direction, a cube), an "adjacent"
//! one only touching a face; the crystal spreads one block a step, a step every [`STEP_TICKS`] ticks, through face
//! neighbours, at most [`MAX_CELLS`] blocks; a source block becomes a crystal and flowing blend vanishes; a mould block
//! touching a new crystal breaks without drops; the catalyst that starts a reaction decides its crystal for the whole body.

pub const BLEND: &str = "aeronautics:levitite_blend";
/// The blend's flowing form (Horizon names a world fluid's flowing form `<namespace>:flowing_<path>`).
pub const FLOWING_BLEND: &str = "aeronautics:flowing_levitite_blend";
pub const LEVITITE: &str = "aeronautics:levitite";
pub const PEARLESCENT: &str = "aeronautics:pearlescent_levitite";
/// How far a heat source reaches the blend (a cube of this radius round it).
pub const NEARBY: i32 = 1;
/// Ticks between two steps of the crystal's spread.
pub const STEP_TICKS: i64 = 4;
/// The most blocks one reaction turns.
pub const MAX_CELLS: usize = 4096;

/// What a reaction makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Crystal {
    Levitite,
    Pearlescent,
}

impl Crystal {
    pub fn block(self) -> &'static str {
        match self {
            Crystal::Levitite => LEVITITE,
            Crystal::Pearlescent => PEARLESCENT,
        }
    }
}

/// How a block starts the reaction: from nearby (heat) or only touching a face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Nearby,
    Touching,
}

/// `#aeronautics:levitite_catalyzer` and its soul twin; a campfire only lit (`lit` is its state).
pub fn heat_source(name: &str, lit: bool) -> Option<Crystal> {
    match name {
        "minecraft:campfire" => lit.then_some(Crystal::Levitite),
        "minecraft:soul_campfire" => lit.then_some(Crystal::Pearlescent),
        "minecraft:magma_block" | "minecraft:torch" | "minecraft:wall_torch" | "create:lit_blaze_burner"
        | "minecraft:fire" => Some(Crystal::Levitite),
        "minecraft:soul_torch" | "minecraft:soul_wall_torch" | "minecraft:soul_fire" => Some(Crystal::Pearlescent),
        _ => None,
    }
}

/// `#aeronautics:levitite_adjacent_catalyzer` (netherrack, `#c:storage_blocks/coal`) and its soul twin
/// (`#minecraft:soul_fire_base_blocks`).
pub fn touching_source(name: &str) -> Option<Crystal> {
    match name {
        "minecraft:netherrack" | "minecraft:coal_block" => Some(Crystal::Levitite),
        "minecraft:soul_sand" | "minecraft:soul_soil" => Some(Crystal::Pearlescent),
        _ => None,
    }
}

/// What a block does to blend near it, and how near it must be.
pub fn catalyst(name: &str, lit: bool) -> Option<(Crystal, Reach)> {
    heat_source(name, lit).map(|c| (c, Reach::Nearby)).or_else(|| touching_source(name).map(|c| (c, Reach::Touching)))
}

/// A block that might start a reaction: worth a look when it appears.
pub fn may_catalyse(name: &str) -> bool {
    catalyst(name, true).is_some()
}

/// `#aeronautics:levitite_breakable`: mould blocks a new crystal breaks.
pub fn breakable(name: &str) -> bool {
    matches!(name, "minecraft:clay" | "minecraft:mud" | "minecraft:packed_mud" | "minecraft:coarse_dirt")
}

/// What starting a reaction does to the catalyst item used on the blend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spend {
    /// `#aeronautics:levitite_catalyzer_no_consume`: torches and campfires stay.
    Keep,
    /// Flint and steel wears by one use, as lighting a fire wears it (`assumed`: how its use is consumed).
    Wear,
    /// A fire charge is used up, one from the stack (`assumed`: likewise).
    UseUp,
}

/// `#aeronautics:levitite_catalyzer` items (and `#aeronautics:levitite_soul_catalyzer`, for Pearlescent Levitite), and
/// what a click spends of them.
pub fn catalyst_item(item: &str) -> Option<(Crystal, Spend)> {
    match item {
        "minecraft:flint_and_steel" => Some((Crystal::Levitite, Spend::Wear)),
        "minecraft:fire_charge" => Some((Crystal::Levitite, Spend::UseUp)),
        "minecraft:torch" | "minecraft:campfire" => Some((Crystal::Levitite, Spend::Keep)),
        "minecraft:soul_torch" | "minecraft:soul_campfire" => Some((Crystal::Pearlescent, Spend::Keep)),
        _ => None,
    }
}

/// Whether a fluid (its registry id, as `Level.getFluidState` names it) is Levitite Blend, still or flowing.
pub fn is_blend_fluid(fluid: &str) -> bool {
    fluid == BLEND || fluid == FLOWING_BLEND
}

/// What a fluid cell is to a reaction: `Some(true)` a blend source, `Some(false)` flowing (or falling) blend, `None`
/// not blend. `fluid` is the fluid's id, `source` the game's `FluidState.isSource`.
pub fn blend_cell(fluid: &str, source: bool) -> Option<bool> {
    is_blend_fluid(fluid).then_some(source)
}

pub type Pos = [i32; 3];

const FACES: [Pos; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

pub fn faces(p: Pos) -> impl Iterator<Item = Pos> {
    FACES.into_iter().map(move |d| [p[0] + d[0], p[1] + d[1], p[2] + d[2]])
}

/// The cells a catalyst at `at` reaches: face neighbours when touching, the cube round it when nearby.
pub fn reached(at: Pos, reach: Reach) -> Vec<Pos> {
    match reach {
        Reach::Touching => faces(at).collect(),
        Reach::Nearby => {
            let mut out = Vec::new();
            for dx in -NEARBY..=NEARBY {
                for dy in -NEARBY..=NEARBY {
                    for dz in -NEARBY..=NEARBY {
                        if (dx, dy, dz) != (0, 0, 0) {
                            out.push([at[0] + dx, at[1] + dy, at[2] + dz]);
                        }
                    }
                }
            }
            out
        }
    }
}

/// What one cell of a reaction becomes: a source block a crystal, flowing blend nothing (air).
pub fn turns_into(source: bool, crystal: Crystal) -> Option<&'static str> {
    source.then(|| crystal.block())
}

/// One step of the spread: the blend cells next to the `frontier` not yet `seen` (marked seen), the next frontier.
/// `is_blend` reads the world. Stops growing at [`MAX_CELLS`].
pub fn spread(frontier: &[Pos], seen: &mut std::collections::HashSet<Pos>, is_blend: impl Fn(Pos) -> bool) -> Vec<Pos> {
    let mut next = Vec::new();
    for &p in frontier {
        for q in faces(p) {
            if seen.len() >= MAX_CELLS {
                return next;
            }
            if !seen.contains(&q) && is_blend(q) {
                seen.insert(q);
                next.push(q);
            }
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn heat_starts_it_from_nearby_and_netherrack_only_touching() {
        assert_eq!(catalyst("minecraft:torch", false), Some((Crystal::Levitite, Reach::Nearby)));
        assert_eq!(catalyst("minecraft:campfire", true), Some((Crystal::Levitite, Reach::Nearby)));
        assert_eq!(catalyst("minecraft:campfire", false), None, "an unlit campfire gives no heat");
        assert_eq!(catalyst("minecraft:soul_fire", false), Some((Crystal::Pearlescent, Reach::Nearby)));
        assert_eq!(catalyst("minecraft:netherrack", false), Some((Crystal::Levitite, Reach::Touching)));
        assert_eq!(catalyst("minecraft:soul_soil", false), Some((Crystal::Pearlescent, Reach::Touching)));
        assert_eq!(catalyst("minecraft:stone", true), None);
        assert_eq!(reached([0, 0, 0], Reach::Touching).len(), 6);
        assert_eq!(reached([0, 0, 0], Reach::Nearby).len(), 26);
        assert!(reached([0, 0, 0], Reach::Nearby).contains(&[1, 1, 1]), "a diagonal neighbour is nearby");
    }

    #[test]
    fn the_crystal_spreads_through_the_whole_connected_fluid_and_no_further() {
        // A pool of 3 × 1 × 3 blend and one separate cell two blocks away.
        let blend: HashSet<Pos> =
            (0..3).flat_map(|x| (0..3).map(move |z| [x, 0, z])).chain(std::iter::once([5, 0, 0])).collect();
        let mut seen = HashSet::from([[0, 0, 0]]);
        let mut frontier = vec![[0, 0, 0]];
        let mut steps = 0;
        while !frontier.is_empty() {
            frontier = spread(&frontier, &mut seen, |p| blend.contains(&p));
            steps += 1;
        }
        assert_eq!(seen.len(), 9, "the whole pool, not the separate cell");
        assert!(!seen.contains(&[5, 0, 0]));
        assert_eq!(steps, 5, "corner to corner is four steps, and one finds nothing more");
    }

    #[test]
    fn sources_crystallise_flowing_blend_vanishes_and_moulds_break() {
        assert_eq!(turns_into(true, Crystal::Levitite), Some(LEVITITE));
        assert_eq!(turns_into(true, Crystal::Pearlescent), Some(PEARLESCENT));
        assert_eq!(turns_into(false, Crystal::Levitite), None);
        assert!(breakable("minecraft:clay") && breakable("minecraft:coarse_dirt"));
        assert!(!breakable("minecraft:dirt"));
        assert_eq!(catalyst_item("minecraft:flint_and_steel"), Some((Crystal::Levitite, Spend::Wear)));
        assert_eq!(catalyst_item("minecraft:fire_charge"), Some((Crystal::Levitite, Spend::UseUp)));
        assert_eq!(catalyst_item("minecraft:campfire"), Some((Crystal::Levitite, Spend::Keep)));
        assert_eq!(catalyst_item("minecraft:soul_torch"), Some((Crystal::Pearlescent, Spend::Keep)));
        assert_eq!(catalyst_item("minecraft:stick"), None);
    }

    #[test]
    fn the_blend_is_read_from_its_fluid_state_source_or_flowing() {
        assert_eq!(blend_cell(BLEND, true), Some(true));
        assert_eq!(blend_cell(FLOWING_BLEND, false), Some(false), "flowing blend vanishes when the crystal reaches it");
        assert_eq!(blend_cell("minecraft:water", true), None);
        assert_eq!(blend_cell("minecraft:empty", false), None);
        // What each becomes.
        assert_eq!(blend_cell(BLEND, true).and_then(|source| turns_into(source, Crystal::Levitite)), Some(LEVITITE));
        assert_eq!(blend_cell(FLOWING_BLEND, false).and_then(|source| turns_into(source, Crystal::Levitite)), None);
    }

    #[test]
    fn a_reaction_stops_growing_at_its_limit() {
        let mut seen = HashSet::from([[0, 0, 0]]);
        let mut frontier = vec![[0, 0, 0]];
        for _ in 0..100 {
            frontier = spread(&frontier, &mut seen, |_| true);
        }
        assert!(seen.len() <= MAX_CELLS);
    }
}
