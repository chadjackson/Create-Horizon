//! Building on a flying ship: a block placed against one of its blocks, or one of its blocks broken.
//!
//! A ship's real blocks live in its plot (`plot.rs`), so both are done there, on the player's behalf: a right click
//! with a block item on a face places that block in the plot cell in front of the face (the ship reads its plot again
//! and grows); a left click breaks the block in the plot, its drops going to the player. The plot's change then
//! rebuilds the ship's body, and splits it if it comes apart (`resync`). Clicks reach here from `structure_click.rs`,
//! which rays the player's look against the ships.
//!
//! On a live ship a right click is first made by a stand-in player in the plot (`use_block.rs`), which places a block
//! item as vanilla does; [`place`] is the fallback for a click the game refuses. `adapted`, for the README: here the
//! block is placed in its default state (no facing from the click), and only when the item's id is a block's
//! (redstone dust, seeds and the like don't place); breaking ignores the tool's speed: a
//! survival player breaks a block in `hits_for` left clicks (two a unit of hardness), and nothing unbreakable breaks.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use create_kinetics::{Dir, Pos};
use create_kinetics::rules::airship_plot as plots;
use create_kinetics::rules::drill;

use crate::compat::{Host, NativeInventoryKind};
use crate::util;

use super::{SHIPS, is_air, lock, ship_of_anchor};

/// The live plot cell of `local` on the ship drawn by `anchor`.
fn plot_cell(host: &dyn Host, anchor: Pos, local: Pos) -> Option<Pos> {
    let id = ship_of_anchor(host, anchor)?;
    let ships = lock(&SHIPS);
    let origin = ships.get(&id)?.plot.as_ref().filter(|p| p.live)?.origin;
    Some(plots::to_plot(origin, local))
}

/// A right click with a block item on the face `face` of the ship's block `local`: the block goes in front of it.
pub fn place(host: &mut dyn Host, anchor: Pos, local: Pos, face: Dir, who: u128) -> bool {
    let face = face.normal();
    let Some(player) = host.server_players().into_iter().find(|p| p.uuid == who) else { return false };
    let Some(held) = host.held_stack(who).filter(|s| s.count > 0) else { return false };
    let Some(state) = host.default_state(&held.item) else { return false };
    let target = [local[0] + face[0], local[1] + face[1], local[2] + face[2]];
    let Some(cell) = plot_cell(&*host, anchor, target) else { return false };
    if !is_air(&host.block(cell)) {
        return false;
    }
    let dimension = host.dimension();
    if !host.set_block(dimension, cell, state, 3) {
        return false;
    }
    if player.game_mode != util::CREATIVE {
        let mut used = held.clone();
        used.count -= 1;
        let new = (used.count > 0).then_some(used);
        let _ = host.set_inventory_slot_typed(who, NativeInventoryKind::Player, usize::from(player.selected_slot), Some(&held), new);
    }
    true
}

/// The left clicks a survival player needs on a block: two a unit of hardness, at least one (`assumed`).
pub fn hits_for(hardness: f32) -> Option<u32> {
    (hardness >= 0.0 && hardness.is_finite()).then(|| ((hardness * 2.0).ceil() as u32).max(1))
}

/// Who is breaking what, and how far along: (anchor, local, hits, game time of the last).
static BREAKING: LazyLock<Mutex<HashMap<u128, (Pos, Pos, u32, i64)>>> = LazyLock::new(Mutex::default);
/// Ticks between two clicks on the same block before its progress is lost.
const KEEP: i64 = 20;

/// A left click on the ship's block `local`: one hit, and the block breaks in the plot once it has had enough.
pub fn hit(host: &mut dyn Host, anchor: Pos, local: Pos, who: u128) -> bool {
    let Some(player) = host.server_players().into_iter().find(|p| p.uuid == who) else { return false };
    if player.game_mode == util::SPECTATOR {
        return false;
    }
    // A left click with the staff locks the ship (`joints/staff.rs`).
    if host.held_stack(who).is_some_and(|s| &*s.item == create_kinetics::rules::airship_joints::STAFF) {
        return false;
    }
    let Some(cell) = plot_cell(&*host, anchor, local) else { return false };
    let name = host.block(cell);
    if is_air(&name) || name == super::ANCHOR {
        return false;
    }
    let Some(needed) = hits_for(drill::hardness(&name)) else { return true };
    let now = util::game_time(&*host);
    let hits = {
        let mut breaking = BREAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = breaking.entry(who).or_insert((anchor, local, 0, now));
        if entry.0 != anchor || entry.1 != local || now - entry.3 > KEEP {
            *entry = (anchor, local, 0, now);
        }
        entry.2 += 1;
        entry.3 = now;
        entry.2
    };
    if player.game_mode != util::CREATIVE && hits < needed {
        return true;
    }
    BREAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&who);
    let creative = player.game_mode == util::CREATIVE;
    let tool = host.held_stack(who);
    super::leaving::breaking(host.new_server(), cell);
    let drops = host.destroy_block(cell, tool.as_ref(), !creative).unwrap_or_default();
    for stack in drops {
        let _ = host.give_stack(who, stack);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harder_blocks_take_more_clicks_and_unbreakable_ones_never_break() {
        assert_eq!(hits_for(0.0), Some(1));
        assert_eq!(hits_for(0.5), Some(1));
        assert_eq!(hits_for(1.5), Some(3));
        assert_eq!(hits_for(50.0), Some(100));
        assert_eq!(hits_for(-1.0), None);
    }
}
