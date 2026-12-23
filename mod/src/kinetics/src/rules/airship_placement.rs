//! How Simulated's and Aeronautics' directional blocks stand when a player places them (the glue is
//! `machines/airship/joints.rs`). No game types.
//!
//! The states are the mods' own (`data`: their block state files); which way a click turns each block isn't published,
//! so every rule here is `assumed`, from what the block is:
//!
//! - a **Rope Connector** and a **Rope Winch** have their mounting plate at their back, so they stand on the face
//!   clicked: on a ceiling they hang;
//! - the other blocks that can face any way are placed as Create's kinetic blocks are: their front to the player, or
//!   away from a sneaking one;
//! - the **Steam Vent** faces the player level; the **Smart Propeller** hangs from a ceiling and pivots about the axis
//!   the player looks along; the **Physics Assembler** is placed as a lever is.

use super::airship_joints::{DOCKING, MAGNET, ROPE_CONNECTOR, ROPE_WINCH, SWIVEL};
use super::{airship, deployer};
use crate::{Axis, Dir};

pub const TORSION_SPRING: &str = "simulated:torsion_spring";
pub const MOUNTED_CANNON: &str = "aeronautics:mounted_potato_cannon";

/// A placement: the face clicked, where the player looks, where they look level, and whether they sneak.
#[derive(Clone, Copy, Debug)]
pub struct Click {
    pub face: Dir,
    pub look: Dir,
    pub level: Dir,
    pub sneaking: bool,
}

/// The state properties `block` is placed with, or `None` for a block this module doesn't place.
pub fn placed(block: &str, click: Click) -> Option<Vec<(&'static str, &'static str)>> {
    let bool_name = |b: bool| if b { "true" } else { "false" };
    let front = if click.sneaking { click.look } else { click.look.opposite() };
    Some(match block {
        ROPE_CONNECTOR | ROPE_WINCH => {
            // The shaft (and the connector's prongs) level on a wall; across the look on a floor or ceiling.
            let along = if click.face.axis() == Axis::Y { click.level.axis() == Axis::Z } else { click.face.axis() == Axis::Z };
            vec![("facing", click.face.name()), ("axis_along_first", bool_name(along))]
        }
        SWIVEL | TORSION_SPRING | DOCKING | MAGNET => vec![("facing", front.name())],
        MOUNTED_CANNON => {
            let (facing, along) = deployer::placement(click.look, click.level, click.sneaking);
            vec![("facing", facing.name()), ("axis_along_first", bool_name(along))]
        }
        airship::SMART_PROPELLER => vec![
            ("axis", if click.level.axis() == Axis::X { "x" } else { "z" }),
            ("ceiling", bool_name(click.face == Dir::Down)),
        ],
        airship::STEAM_VENT => vec![("facing", click.level.opposite().name())],
        airship::ASSEMBLER => {
            let (face, facing) = match click.face {
                Dir::Up => ("floor", click.level),
                Dir::Down => ("ceiling", click.level),
                wall => ("wall", wall),
            };
            vec![("face", face), ("facing", facing.name())]
        }
        b if airship::is_propeller(b) => vec![("facing", front.name())],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::fluid_valve::shaft_faces;

    const ALL: [Dir; 6] = [Dir::Down, Dir::Up, Dir::North, Dir::South, Dir::West, Dir::East];

    fn click(face: Dir, look: Dir, level: Dir) -> Click {
        Click { face, look, level, sneaking: false }
    }

    fn of<'a>(props: &'a [(&'static str, &'static str)], key: &str) -> &'a str {
        props.iter().find(|(k, _)| *k == key).unwrap().1
    }

    #[test]
    fn a_rope_connector_and_a_winch_stand_on_the_face_clicked_whatever_the_look() {
        for block in [ROPE_CONNECTOR, ROPE_WINCH] {
            for face in ALL {
                for look in ALL {
                    let p = placed(block, click(face, look, Dir::North)).unwrap();
                    assert_eq!(of(&p, "facing"), face.name());
                }
            }
        }
    }

    #[test]
    fn a_winchs_shaft_is_level_and_across_the_look() {
        for face in ALL {
            for level in [Dir::North, Dir::South, Dir::West, Dir::East] {
                let p = placed(ROPE_WINCH, click(face, level, level)).unwrap();
                let shaft = shaft_faces(face, of(&p, "axis_along_first") == "true")[0].axis();
                assert_ne!(shaft, Axis::Y, "{face:?} {level:?}");
                assert_ne!(shaft, face.axis());
                if face.axis() == Axis::Y {
                    assert_ne!(shaft, level.axis());
                }
            }
        }
    }

    #[test]
    fn the_other_blocks_face_the_player_or_away_when_sneaking() {
        for block in [SWIVEL, TORSION_SPRING, DOCKING, MAGNET, airship::PROPELLERS[0], airship::PROPELLER_BEARING, airship::GYRO_BEARING, MOUNTED_CANNON] {
            let c = click(Dir::Up, Dir::Down, Dir::West);
            assert_eq!(of(&placed(block, c).unwrap(), "facing"), "up", "{block}");
            assert_eq!(of(&placed(block, Click { sneaking: true, ..c }).unwrap(), "facing"), "down", "{block}");
            assert_eq!(of(&placed(block, click(Dir::Down, Dir::Up, Dir::West)).unwrap(), "facing"), "down", "{block}");
        }
    }

    #[test]
    fn the_blocks_with_fewer_ways_take_only_values_they_have() {
        for face in ALL {
            for level in [Dir::North, Dir::South, Dir::West, Dir::East] {
                let c = click(face, level, level);
                let p = placed(airship::SMART_PROPELLER, c).unwrap();
                assert_eq!(of(&p, "ceiling") == "true", face == Dir::Down);
                assert!(["x", "z"].contains(&of(&p, "axis")));
                for block in [airship::STEAM_VENT, airship::ASSEMBLER] {
                    let p = placed(block, c).unwrap();
                    assert!(!["up", "down"].contains(&of(&p, "facing")), "{block} {face:?}");
                }
            }
        }
        assert_eq!(placed(airship::BURNER, click(Dir::Up, Dir::Down, Dir::North)), None);
    }
}
