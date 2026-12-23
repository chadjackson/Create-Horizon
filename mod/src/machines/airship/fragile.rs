//! Fragile blocks (`#sable:fragile` in the data: leaves, ice, melons, pumpkins, cactus, bamboo, lily pads) break when
//! their ship crashes: a change of speed of [`physics::FRAGILE_IMPACT`] in one tick (`assumed`). Called after each
//! physics step with the ship's new velocity. On a live ship the block is broken in its plot (the ship then reads
//! itself again and rebuilds its body) and its drops fall where the block was in the world. The breaking waits for the
//! next level tick's start ([`flush`]), so no ship table is locked while the world changes.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::airship_physics as physics;
use create_kinetics::rules::airship_plot as plots;
use glam::{DQuat, DVec3};

use super::Ship;
use crate::compat::Host;
use crate::util;

/// Each ship's velocity after the last step.
static LAST: LazyLock<Mutex<HashMap<u64, [f64; 3]>>> = LazyLock::new(Mutex::default);
/// Blocks to break, by dimension: the plot cell and where the block was in the world.
static PENDING: LazyLock<Mutex<Vec<(String, [i32; 3], [f64; 3])>>> = LazyLock::new(Mutex::default);

/// Breaks the blocks [`after_step`] found, in this level: called at the start of its tick.
pub(super) fn flush(host: &mut dyn Host, dimension: &str) {
    let mine: Vec<_> = {
        let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
        if pending.is_empty() {
            return;
        }
        let (mine, rest): (Vec<_>, Vec<_>) = pending.drain(..).partition(|(d, _, _)| d == dimension);
        *pending = rest;
        mine
    };
    for (_, cell, at) in mine {
        super::leaving::breaking(host.new_server(), cell);
        let drops = host.destroy_block(cell, None, true).unwrap_or_default();
        for stack in drops {
            let _ = util::spawn_item(host, at, &stack, [0.0; 3], 10);
        }
    }
}

/// Notes the ship's fragile blocks for breaking if it has just crashed; forgets a ship gone with `velocity` `None`.
pub(super) fn after_step(id: u64, ship: &Ship, velocity: Option<[f64; 3]>, position: DVec3, rotation: DQuat) {
    let before = {
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        match velocity {
            Some(v) => last.insert(id, v),
            None => {
                last.remove(&id);
                return;
            }
        }
    };
    let (Some(before), Some(after)) = (before, velocity) else { return };
    if !physics::breaks_fragile(before, after) {
        return;
    }
    let Some(origin) = ship.plot.as_ref().filter(|p| p.live).map(|p| p.origin) else { return };
    let fragile: Vec<_> = ship
        .moving
        .blocks
        .iter()
        .filter(|b| physics::physics_of(&b.state.name, &|k| b.state.get(k).map(str::to_owned)).fragile)
        .map(|b| b.local)
        .collect();
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    for local in fragile {
        let at = position + rotation * (DVec3::new(f64::from(local[0]), f64::from(local[1]), f64::from(local[2])) + DVec3::splat(0.5));
        pending.push((ship.dimension.clone(), plots::to_plot(origin, local), at.to_array()));
    }
}
