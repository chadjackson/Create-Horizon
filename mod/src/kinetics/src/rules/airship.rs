//! Simulated contraptions (Create Simulated and Create Aeronautics 1.3.3): the rules of a physics-driven ship, with no
//! game types, so they are tested in milliseconds. The glue is `machines/airship.rs`; the physics step itself is
//! Rapier through `sable-core` (vendored, `mod/src/vendor/`).
//!
//! Where each number comes from, as `PORT` rows say it:
//! - `measured`: by the Cogtopia port's Java lab (github.com/a11q1/cogtopia-horizon, `reports/workstreams/`), on
//!   Sable 2.0.3 and Aeronautics 1.3.0, watched in the running game without reading its code;
//! - `config`: the default of the mod's own generated server config, as that lab captured it;
//! - `docs`: the mod's in-game texts (its Ponder scenes and tooltips);
//! - `assumed`: chosen here because nothing above gives it. Each says why.

use super::airship_config::{self as config};
use crate::{Dir, Pos};

/// `measured`: Sable's gravity, in blocks per second squared (`sable-core`'s `SABLE_GRAVITY_M_S2`).
pub const GRAVITY: f64 = 10.951;
/// `measured`: Sable's linear and angular damping, per second.
pub const DAMPING_PER_S: f64 = 0.08962;
/// A server tick, in seconds.
pub const TICK: f64 = 0.05;

/// `config`: `assembly.maxBlocksMoved` is 128 000. `assumed`: this port stops at 4 096, because every block is a
/// collider of its own and the structure is drawn from one block entity.
pub const MAX_BLOCKS: usize = 4096;
/// `config`: `assembly.disassemblyMaxVelocity`, blocks per second.
pub const DISASSEMBLY_MAX_SPEED: f64 = 5.0;
/// `config`: `assembly.disassemblyMaxAngularVelocity`, radians per second.
pub const DISASSEMBLY_MAX_TURN_RATE: f64 = std::f64::consts::FRAC_PI_2;
/// `config`: `assembly.disassemblyDegreeTolerance`.
pub const DISASSEMBLY_TOLERANCE_DEGREES: f64 = 4.0;

/// The most blocks a ship holds: this port's [`MAX_BLOCKS`], or fewer when `assembly.maxBlocksMoved` says so.
pub fn max_blocks() -> usize {
    let configured = config::current().max_blocks_moved.max(0);
    MAX_BLOCKS.min(usize::try_from(configured).unwrap_or(MAX_BLOCKS))
}

/// `measured`: the mass Sable gives a block, in its mass units (1 unit = 1 kg in this port's forces), where the
/// Cogtopia lab weighed it. `None` for a block the lab didn't weigh. Most agree with the data
/// (`airship_physics_data.rs`); three don't, and the measurement is kept: the Redstone Block (the data says 4, as
/// `#c:storage_blocks` is `#sable:super_heavy`), the Hot Air Burner (no rule: 1) and the Symmetric Sails (0.25,
/// `#sable:super_light`).
pub fn measured_mass(block: &str) -> Option<f64> {
    Some(match block {
        "minecraft:stone" => 2.0,
        "minecraft:oak_planks" => 0.5,
        "minecraft:iron_block" => 4.0,
        "minecraft:stone_slab" => 1.0,
        "minecraft:redstone_block" => 0.5,
        "minecraft:slime_block" | "minecraft:dirt" | "minecraft:glass" => 1.0,
        "minecraft:oak_fence" => 0.25,
        "minecraft:bedrock" => 1000.0,
        "aeronautics:adjustable_burner" => 4.0,
        super::offroad::WHEEL_MOUNT => super::offroad::MOUNT_MASS,
        _ if is_envelope(block) || block.ends_with("_wool") => 0.25,
        _ if block.starts_with("simulated:") && block.ends_with("_symmetric_sail") => 1.0,
        _ => return None,
    })
}

/// A block's mass in its default state: [`measured_mass`], else the data (`airship_physics::physics_of`), else
/// Sable's default of 1.
pub fn mass_of(block: &str) -> f64 {
    super::airship_physics::physics_of_name(block).mass
}

/// `data`: the Hot Air Envelopes (`aeronautics:*_envelope`, and the ones round a shaft).
pub fn is_envelope(block: &str) -> bool {
    block.starts_with("aeronautics:") && (block.ends_with("_envelope") || block.ends_with("_envelope_encased_shaft"))
}

/// `data`: `#aeronautics:airtight` is `#aeronautics:envelope` and `#minecraft:wool` (the tag the lab read).
pub fn is_airtight(block: &str) -> bool {
    is_envelope(block) || (block.starts_with("minecraft:") && block.ends_with("_wool"))
}

pub const BURNER: &str = "aeronautics:adjustable_burner";
/// `docs` (its ponder): "Steam Vents generate Lift by filling Balloons with Steam"; redstone opens it and scales it;
/// "Like Steam Engines, sufficient Heat, Water, and Boiler Space are required".
pub const STEAM_VENT: &str = "aeronautics:steam_vent";
/// `config`: `blocks.steam_vent_hot_air_amount`, the most steam a Steam Vent gives (the top of its value panel), at
/// its boiler's full efficiency.
pub const VENT_MAX: f64 = 5000.0;
/// `assumed`: a vent placed fresh is set to the top of its panel, as a burner is.
pub const VENT_DEFAULT: f64 = VENT_MAX;
/// `docs`: the language key of the burner's and the vent's value panel ("Max Hot Air Output").
pub const PANEL_LABEL: &str = "aeronautics.scroll_option.hot_air_amount";

/// What a burner or vent is set to give at most: its value panel's number (`ScrollValue`, `None` before the panel was
/// touched: the default), within the panel's range (`docs`: "The input panel can be used to select the maximum Hot Air
/// output").
/// The top of the panel is the config's (`blocks.hot_air_burner_max`, `blocks.steam_vent_hot_air_amount`); an untouched
/// panel stands at its top.
pub fn panel_output(block: &str, scroll: Option<i32>) -> f64 {
    let max = panel_max(block);
    scroll.map_or(max, f64::from).clamp(0.0, max)
}

/// The most a burner (or, for [`STEAM_VENT`], a vent) gives, from the config in force.
pub fn panel_max(block: &str) -> f64 {
    let c = config::current();
    let max = if block == STEAM_VENT { c.steam_vent_max } else { c.hot_air_burner_max };
    max.max(0) as f64
}

/// How far a burner's or a vent's balloon search reaches (`blocks.hot_air_burner_max_range`,
/// `blocks.steam_vent_max_range`).
pub fn balloon_range(block: &str) -> i32 {
    let c = config::current();
    let range = if block == STEAM_VENT { c.steam_vent_range } else { c.hot_air_burner_range };
    i32::try_from(range.clamp(0, 1024)).unwrap_or(BALLOON_RANGE)
}

/// What a vent's steam lifts, as hot air: `physics.steamStrength` over `physics.hotAirStrength` (1 by default: steam
/// lifts as hot air).
pub fn steam_share() -> f64 {
    let c = config::current();
    if c.hot_air_strength.is_finite() && c.hot_air_strength > 0.0 && c.steam_strength.is_finite() {
        (c.steam_strength / c.hot_air_strength).max(0.0)
    } else {
        1.0
    }
}

/// A block that fills the balloon above it: the Hot Air Burner and the Steam Vent.
pub fn is_lifter(block: &str) -> bool {
    block == BURNER || block == STEAM_VENT
}
pub const ASSEMBLER: &str = "simulated:physics_assembler";
pub const PROPELLERS: [&str; 2] = ["aeronautics:wooden_propeller", "aeronautics:andesite_propeller"];

// --- balloons ----------------------------------------------------------------------------------------------------

/// `config`: `blocks.hot_air_burner_max_range`, how far a burner's search for its balloon reaches.
pub const BALLOON_RANGE: i32 = 80;
/// `assumed`: the most cells a balloon holds; past it the search stops and the balloon counts as open.
pub const MAX_BALLOON: usize = 32_768;

/// What a burner fills.
#[derive(Clone, Debug, PartialEq)]
pub struct Balloon {
    /// The empty cells hot air can fill, highest first (it fills from the top down: `docs`, "Hot Air sources fill
    /// Balloons from the top downwards").
    pub cells: Vec<[i32; 3]>,
}

/// The balloon above a burner at `burner` (local cells): the space reached from the cell above it through anything
/// but airtight blocks. `cell` says what is at a local cell: `None` for empty, `Some(name)` for a block of the
/// structure. A search that leaves the structure's bounds `min`..=`max`, or goes further than [`BALLOON_RANGE`], finds no
/// balloon (the air would escape: `docs`, "Hot Air must be contained by Airtight Blocks"). Blocks inside that aren't
/// airtight take room and hold none (`docs`, "Blocks inside the Balloon will reduce the available Volume").
pub fn balloon(burner: [i32; 3], min: [i32; 3], max: [i32; 3], cell: &dyn Fn([i32; 3]) -> Option<String>) -> Option<Balloon> {
    balloon_within(burner, min, max, BALLOON_RANGE, cell)
}

/// [`balloon`], reaching no further than `range` from the burner.
pub fn balloon_within(
    burner: [i32; 3],
    min: [i32; 3],
    max: [i32; 3],
    range: i32,
    cell: &dyn Fn([i32; 3]) -> Option<String>,
) -> Option<Balloon> {
    let start = [burner[0], burner[1] + 1, burner[2]];
    if cell(start).is_some_and(|b| is_airtight(&b)) {
        return None;
    }
    let mut seen = std::collections::HashSet::from([start]);
    let mut queue = std::collections::VecDeque::from([start]);
    let mut empty = Vec::new();
    while let Some(at) = queue.pop_front() {
        if (0..3).any(|i| at[i] < min[i] || at[i] > max[i]) || (0..3).any(|i| (at[i] - burner[i]).abs() > range) {
            return None;
        }
        match cell(at) {
            None => empty.push(at),
            // `assumed`: a burner is part of the balloon's floor, so several burners side by side hold it as a wall would.
            Some(name) if is_airtight(&name) || is_lifter(&name) => continue,
            Some(_) => {}
        }
        if seen.len() > MAX_BALLOON {
            return None;
        }
        // The burner's own cell is where the air comes from, not part of the balloon.
        for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let next = [at[0] + d[0], at[1] + d[1], at[2] + d[2]];
            if next != burner && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    if empty.is_empty() {
        return None;
    }
    empty.sort_by(|a, b| b[1].cmp(&a[1]).then(a.cmp(b)));
    Some(Balloon { cells: empty })
}

/// `config`: `physics.hotAirStrength`. `assumed`: it is the lift of one block of hot air, in newtons, per unit of
/// gravity (so 1.5 × 10.951 ≈ 16.4 N a cell at sea level): a balloon of 27 cells then lifts its 98 envelope
/// blocks and a burner with room to spare.
pub const HOT_AIR_STRENGTH: f64 = 1.5;
/// `config`: `blocks.hot_air_burner_max`, the most hot air a burner gives (the top of its value panel).
pub const BURNER_MAX: f64 = 500.0;
/// `assumed`: a burner placed fresh is set to the top of its panel.
pub const BURNER_DEFAULT: f64 = BURNER_MAX;
/// `assumed`: how fast a balloon fills or empties, the share of the gap closed each tick (about 8 s to 90 %): a
/// balloon that filled at once would throw a ship up faster than anyone standing in it is carried.
pub const FILL_RATE: f64 = 0.015;

/// `docs`: "Lift weakens as Altitude increases" and "Simulated Contraptions will settle when Lift and Weight are in
/// balance". `assumed`: air pressure falls as `exp(-(y - 63) / 128)`: 1 at sea level, a seventh at the build height,
/// so a balloon at full output settles at a height its weight decides; nothing above the build height; capped at 1.5
/// under the sea.
pub fn pressure(y: f64) -> f64 {
    if !y.is_finite() || y >= BUILD_HEIGHT {
        return 0.0;
    }
    (-(y - 63.0) / PRESSURE_SCALE_HEIGHT).exp().min(1.5)
}

/// `assumed`: the height over which air pressure falls by a factor of e, in blocks.
pub const PRESSURE_SCALE_HEIGHT: f64 = 128.0;
/// The top of the overworld's build space: no air, so no lift, above it.
pub const BUILD_HEIGHT: f64 = 320.0;

/// The height at which `hot_air` cells of hot air hold up `mass`, if any: where lift equals weight.
pub fn settling_height(hot_air: f64, mass: f64) -> Option<f64> {
    let sea_level_lift = lift(hot_air, 63.0);
    let weight = mass * GRAVITY;
    if sea_level_lift <= weight || weight <= 0.0 {
        return None;
    }
    Some((63.0 + PRESSURE_SCALE_HEIGHT * (sea_level_lift / weight).ln()).min(BUILD_HEIGHT))
}

/// The hot air a set of burners wants in a balloon: each burner's output, scaled by its redstone power (`docs`,
/// "Adjusting the Redstone Input will scale the selected output proportionally"), capped by the balloon's room
/// (`docs`, "The Lift Force is limited by the size of the Balloon").
pub fn hot_air_target(outputs: &[(f64, u8)], room: usize) -> f64 {
    let cap = panel_max(STEAM_VENT).max(panel_max(BURNER));
    let wanted: f64 = outputs.iter().map(|(output, power)| output.clamp(0.0, cap) * f64::from((*power).min(15)) / 15.0).sum();
    wanted.min(room as f64)
}

/// The balloon's hot air one tick on, towards `target`.
pub fn fill(current: f64, target: f64) -> f64 {
    if !current.is_finite() {
        return 0.0;
    }
    let next = current + (target - current) * FILL_RATE;
    if (next - target).abs() < 1e-2 { target } else { next.max(0.0) }
}

/// The lift of `hot_air` cells of hot air at height `y`, in newtons (straight up).
pub fn lift(hot_air: f64, y: f64) -> f64 {
    hot_air.max(0.0) * hot_air_strength() * GRAVITY * pressure(y)
}

/// `physics.hotAirStrength` in force (never negative).
pub fn hot_air_strength() -> f64 {
    let strength = config::current().hot_air_strength;
    if strength.is_finite() { strength.max(0.0) } else { HOT_AIR_STRENGTH }
}

/// Where the hot air is: the middle of the top `hot_air` cells (the balloon fills from the top down).
pub fn lift_point(balloon: &Balloon, hot_air: f64) -> Option<[f64; 3]> {
    let n = (hot_air.ceil() as usize).min(balloon.cells.len());
    if n == 0 {
        return None;
    }
    let mut sum = [0.0; 3];
    for c in &balloon.cells[..n] {
        for i in 0..3 {
            sum[i] += f64::from(c[i]) + 0.5;
        }
    }
    Some(sum.map(|s| s / n as f64))
}

// --- drag ---------------------------------------------------------------------------------------------------

/// `measured`: a hollow 5 × 5 × 5 shell of 98 envelopes (24.5 mass units) falls at a steady 8 blocks a second
/// (`aeronautics:simple_drag`, `floating_scale` 0.33, on `#aeronautics:airtight`). `assumed`: the drag is quadratic in
/// speed and shared by the airtight blocks, so each one gives `24.5 × 10.951 / 8² / 98` newtons per (block/s)².
pub const DRAG_PER_AIRTIGHT_BLOCK: f64 = 24.5 * GRAVITY / (8.0 * 8.0) / 98.0;

/// The drag on a ship with `airtight` airtight blocks moving at `velocity`, in newtons, against the motion.
pub fn drag(airtight: usize, velocity: [f64; 3]) -> [f64; 3] {
    let speed = (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2]).sqrt();
    if airtight == 0 || !speed.is_finite() || speed < 1e-9 {
        return [0.0; 3];
    }
    let k = DRAG_PER_AIRTIGHT_BLOCK * airtight as f64 * speed;
    velocity.map(|v| -k * v)
}

// --- propellers --------------------------------------------------------------------------------------------------

/// `config`: `physics.woodenPropellerThrust` and `andesitePropellerThrust` are both 1.0, a factor on a base thrust
/// the config doesn't give. `assumed`: 2 N for each RPM, so a 64 RPM propeller pushes 128 N, half a small ship's
/// weight.
pub const THRUST_PER_RPM: f64 = 2.0;
/// `config`: `physics.woodenPropellerAirflow` (0.1). `assumed`: the speed of the air it throws is that many blocks a
/// second for each RPM: thrust falls to nothing once the ship flies as fast (`docs`, "If the Propeller is moving
/// through the air, it cannot push as hard").
pub const AIRFLOW_PER_RPM: f64 = 0.1;

/// A propeller's thrust along its axis, in newtons: `rpm` signed by its turn (reversed spin reverses thrust: `docs`),
/// `reversed` when a wrench reversed it (`docs`), `axial_speed` how fast the ship moves along the thrust's direction.
pub fn thrust(rpm: f64, reversed: bool, axial_speed: f64, y: f64) -> f64 {
    propeller_thrust(PROPELLERS[0], rpm, reversed, axial_speed, y)
}

/// The speed of the air `block` throws at `rpm`, blocks a second (the goggles' "Airflow"): its config's
/// `physics.<kind>PropellerAirflow` per RPM, a Propeller Bearing's [`AIRFLOW_PER_RPM`] scaled by
/// `physics.propellerBearingAirflow` over its default.
pub fn propeller_airflow(block: &str, rpm: f64) -> f64 {
    let c = config::current();
    let per_rpm = match block {
        "aeronautics:andesite_propeller" => c.andesite_propeller_airflow,
        SMART_PROPELLER => c.smart_propeller_airflow,
        PROPELLER_BEARING | GYRO_BEARING => AIRFLOW_PER_RPM * c.propeller_bearing_airflow / 0.05,
        _ => c.wooden_propeller_airflow,
    };
    let flow = per_rpm * rpm.abs();
    if flow.is_finite() { flow.max(0.0) } else { 0.0 }
}

/// [`thrust`] for the propeller `block`, with its config factors: `physics.<kind>PropellerThrust` on
/// [`THRUST_PER_RPM`] and `physics.<kind>PropellerAirflow` (blocks a second per RPM) for the Wooden, Andesite and Smart
/// Propellers.
pub fn propeller_thrust(block: &str, rpm: f64, reversed: bool, axial_speed: f64, y: f64) -> f64 {
    if !rpm.is_finite() || rpm == 0.0 {
        return 0.0;
    }
    let c = config::current();
    let (factor, airflow_per_rpm) = match block {
        "aeronautics:andesite_propeller" => (c.andesite_propeller_thrust, c.andesite_propeller_airflow),
        SMART_PROPELLER => (c.smart_propeller_thrust, c.smart_propeller_airflow),
        _ => (c.wooden_propeller_thrust, c.wooden_propeller_airflow),
    };
    if !factor.is_finite() || !airflow_per_rpm.is_finite() || airflow_per_rpm <= 0.0 {
        return 0.0;
    }
    let sign = rpm.signum() * if reversed { -1.0 } else { 1.0 };
    let airflow = airflow_per_rpm * rpm.abs();
    let along = axial_speed * sign;
    let left = (1.0 - along / airflow).clamp(0.0, 1.0);
    sign * factor * THRUST_PER_RPM * rpm.abs() * left * pressure(y)
}

// --- propeller bearings ------------------------------------------------------------------------------------------

/// `measured` (the Cogtopia lab, at rest, `aeronautics-core::SailPropeller`): a Propeller Bearing's thrust is
/// `C · |ω|^a · sails^b` newtons, with ω its speed in rad/s.
pub const SAIL_THRUST_COEFF: f64 = 3.409;
pub const SAIL_OMEGA_EXPONENT: f64 = 1.0598;
pub const SAIL_EXPONENT: f64 = 0.6745;
/// `docs` ("as long as it has at least 2 valid sail-like blocks").
pub const MIN_SAILS: u32 = 2;
/// The most sails one bearing counts, and the farthest a sail may be from it: `assumed` (a bearing's structure is
/// bounded in the original as well; the bound isn't known).
pub const MAX_SAILS: u32 = 256;

/// `data` (`#create:windmill_sails`, which Simulated adds its Symmetric Sails to): the blocks a bearing counts.
pub fn is_sail(block: &str) -> bool {
    (block.starts_with("create:") && (block.ends_with("_sail") || block == "create:sail_frame"))
        || (block.starts_with("simulated:") && block.ends_with("_symmetric_sail"))
}

pub const PROPELLER_BEARING: &str = "aeronautics:propeller_bearing";

pub const SMART_PROPELLER: &str = "aeronautics:smart_propeller";
pub const GYRO_BEARING: &str = "aeronautics:gyroscopic_propeller_bearing";
/// How far a Gyroscopic Propeller Bearing tilts its propeller back towards upright, in radians: `assumed` (the
/// ponder shows it holding a helicopter's rotor upright; the limit isn't given).
pub const MAX_GYRO_TILT: f64 = std::f64::consts::FRAC_PI_4;

/// A block that pushes a ship: the propellers (the Smart Propeller too), and the Propeller Bearing with its sails.
pub fn is_propeller(block: &str) -> bool {
    PROPELLERS.contains(&block) || block == SMART_PROPELLER || block == PROPELLER_BEARING || block == GYRO_BEARING
}

/// A bearing that pushes by the sail law: the Propeller Bearing and the Gyroscopic one.
pub fn is_sail_bearing(block: &str) -> bool {
    block == PROPELLER_BEARING || block == GYRO_BEARING
}

/// `docs` (its ponder: it "attempts to keep the propeller upright"; facing down it steadies a top-heavy ship; "Applying
/// a Redstone signal will reset the Tilt to zero"): the direction a Gyroscopic Propeller Bearing pushes, given its
/// facing in the world: turned back towards straight up (or down, when it faces down) by at most [`MAX_GYRO_TILT`];
/// along its facing when `powered`.
pub fn gyro_thrust_direction(facing: [f64; 3], powered: bool) -> Option<[f64; 3]> {
    let len = (facing[0] * facing[0] + facing[1] * facing[1] + facing[2] * facing[2]).sqrt();
    if !len.is_finite() || len < 1e-9 {
        return None;
    }
    let a = facing.map(|v| v / len);
    if powered {
        return Some(a);
    }
    let target = [0.0, if a[1] >= 0.0 { 1.0 } else { -1.0 }, 0.0];
    let cos = (a[1] * target[1]).clamp(-1.0, 1.0);
    let angle = cos.acos();
    if angle <= MAX_GYRO_TILT {
        return Some(target);
    }
    // Turn `a` towards `target` by MAX_GYRO_TILT, in the plane they span.
    let perp = [target[0] - cos * a[0], target[1] - cos * a[1], target[2] - cos * a[2]];
    let n = (perp[0] * perp[0] + perp[1] * perp[1] + perp[2] * perp[2]).sqrt();
    if n < 1e-9 {
        return Some(a);
    }
    let (s, c) = MAX_GYRO_TILT.sin_cos();
    Some([0, 1, 2].map(|i| a[i] * c + perp[i] / n * s))
}

/// `docs` (its tooltip: it "pitches the propeller along one axis to attempt to face upwards"): the direction a Smart
/// Propeller pushes, given its pivot axis in the world: the direction across the pivot nearest straight up. `None`
/// when the pivot itself stands upright (no direction across it is nearer up than another).
pub fn smart_thrust_direction(pivot: [f64; 3]) -> Option<[f64; 3]> {
    let len = (pivot[0] * pivot[0] + pivot[1] * pivot[1] + pivot[2] * pivot[2]).sqrt();
    if !len.is_finite() || len < 1e-9 {
        return None;
    }
    let a = pivot.map(|v| v / len);
    // Up, less its part along the pivot.
    let d = [-a[1] * a[0], 1.0 - a[1] * a[1], -a[1] * a[2]];
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    (n > 1e-6).then(|| d.map(|v| v / n))
}

/// The sails of the propeller on the bearing at `bearing`, facing `facing` (`docs`: "Propeller Bearings attach to
/// the block in front of them"): the sails joined to the block in front, through sails. `assumed`: on a ship, where
/// the whole ship is one structure, only sails joined through sails count, so a ship's other sails aren't counted.
pub fn propeller_sails(cells: &std::collections::HashMap<Pos, String>, bearing: Pos, facing: Dir) -> u32 {
    propeller_sails_by(&|at| cells.get(&at).cloned(), bearing, facing)
}

/// [`propeller_sails`] with the blocks read through `cell` (`None` for an empty cell): a bearing in the world, which the
/// goggles count for (`machines/airship_goggles.rs`).
pub fn propeller_sails_by(cell: &dyn Fn(Pos) -> Option<String>, bearing: Pos, facing: Dir) -> u32 {
    let n = facing.normal();
    let front = [bearing[0] + n[0], bearing[1] + n[1], bearing[2] + n[2]];
    let Some(front_block) = cell(front) else { return 0 };
    let mut seen = std::collections::HashSet::from([bearing, front]);
    let mut queue: Vec<Pos> = Vec::new();
    let mut sails = 0u32;
    if is_sail(&front_block) {
        sails = 1;
    }
    queue.push(front);
    while let Some(at) = queue.pop() {
        for d in Dir::ALL {
            let m = d.normal();
            let next = [at[0] + m[0], at[1] + m[1], at[2] + m[2]];
            if seen.contains(&next) || cell(next).is_none_or(|b| !is_sail(&b)) {
                continue;
            }
            seen.insert(next);
            sails += 1;
            if sails >= MAX_SAILS {
                return MAX_SAILS;
            }
            queue.push(next);
        }
    }
    sails
}

/// A Propeller Bearing's thrust along its facing, in newtons: `rpm` signed by its turn (reversed spin, reversed
/// thrust: `docs`), `reversed` when a wrench reversed it (`docs`), `axial_speed` how fast the ship moves along its
/// facing. The airflow fade is the propellers' (`assumed`; the lab measured at rest only).
pub fn bearing_thrust(rpm: f64, sails: u32, reversed: bool, axial_speed: f64, y: f64) -> f64 {
    if !rpm.is_finite() || rpm == 0.0 || sails < MIN_SAILS {
        return 0.0;
    }
    let sign = rpm.signum() * if reversed { -1.0 } else { 1.0 };
    let omega = rpm.abs() * std::f64::consts::TAU / 60.0;
    // `config`: `physics.propellerBearingThrust` and `propellerBearingAirflow` scale the measured law and the
    // propellers' fade, relative to their defaults (0.2 and 0.05), as the base they multiply isn't known.
    let c = config::current();
    let (thrust_factor, airflow_factor) = (c.propeller_bearing_thrust / 0.2, c.propeller_bearing_airflow / 0.05);
    if !thrust_factor.is_finite() || !airflow_factor.is_finite() || airflow_factor <= 0.0 {
        return 0.0;
    }
    let law = thrust_factor * SAIL_THRUST_COEFF * omega.powf(SAIL_OMEGA_EXPONENT) * f64::from(sails.min(MAX_SAILS)).powf(SAIL_EXPONENT);
    let airflow = airflow_factor * AIRFLOW_PER_RPM * rpm.abs();
    let left = (1.0 - axial_speed * sign / airflow).clamp(0.0, 1.0);
    sign * law * left * pressure(y)
}

// --- levitite -----------------------------------------------------------------------------------------------------

/// `data` (`#aeronautics:levitite`): the blocks that float a ship.
pub fn is_levitite(block: &str) -> bool {
    block == "aeronautics:levitite" || block == "aeronautics:pearlescent_levitite"
}

/// `data` (`aeronautics:floating_materials/levitite`, through `#aeronautics:levitite` in
/// `physics_block_properties/levitite`): what a levitite block holds and how it resists motion. The rules are
/// `airship_physics::floating_force`, for every floating material that lifts.
pub fn levitite() -> &'static super::airship_physics::Floating {
    super::airship_physics::floating("aeronautics:levitite").expect("the data has levitite")
}

/// The force `blocks` levitite blocks put on a ship of mass `mass` moving at `velocity`
/// (`airship_physics::floating_force` with levitite alone).
pub fn levitite_force(blocks: usize, mass: f64, velocity: [f64; 3]) -> [f64; 3] {
    if blocks == 0 {
        return [0.0; 3];
    }
    super::airship_physics::floating_force(&[(levitite(), blocks as f64)], mass, velocity)
}

// --- disassembly -------------------------------------------------------------------------------------------------

/// Why a ship can't be set down, as the mod words it (`docs`, Simulated's `simulated.gui.assembly.exception.*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    TooFast,
    CouldNotAlign,
    TooFarFromGround,
    OutOfWorld,
}

impl Refusal {
    pub fn key(self) -> &'static str {
        match self {
            Refusal::TooFast => "simulated.gui.assembly.exception.tooFast",
            Refusal::CouldNotAlign => "simulated.gui.assembly.exception.couldNotAlign",
            Refusal::TooFarFromGround => "simulated.gui.assembly.exception.tooFarFromGround",
            Refusal::OutOfWorld => "simulated.gui.assembly.exception.outOfWorld",
        }
    }
    pub fn english(self) -> &'static str {
        match self {
            Refusal::TooFast => "Moving too fast to disassemble!",
            Refusal::CouldNotAlign => "Could not align Simulated Contraption to disassemble!",
            Refusal::TooFarFromGround => "Too far from the ground to disassemble!",
            Refusal::OutOfWorld => "Cannot disassemble out of the world!",
        }
    }
}

/// The quarter turns about +Y (right-handed, 0 to 3) a ship turned by `q` is set down with: `None` when it is tilted
/// more than the tolerance. `assumed`: the tolerance is on the tilt only; a turn about the vertical is squared to the
/// nearest quarter, as Create sets its own contraptions down.
pub fn aligned_quarters(q: [f64; 4]) -> Option<i32> {
    use super::collider::quat_rotate;
    let up = quat_rotate(q, [0.0, 1.0, 0.0]);
    let tolerance = config::current().disassembly_degree_tolerance.to_radians();
    if up[1] < tolerance.cos() {
        return None;
    }
    let x = quat_rotate(q, [1.0, 0.0, 0.0]);
    // Right-handed about +Y: +X goes to -Z after a quarter turn.
    let yaw = (-x[2]).atan2(x[0]);
    let quarters = (yaw / std::f64::consts::FRAC_PI_2).round();
    Some((quarters as i32).rem_euclid(4))
}

/// Whether a ship may be set down: slow enough, aligned, inside the world, and with ground within a block under it
/// (`config`, `disallowMidAirDisassembly`; `assumed`: "near the ground" is a block within one of the lowest cells).
pub fn may_set_down(speed: f64, turn_rate: f64, q: [f64; 4], inside_world: bool, ground_below: bool) -> Result<i32, Refusal> {
    let c = config::current();
    if !speed.is_finite() || !(speed <= c.disassembly_max_velocity) || !turn_rate.is_finite() || !(turn_rate <= c.disassembly_max_angular_velocity) {
        return Err(Refusal::TooFast);
    }
    let Some(quarters) = aligned_quarters(q) else { return Err(Refusal::CouldNotAlign) };
    if !inside_world {
        return Err(Refusal::OutOfWorld);
    }
    if !ground_below && c.disallow_mid_air_disassembly {
        return Err(Refusal::TooFarFromGround);
    }
    Ok(quarters)
}

/// A local cell turned by `quarters` right-handed quarter turns about +Y (the set-down's turn).
pub fn turn_cell(cell: [i32; 3], quarters: i32) -> [i32; 3] {
    let [mut x, y, mut z] = cell;
    for _ in 0..quarters.rem_euclid(4) {
        (x, z) = (z, -x);
    }
    [x, y, z]
}

// --- colliders ---------------------------------------------------------------------------------------------------

/// The thinnest a collider box may be, in blocks: thinner boxes of a shape (a carpet is 1/16) are thickened to it, so
/// the physics never meets a flat box. `assumed`.
pub const MIN_COLLIDER: f64 = 1.0 / 16.0;
/// A block with no collision shape (a lever, a torch) still weighs: its mass sits in a box this wide at its centre,
/// small enough not to be felt. `assumed`.
pub const MASS_CORE: f64 = 0.05;

/// One collider of a ship block: a box in the block's own space (0..1 on each axis), and its density, so that the
/// block's boxes together weigh `mass`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColliderBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub density: f64,
}

/// The colliders of a block with mass `mass` whose collision shape is `boxes` (each `[min, max]` in the block's
/// space, as the game gives them): each box kept inside the block's cell and at least [`MIN_COLLIDER`] thick, and
/// the mass shared out by volume. No boxes (or none with room) gives one [`MASS_CORE`] box holding all the mass.
pub fn collider_boxes(boxes: &[([f64; 3], [f64; 3])], mass: f64) -> Vec<ColliderBox> {
    let mass = if mass.is_finite() && mass > 0.0 { mass } else { 1.0 };
    let mut kept: Vec<([f64; 3], [f64; 3])> = Vec::new();
    for (min, max) in boxes {
        if !min.iter().chain(max.iter()).all(|v| v.is_finite()) {
            continue;
        }
        let mut lo = [0.0; 3];
        let mut hi = [0.0; 3];
        for i in 0..3 {
            let (a, b) = (min[i].min(max[i]).clamp(0.0, 1.0), min[i].max(max[i]).clamp(0.0, 1.0));
            let (a, b) = if b - a < MIN_COLLIDER {
                let mid = ((a + b) / 2.0).clamp(MIN_COLLIDER / 2.0, 1.0 - MIN_COLLIDER / 2.0);
                (mid - MIN_COLLIDER / 2.0, mid + MIN_COLLIDER / 2.0)
            } else {
                (a, b)
            };
            lo[i] = a;
            hi[i] = b;
        }
        kept.push((lo, hi));
    }
    if kept.is_empty() {
        let (a, b) = (0.5 - MASS_CORE / 2.0, 0.5 + MASS_CORE / 2.0);
        kept.push(([a; 3], [b; 3]));
    }
    let volume: f64 = kept.iter().map(|(lo, hi)| (hi[0] - lo[0]) * (hi[1] - lo[1]) * (hi[2] - lo[2])).sum();
    kept.into_iter().map(|(min, max)| ColliderBox { min, max, density: mass / volume }).collect()
}

/// Whether a block's colliders are one whole cube: such blocks of one material can be merged ([`merge_cubes`]).
pub fn is_whole_cube(boxes: &[ColliderBox]) -> bool {
    matches!(boxes, [b] if b.min == [0.0; 3] && b.max == [1.0; 3])
}

/// Whole-cube cells merged into as few boxes as a greedy sweep finds: `cells` gives each cell's material (blocks of
/// one material weigh, slide and bounce alike), and each box is `(min, max)` in cells (both inclusive) and its material.
/// Every cell is in exactly one box, and a box holds one material only, so the boxes weigh what the cells weigh, with
/// the same centre of mass and inertia (a box's are the sum of its cells'). The sweep takes the lowest cell left (by
/// y, then z, then x), runs along x, then widens along z and up along y while every cell is left and alike. `perf`:
/// a ship's hull of N plank blocks becomes a handful of boxes for the physics.
pub fn merge_cubes(cells: &std::collections::HashMap<Pos, usize>) -> Vec<(Pos, Pos, usize)> {
    let mut order: Vec<Pos> = cells.keys().copied().collect();
    order.sort_unstable_by_key(|p| (p[1], p[2], p[0]));
    let mut left: std::collections::HashSet<Pos> = cells.keys().copied().collect();
    let free = |left: &std::collections::HashSet<Pos>, p: Pos, m: usize| left.contains(&p) && cells.get(&p) == Some(&m);
    let mut out = Vec::new();
    for start in order {
        if !left.contains(&start) {
            continue;
        }
        let m = cells[&start];
        let [x0, y0, z0] = start;
        let mut x1 = x0;
        while free(&left, [x1 + 1, y0, z0], m) {
            x1 += 1;
        }
        let mut z1 = z0;
        while (x0..=x1).all(|x| free(&left, [x, y0, z1 + 1], m)) {
            z1 += 1;
        }
        let mut y1 = y0;
        while (x0..=x1).all(|x| (z0..=z1).all(|z| free(&left, [x, y1 + 1, z], m))) {
            y1 += 1;
        }
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    left.remove(&[x, y, z]);
                }
            }
        }
        out.push((start, [x1, y1, z1], m));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_blocks_weigh_what_sable_gave_them_and_the_rest_by_their_kind() {
        assert_eq!(mass_of("minecraft:stone"), 2.0);
        assert_eq!(mass_of("aeronautics:white_envelope"), 0.25);
        assert_eq!(mass_of("aeronautics:red_envelope"), 0.25);
        assert_eq!(mass_of("minecraft:red_wool"), 0.25);
        assert_eq!(mass_of(BURNER), 4.0);
        assert_eq!(mass_of("create:andesite_casing"), 1.0);
        // The data, not a guess by name: glass weighs Sable's default (as the lab weighed it).
        assert_eq!(mass_of("minecraft:glass"), 1.0);
        assert_eq!(levitite().lift_strength, Some(10.0));
        if super::super::airship_physics::WITH_SABLE {
            assert_eq!(mass_of("minecraft:spruce_planks"), 0.5);
            assert_eq!(mass_of("create:brass_block"), 4.0);
            assert_eq!(mass_of("minecraft:white_carpet"), 0.25);
        }
    }

    /// A hollow cube of envelope `size` wide (outer), with a burner in the middle of its floor.
    fn shell(size: i32, hole: Option<[i32; 3]>) -> impl Fn([i32; 3]) -> Option<String> {
        move |c: [i32; 3]| {
            if Some(c) == hole {
                return None;
            }
            let edge = |v: i32| v == 0 || v == size - 1;
            if c == [size / 2, 0, size / 2] {
                Some(BURNER.to_owned())
            } else if (0..3).all(|i| c[i] >= 0 && c[i] < size) && (edge(c[0]) || edge(c[1]) || edge(c[2])) {
                Some("aeronautics:white_envelope".to_owned())
            } else {
                None
            }
        }
    }

    #[test]
    fn a_closed_shell_is_a_balloon_of_its_inside_filled_from_the_top_and_a_hole_leaks_it() {
        let cell = shell(5, None);
        let b = balloon([2, 0, 2], [0, 0, 0], [4, 4, 4], &cell).expect("closed");
        assert_eq!(b.cells.len(), 27);
        assert_eq!(b.cells[0][1], 3);
        assert_eq!(b.cells.last().unwrap()[1], 1);
        // A second burner beside the first is floor, not a hole.
        let two = |c: [i32; 3]| if c == [1, 0, 2] { Some(BURNER.to_owned()) } else { cell(c) };
        assert_eq!(balloon([2, 0, 2], [0, 0, 0], [4, 4, 4], &two).map(|b| b.cells.len()), Some(27));
        let leaky = shell(5, Some([0, 2, 2]));
        assert_eq!(balloon([2, 0, 2], [0, 0, 0], [4, 4, 4], &leaky), None);
    }

    #[test]
    fn a_burner_scales_with_power_and_the_balloon_caps_the_air() {
        assert_eq!(hot_air_target(&[(500.0, 15)], 27), 27.0);
        assert_eq!(hot_air_target(&[(15.0, 5)], 27), 5.0);
        assert_eq!(hot_air_target(&[(15.0, 0)], 27), 0.0);
        assert_eq!(hot_air_target(&[(10.0, 15), (10.0, 15)], 27), 20.0);
        let mut air = 0.0;
        for _ in 0..600 {
            air = fill(air, 27.0);
        }
        assert_eq!(air, 27.0);
    }

    #[test]
    fn hot_air_lifts_less_higher_up_and_a_5_block_shell_lifts_itself() {
        assert!(lift(10.0, 200.0) < lift(10.0, 63.0));
        let weight = (98.0 * 0.25 + 4.0) * GRAVITY;
        assert!(lift(27.0, 80.0) > weight, "{} {}", lift(27.0, 80.0), weight);
    }

    #[test]
    fn a_6_block_balloon_at_full_output_settles_well_inside_the_sky_and_nothing_lifts_above_the_build_height() {
        // 152 envelope blocks with a burner in place of one, the balloon's 64 cells all full.
        let mass = 151.0 * 0.25 + 4.0;
        let y = settling_height(64.0, mass).expect("it rises");
        assert!((150.0..250.0).contains(&y), "{y}");
        assert!((lift(64.0, y) - mass * GRAVITY).abs() < 1e-6);
        assert_eq!(lift(64.0, BUILD_HEIGHT), 0.0);
        assert_eq!(pressure(400.0), 0.0);
        // A balloon too small for its weight never rises.
        assert_eq!(settling_height(2.0, mass), None);
    }

    #[test]
    fn the_measured_shell_falls_at_eight_blocks_a_second_against_its_drag() {
        let f = drag(98, [0.0, -8.0, 0.0]);
        assert!((f[1] - 24.5 * GRAVITY).abs() < 1e-9, "{f:?}");
        assert_eq!(drag(0, [0.0, -8.0, 0.0]), [0.0; 3]);
        assert_eq!(drag(10, [0.0; 3]), [0.0; 3]);
    }

    #[test]
    fn thrust_reverses_with_the_spin_or_the_wrench_and_fades_as_the_ship_catches_the_airflow() {
        assert!(thrust(64.0, false, 0.0, 63.0) > 0.0);
        assert!(thrust(-64.0, false, 0.0, 63.0) < 0.0);
        assert!(thrust(64.0, true, 0.0, 63.0) < 0.0);
        assert_eq!(thrust(64.0, false, 6.4, 63.0), 0.0);
        assert!(thrust(64.0, false, 3.2, 63.0) < thrust(64.0, false, 0.0, 63.0));
        assert_eq!(thrust(0.0, false, 0.0, 63.0), 0.0);
    }

    #[test]
    fn a_ship_is_set_down_only_slow_level_and_near_the_ground() {
        let level = [0.0, 0.0, 0.0, 1.0];
        assert_eq!(may_set_down(1.0, 0.1, level, true, true), Ok(0));
        assert_eq!(may_set_down(6.0, 0.1, level, true, true), Err(Refusal::TooFast));
        assert_eq!(may_set_down(1.0, 0.1, level, true, false), Err(Refusal::TooFarFromGround));
        let tilted = [(0.1f64).sin(), 0.0, 0.0, (0.1f64).cos()];
        assert_eq!(may_set_down(1.0, 0.1, tilted, true, true), Err(Refusal::CouldNotAlign));
        let h = std::f64::consts::FRAC_1_SQRT_2;
        assert_eq!(aligned_quarters([0.0, h, 0.0, h]), Some(1));
        // Turned 10 degrees about the vertical: squared to no turn. 40 degrees: still none; 50: a quarter.
        let about_y = |deg: f64| [0.0, (deg.to_radians() / 2.0).sin(), 0.0, (deg.to_radians() / 2.0).cos()];
        assert_eq!(aligned_quarters(about_y(10.0)), Some(0));
        assert_eq!(aligned_quarters(about_y(50.0)), Some(1));
        assert_eq!(turn_cell([1, 0, 0], 1), [0, 0, -1]);
        assert_eq!(turn_cell([1, 2, 3], 4), [1, 2, 3]);
    }

    #[test]
    fn colliders_keep_the_mass_and_the_shape() {
        let weight = |c: &[ColliderBox]| c.iter().map(|b| (0..3).map(|i| b.max[i] - b.min[i]).product::<f64>() * b.density).sum::<f64>();
        // A full cube: one box, its density its mass.
        let cube = collider_boxes(&[([0.0; 3], [1.0; 3])], 2.0);
        assert_eq!(cube, vec![ColliderBox { min: [0.0; 3], max: [1.0; 3], density: 2.0 }]);
        // A bottom slab weighs the same, packed in half the room.
        let slab = collider_boxes(&[([0.0; 3], [1.0, 0.5, 1.0])], 1.0);
        assert_eq!(slab.len(), 1);
        assert!((slab[0].density - 2.0).abs() < 1e-12 && (weight(&slab) - 1.0).abs() < 1e-12);
        // Stairs: two boxes share the mass by volume.
        let stairs = collider_boxes(&[([0.0; 3], [1.0, 0.5, 1.0]), ([0.0, 0.5, 0.5], [1.0; 3])], 1.0);
        assert_eq!(stairs.len(), 2);
        assert!((weight(&stairs) - 1.0).abs() < 1e-12);
        // A carpet is thickened to the thinnest collider, still at the floor.
        let carpet = collider_boxes(&[([0.0; 3], [1.0, 1.0 / 32.0, 1.0])], 0.25);
        assert!((carpet[0].max[1] - carpet[0].min[1] - MIN_COLLIDER).abs() < 1e-12 && carpet[0].min[1] == 0.0);
        // A lever: no shape, its mass in a tiny core at the centre.
        let lever = collider_boxes(&[], 1.0);
        assert_eq!(lever.len(), 1);
        assert!((lever[0].max[0] - lever[0].min[0] - MASS_CORE).abs() < 1e-12 && (weight(&lever) - 1.0).abs() < 1e-9);
        // Boxes past the cell (a fence's 1.5 height) are kept inside it; nonsense is dropped.
        let fence = collider_boxes(&[([0.375, 0.0, 0.375], [0.625, 1.5, 0.625]), ([f64::NAN, 0.0, 0.0], [1.0; 3])], 1.0);
        assert_eq!(fence.len(), 1);
        assert_eq!(fence[0].max[1], 1.0);
        assert!(is_whole_cube(&cube) && !is_whole_cube(&slab) && !is_whole_cube(&stairs));
    }

    #[test]
    fn whole_cubes_of_one_material_merge_into_few_boxes_that_cover_each_cell_once() {
        use std::collections::HashMap;
        // A filled 6 x 4 x 5 hull of one material is one box.
        let mut cells: HashMap<Pos, usize> = HashMap::new();
        for x in 0..6 {
            for y in 0..4 {
                for z in 0..5 {
                    cells.insert([x, y, z], 0);
                }
            }
        }
        assert_eq!(merge_cubes(&cells), vec![([0, 0, 0], [5, 3, 4], 0)]);
        // Another material in one corner, a hole in the middle, and a cell off on its own: every cell in exactly one
        // box of its own material, and still few boxes.
        cells.insert([0, 3, 0], 1);
        cells.remove(&[2, 1, 2]);
        cells.insert([9, 0, 0], 0);
        let boxes = merge_cubes(&cells);
        let mut covered: HashMap<Pos, usize> = HashMap::new();
        for (min, max, m) in &boxes {
            for x in min[0]..=max[0] {
                for y in min[1]..=max[1] {
                    for z in min[2]..=max[2] {
                        assert!(covered.insert([x, y, z], *m).is_none(), "{:?} twice", [x, y, z]);
                    }
                }
            }
        }
        assert_eq!(covered, cells);
        assert!(boxes.len() <= 10, "{} boxes", boxes.len());
        assert!(merge_cubes(&HashMap::new()).is_empty());
    }

    #[test]
    fn a_smart_propeller_pushes_across_its_pivot_as_near_up_as_it_can() {
        // Level: straight up.
        let up = smart_thrust_direction([1.0, 0.0, 0.0]).unwrap();
        assert!((up[1] - 1.0).abs() < 1e-12);
        // The ship rolled 30 degrees about z: the pivot x tilts, the push stays across it and as near up as it can.
        let (s, c) = (30f64.to_radians().sin(), 30f64.to_radians().cos());
        let tilted = smart_thrust_direction([c, s, 0.0]).unwrap();
        assert!((tilted[0] * c + tilted[1] * s).abs() < 1e-12);
        assert!((tilted[1] - c).abs() < 1e-12 && tilted[1] > 0.0);
        // A ship pitched about the pivot itself doesn't tilt the push at all.
        assert!((smart_thrust_direction([0.0, 0.0, 2.0]).unwrap()[1] - 1.0).abs() < 1e-12);
        // An upright pivot has no answer, nor does nonsense.
        assert_eq!(smart_thrust_direction([0.0, 1.0, 0.0]), None);
        assert_eq!(smart_thrust_direction([f64::NAN, 0.0, 0.0]), None);
        assert!(is_propeller(SMART_PROPELLER) && is_propeller(PROPELLER_BEARING) && !is_propeller(BURNER));
    }

    #[test]
    fn a_gyroscopic_bearing_keeps_its_push_upright_within_its_tilt_unless_powered() {
        let tilted = |deg: f64| [deg.to_radians().sin(), deg.to_radians().cos(), 0.0];
        // Tilted 30 degrees: pushed straight up; facing down, straight down.
        assert_eq!(gyro_thrust_direction(tilted(30.0), false), Some([0.0, 1.0, 0.0]));
        assert_eq!(gyro_thrust_direction([0.1, -1.0, 0.0], false), Some([0.0, -1.0, 0.0]));
        // Tilted 70 degrees: turned back 45, so 25 from upright.
        let d = gyro_thrust_direction(tilted(70.0), false).unwrap();
        assert!((d[1] - 25f64.to_radians().cos()).abs() < 1e-9 && d[0] > 0.0);
        // A redstone signal: along its facing.
        let f = tilted(30.0);
        let p = gyro_thrust_direction(f, true).unwrap();
        assert!((0..3).all(|i| (p[i] - f[i]).abs() < 1e-12));
        assert_eq!(gyro_thrust_direction([0.0; 3], false), None);
        assert!(is_sail_bearing(GYRO_BEARING) && is_propeller(GYRO_BEARING) && !is_sail_bearing(SMART_PROPELLER));
    }

    #[test]
    fn propeller_bearings_count_their_sails_and_push_by_the_measured_law() {
        use std::collections::HashMap;
        let mut cells: HashMap<Pos, String> = HashMap::new();
        cells.insert([0, 0, 0], PROPELLER_BEARING.into());
        cells.insert([0, 1, 0], "minecraft:oak_planks".into()); // the hub in front (facing up)
        for p in [[1, 1, 0], [2, 1, 0], [-1, 1, 0], [-2, 1, 0], [0, 1, 1], [0, 1, -1]] {
            cells.insert(p, "create:white_sail".into());
        }
        cells.insert([0, 2, 0], "simulated:red_symmetric_sail".into());
        // A sail elsewhere on the ship, joined only through a plank: not this propeller's.
        cells.insert([5, 1, 0], "create:white_sail".into());
        cells.insert([4, 1, 0], "minecraft:oak_planks".into());
        cells.insert([3, 1, 0], "minecraft:oak_planks".into());
        assert_eq!(propeller_sails(&cells, [0, 0, 0], Dir::Up), 7);
        assert_eq!(propeller_sails(&cells, [0, 0, 0], Dir::Down), 0);
        // The law at rest, at sea level's pressure: 64 RPM with 8 sails.
        let omega: f64 = 64.0 * std::f64::consts::TAU / 60.0;
        let want = SAIL_THRUST_COEFF * omega.powf(SAIL_OMEGA_EXPONENT) * 8f64.powf(SAIL_EXPONENT);
        assert!((bearing_thrust(64.0, 8, false, 0.0, 63.0) - want).abs() < 1e-9);
        // Spin and wrench reverse it; fewer than two sails push nothing; flying with it fades it.
        assert!((bearing_thrust(-64.0, 8, false, 0.0, 63.0) + want).abs() < 1e-9);
        assert!((bearing_thrust(64.0, 8, true, 0.0, 63.0) + want).abs() < 1e-9);
        assert_eq!(bearing_thrust(64.0, 1, false, 0.0, 63.0), 0.0);
        assert!(bearing_thrust(64.0, 8, false, 3.2, 63.0) < want / 2.0 + 1e-9);
        assert_eq!(bearing_thrust(64.0, 8, false, 6.4, 63.0), 0.0);
        assert!(is_sail("create:sail_frame") && !is_sail("create:sail_frame_x") && !is_sail("minecraft:white_wool"));
    }

    #[test]
    fn the_value_panel_sets_the_most_a_burner_or_vent_gives_and_a_lower_setting_settles_lower() {
        assert_eq!(panel_output(BURNER, None), BURNER_MAX);
        assert_eq!(panel_output(BURNER, Some(120)), 120.0);
        assert_eq!(panel_output(BURNER, Some(9000)), BURNER_MAX);
        assert_eq!(panel_output(BURNER, Some(-3)), 0.0);
        assert_eq!(panel_output(STEAM_VENT, None), 5000.0);
        assert_eq!(panel_output(STEAM_VENT, Some(800)), 800.0);
        // A balloon of 64 cells: at the top of the panel the air is capped by the room; turned down, less air, and a
        // ship settles lower (or not at all).
        let full = hot_air_target(&[(panel_output(BURNER, None), 15)], 64);
        let low = hot_air_target(&[(panel_output(BURNER, Some(40)), 15)], 64);
        assert_eq!((full, low), (64.0, 40.0));
        let mass = 30.0;
        let high = settling_height(full, mass).unwrap();
        let lower = settling_height(low, mass).unwrap();
        assert!(high > lower + 40.0, "{high} {lower}");
        // A vent's steam counts the same as hot air, scaled by its redstone.
        assert_eq!(hot_air_target(&[(panel_output(STEAM_VENT, Some(800)), 15)], 10_000), 800.0);
        assert_eq!(hot_air_target(&[(panel_output(STEAM_VENT, Some(800)), 3)], 10_000), 160.0);
    }

    #[test]
    fn levitite_holds_a_ship_up_but_never_lifts_it_and_resists_slow_motion() {
        // Enough levitite: it holds the whole weight, and no more.
        let still = levitite_force(3, 20.0, [0.0; 3]);
        assert!((still[1] - 20.0 * GRAVITY).abs() < 1e-9 && still[0] == 0.0 && still[2] == 0.0);
        assert_eq!(levitite_force(30, 20.0, [0.0; 3])[1], still[1]);
        // Too little: only its share.
        assert!((levitite_force(1, 20.0, [0.0; 3])[1] - 10.0 * GRAVITY).abs() < 1e-9);
        // Moving slowly it pushes back hard; quickly, a twentieth as hard for each unit of speed.
        let slow = levitite_force(3, 20.0, [0.5, 0.0, 0.0])[0] / 0.5;
        let fast = levitite_force(3, 20.0, [6.0, 0.0, 0.0])[0] / 6.0;
        assert!(slow < 0.0 && fast < 0.0 && slow / fast > 10.0);
        // Falling, it brakes the fall.
        assert!(levitite_force(3, 20.0, [0.0, -1.0, 0.0])[1] > still[1]);
        assert_eq!(levitite_force(0, 20.0, [1.0; 3]), [0.0; 3]);
        assert_eq!(levitite_force(3, f64::NAN, [1.0; 3]), [0.0; 3]);
        assert!(is_levitite("aeronautics:pearlescent_levitite") && !is_levitite("aeronautics:levitite_blend"));
    }
}
