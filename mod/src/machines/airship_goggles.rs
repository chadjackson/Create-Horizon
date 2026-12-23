//! The goggle readouts of the airship blocks (Simulated, Aeronautics, Offroad): what a player wearing Engineer's
//! Goggles sees beside the crosshair when looking at a propeller, a burner or vent and its balloon, levitite, a Wheel
//! Mount or a sensor, in the world or on a flying ship. The lines are `create_kinetics::rules::airship_goggles`; this
//! reads the values and `goggles.rs` draws them in Create's box.
//!
//! **For the Aviator's Goggles** (`aeronautics:aviators_goggles`, another worker's port): [`GOGGLE_ITEMS`] already
//! names them, so [`wears_goggles`] is true once they exist and are worn; an item or hook of their own that wants the
//! lines calls [`airship_goggle_lines`] with what it aims at ([`aimed`]). Nothing else needs to change here.
//!
//! **Where the values come from:**
//! - in the world: the block's states and the client's copy of its block entity (its update tag), as Create's goggles
//!   read theirs: a propeller's speed, a burner's panel, a mount's tire; a balloon is searched through the client's
//!   blocks (`rules::airship::balloon`), at most twice a second;
//! - on a flying ship: the ship's anchor (its structure, its burners and propellers, the hot air of its balloons and its
//!   pose, `airship::ship_block`), rewritten every two seconds, so a reading may lag that much. A block's own entity
//!   lives in the ship's plot, far away, which a client hasn't loaded: a mount's tire and the sensors' switches aren't
//!   known there (`adapted`).
//! - `/airship goggles <x> <y> <z>` (operators) prints the same lines on the server, in English, for a block in the
//!   world or one a flying ship holds at that cell.

use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use create_kinetics::rules::airship as ship_rules;
use create_kinetics::rules::airship_goggles::{self as rules, BalloonReadout, Facts, Gas, Readout};
use create_kinetics::rules::goggles::{Lang, Line, plain};
use create_kinetics::rules::offroad;
use create_kinetics::rules::sensors::{self as sensor_rules, Frame};
use create_kinetics::{Dir, Pos};

use crate::compat::{Compound, EquipmentSlot, Hooks, Host};
use crate::util;

use super::airship::{self, ShipBlock};

/// The head items that show the readouts: Create's Engineer's Goggles and Aeronautics' Aviator's Goggles (`docs`: the
/// latter's tooltip says it shows what Create's goggles show).
pub const GOGGLE_ITEMS: [&str; 2] = ["create:goggles", "aeronautics:aviators_goggles"];

/// `assumed`: how long a block's readout is kept before it is read again (the goggles draw every frame).
const KEEP: Duration = Duration::from_millis(500);

/// Whether the local player wears goggles that show the readouts.
pub fn wears_goggles(host: &dyn Host) -> bool {
    host.equipment(EquipmentSlot::Head).is_some_and(|stack| GOGGLE_ITEMS.contains(&&*stack.item))
}

/// What the goggles look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A block in the world.
    World(Pos),
    /// The block at `local` of the ship drawn by the anchor at `anchor`.
    Ship { anchor: Pos, local: Pos },
}

/// The blocks with a readout. A cheap test on the id first: nearly every block looked at is none of them.
pub fn is_subject(block: &str) -> bool {
    let ns = block.split_once(':').map_or("", |(ns, _)| ns);
    if !matches!(ns, "aeronautics" | "simulated" | "offroad") {
        return false;
    }
    ship_rules::is_propeller(block)
        || ship_rules::is_lifter(block)
        || ship_rules::is_levitite(block)
        || block == offroad::WHEEL_MOUNT
        || matches!(block, sensor_rules::ALTITUDE | sensor_rules::VELOCITY | sensor_rules::GIMBAL | sensor_rules::OPTICAL)
}

/// The goggle lines of what `target` is, in `lang` (empty when it has none). The function the Aviator's Goggles call.
pub fn airship_goggle_lines(host: &dyn Host, lang: &Lang, target: Target) -> Vec<Line> {
    facts(host, target).map(|f| rules::goggle_lines(lang, &f)).unwrap_or_default()
}

/// What the local player aims at that has (or hides) a readout: a ship's block nearer than any real block, else a real
/// block with a readout. `Some((target, block))`; a ship's block with none still comes back (it hides what is behind).
pub fn aimed(host: &dyn Host, reach: f32) -> Option<(Target, String)> {
    if let Some(hit) = host.new_client().and_then(super::structure_click::aimed_structure)
        && host.block(hit.controller) == airship::ANCHOR
    {
        return Some((Target::Ship { anchor: hit.controller, local: hit.local }, hit.name));
    }
    let hit = host.raycast(reach)?;
    is_subject(&hit.block).then(|| (Target::World([hit.block_x, hit.block_y, hit.block_z]), hit.block))
}

/// The last readout the HUD asked for: kept for [`KEEP`].
static LAST: LazyLock<Mutex<Option<(Target, Instant, Option<Facts>)>>> = LazyLock::new(Mutex::default);

/// The goggle lines the HUD shows now: `None` when the player wears no goggles or aims at nothing of the airships,
/// `Some` (perhaps empty) when it does. Called by `goggles.rs` each frame.
pub fn hud_lines(host: &dyn Host, lang: &Lang, reach: f32) -> Option<Vec<Line>> {
    if !wears_goggles(host) {
        return None;
    }
    let (target, block) = aimed(host, reach)?;
    if !is_subject(&block) {
        return Some(Vec::new());
    }
    let now = Instant::now();
    let kept = LAST
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .filter(|(t, at, _)| *t == target && now.duration_since(*at) < KEEP)
        .map(|(_, _, f)| f.clone());
    let facts = match kept {
        Some(f) => f,
        None => {
            let f = facts(host, target);
            *LAST.lock().unwrap_or_else(PoisonError::into_inner) = Some((target, now, f.clone()));
            f
        }
    };
    Some(facts.map(|f| rules::goggle_lines(lang, &f)).unwrap_or_default())
}

// --- reading the block ----------------------------------------------------------------------------------------------

fn is_air(name: &str) -> bool {
    name.is_empty() || matches!(name, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

fn add(a: Pos, d: [i32; 3]) -> Pos {
    [a[0] + d[0], a[1] + d[1], a[2] + d[2]]
}

fn unit(d: Dir) -> [f64; 3] {
    d.normal().map(f64::from)
}

/// What the block at `target` says to the goggles.
pub fn facts(host: &dyn Host, target: Target) -> Option<Facts> {
    match target {
        Target::World(pos) => world_facts(host, pos),
        Target::Ship { anchor, local } => ship_facts(host, &airship::ship_block(host, anchor, local)?, local),
    }
}

/// A propeller's readout: its thrust along `direction`, its airflow and what it lifts.
fn propeller(block: &str, thrust: f64, rpm: f64, direction: [f64; 3]) -> Readout {
    Readout::Propeller {
        thrust,
        airflow: ship_rules::propeller_airflow(block, rpm),
        can_lift: rules::can_lift(thrust, direction, ship_rules::GRAVITY),
    }
}

/// A lifter's readout from its output now, its balloon's room and hot air (`None` in the world) and the height.
fn lifter(block: &str, output: f64, balloon: Option<(usize, Option<f64>)>, y: f64) -> Readout {
    let gas = if block == ship_rules::STEAM_VENT { Gas::Steam } else { Gas::HotAir };
    let balloon = balloon.map(|(volume, hot_air)| {
        // On a ship, what its hot air lifts; in the world, what the output would lift once the balloon filled.
        let air = hot_air.unwrap_or_else(|| output.min(volume as f64));
        BalloonReadout { volume, hot_air, lift: ship_rules::lift(air, y) / ship_rules::GRAVITY }
    });
    Readout::Lifter { gas, output, balloon }
}

fn levitite_lift() -> f64 {
    ship_rules::levitite().lift_strength.unwrap_or(0.0)
}

/// Whether a world cell stops a sensor's beam: anything with a collision shape (as `sensors.rs`).
fn blocks_beam(host: &dyn Host, at: Pos) -> bool {
    !is_air(&host.block(at)) && !host.block_collision(at).is_empty()
}

/// A sensor's readout, from where it is (`frame`) and, for the Optical Sensor, its beam's hit.
fn sensor(block: &str, frame: &Frame, facing: Option<Dir>, towards: bool, beam: Option<(String, f64)>) -> Option<Readout> {
    Some(match block {
        sensor_rules::ALTITUDE => {
            let y = frame.position[1] - 0.5;
            Readout::Altitude { height: y, pressure_percent: sensor_rules::air_pressure_percent(y) }
        }
        sensor_rules::VELOCITY => Readout::Velocity { speed: frame.speed_along(facing?), towards },
        sensor_rules::GIMBAL => {
            let (x, z) = sensor_rules::gimbal_angles(frame.rotation);
            Readout::Gimbal { x, z }
        }
        sensor_rules::OPTICAL => Readout::Optical { hit: beam },
        _ => return None,
    })
}

/// The block's facts in the world.
fn world_facts(host: &dyn Host, pos: Pos) -> Option<Facts> {
    let block = host.block(pos);
    if !is_subject(&block) {
        return None;
    }
    let prop = |key: &str| host.block_property(pos, key);
    let y = f64::from(pos[1]) + 0.5;
    let entity = host.mod_block_entity(pos);
    let rpm = entity.as_ref().map_or(0.0, |e| f64::from(crate::kinetic::speed(e)));
    let reversed = prop("reversed").as_deref() == Some("true");
    if ship_rules::is_propeller(&block) {
        let (thrust, direction) = if ship_rules::is_sail_bearing(&block) {
            let facing = util::facing(host, pos, "facing").unwrap_or(Dir::Up);
            let cell = |at: Pos| Some(host.block(at)).filter(|b| !is_air(b));
            let sails = ship_rules::propeller_sails_by(&cell, pos, facing);
            let direction = if block == ship_rules::GYRO_BEARING {
                ship_rules::gyro_thrust_direction(unit(facing), false).unwrap_or(unit(facing))
            } else {
                unit(facing)
            };
            (ship_rules::bearing_thrust(rpm, sails, reversed, 0.0, y + direction[1]), direction)
        } else if block == ship_rules::SMART_PROPELLER {
            let pivot = if prop("axis").as_deref() == Some("z") { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
            (ship_rules::propeller_thrust(&block, rpm, reversed, 0.0, y), ship_rules::smart_thrust_direction(pivot).unwrap_or([0.0, 1.0, 0.0]))
        } else {
            let facing = util::facing(host, pos, "facing").unwrap_or(Dir::Up);
            (ship_rules::propeller_thrust(&block, rpm, reversed, 0.0, y), unit(facing))
        };
        return Some(Facts {
            readout: propeller(&block, thrust, rpm, direction),
            kinetic: Some((airship::propeller_impact(&block), rpm as f32)),
        });
    }
    if ship_rules::is_lifter(&block) {
        // `assumed`: lit (a burner) or open (a vent) by its `powered` state, at its full setting; the redstone level that
        // scales it isn't known to a client.
        let on = prop("powered").as_deref() == Some("true");
        let full = if block == ship_rules::STEAM_VENT { airship::vent_output_at(host, pos) } else { airship::panel_output_at(host, pos, &block) };
        let output = if on { full } else { 0.0 };
        let balloon = world_balloon(host, pos).map(|v| (v, None));
        return Some(Facts { readout: lifter(&block, output, balloon, y), kinetic: None });
    }
    if ship_rules::is_levitite(&block) {
        return Some(Facts { readout: Readout::Floating { lift: levitite_lift() }, kinetic: None });
    }
    if block == offroad::WHEEL_MOUNT {
        let nbt = entity.as_ref().map(|e| &e.nbt);
        let tire = nbt.and_then(super::wheel_mount::tire_of);
        let suspension = nbt.map_or(offroad::DEFAULT_SUSPENSION, super::wheel_mount::suspension_of);
        return Some(Facts {
            readout: Readout::Wheel { tire, suspension },
            kinetic: Some((create_kinetics::rules::airship_config::current().wheel_mount_impact as f32, rpm as f32)),
        });
    }
    // A sensor in the world: still and level.
    let frame = Frame::still(pos);
    let facing = util::facing(host, pos, "facing");
    let towards = entity.as_ref().is_some_and(|e| util::boolean(&e.nbt, "Towards"));
    let beam = if block == sensor_rules::OPTICAL {
        let target = prop("target").unwrap_or_else(|| "wall".into());
        let look = sensor_rules::look_of(&target, facing.unwrap_or(Dir::North));
        let range = super::sensors::optical_range(entity.as_ref().map_or(&Compound::new(), |e| &e.nbt));
        sensor_rules::beam_cells(pos, look, range)
            .find(|(at, _)| blocks_beam(host, *at))
            .map(|(at, d)| (host.block(at), d))
    } else {
        None
    };
    Some(Facts { readout: sensor(&block, &frame, facing, towards, beam)?, kinetic: None })
}

/// The balloon above a burner or vent in the world: its room, searched through the client's blocks and kept a second.
fn world_balloon(host: &dyn Host, pos: Pos) -> Option<usize> {
    static KEPT: LazyLock<Mutex<Option<(Pos, Instant, Option<usize>)>>> = LazyLock::new(Mutex::default);
    let now = Instant::now();
    if let Some((at, when, room)) = *KEPT.lock().unwrap_or_else(PoisonError::into_inner)
        && at == pos
        && now.duration_since(when) < Duration::from_secs(1)
    {
        return room;
    }
    let r = ship_rules::balloon_range(&host.block(pos));
    let min = [pos[0] - r, pos[1] - r, pos[2] - r];
    let max = [pos[0] + r, pos[1] + r, pos[2] + r];
    let cell = |at: Pos| Some(host.block(at)).filter(|b| !is_air(b));
    let room = ship_rules::balloon_within(pos, min, max, r, &cell).map(|b| b.cells.len());
    *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = Some((pos, now, room));
    room
}

/// The block's facts on a flying ship.
fn ship_facts(host: &dyn Host, b: &ShipBlock, local: Pos) -> Option<Facts> {
    let block = b.state.name.as_str();
    if !is_subject(block) {
        return None;
    }
    let turn = |v: [f64; 3]| airship::rotate(b.rotation, v);
    let y = b.centre[1];
    let reversed = b.state.get("reversed") == Some("true");
    if ship_rules::is_propeller(block) {
        let (facing, rpm) = b.propeller.unwrap_or((Dir::Up, 0.0));
        let mut axis = turn(unit(facing));
        if block == ship_rules::SMART_PROPELLER {
            axis = ship_rules::smart_thrust_direction(axis).unwrap_or(axis);
        }
        let along = |d: [f64; 3]| (0..3).map(|i| b.velocity[i] * d[i]).sum::<f64>();
        let (thrust, direction) = if ship_rules::is_sail_bearing(block) {
            let push = if block == ship_rules::GYRO_BEARING {
                ship_rules::gyro_thrust_direction(axis, false).unwrap_or(axis)
            } else {
                axis
            };
            let sails = ship_rules::propeller_sails(&b.cells, local, facing);
            (ship_rules::bearing_thrust(rpm, sails, reversed, along(push), y + axis[1]), push)
        } else {
            (ship_rules::propeller_thrust(block, rpm, reversed, along(axis), y), axis)
        };
        return Some(Facts {
            readout: propeller(block, thrust, rpm, direction),
            kinetic: Some((airship::propeller_impact(block), rpm as f32)),
        });
    }
    if ship_rules::is_lifter(block) {
        // `adapted`: a vent's redstone level isn't kept with its ship's parts; on, it is counted at its full output.
        let output = b.burner.map_or(0.0, |(output, on)| if on { output } else { 0.0 });
        let balloon = b.balloon.map(|(room, air)| (room, Some(air)));
        return Some(Facts { readout: lifter(block, output, balloon, y), kinetic: None });
    }
    if ship_rules::is_levitite(block) {
        return Some(Facts { readout: Readout::Floating { lift: levitite_lift() }, kinetic: None });
    }
    if block == offroad::WHEEL_MOUNT {
        let tire = b.data.as_ref().and_then(super::wheel_mount::tire_of);
        let suspension = b.data.as_ref().map_or(offroad::DEFAULT_SUSPENSION, super::wheel_mount::suspension_of);
        return Some(Facts { readout: Readout::Wheel { tire, suspension }, kinetic: None });
    }
    let frame = Frame { position: b.centre, rotation: b.rotation, velocity: b.velocity };
    let facing = b.state.get("facing").and_then(Dir::from_name);
    let towards = b.data.as_ref().is_some_and(|d| util::boolean(d, "Towards"));
    let beam = if block == sensor_rules::OPTICAL {
        let look = sensor_rules::look_of(b.state.get("target").unwrap_or("wall"), facing.unwrap_or(Dir::North));
        ship_beam(host, b, local, look)
    } else {
        None
    };
    Some(Facts { readout: sensor(block, &frame, facing, towards, beam)?, kinetic: None })
}

/// An Optical Sensor's beam on a ship: through the ship's own cells along its look, and in the world from where it
/// really is, turned with the ship (`assumed`: sampled every quarter block); the nearer hit.
fn ship_beam(host: &dyn Host, b: &ShipBlock, local: Pos, look: Dir) -> Option<(String, f64)> {
    let range = super::sensors::optical_range(b.data.as_ref().unwrap_or(&Compound::new()));
    let own = sensor_rules::beam_cells(local, look, range)
        .find_map(|(at, d)| b.cells.get(&at).filter(|n| !is_air(n)).map(|n| (n.clone(), d)));
    let d = airship::rotate(b.rotation, unit(look));
    let from = sensor_rules::face_point(b.centre, d);
    let world = (1..=(range * 4.0) as i32).find_map(|k| {
        let t = f64::from(k) * 0.25;
        let at = [0, 1, 2].map(|i| (from[i] + d[i] * t).floor() as i32);
        blocks_beam(host, at).then(|| (host.block(at), (t - 0.25).max(0.0).floor()))
    });
    match (own, world) {
        (Some(a), Some(w)) => Some(if a.1 <= w.1 { a } else { w }),
        (a, w) => a.or(w),
    }
}

// --- `/airship goggles <x> <y> <z>` (server) -----------------------------------------------------------------------

/// The lines the goggles show for the block at a world cell, or for the ship's block there, as plain English text.
pub fn command(host: &dyn Host, rest: &str) -> String {
    let words: Vec<i32> = rest.split_whitespace().skip(1).filter_map(|w| w.parse().ok()).collect();
    let [x, y, z] = words[..] else { return "/airship goggles <x> <y> <z>".to_owned() };
    let pos = [x, y, z];
    let target = match airship::ship_cell_at(host.dimension(), pos) {
        Some((anchor, local)) => Target::Ship { anchor, local },
        None => Target::World(pos),
    };
    let lang = Lang::default();
    let lines = airship_goggle_lines(host, &lang, target);
    let head = match target {
        Target::World(_) => format!("goggles at {pos:?} ({}):", host.block(pos)),
        Target::Ship { anchor, local } => format!("goggles at {pos:?} (ship anchor {anchor:?}, local {local:?}):"),
    };
    let mut out = vec![head];
    if lines.is_empty() {
        out.push("  (nothing)".to_owned());
    }
    out.extend(lines.iter().map(|l| plain(l)));
    out.join("\n")
}

struct AirshipGoggles;

/// No hooks of its own: `goggles.rs` asks [`hud_lines`], `airship/mod.rs` [`command`].
pub fn hooks() -> Box<dyn Hooks> {
    Box::new(AirshipGoggles)
}

impl Hooks for AirshipGoggles {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_airship_blocks_with_a_readout_are_subjects() {
        for block in [
            "aeronautics:wooden_propeller",
            "aeronautics:smart_propeller",
            "aeronautics:propeller_bearing",
            "aeronautics:gyroscopic_propeller_bearing",
            "aeronautics:adjustable_burner",
            "aeronautics:steam_vent",
            "aeronautics:levitite",
            "aeronautics:pearlescent_levitite",
            "offroad:wheel_mount",
            "simulated:altitude_sensor",
            "simulated:velocity_sensor",
            "simulated:gimbal_sensor",
            "simulated:optical_sensor",
        ] {
            assert!(is_subject(block), "{block}");
        }
        for block in ["create:shaft", "minecraft:stone", "aeronautics:white_envelope", "simulated:laser_sensor", "simulated:physics_assembler"] {
            assert!(!is_subject(block), "{block}");
        }
    }

    #[test]
    fn a_lifter_in_the_world_lifts_what_its_output_would_fill() {
        // 500 hot air in a 27-cell balloon at sea level: 27 cells, 1.5 each.
        let Readout::Lifter { balloon: Some(b), .. } = lifter(ship_rules::BURNER, 500.0, Some((27, None)), 63.0) else {
            panic!()
        };
        assert!((b.lift - 27.0 * 1.5).abs() < 1e-6);
        // On a ship, what its hot air lifts.
        let Readout::Lifter { balloon: Some(b), gas, .. } = lifter(ship_rules::STEAM_VENT, 5000.0, Some((100, Some(10.0))), 63.0) else {
            panic!()
        };
        assert_eq!(gas, Gas::Steam);
        assert!((b.lift - 15.0).abs() < 1e-6);
    }

    #[test]
    fn a_propeller_pushing_up_says_what_it_lifts() {
        let Readout::Propeller { can_lift, airflow, .. } = propeller(ship_rules::PROPELLERS[0], 109.51, 64.0, [0.0, 1.0, 0.0]) else { panic!() };
        assert!((airflow - 6.4).abs() < 1e-9);
        assert!(can_lift.is_some_and(|m| (m - 10.0).abs() < 1e-9));
    }
}
