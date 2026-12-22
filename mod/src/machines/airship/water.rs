//! Water under a ship: each of its blocks in water is pushed up by the water it displaces and braked by it
//! (`rules::airship_physics`: a block's `sable:volume` from the data, water weighing one mass unit a block, the
//! Cogtopia aeronautics core's float drag). Called once a tick for each ship, right after `apply_forces` (it reads the world, which `apply_forces` has no host for).
//!
//! The world's water is read as the game holds it, `Level.getFluidState` (`LevelRef::fluid_state`): any fluid in
//! `#minecraft:water` counts (still or flowing water, a waterlogged block, kelp, seagrass, a bubble column, a mod's
//! water), at its own height in the cell (`FluidState.getHeight`, `LevelRef::fluid_height`), so flowing water buoys a
//! ship lower than still water; lava and other fluids don't buoy. A cell's surface is remembered per level for
//! [`REFRESH`] ticks, so a ship at rest asks the world nothing and a moving one asks only for the cells it has newly
//! entered.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use cogtopia_physics_api::ForceSink;
use create_kinetics::rules::airship_physics as physics;
use glam::{DQuat, DVec3};
use sable_core::SableWorld;

use super::Ship;
use crate::compat::{Host, LevelRef};

/// `assumed`: how long a cell's water is remembered, in ticks (water rarely changes under a ship).
const REFRESH: i64 = 20;
/// `assumed`: the most cells remembered per level before the memory starts over.
const MAX_CELLS: usize = 65_536;
/// `FluidTags.WATER`.
const WATER_TAG: &str = "minecraft:water";

#[derive(Default)]
struct Seen {
    at: i64,
    /// Each cell's water surface, `None` for a cell with no water.
    cells: HashMap<[i32; 3], Option<f64>>,
    /// Whether each fluid is in `#minecraft:water` (asked once a fluid per [`REFRESH`], as the tags can reload).
    water: HashMap<mod_api::FluidKey, bool>,
}

static SEEN: LazyLock<Mutex<HashMap<String, Seen>>> = LazyLock::new(Mutex::default);

fn is_water(host: &dyn mod_api::Host, fluid: mod_api::FluidKey) -> bool {
    let id = fluid.id(host);
    match host.fluid_in_tag(&id, WATER_TAG) {
        Some(tagged) => tagged,
        // The tags aren't loaded: vanilla's own two.
        None => matches!(id.as_str(), "minecraft:water" | "minecraft:flowing_water"),
    }
}

/// The water surface in `cell`, if it holds water.
fn surface_in(host: &dyn mod_api::Host, level: LevelRef, seen: &mut Seen, cell: [i32; 3]) -> Option<f64> {
    if let Some(s) = seen.cells.get(&cell) {
        return *s;
    }
    let s = level.fluid_state(host, cell).filter(|f| !f.is_empty()).and_then(|f| {
        let water = *seen.water.entry(f.fluid).or_insert_with(|| is_water(host, f.fluid));
        let height = if water { level.fluid_height(host, cell) } else { None };
        physics::water_surface(cell[1], physics::CellFluid { water, amount: f.amount, height })
    });
    seen.cells.insert(cell, s);
    s
}

/// The water surface over the block whose centre is in `cell`: in it, or in the cell under it.
fn surface(host: &dyn mod_api::Host, level: LevelRef, seen: &mut Seen, cell: [i32; 3]) -> Option<f64> {
    surface_in(host, level, seen, cell).or_else(|| surface_in(host, level, seen, [cell[0], cell[1] - 1, cell[2]]))
}

/// Pushes the ship up and brakes it where its blocks are in water; true when any is.
pub(super) fn apply(host: &dyn Host, world: &mut SableWorld, ship: &Ship, position: DVec3, rotation: DQuat, now: i64) -> bool {
    let body = ship.body;
    let Some(state) = world.state(body) else { return false };
    let Some(level) = host.level(&ship.dimension) else { return false };
    let base = host.new_host();
    let com = world.centre_of_mass(body).unwrap_or(position);
    let mut levels = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let seen = levels.entry(ship.dimension.clone()).or_default();
    if now - seen.at >= REFRESH || seen.cells.len() > MAX_CELLS {
        seen.cells.clear();
        seen.water.clear();
        seen.at = now;
    }
    let mut any = false;
    for block in &ship.moving.blocks {
        let local = DVec3::new(f64::from(block.local[0]), f64::from(block.local[1]), f64::from(block.local[2])) + DVec3::splat(0.5);
        let centre = position + rotation * local;
        let cell = [centre.x.floor() as i32, centre.y.floor() as i32, centre.z.floor() as i32];
        let fraction = physics::submerged(centre.y, surface(base, level, seen, cell));
        if fraction <= 0.0 {
            continue;
        }
        let p = physics::physics_of(&block.state.name, &|k| block.state.get(k).map(str::to_owned));
        let up = physics::buoyancy(p.volume, fraction);
        // The block's own velocity, the ship's turn included, so the water damps a roll as well as a fall.
        let v = state.linear_velocity + state.angular_velocity.cross(centre - com);
        let drag = DVec3::from_array(physics::water_drag(p.volume, fraction, v.to_array()));
        let force = DVec3::new(0.0, up, 0.0) + drag;
        if force.length_squared() > 0.0 {
            world.apply_force_at(body, force, centre);
            any = true;
        }
    }
    drop(levels);
    if any {
        world.wake_body(body, false);
    }
    any
}
