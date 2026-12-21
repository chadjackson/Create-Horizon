//! What Engineer's Goggles (and Aeronautics' Aviator's Goggles) show for the airship blocks: the lines, from plain
//! values the glue (`machines/airship_goggles.rs`) reads off the block, its block entity or its ship. No game types.
//!
//! The words are the mods' own language keys (`docs`: Aeronautics' `aeronautics.propeller.thrust` "Thrust: %s",
//! `aeronautics.propeller.airflow`, `aeronautics.propeller.can_lift`, `aeronautics.lifting_gas.*`, the `aeronautics.unit.*`
//! units; Simulated's `simulated.altitude_sensor.*`, `simulated.gimbal_sensor.*`, the Display Link labels of the
//! Velocity and Optical Sensors, `simulated.tooltip.floating`; Offroad's `offroad.scroll_option.suspension_strength`).
//! The client's language has them (the package writes them, `tools/content_airship.py`); [`ENGLISH`] is the same
//! text for a caller with no language (the server's `/airship goggles`, the tests).
//!
//! Units (`docs`: the mods word mass and lift in `kpg` and force in `pN` with metric prefixes). `assumed`: one of this
//! port's mass units is 1 kpg (the mod shows lift and mass in the same unit, and levitite's lift of 10 is "10 kpg"), so
//! one of its newtons (a mass unit times a block a second squared) is 1 kpN; a value is written with the largest
//! prefix it reaches (pN under 1 kpN, MpN from 1000 kpN; kpg up to Mpg and Gpg); a cell of hot air is 1 m³.

use super::goggles::{AQUA, Builder, GOLD, GRAY, Lang, Line, RED, blank};
use super::goggles_kinetic::stress_impact_stats;

/// The English text of every key used here, as the mods' language files have it (`docs`).
pub const ENGLISH: &[(&str, &str)] = &[
    ("aeronautics.propeller.thrust", "Thrust: %s"),
    ("aeronautics.propeller.airflow", "Airflow: %s"),
    ("aeronautics.propeller.can_lift", "Can lift: %s"),
    ("aeronautics.generic.hot_air", "Hot Air"),
    ("aeronautics.lifting_gas.steam", "Steam"),
    ("aeronautics.lifting_gas.gas_output", "%s output: %s"),
    ("aeronautics.lifting_gas.balloon_volume", "Balloon volume: %s"),
    ("aeronautics.lifting_gas.fill", "Fill... %s"),
    ("aeronautics.lifting_gas.total_lift", "Total lift: %s"),
    ("aeronautics.lifting_gas.no_suitable_balloon", "No suitable balloon found"),
    ("aeronautics.unit.pn", "%s pN"),
    ("aeronautics.unit.kpn", "%s kpN"),
    ("aeronautics.unit.mpn", "%s MpN"),
    ("aeronautics.unit.gpn", "%s GpN"),
    ("aeronautics.unit.kpg", "%s kpg"),
    ("aeronautics.unit.mpg", "%s Mpg"),
    ("aeronautics.unit.gpg", "%s Gpg"),
    ("aeronautics.unit.meter_cubed", "%s m³"),
    ("aeronautics.unit.meters_per_second", "%s m/s"),
    ("simulated.tooltip.properties", "Properties:"),
    ("simulated.tooltip.floating", "Floating"),
    ("simulated.unit.floating", "%s kpg"),
    ("simulated.altitude_sensor.height", "Height: %s"),
    ("simulated.altitude_sensor.air_pressure", "Air Pressure: %s"),
    ("simulated.display_source.velocity_sensor.speed", "Relative Speed"),
    ("simulated.velocity_sensor.selection.away", "Away"),
    ("simulated.velocity_sensor.selection.towards", "Towards"),
    ("simulated.gimbal_sensor.x_angle", "X Angle: %s"),
    ("simulated.gimbal_sensor.z_angle", "Z Angle: %s"),
    ("simulated.display_source.optical_sensor.detected_block", "Detected Block"),
    ("simulated.display_source.optical_sensor.block_distance", "Block Distance"),
    ("simulated.unit.length_blocks", "Blocks"),
    ("offroad.scroll_option.suspension_strength", "Suspension Strength"),
];

/// Key `key` in the language, else in [`ENGLISH`], else the key itself.
fn get(lang: &Lang, key: &str) -> String {
    lang.get(key)
        .or_else(|| ENGLISH.iter().find(|(k, _)| *k == key).map(|(_, v)| (*v).to_owned()))
        .unwrap_or_else(|| key.to_owned())
}

/// `%s` filled with `args` in turn (the mods' keys use plain `%s` only).
fn fill(format: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = format;
    let mut next = args.iter();
    while let Some(at) = rest.find("%s") {
        out.push_str(&rest[..at]);
        out.push_str(next.next().copied().unwrap_or(""));
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out.replace("%%", "%")
}

/// Key `key` worded with `args`.
pub fn text(lang: &Lang, key: &str, args: &[&str]) -> String {
    fill(&get(lang, key), args)
}

/// A number as Create's goggles write it (two decimals at most, grouped thousands).
fn num(value: f64) -> String {
    super::goggles::number(value)
}

/// A force of `newtons` of this port (1 kpN each), with the largest metric prefix it reaches.
pub fn force(lang: &Lang, newtons: f64) -> String {
    let kpn = newtons.abs();
    let (key, value) = if kpn < 1.0 {
        ("aeronautics.unit.pn", kpn * 1000.0)
    } else if kpn < 1000.0 {
        ("aeronautics.unit.kpn", kpn)
    } else if kpn < 1.0e6 {
        ("aeronautics.unit.mpn", kpn / 1000.0)
    } else {
        ("aeronautics.unit.gpn", kpn / 1.0e6)
    };
    text(lang, key, &[&num(value)])
}

/// A mass (or lift) of `units` of this port's mass (1 kpg each).
pub fn mass(lang: &Lang, units: f64) -> String {
    let kpg = units.abs();
    let (key, value) = if kpg < 1000.0 {
        ("aeronautics.unit.kpg", kpg)
    } else if kpg < 1.0e6 {
        ("aeronautics.unit.mpg", kpg / 1000.0)
    } else {
        ("aeronautics.unit.gpg", kpg / 1.0e6)
    };
    text(lang, key, &[&num(value)])
}

/// A line `format` (`"Thrust: %s"`) with its label grey and its value aqua, as the goggles colour stats.
fn stat(lang: &Lang, key: &str, value: &str, tooltip: &mut Vec<Line>) {
    let format = get(lang, key);
    let line = match format.split_once("%s") {
        Some((before, after)) => Builder::new().text_in(GRAY, before).text_in(AQUA, value).text_in(GRAY, after),
        None => Builder::new().text_in(GRAY, format).text_in(GRAY, ": ").text_in(AQUA, value),
    };
    line.for_goggles(tooltip);
}

/// A label key with no `%s` of its own (a Display Link label) and its value: "Relative Speed: 3 m/s".
fn labelled(lang: &Lang, key: &str, value: &str, tooltip: &mut Vec<Line>) {
    Builder::new().text_in(GRAY, get(lang, key)).text_in(GRAY, ": ").text_in(AQUA, value).for_goggles(tooltip);
}

/// The gas a lifter gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gas {
    /// A Hot Air Burner's.
    HotAir,
    /// A Steam Vent's.
    Steam,
}

/// The balloon above a lifter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BalloonReadout {
    /// Its empty cells (1 m³ each).
    pub volume: usize,
    /// The hot air in it, in cells: on a flying ship, what it holds now; `None` in the world, where nothing fills it.
    pub hot_air: Option<f64>,
    /// What it lifts, in mass units (kpg): on a ship its hot air's lift, in the world what the lifter's output would
    /// lift once it filled (capped by the balloon's room).
    pub lift: f64,
}

/// What a block says to the goggles.
#[derive(Clone, Debug, PartialEq)]
pub enum Readout {
    /// A propeller or a propeller bearing: its thrust now (newtons, signed along where it pushes), the speed of the air
    /// it throws (blocks a second) and, when it pushes up, the weight it holds (mass units).
    Propeller { thrust: f64, airflow: f64, can_lift: Option<f64> },
    /// A Hot Air Burner or Steam Vent: its gas, what it gives now (cells of gas) and its balloon (`None`: none found).
    Lifter { gas: Gas, output: f64, balloon: Option<BalloonReadout> },
    /// A block that floats a ship (levitite): what one block holds up, in mass units.
    Floating { lift: f64 },
    /// A Wheel Mount: its tire's name (none: no tire) and its suspension strength.
    Wheel { tire: Option<String>, suspension: i32 },
    /// An Altitude Sensor: its height (blocks) and the air pressure there (percent).
    Altitude { height: f64, pressure_percent: i32 },
    /// A Velocity Sensor: its speed along its axis (blocks a second, signed), and whether it gives towards its motion.
    Velocity { speed: f64, towards: bool },
    /// A Gimbal Sensor: its tilt about each horizontal axis, in degrees.
    Gimbal { x: f64, z: f64 },
    /// An Optical Sensor: the block its beam meets (its name) and how far it is, blocks; `None` when nothing is in range.
    Optical { hit: Option<(String, f64)> },
}

/// A block's goggle facts: its readout and, for a kinetic block, its stress impact (su per RPM) and theoretical speed.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub readout: Readout,
    pub kinetic: Option<(f32, f32)>,
}

/// `assumed`: the share of a propeller's push that must point up (the cosine of its angle from straight up) for the
/// goggles to say what it can lift.
pub const LIFTING_COSINE: f64 = 0.7;

/// What a push of `thrust` newtons along `direction` (a unit vector, world axes) can hold up, in mass units, when it
/// points up enough to say ([`LIFTING_COSINE`]): its upward part over gravity.
pub fn can_lift(thrust: f64, direction: [f64; 3], gravity: f64) -> Option<f64> {
    let up = thrust * direction[1];
    let len = (direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2]).sqrt();
    (len > 1e-9 && up / (thrust.abs().max(1e-12) * len) >= LIFTING_COSINE && gravity > 0.0).then(|| up / gravity)
}

/// The goggle lines of a block with `facts`.
pub fn goggle_lines(lang: &Lang, facts: &Facts) -> Vec<Line> {
    let mut tooltip: Vec<Line> = Vec::new();
    match &facts.readout {
        Readout::Propeller { thrust, airflow, can_lift } => {
            stat(lang, "aeronautics.propeller.thrust", &force(lang, *thrust), &mut tooltip);
            let flow = text(lang, "aeronautics.unit.meters_per_second", &[&num(airflow.abs())]);
            stat(lang, "aeronautics.propeller.airflow", &flow, &mut tooltip);
            if let Some(lift) = can_lift {
                stat(lang, "aeronautics.propeller.can_lift", &mass(lang, *lift), &mut tooltip);
            }
        }
        Readout::Lifter { gas, output, balloon } => {
            let name = get(lang, match gas {
                Gas::HotAir => "aeronautics.generic.hot_air",
                Gas::Steam => "aeronautics.lifting_gas.steam",
            });
            let amount = text(lang, "aeronautics.unit.meter_cubed", &[&num(output.max(0.0))]);
            let format = get(lang, "aeronautics.lifting_gas.gas_output");
            // "%s output: %s": the gas's name, then the amount.
            let line = match format.split_once("%s") {
                Some((before, rest)) => {
                    let (middle, after) = rest.split_once("%s").unwrap_or((rest, ""));
                    Builder::new()
                        .text_in(GRAY, before)
                        .text_in(GOLD, name)
                        .text_in(GRAY, middle)
                        .text_in(AQUA, amount)
                        .text_in(GRAY, after)
                }
                None => Builder::new().text_in(GRAY, format),
            };
            line.for_goggles(&mut tooltip);
            match balloon {
                None => Builder::new()
                    .text_in(RED, get(lang, "aeronautics.lifting_gas.no_suitable_balloon"))
                    .for_goggles(&mut tooltip),
                Some(b) => {
                    let volume = text(lang, "aeronautics.unit.meter_cubed", &[&num(b.volume as f64)]);
                    stat(lang, "aeronautics.lifting_gas.balloon_volume", &volume, &mut tooltip);
                    if let Some(air) = b.hot_air {
                        let share = if b.volume == 0 { 0.0 } else { (air / b.volume as f64).clamp(0.0, 1.0) };
                        stat(lang, "aeronautics.lifting_gas.fill", &format!("{}%", (share * 100.0).round() as i64), &mut tooltip);
                    }
                    stat(lang, "aeronautics.lifting_gas.total_lift", &mass(lang, b.lift), &mut tooltip);
                }
            }
        }
        Readout::Floating { lift } => {
            Builder::new().text_in(GRAY, get(lang, "simulated.tooltip.properties")).for_goggles(&mut tooltip);
            Builder::new()
                .text_in(GRAY, get(lang, "simulated.tooltip.floating"))
                .text_in(GRAY, " ")
                .text_in(AQUA, text(lang, "simulated.unit.floating", &[&num(*lift)]))
                .for_goggles_at(&mut tooltip, 1);
        }
        Readout::Wheel { tire, suspension } => {
            if let Some(tire) = tire {
                Builder::new().text_in(GOLD, lang.item_name(tire)).for_goggles(&mut tooltip);
            }
            labelled(lang, "offroad.scroll_option.suspension_strength", &suspension.to_string(), &mut tooltip);
        }
        Readout::Altitude { height, pressure_percent } => {
            stat(lang, "simulated.altitude_sensor.height", &num(*height), &mut tooltip);
            stat(lang, "simulated.altitude_sensor.air_pressure", &format!("{pressure_percent}%"), &mut tooltip);
        }
        Readout::Velocity { speed, towards } => {
            let value = text(lang, "aeronautics.unit.meters_per_second", &[&num(*speed)]);
            labelled(lang, "simulated.display_source.velocity_sensor.speed", &value, &mut tooltip);
            let way = if *towards { "simulated.velocity_sensor.selection.towards" } else { "simulated.velocity_sensor.selection.away" };
            Builder::new().text_in(GOLD, get(lang, way)).for_goggles(&mut tooltip);
        }
        Readout::Gimbal { x, z } => {
            stat(lang, "simulated.gimbal_sensor.x_angle", &format!("{}°", num(*x)), &mut tooltip);
            stat(lang, "simulated.gimbal_sensor.z_angle", &format!("{}°", num(*z)), &mut tooltip);
        }
        Readout::Optical { hit } => {
            let (name, distance) = match hit {
                Some((block, d)) => (lang.block_name(block), format!("{} {}", num(*d), get(lang, "simulated.unit.length_blocks"))),
                None => ("-".to_owned(), "-".to_owned()),
            };
            labelled(lang, "simulated.display_source.optical_sensor.detected_block", &name, &mut tooltip);
            labelled(lang, "simulated.display_source.optical_sensor.block_distance", &distance, &mut tooltip);
        }
    }
    if let Some((impact, theoretical)) = facts.kinetic
        && impact.abs() >= 1.0e-5
    {
        tooltip.push(blank());
        Builder::new().tr(lang, "gui.goggles.kinetic_stats", &[]).for_goggles(&mut tooltip);
        stress_impact_stats(lang, &mut tooltip, impact, theoretical);
    }
    tooltip
}

/// The ship's cell that a world block whose middle is at `local` (in the ship's frame) stands for: the occupied cell
/// holding that point, else the occupied cell of those the block overlaps whose middle is nearest (a ship rarely sits
/// on the world's grid: it bobs and drifts, so a block named by its world cell may be partly in the next cell).
/// `None` when the block overlaps no occupied cell.
pub fn ship_cell_near(local: [f64; 3], occupied: &dyn Fn([i32; 3]) -> bool) -> Option<[i32; 3]> {
    if !local.iter().all(|v| v.is_finite()) {
        return None;
    }
    let holding = local.map(|v| v.floor() as i32);
    if occupied(holding) {
        return Some(holding);
    }
    let mut best: Option<([i32; 3], f64)> = None;
    for dx in [-0.5, 0.5] {
        for dy in [-0.5, 0.5] {
            for dz in [-0.5, 0.5] {
                let cell = [(local[0] + dx).floor() as i32, (local[1] + dy).floor() as i32, (local[2] + dz).floor() as i32];
                if !occupied(cell) {
                    continue;
                }
                let d: f64 = (0..3).map(|i| (f64::from(cell[i]) + 0.5 - local[i]).powi(2)).sum();
                if best.is_none_or(|(_, b)| d < b) {
                    best = Some((cell, d));
                }
            }
        }
    }
    best.map(|(cell, _)| cell)
}

/// Every key [`goggle_lines`] may ask for, for the content's language file and its tests.
pub fn keys() -> impl Iterator<Item = &'static str> {
    ENGLISH.iter().map(|(k, _)| *k)
}

#[cfg(test)]
mod tests {
    use super::super::goggles::plain;
    use super::*;

    fn lang() -> Lang<'static> {
        Lang::default()
    }

    fn lines(readout: Readout) -> Vec<String> {
        goggle_lines(&lang(), &Facts { readout, kinetic: None }).iter().map(|l| plain(l)).collect()
    }

    #[test]
    fn forces_and_masses_take_the_largest_prefix_they_reach() {
        let l = lang();
        assert_eq!(force(&l, 0.5), "500 pN");
        assert_eq!(force(&l, 128.0), "128 kpN");
        assert_eq!(force(&l, -2500.0), "2.5 MpN");
        assert_eq!(force(&l, 3.0e6), "3 GpN");
        assert_eq!(mass(&l, 10.0), "10 kpg");
        assert_eq!(mass(&l, 12_000.0), "12 Mpg");
        assert_eq!(mass(&l, 2.0e6), "2 Gpg");
    }

    #[test]
    fn a_propeller_says_its_thrust_and_airflow_and_what_it_lifts_pushing_up() {
        let up = lines(Readout::Propeller { thrust: 128.0, airflow: 6.4, can_lift: Some(128.0 / 10.951) });
        assert_eq!(up, ["    Thrust: 128 kpN", "    Airflow: 6.4 m/s", "    Can lift: 11.69 kpg"]);
        let still = lines(Readout::Propeller { thrust: 0.0, airflow: 0.0, can_lift: None });
        assert_eq!(still, ["    Thrust: 0 pN", "    Airflow: 0 m/s"]);
    }

    #[test]
    fn only_a_push_that_points_up_can_lift() {
        assert_eq!(can_lift(109.51, [0.0, 1.0, 0.0], 10.951), Some(10.0));
        assert_eq!(can_lift(100.0, [1.0, 0.0, 0.0], 10.951), None);
        // A reversed propeller facing up pushes down.
        assert_eq!(can_lift(-100.0, [0.0, 1.0, 0.0], 10.951), None);
        // Facing down and reversed it pushes up.
        assert!(can_lift(-109.51, [0.0, -1.0, 0.0], 10.951).is_some_and(|m| (m - 10.0).abs() < 1e-9));
        // Tilted 60° from up: too far to say.
        assert_eq!(can_lift(100.0, [0.866, 0.5, 0.0], 10.951), None);
    }

    #[test]
    fn a_burner_says_its_output_and_its_balloon_or_that_it_has_none() {
        let lit = lines(Readout::Lifter {
            gas: Gas::HotAir,
            output: 500.0,
            balloon: Some(BalloonReadout { volume: 216, hot_air: Some(108.0), lift: 162.0 }),
        });
        assert_eq!(lit, [
            "    Hot Air output: 500 m³",
            "    Balloon volume: 216 m³",
            "    Fill... 50%",
            "    Total lift: 162 kpg",
        ]);
        let world = lines(Readout::Lifter { gas: Gas::Steam, output: 0.0, balloon: None });
        assert_eq!(world, ["    Steam output: 0 m³", "    No suitable balloon found"]);
        // In the world there is no fill line.
        let placed = lines(Readout::Lifter {
            gas: Gas::HotAir,
            output: 0.0,
            balloon: Some(BalloonReadout { volume: 27, hot_air: None, lift: 0.0 }),
        });
        assert_eq!(placed.len(), 3);
    }

    #[test]
    fn levitite_wheels_and_sensors() {
        assert_eq!(lines(Readout::Floating { lift: 10.0 }), ["    Properties:", "     Floating 10 kpg"]);
        assert_eq!(
            lines(Readout::Wheel { tire: Some("offroad:large_tire".into()), suspension: 10 }),
            ["    Large Tire", "    Suspension Strength: 10"]
        );
        assert_eq!(lines(Readout::Wheel { tire: None, suspension: 10 }), ["    Suspension Strength: 10"]);
        assert_eq!(
            lines(Readout::Altitude { height: 200.0, pressure_percent: 34 }),
            ["    Height: 200", "    Air Pressure: 34%"]
        );
        assert_eq!(
            lines(Readout::Velocity { speed: -3.5, towards: false }),
            ["    Relative Speed: -3.5 m/s", "    Away"]
        );
        assert_eq!(lines(Readout::Gimbal { x: 12.5, z: 0.0 }), ["    X Angle: 12.5°", "    Z Angle: 0°"]);
        assert_eq!(
            lines(Readout::Optical { hit: Some(("minecraft:stone".into(), 3.0)) }),
            ["    Detected Block: Stone", "    Block Distance: 3 Blocks"]
        );
        assert_eq!(lines(Readout::Optical { hit: None }), ["    Detected Block: -", "    Block Distance: -"]);
    }

    #[test]
    fn a_kinetic_block_adds_its_stress_after_a_blank_line() {
        let facts = Facts { readout: Readout::Propeller { thrust: 0.0, airflow: 0.0, can_lift: None }, kinetic: Some((4.0, 64.0)) };
        let out = goggle_lines(&lang(), &facts);
        assert_eq!(plain(&out[2]), "");
        assert!(out.len() > 4);
        let none = Facts { readout: Readout::Floating { lift: 2.0 }, kinetic: Some((0.0, 0.0)) };
        assert_eq!(goggle_lines(&lang(), &none).len(), 2);
    }

    #[test]
    fn a_world_block_finds_the_ship_cell_it_overlaps_most() {
        let occupied = |c: [i32; 3]| c == [1, 1, -1] || c == [1, 0, -1];
        // On the grid: the cell itself.
        assert_eq!(ship_cell_near([1.5, 1.5, -0.5], &occupied), Some([1, 1, -1]));
        // The ship sank 0.6 under the block named: the block's middle is in the empty cell above, the levitite below.
        assert_eq!(ship_cell_near([1.5, 2.1, -0.5], &occupied), Some([1, 1, -1]));
        // Drifted 0.3 sideways too.
        assert_eq!(ship_cell_near([1.8, 2.1, -0.2], &occupied), Some([1, 1, -1]));
        // Nothing overlapped.
        assert_eq!(ship_cell_near([4.5, 1.5, -0.5], &occupied), None);
        assert_eq!(ship_cell_near([f64::NAN, 1.5, -0.5], &occupied), None);
    }

    #[test]
    fn the_language_wins_over_the_english() {
        let mut table = std::collections::BTreeMap::new();
        table.insert("aeronautics.propeller.thrust".to_owned(), "Schub: %s".to_owned());
        let lang = Lang::new(table);
        let out = goggle_lines(&lang, &Facts { readout: Readout::Propeller { thrust: 1.0, airflow: 0.1, can_lift: None }, kinetic: None });
        assert_eq!(plain(&out[0]), "    Schub: 1 kpN");
        assert_eq!(plain(&out[1]), "    Airflow: 0.1 m/s");
    }
}
