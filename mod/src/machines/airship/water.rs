//! Water under a ship: each of its blocks in water is pushed up by the water it displaces and braked by it
//! (`rules::airship_physics`: a block's `sable:volume` from the data, water weighing one mass unit a block, the
//! Cogtopia aeronautics core's float drag). Called once a tick for each ship, right after `apply_forces` (it reads the world, which `apply_forces` has no host for).
//!
//! The world's water is read with `Host::block` (water, the plants that live in it, a bubble column) and the
//! `waterlogged` property, a cell at a time, and remembered per level for [`REFRESH`] ticks, so a ship at rest asks
//! the world nothing and a moving one asks only for the cells it has newly entered.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use cogtopia_physics_api::ForceSink;
use create_kinetics::rules::airship_physics as physics;
use glam::{DQuat, DVec3};
use sable_core::SableWorld;

use super::Ship;
use crate::compat::Host;

/// `assumed`: how long a cell's water is remembered, in ticks (water rarely changes under a ship).
const REFRESH: i64 = 20;
/// `assumed`: the most cells remembered per level before the memory starts over.
const MAX_CELLS: usize = 65_536;

#[derive(Default)]
struct Seen {
    at: i64,
    cells: HashMap<[i32; 3], bool>,
}

static SEEN: LazyLock<Mutex<HashMap<String, Seen>>> = LazyLock::new(Mutex::default);

fn wet(host: &dyn Host, seen: &mut Seen, cell: [i32; 3]) -> bool {
    if let Some(w) = seen.cells.get(&cell) {
        return *w;
    }
    let name = host.block(cell);
    let w = match name.as_str() {
        "" | "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" => false,
        _ if physics::holds_water(&name, false) => true,
        _ => host.block_property(cell, "waterlogged").as_deref() == Some("true"),
    };
    seen.cells.insert(cell, w);
    w
}

/// The water surface over the block whose centre is in `cell`: in it, or in the cell under it.
fn surface(host: &dyn Host, seen: &mut Seen, cell: [i32; 3]) -> Option<f64> {
    if wet(host, seen, cell) {
        let above = wet(host, seen, [cell[0], cell[1] + 1, cell[2]]);
        return Some(physics::water_top(cell[1], above));
    }
    let below = [cell[0], cell[1] - 1, cell[2]];
    wet(host, seen, below).then(|| physics::water_top(below[1], false))
}

/// Pushes the ship up and brakes it where its blocks are in water; true when any is.
pub(super) fn apply(host: &dyn Host, world: &mut SableWorld, ship: &Ship, position: DVec3, rotation: DQuat, now: i64) -> bool {
    let body = ship.body;
    let Some(state) = world.state(body) else { return false };
    let com = world.centre_of_mass(body).unwrap_or(position);
    let mut levels = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let seen = levels.entry(ship.dimension.clone()).or_default();
    if now - seen.at >= REFRESH || seen.cells.len() > MAX_CELLS {
        seen.cells.clear();
        seen.at = now;
    }
    let mut any = false;
    for block in &ship.moving.blocks {
        let local = DVec3::new(f64::from(block.local[0]), f64::from(block.local[1]), f64::from(block.local[2])) + DVec3::splat(0.5);
        let centre = position + rotation * local;
        let cell = [centre.x.floor() as i32, centre.y.floor() as i32, centre.z.floor() as i32];
        let fraction = physics::submerged(centre.y, surface(host, seen, cell));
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
