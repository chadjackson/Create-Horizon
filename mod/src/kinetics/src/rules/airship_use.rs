//! Using a block of a flying ship, the rules (`machines/airship/use_block.rs` is the glue): where the stand-in player
//! that uses the block in the ship's plot stands and looks, and whether the real player is still near enough to keep a
//! menu of that block open. No game types.
//!
//! A flying ship's real blocks are in its plot (`airship_plot`), far from where it flies. A click on one of them is
//! made there by a connectionless player on the clicking player's behalf (`docs`: the blocks "remain completely
//! interactable"; how is `assumed`): it holds the player's stack, stands [`EYE_BACK`] blocks back from the point
//! clicked along the player's own look turned into the ship's frame (so a block placed faces the player as it would on
//! the ship), and its menu, if the block opens one, is opened for the player. The menu stays open while the player
//! stays within reach of the block where it really is on the ship, as vanilla's still-valid check asks.

/// `assumed`: how far back from the point clicked the stand-in's eye is, along the look (inside any reach).
pub const EYE_BACK: f64 = 1.5;

/// The workstation menu of a block that has a menu but no block entity, for the ones the game opens without a block.
/// (An enchanting table isn't one: its menu reads the bookshelves round it.)
pub fn station_menu(block: &str) -> Option<&'static str> {
    Some(match block {
        "minecraft:crafting_table" => "minecraft:crafting",
        "minecraft:loom" => "minecraft:loom",
        "minecraft:grindstone" => "minecraft:grindstone",
        "minecraft:cartography_table" => "minecraft:cartography_table",
        "minecraft:stonecutter" => "minecraft:stonecutter",
        "minecraft:smithing_table" => "minecraft:smithing",
        "minecraft:anvil" | "minecraft:chipped_anvil" | "minecraft:damaged_anvil" => "minecraft:anvil",
        _ => return None,
    })
}

/// `AnvilMenu.onTake`: the chance that a use wears an anvil.
pub const ANVIL_WEAR: f32 = 0.12;

/// `AnvilBlock.damage`: what a worn anvil becomes; `None` when it breaks.
pub fn worn_anvil(block: &str) -> Option<&'static str> {
    match block {
        "minecraft:anvil" => Some("minecraft:chipped_anvil"),
        "minecraft:chipped_anvil" => Some("minecraft:damaged_anvil"),
        _ => None,
    }
}

/// `Player.isWithinBlockInteractionRange`'s buffer for an open container's still-valid check.
pub const CONTAINER_BUFFER: f64 = 4.0;

/// Where the stand-in stands and looks, in the ship's frame (a plot is that frame moved by its origin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: [f64; 3],
    /// Vanilla yaw and pitch, degrees.
    pub yaw: f32,
    pub pitch: f32,
}

/// The stand-in's view of a click at `point` (on the face whose normal is `face`) by a player whose eye is at `eye`,
/// both in the ship's frame: it looks along the player's look, [`EYE_BACK`] blocks back from the point. An eye on the
/// point itself looks straight into the face.
pub fn fake_view(eye: [f64; 3], point: [f64; 3], face: [i32; 3]) -> View {
    let d = [point[0] - eye[0], point[1] - eye[1], point[2] - eye[2]];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let look = if length > 1e-6 && length.is_finite() {
        [d[0] / length, d[1] / length, d[2] / length]
    } else {
        [-f64::from(face[0]), -f64::from(face[1]), -f64::from(face[2])]
    };
    let eye = [0, 1, 2].map(|i| point[i] - look[i] * EYE_BACK);
    let (yaw, pitch) = yaw_pitch(look);
    View { eye, yaw, pitch }
}

/// The vanilla yaw and pitch (degrees) of a look of length 1 (`Entity.calculateViewVector`'s inverse).
pub fn yaw_pitch(look: [f64; 3]) -> (f32, f32) {
    let yaw = (-look[0]).atan2(look[2]).to_degrees();
    let pitch = (-look[1]).clamp(-1.0, 1.0).asin().to_degrees();
    (yaw as f32, pitch as f32)
}

/// How far a point is from a block's box (`AABB.distanceToSqr`'s root), the point given from the block's middle, in
/// the block's own frame (so a turned ship's block is measured as it is turned).
pub fn distance_to_block(from_middle: [f64; 3]) -> f64 {
    from_middle.iter().map(|v| (v.abs() - 0.5).max(0.0).powi(2)).sum::<f64>().sqrt()
}

/// `Player.isWithinBlockInteractionRange(pos, buffer)`: the box nearer than the reach and the buffer.
pub fn within(distance: f64, reach: f64, buffer: f64) -> bool {
    distance < reach + buffer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::nixie_tube::look_vector;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn stations_without_a_block_entity_have_a_menu_and_anvils_wear_in_two_steps() {
        assert_eq!(station_menu("minecraft:crafting_table"), Some("minecraft:crafting"));
        assert_eq!(station_menu("minecraft:damaged_anvil"), Some("minecraft:anvil"));
        assert_eq!(station_menu("minecraft:enchanting_table"), None);
        assert_eq!(station_menu("minecraft:chest"), None);
        assert_eq!(worn_anvil("minecraft:anvil"), Some("minecraft:chipped_anvil"));
        assert_eq!(worn_anvil("minecraft:chipped_anvil").and_then(worn_anvil), None);
    }

    #[test]
    fn the_stand_in_looks_where_the_player_looks_from_a_block_and_a_half_back() {
        // A player above and north of a block's top, looking down onto it.
        let view = fake_view([0.5, 3.0, -1.5], [0.5, 1.0, 0.5], [0, 1, 0]);
        let look = look_vector(view.yaw, view.pitch);
        let d = [0.0, -2.0, 2.0f64];
        let n = (8.0f64).sqrt();
        assert!((0..3).all(|i| close(look[i], d[i] / n)));
        let back = [0, 1, 2].map(|i| [0.5, 1.0, 0.5][i] - look[i] * EYE_BACK);
        assert!((0..3).all(|i| close(view.eye[i], back[i])));
        // Facing south (yaw 0), looking 45 degrees down.
        assert!(close(f64::from(view.yaw), 0.0) && close(f64::from(view.pitch), 45.0));
    }

    #[test]
    fn an_eye_on_the_point_looks_into_the_face() {
        let view = fake_view([1.0, 0.5, 0.5], [1.0, 0.5, 0.5], [1, 0, 0]);
        assert!(close(view.eye[0], 2.5) && close(view.eye[1], 0.5));
        // Looking west: yaw 90.
        assert!(close(f64::from(view.yaw), 90.0) && close(f64::from(view.pitch), 0.0));
    }

    #[test]
    fn yaw_and_pitch_turn_back_into_the_same_look() {
        for (yaw, pitch) in [(0.0f32, 0.0f32), (90.0, 10.0), (-135.0, -60.0), (170.0, 89.0)] {
            let (y, p) = yaw_pitch(look_vector(yaw, pitch));
            let a = look_vector(y, p);
            let b = look_vector(yaw, pitch);
            assert!((0..3).all(|i| close(a[i], b[i])), "{yaw} {pitch}");
        }
    }

    #[test]
    fn the_distance_is_to_the_blocks_box_and_a_menu_keeps_the_containers_buffer() {
        assert_eq!(distance_to_block([0.2, -0.4, 0.0]), 0.0);
        assert!(close(distance_to_block([3.5, 0.0, 0.0]), 3.0));
        assert!(close(distance_to_block([-1.5, 1.5, 0.0]), 2f64.sqrt()));
        // Survival reach 4.5: an open chest stays open up to 8.5 blocks from its box, not at 8.5.
        assert!(within(8.4, 4.5, CONTAINER_BUFFER));
        assert!(!within(8.5, 4.5, CONTAINER_BUFFER));
        // A click's own buffer is 1.
        assert!(within(5.0, 4.5, 1.0) && !within(5.6, 4.5, 1.0));
    }
}
