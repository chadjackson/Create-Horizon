//! The server configs of Simulated, Aeronautics and Offroad (`simulated-server.toml`, `aeronautics-server.toml`,
//! `offroad-server.toml`), with their keys and defaults as the Cogtopia lab captured the files the mods generate
//! (`tests/java-oracles/{simulated,aeronautics,offroad}_config.json`, `config`). This port keeps them as
//! `config/create_rs/<the same name>` (a world's `serverconfig/create_rs/` copy wins), read when a world opens and
//! again whenever the file changes.
//!
//! The parser takes the part of TOML these files use: `[a.b.c]` sections, `key = number | true | false | "text"`,
//! quoted keys and `#` comments. A key that is missing or whose value doesn't read keeps its default; unknown keys are
//! ignored; nothing panics.
//!
//! Every key of the files is written out, also those this port doesn't use yet (marked so in the file, with the reason):
//! what they set isn't ported, or their name alone doesn't say what they do.
//!
//! The panel tops (`optical_sensor_max_range`, `laser_pointer_max_range`) are read by the server, which keeps what a
//! player sets under them, and by the client, which draws the panel: a client of a server with other tops shows its own.

use std::sync::{PoisonError, RwLock};

use crate::rules::portable_engine::COLOURS;

/// One of the three files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum File {
    Simulated,
    Aeronautics,
    Offroad,
}

impl File {
    pub const ALL: [File; 3] = [File::Simulated, File::Aeronautics, File::Offroad];

    /// Where the file is, relative to `config/`.
    pub fn path(self) -> &'static str {
        match self {
            File::Simulated => "create_rs/simulated-server.toml",
            File::Aeronautics => "create_rs/aeronautics-server.toml",
            File::Offroad => "create_rs/offroad-server.toml",
        }
    }

    /// The file a registered config path names (`/` or `\` separated).
    pub fn of_path(path: &str) -> Option<File> {
        let path = path.replace('\\', "/");
        File::ALL.into_iter().find(|f| path == f.path() || path.ends_with(&format!("/{}", f.path())))
    }

    fn title(self) -> &'static str {
        match self {
            File::Simulated => "Create Simulated",
            File::Aeronautics => "Create Aeronautics",
            File::Offroad => "Create Offroad",
        }
    }
}

/// A value in a file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Float(f64),
    Int(i64),
    Bool(bool),
}

impl Value {
    fn render(self) -> String {
        match self {
            Value::Float(v) => format!("{v:?}"),
            Value::Int(v) => v.to_string(),
            Value::Bool(v) => v.to_string(),
        }
    }
}

/// A key of a file: where it sits, its default, whether this port uses it, and what it does.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub file: File,
    pub section: &'static str,
    pub name: &'static str,
    pub default: Value,
    pub used: bool,
    pub doc: &'static str,
}

const fn k(file: File, section: &'static str, name: &'static str, default: Value, used: bool, doc: &'static str) -> Key {
    Key { file, section, name, default, used, doc }
}

use File::{Aeronautics as A, Offroad as O, Simulated as S};
use Value::{Bool as B, Float as F, Int as I};

const IMPACT: &str = "kinetics.stressValues.v2.impact";
const CAPACITY: &str = "kinetics.stressValues.v2.capacity";
const ENGINE: &str = "Stress capacity of a Portable Engine of this colour, per RPM.";

/// Every key of the three files, in the order the files list them.
pub const KEYS: &[Key] = &[
    // --- simulated-server.toml ---
    k(S, IMPACT, "rope_winch", F(4.0), true, "Stress impact of the Rope Winch, per RPM."),
    k(S, IMPACT, "auger_shaft", F(0.5), true, "Stress impact of the Auger Shaft, per RPM."),
    k(S, IMPACT, "torsion_spring", F(16.0), true, "Stress impact of the Torsion Spring, per RPM."),
    k(S, IMPACT, "auger_cog", F(0.5), true, "Stress impact of the Auger Cogwheel, per RPM."),
    k(S, IMPACT, "swivel_bearing", F(4.0), true, "Stress impact of the Swivel Bearing, per RPM."),
    k(S, CAPACITY, "light_blue_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "yellow_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "gray_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "black_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "red_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "lime_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "light_gray_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "pink_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "green_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "cyan_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "torsion_spring", F(8.0), true, "Stress capacity of the Torsion Spring springing back, per RPM."),
    k(S, CAPACITY, "brown_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "magenta_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "purple_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "steering_wheel", F(16.0), true, "Stress capacity of the Steering Wheel, per RPM."),
    k(S, CAPACITY, "white_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "blue_portable_engine", F(64.0), true, ENGINE),
    k(S, CAPACITY, "orange_portable_engine", F(64.0), true, ENGINE),
    k(S, "assembly", "maxBlocksMoved", I(128_000), true,
      "The most blocks a Physics Assembler moves. This port stops at 4096 whatever is set here; a lower number lowers it."),
    k(S, "assembly", "honeyGlueRange", I(48), true, "How far apart the two corners of a Honey Glue selection may be, in blocks (at most 128)."),
    k(S, "assembly", "mergingGlueRange", F(4.0), true, "How far apart two faces Merging Glue joins may be, in blocks."),
    k(S, "assembly", "maxDisassemblyTicks", I(20), false, "Not used yet: this port sets a ship down at once."),
    k(S, "assembly", "disassemblyDegreeTolerance", F(4.0), true, "How far a ship may be tilted and still be set down, in degrees."),
    k(S, "assembly", "disassemblyMaxVelocity", F(5.0), true, "The fastest a ship may move and still be set down, in blocks a second."),
    k(S, "assembly", "disassemblyMaxAngularVelocity", F(std::f64::consts::FRAC_PI_2), true,
      "The fastest a ship may turn and still be set down, in radians a second."),
    k(S, "assembly", "disallowMidAirDisassembly", B(true), true, "Whether a ship must be near the ground to be set down."),
    k(S, "assembly", "Primary Disassembly", B(false), false, "Not used yet: what it switches isn't known."),
    k(S, "physics", "redstoneMagnetStrength", F(1000.0), true, "A Redstone Magnet's force at one block, in newtons."),
    k(S, "physics", "dockingConnectorStrength", F(1000.0), true, "A Docking Connector's pull, in newtons."),
    k(S, "physics", "redstoneMagnetLinearAccelerationClamping", F(500.0), true,
      "The most a magnet accelerates a ship, in blocks a second squared."),
    k(S, "physics", "redstoneMagnetAngularAccelerationClamping", F(50.0), true,
      "The most a magnet turns a ship faster, in radians a second squared."),
    k(S, "physics", "dockingConnectorLinearAccelerationClamping", F(500.0), true,
      "The most a Docking Connector accelerates a ship, in blocks a second squared."),
    k(S, "physics", "dockingConnectorAngularAccelerationClamping", F(50.0), true,
      "The most a Docking Connector turns a ship faster, in radians a second squared."),
    k(S, "physics", "swivel_stiffness", F(1600.0), true,
      "Stiffness of a Swivel Bearing's and a docked pair's hold (per second squared); read when the joint is made."),
    k(S, "physics", "swivel_friction", F(0.3), true, "How hard an unlocked Swivel Bearing is braked: the share of its spin it loses a second."),
    k(S, "physics", "swivel_damping", F(40.0), true,
      "Damping of a Swivel Bearing's and a docked pair's hold (per second); read when the joint is made."),
    k(S, "physics", "docking_connector_angle", F(20.0), true, "Within this angle (degrees), two Docking Connectors lock."),
    k(S, "physics", "docking_connector_distance", F(0.5), true, "Within this distance (blocks), two Docking Connectors lock."),
    k(S, "physics", "handleMaxForce", F(120.0), false, "Not used yet: a Handle holds its player by a share of the gap, not by a force, and moves no ship."),
    k(S, "physics", "physics_staff_linear_stiffness", F(2650.0), true, "Stiffness of the Creative Physics Staff's hold on a ship's place."),
    k(S, "physics", "physics_staff_linear_damping", F(125.0), true, "Damping of the Creative Physics Staff's hold on a ship's place."),
    k(S, "physics", "physics_staff_angular_stiffness", F(10000.0), true,
      "Stiffness of the Creative Physics Staff's hold on a ship's turn."),
    k(S, "physics", "physics_staff_angular_damping", F(850.0), true, "Damping of the Creative Physics Staff's hold on a ship's turn."),
    k(S, "blocks", "optical_sensor_max_range", I(15), true,
      "The top of the Optical Sensor's value panel: the farthest its beam can be set to reach, in blocks."),
    k(S, "blocks", "laser_pointer_max_range", I(100), true,
      "The top of the Laser Pointer's value panel: the farthest its laser can be set to reach, in blocks."),
    k(S, "blocks", "max_rope_range", F(40.0), true, "The longest rope, in blocks."),
    k(S, "blocks", "max_rope_winch_stretch_allowed", F(25.0), true, "How far past its length a rope stretches before it snaps, in blocks."),
    k(S, "blocks", "max_rope_zipline_angle", F(85.0), true, "The steepest rope a player can slide down with a Wrench, in degrees from level."),
    k(S, "blocks", "max_swivel_bearing_speed", F(96.0), true, "The fastest a Swivel Bearing turns its ship, in RPM."),
    k(S, "blocks", "docking_connector_fe_capacity", I(10_000), false, "Not used yet: Docking Connectors pass no energy."),
    k(S, "blocks", "docking_connector_fe_throughput", I(10_000), false, "Not used yet: Docking Connectors pass no energy."),
    k(S, "equipment", "maxPlungerLauncherShots", I(100), true, "How many shots wear a Plunger Launcher out; a full Backtank's air is worth as many."),
    k(S, "equipment", "maxPlungerLauncherRange", I(64), true, "How far from where it was fired a plunger is lost, in blocks."),
    // --- aeronautics-server.toml ---
    k(A, "physics", "recoil_magnitude", F(0.2), false, "Not used yet: the Mounted Potato Cannon has no recoil here."),
    k(A, "physics", "propellerBearingThrust", F(0.2), true, "Propeller Bearings' thrust, relative to this default."),
    k(A, "physics", "propellerBearingAirflow", F(0.05), true, "Propeller Bearings' airflow, relative to this default."),
    k(A, "physics", "woodenPropellerThrust", F(1.0), true, "Wooden Propeller thrust, a factor on 2 newtons per RPM."),
    k(A, "physics", "woodenPropellerAirflow", F(0.1), true, "Wooden Propeller airflow, blocks a second per RPM."),
    k(A, "physics", "andesitePropellerThrust", F(1.0), true, "Andesite Propeller thrust, a factor on 2 newtons per RPM."),
    k(A, "physics", "andesitePropellerAirflow", F(0.1), true, "Andesite Propeller airflow, blocks a second per RPM."),
    k(A, "physics", "smartPropellerThrust", F(1.0), true, "Smart Propeller thrust, a factor on 2 newtons per RPM."),
    k(A, "physics", "smartPropellerAirflow", F(0.1), true, "Smart Propeller airflow, blocks a second per RPM."),
    k(A, "physics", "hotAirStrength", F(1.5), true, "Lift of one block of hot air, in units of its weight at sea level."),
    k(A, "physics", "steamStrength", F(1.5), true, "Lift of one block of steam, in units of its weight at sea level."),
    k(A, "blocks", "break_blocks_on_levitite_crystallize", B(true), true, "Whether mould blocks break when Levitite Blend crystallises."),
    k(A, "blocks", "hot_air_burner_max", I(500), true, "The most hot air a Hot Air Burner gives."),
    k(A, "blocks", "hot_air_burner_max_range", I(80), true, "How far a Hot Air Burner's search for its balloon reaches, in blocks."),
    k(A, "blocks", "steam_vent_hot_air_amount", I(5000), true, "The most steam a Steam Vent gives."),
    k(A, "blocks", "steam_vent_max_range", I(80), true, "How far a Steam Vent's search for its balloon reaches, in blocks."),
    k(A, IMPACT, "smart_propeller", F(4.0), true, "Stress impact of the Smart Propeller, per RPM."),
    k(A, IMPACT, "gyroscopic_propeller_bearing", F(2.0), true, "Stress impact of the Gyroscopic Propeller Bearing, per RPM."),
    k(A, IMPACT, "mounted_potato_cannon", F(2.0), true, "Stress impact of the Mounted Potato Cannon, per RPM."),
    k(A, IMPACT, "propeller_bearing", F(2.0), true, "Stress impact of the Propeller Bearing, per RPM."),
    k(A, IMPACT, "andesite_propeller", F(4.0), true, "Stress impact of the Andesite Propeller, per RPM."),
    k(A, IMPACT, "wooden_propeller", F(4.0), true, "Stress impact of the Wooden Propeller, per RPM."),
    // --- offroad-server.toml ---
    k(O, "blocks", "borehead_bearing_search_radius", F(1.5), true, "How far round itself a Rock Cutting Wheel cuts, in blocks (at most 8)."),
    k(O, "blocks", "borehead_bearing_stall_recovery_ticks", I(10), true,
      "Ticks with nothing left to cut before a stalled Borehead Bearing turns again."),
    k(O, "blocks", "borehead_bearing_stalling_enabled", B(true), true, "Whether a Borehead Bearing stands still while its wheels cut."),
    k(O, "blocks", "borehead_bearing_rotation_divisor", F(4.0), true,
      "A Borehead Bearing's structure turns at the input speed over this; read when it takes the structure."),
    k(O, IMPACT, "wheel_mount", F(16.0), true, "Stress impact of the Wheel Mount, per RPM."),
    k(O, IMPACT, "borehead_bearing", F(8.0), true, "Stress impact of the Borehead Bearing, per RPM and Rock Cutting Wheel."),
];

/// The values this port uses. `DEFAULT` holds the mods' defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirshipConfig {
    // Simulated.
    pub rope_winch_impact: f64,
    pub auger_shaft_impact: f64,
    pub torsion_spring_impact: f64,
    pub auger_cog_impact: f64,
    pub swivel_bearing_impact: f64,
    pub torsion_spring_capacity: f64,
    pub steering_wheel_capacity: f64,
    /// In the order of `portable_engine::COLOURS`.
    pub portable_engine_capacity: [f64; COLOURS.len()],
    pub max_blocks_moved: i64,
    pub honey_glue_range: i64,
    pub merging_glue_range: f64,
    pub disassembly_degree_tolerance: f64,
    pub disassembly_max_velocity: f64,
    pub disassembly_max_angular_velocity: f64,
    pub disallow_mid_air_disassembly: bool,
    pub redstone_magnet_strength: f64,
    pub docking_connector_strength: f64,
    pub magnet_linear_clamp: f64,
    pub magnet_angular_clamp: f64,
    pub docking_linear_clamp: f64,
    pub docking_angular_clamp: f64,
    pub swivel_stiffness: f64,
    pub swivel_friction: f64,
    pub swivel_damping: f64,
    pub docking_connector_angle: f64,
    pub docking_connector_distance: f64,
    pub staff_linear_stiffness: f64,
    pub staff_linear_damping: f64,
    pub staff_angular_stiffness: f64,
    pub staff_angular_damping: f64,
    pub optical_sensor_max: i64,
    pub laser_pointer_max: i64,
    pub max_rope_range: f64,
    pub max_rope_winch_stretch: f64,
    pub max_zipline_angle: f64,
    pub max_swivel_bearing_speed: f64,
    pub plunger_shots: i64,
    pub plunger_range: i64,
    // Aeronautics.
    pub propeller_bearing_thrust: f64,
    pub propeller_bearing_airflow: f64,
    pub wooden_propeller_thrust: f64,
    pub wooden_propeller_airflow: f64,
    pub andesite_propeller_thrust: f64,
    pub andesite_propeller_airflow: f64,
    pub smart_propeller_thrust: f64,
    pub smart_propeller_airflow: f64,
    pub hot_air_strength: f64,
    pub steam_strength: f64,
    pub break_moulds: bool,
    pub hot_air_burner_max: i64,
    pub hot_air_burner_range: i64,
    pub steam_vent_max: i64,
    pub steam_vent_range: i64,
    pub smart_propeller_impact: f64,
    pub gyro_bearing_impact: f64,
    pub potato_cannon_impact: f64,
    pub propeller_bearing_impact: f64,
    pub andesite_propeller_impact: f64,
    pub wooden_propeller_impact: f64,
    // Offroad.
    pub borehead_radius: f64,
    pub borehead_recovery_ticks: i64,
    pub borehead_stalling: bool,
    pub borehead_divisor: f64,
    pub wheel_mount_impact: f64,
    pub borehead_impact: f64,
}

impl AirshipConfig {
    pub const DEFAULT: AirshipConfig = AirshipConfig {
        rope_winch_impact: 4.0,
        auger_shaft_impact: 0.5,
        torsion_spring_impact: 16.0,
        auger_cog_impact: 0.5,
        swivel_bearing_impact: 4.0,
        torsion_spring_capacity: 8.0,
        steering_wheel_capacity: 16.0,
        portable_engine_capacity: [64.0; COLOURS.len()],
        max_blocks_moved: 128_000,
        honey_glue_range: 48,
        merging_glue_range: 4.0,
        disassembly_degree_tolerance: 4.0,
        disassembly_max_velocity: 5.0,
        disassembly_max_angular_velocity: std::f64::consts::FRAC_PI_2,
        disallow_mid_air_disassembly: true,
        redstone_magnet_strength: 1000.0,
        docking_connector_strength: 1000.0,
        magnet_linear_clamp: 500.0,
        magnet_angular_clamp: 50.0,
        docking_linear_clamp: 500.0,
        docking_angular_clamp: 50.0,
        swivel_stiffness: 1600.0,
        swivel_friction: 0.3,
        swivel_damping: 40.0,
        docking_connector_angle: 20.0,
        docking_connector_distance: 0.5,
        staff_linear_stiffness: 2650.0,
        staff_linear_damping: 125.0,
        staff_angular_stiffness: 10000.0,
        staff_angular_damping: 850.0,
        optical_sensor_max: 15,
        laser_pointer_max: 100,
        max_rope_range: 40.0,
        max_rope_winch_stretch: 25.0,
        max_zipline_angle: 85.0,
        max_swivel_bearing_speed: 96.0,
        plunger_shots: 100,
        plunger_range: 64,
        propeller_bearing_thrust: 0.2,
        propeller_bearing_airflow: 0.05,
        wooden_propeller_thrust: 1.0,
        wooden_propeller_airflow: 0.1,
        andesite_propeller_thrust: 1.0,
        andesite_propeller_airflow: 0.1,
        smart_propeller_thrust: 1.0,
        smart_propeller_airflow: 0.1,
        hot_air_strength: 1.5,
        steam_strength: 1.5,
        break_moulds: true,
        hot_air_burner_max: 500,
        hot_air_burner_range: 80,
        steam_vent_max: 5000,
        steam_vent_range: 80,
        smart_propeller_impact: 4.0,
        gyro_bearing_impact: 2.0,
        potato_cannon_impact: 2.0,
        propeller_bearing_impact: 2.0,
        andesite_propeller_impact: 4.0,
        wooden_propeller_impact: 4.0,
        borehead_radius: 1.5,
        borehead_recovery_ticks: 10,
        borehead_stalling: true,
        borehead_divisor: 4.0,
        wheel_mount_impact: 16.0,
        borehead_impact: 8.0,
    };

    /// The field a used key sets.
    fn slot(&mut self, file: File, section: &str, name: &str) -> Option<Slot<'_>> {
        use Slot::{Bool as Sb, Float as Sf, Int as Si};
        Some(match (file, section, name) {
            (S, IMPACT, "rope_winch") => Sf(&mut self.rope_winch_impact),
            (S, IMPACT, "auger_shaft") => Sf(&mut self.auger_shaft_impact),
            (S, IMPACT, "torsion_spring") => Sf(&mut self.torsion_spring_impact),
            (S, IMPACT, "auger_cog") => Sf(&mut self.auger_cog_impact),
            (S, IMPACT, "swivel_bearing") => Sf(&mut self.swivel_bearing_impact),
            (S, CAPACITY, "torsion_spring") => Sf(&mut self.torsion_spring_capacity),
            (S, CAPACITY, "steering_wheel") => Sf(&mut self.steering_wheel_capacity),
            (S, CAPACITY, name) => Sf(&mut self.portable_engine_capacity[engine_colour(name)?]),
            (S, "assembly", "maxBlocksMoved") => Si(&mut self.max_blocks_moved),
            (S, "assembly", "honeyGlueRange") => Si(&mut self.honey_glue_range),
            (S, "assembly", "mergingGlueRange") => Sf(&mut self.merging_glue_range),
            (S, "assembly", "disassemblyDegreeTolerance") => Sf(&mut self.disassembly_degree_tolerance),
            (S, "assembly", "disassemblyMaxVelocity") => Sf(&mut self.disassembly_max_velocity),
            (S, "assembly", "disassemblyMaxAngularVelocity") => Sf(&mut self.disassembly_max_angular_velocity),
            (S, "assembly", "disallowMidAirDisassembly") => Sb(&mut self.disallow_mid_air_disassembly),
            (S, "physics", "redstoneMagnetStrength") => Sf(&mut self.redstone_magnet_strength),
            (S, "physics", "dockingConnectorStrength") => Sf(&mut self.docking_connector_strength),
            (S, "physics", "redstoneMagnetLinearAccelerationClamping") => Sf(&mut self.magnet_linear_clamp),
            (S, "physics", "redstoneMagnetAngularAccelerationClamping") => Sf(&mut self.magnet_angular_clamp),
            (S, "physics", "dockingConnectorLinearAccelerationClamping") => Sf(&mut self.docking_linear_clamp),
            (S, "physics", "dockingConnectorAngularAccelerationClamping") => Sf(&mut self.docking_angular_clamp),
            (S, "physics", "swivel_stiffness") => Sf(&mut self.swivel_stiffness),
            (S, "physics", "swivel_friction") => Sf(&mut self.swivel_friction),
            (S, "physics", "swivel_damping") => Sf(&mut self.swivel_damping),
            (S, "physics", "docking_connector_angle") => Sf(&mut self.docking_connector_angle),
            (S, "physics", "docking_connector_distance") => Sf(&mut self.docking_connector_distance),
            (S, "physics", "physics_staff_linear_stiffness") => Sf(&mut self.staff_linear_stiffness),
            (S, "physics", "physics_staff_linear_damping") => Sf(&mut self.staff_linear_damping),
            (S, "physics", "physics_staff_angular_stiffness") => Sf(&mut self.staff_angular_stiffness),
            (S, "physics", "physics_staff_angular_damping") => Sf(&mut self.staff_angular_damping),
            (S, "blocks", "optical_sensor_max_range") => Si(&mut self.optical_sensor_max),
            (S, "blocks", "laser_pointer_max_range") => Si(&mut self.laser_pointer_max),
            (S, "blocks", "max_rope_range") => Sf(&mut self.max_rope_range),
            (S, "blocks", "max_rope_winch_stretch_allowed") => Sf(&mut self.max_rope_winch_stretch),
            (S, "blocks", "max_rope_zipline_angle") => Sf(&mut self.max_zipline_angle),
            (S, "blocks", "max_swivel_bearing_speed") => Sf(&mut self.max_swivel_bearing_speed),
            (S, "equipment", "maxPlungerLauncherShots") => Si(&mut self.plunger_shots),
            (S, "equipment", "maxPlungerLauncherRange") => Si(&mut self.plunger_range),
            (A, "physics", "propellerBearingThrust") => Sf(&mut self.propeller_bearing_thrust),
            (A, "physics", "propellerBearingAirflow") => Sf(&mut self.propeller_bearing_airflow),
            (A, "physics", "woodenPropellerThrust") => Sf(&mut self.wooden_propeller_thrust),
            (A, "physics", "woodenPropellerAirflow") => Sf(&mut self.wooden_propeller_airflow),
            (A, "physics", "andesitePropellerThrust") => Sf(&mut self.andesite_propeller_thrust),
            (A, "physics", "andesitePropellerAirflow") => Sf(&mut self.andesite_propeller_airflow),
            (A, "physics", "smartPropellerThrust") => Sf(&mut self.smart_propeller_thrust),
            (A, "physics", "smartPropellerAirflow") => Sf(&mut self.smart_propeller_airflow),
            (A, "physics", "hotAirStrength") => Sf(&mut self.hot_air_strength),
            (A, "physics", "steamStrength") => Sf(&mut self.steam_strength),
            (A, "blocks", "break_blocks_on_levitite_crystallize") => Sb(&mut self.break_moulds),
            (A, "blocks", "hot_air_burner_max") => Si(&mut self.hot_air_burner_max),
            (A, "blocks", "hot_air_burner_max_range") => Si(&mut self.hot_air_burner_range),
            (A, "blocks", "steam_vent_hot_air_amount") => Si(&mut self.steam_vent_max),
            (A, "blocks", "steam_vent_max_range") => Si(&mut self.steam_vent_range),
            (A, IMPACT, "smart_propeller") => Sf(&mut self.smart_propeller_impact),
            (A, IMPACT, "gyroscopic_propeller_bearing") => Sf(&mut self.gyro_bearing_impact),
            (A, IMPACT, "mounted_potato_cannon") => Sf(&mut self.potato_cannon_impact),
            (A, IMPACT, "propeller_bearing") => Sf(&mut self.propeller_bearing_impact),
            (A, IMPACT, "andesite_propeller") => Sf(&mut self.andesite_propeller_impact),
            (A, IMPACT, "wooden_propeller") => Sf(&mut self.wooden_propeller_impact),
            (O, IMPACT, "wheel_mount") => Sf(&mut self.wheel_mount_impact),
            (O, IMPACT, "borehead_bearing") => Sf(&mut self.borehead_impact),
            (O, "blocks", "borehead_bearing_search_radius") => Sf(&mut self.borehead_radius),
            (O, "blocks", "borehead_bearing_stall_recovery_ticks") => Si(&mut self.borehead_recovery_ticks),
            (O, "blocks", "borehead_bearing_stalling_enabled") => Sb(&mut self.borehead_stalling),
            (O, "blocks", "borehead_bearing_rotation_divisor") => Sf(&mut self.borehead_divisor),
            _ => return None,
        })
    }

    /// `file`'s keys back to their defaults, then those `text` sets that read.
    pub fn with_file(mut self, file: File, text: &str) -> AirshipConfig {
        let mut defaults = AirshipConfig::DEFAULT;
        for key in KEYS.iter().filter(|key| key.file == file) {
            if let (Some(mine), Some(default)) = (self.slot(file, key.section, key.name), defaults.slot(file, key.section, key.name)) {
                mine.copy_from(default);
            }
        }
        for (section, name, value) in parse(text) {
            if let Some(slot) = self.slot(file, &section, &name) {
                slot.set(value);
            }
        }
        self
    }

    /// A used key's value, as the file would write it.
    pub fn value(&self, key: &Key) -> Option<Value> {
        let mut copy = *self;
        copy.slot(key.file, key.section, key.name).map(|s| s.get())
    }

    /// A Swivel Bearing's hold, also a docked pair's: stiffness (s⁻²) and damping (s⁻¹), never negative.
    pub fn swivel_hold(&self) -> (f64, f64) {
        (finite_or(self.swivel_stiffness, 1600.0).max(0.0), finite_or(self.swivel_damping, 40.0).max(0.0))
    }

    /// The Creative Physics Staff's hold on a ship's place: stiffness and damping, never negative.
    pub fn staff_hold(&self) -> (f64, f64) {
        (finite_or(self.staff_linear_stiffness, 2650.0).max(0.0), finite_or(self.staff_linear_damping, 125.0).max(0.0))
    }

    /// The staff's hold on a ship's turn: stiffness and damping, never negative.
    pub fn staff_angular_hold(&self) -> (f64, f64) {
        (finite_or(self.staff_angular_stiffness, 10000.0).max(0.0), finite_or(self.staff_angular_damping, 850.0).max(0.0))
    }

    /// The stress capacity per RPM of the Portable Engine `block`, never negative; 0 for another block.
    pub fn engine_capacity(&self, block: &str) -> f32 {
        let colour = block.strip_prefix("simulated:").and_then(engine_colour);
        colour.map_or(0.0, |i| self.portable_engine_capacity[i].max(0.0) as f32)
    }

    /// How far apart Honey Glue's two corners may be, in blocks. `assumed`: never past 128, so one click can't search
    /// a whole landscape.
    pub fn honey_range(&self) -> f64 {
        self.honey_glue_range.clamp(1, 128) as f64
    }

    /// The tops of the Optical Sensor's and the Laser Pointer's value panels, at least a block.
    pub fn optical_top(&self) -> i32 {
        self.optical_sensor_max.clamp(1, 1024) as i32
    }

    pub fn laser_top(&self) -> i32 {
        self.laser_pointer_max.clamp(1, 1024) as i32
    }

    /// The Plunger Launcher's durability, at least one shot.
    pub fn plunger_max_shots(&self) -> u32 {
        self.plunger_shots.clamp(1, i64::from(i32::MAX)) as u32
    }
}

/// Which of `portable_engine::COLOURS` the engine key or block path `name` (`red_portable_engine`) is.
fn engine_colour(name: &str) -> Option<usize> {
    let colour = name.strip_suffix("_portable_engine")?;
    COLOURS.iter().position(|c| *c == colour)
}

impl Default for AirshipConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

fn finite_or(v: f64, or: f64) -> f64 {
    if v.is_finite() { v } else { or }
}

enum Slot<'a> {
    Float(&'a mut f64),
    Int(&'a mut i64),
    Bool(&'a mut bool),
}

impl Slot<'_> {
    /// Takes `value` if it reads as this slot's type and is finite; else leaves the slot alone.
    fn set(self, value: Value) {
        match (self, value) {
            (Slot::Float(s), Value::Float(v)) if v.is_finite() => *s = v,
            (Slot::Float(s), Value::Int(v)) => *s = v as f64,
            (Slot::Int(s), Value::Int(v)) => *s = v,
            (Slot::Int(s), Value::Float(v)) if v.is_finite() && v.fract() == 0.0 && v.abs() < 9e15 => *s = v as i64,
            (Slot::Bool(s), Value::Bool(v)) => *s = v,
            _ => {}
        }
    }

    fn get(&self) -> Value {
        match self {
            Slot::Float(s) => Value::Float(**s),
            Slot::Int(s) => Value::Int(**s),
            Slot::Bool(s) => Value::Bool(**s),
        }
    }

    fn copy_from(self, other: Slot<'_>) {
        self.set(other.get());
    }
}

// --- the files ---------------------------------------------------------------------------------------------------

/// The text written to `file` when it is missing: every key with its default, under its section, each with a comment.
pub fn default_text(file: File) -> String {
    let mut out = format!(
        "# {} server config, as Create (Rust) reads it.\n# The keys and defaults are the mod's own; keys marked \"Not used yet\" do nothing in this port.\n",
        file.title()
    );
    let mut section = "";
    for key in KEYS.iter().filter(|key| key.file == file) {
        if key.section != section {
            section = key.section;
            out.push_str(&format!("\n[{section}]\n"));
        }
        let name = if key.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            key.name.to_owned()
        } else {
            format!("\"{}\"", key.name)
        };
        out.push_str(&format!("# {}\n{name} = {}\n", key.doc, key.default.render()));
    }
    out
}

/// The `(section, key, value)` of each line of `text` that reads; the rest is skipped.
pub fn parse(text: &str) -> Vec<(String, String, Value)> {
    let mut out = Vec::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[') {
            // `[a.b]` (and `[[a]]`, which these files don't have: skipped by naming no section).
            section = match inner.strip_suffix(']') {
                Some(name) if !name.starts_with('[') => name.split('.').map(|p| unquote(p.trim())).collect::<Vec<_>>().join("."),
                _ => String::from("\u{0}"),
            };
            continue;
        }
        let Some((key, value)) = split_key(line) else { continue };
        if let Some(value) = read_value(value.trim()) {
            out.push((section.clone(), key, value));
        }
    }
    out
}

/// The line without its `#` comment (a `#` inside quotes stays).
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

fn unquote(s: &str) -> String {
    s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s).to_owned()
}

/// `key = value`, the key bare or quoted.
fn split_key(line: &str) -> Option<(String, &str)> {
    if let Some(rest) = line.strip_prefix('"') {
        let end = rest.find('"')?;
        let after = rest[end + 1..].trim_start().strip_prefix('=')?;
        return Some((rest[..end].to_owned(), after));
    }
    let (key, value) = line.split_once('=')?;
    let key = key.trim();
    (!key.is_empty()).then(|| (key.to_owned(), value))
}

fn read_value(v: &str) -> Option<Value> {
    match v {
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        _ => {}
    }
    if v.starts_with('"') {
        return None;
    }
    let digits: String = v.chars().filter(|c| *c != '_').collect();
    if let Ok(i) = digits.parse::<i64>() {
        return Some(Value::Int(i));
    }
    match digits.parse::<f64>() {
        Ok(f) if f.is_finite() => Some(Value::Float(f)),
        _ => None,
    }
}

// --- the live config ---------------------------------------------------------------------------------------------

static CURRENT: RwLock<AirshipConfig> = RwLock::new(AirshipConfig::DEFAULT);

/// The config in force (a copy: no lock is held after this returns, so a caller may call into the game freely).
pub fn current() -> AirshipConfig {
    *CURRENT.read().unwrap_or_else(PoisonError::into_inner)
}

/// Reads `text` as `file` into the config in force. False for a path that isn't one of the three files.
pub fn install(path: &str, text: &str) -> bool {
    let Some(file) = File::of_path(path) else { return false };
    let mut current = CURRENT.write().unwrap_or_else(PoisonError::into_inner);
    *current = current.with_file(file, text);
    true
}

/// The used keys whose value differs from the default, as `file: section.key = value` lines (for `/airship config`).
pub fn describe(config: &AirshipConfig) -> Vec<String> {
    KEYS.iter()
        .filter(|key| key.used)
        .filter_map(|key| {
            let value = config.value(key)?;
            (value != key.default).then(|| format!("{}: {}.{} = {}", key.file.path(), key.section, key.name, value.render()))
        })
        .collect()
}

/// A used key's value in force, by `section.key` (any file): for `/airship config <key>`.
pub fn lookup(config: &AirshipConfig, dotted: &str) -> Option<String> {
    KEYS.iter()
        .filter(|key| key.used)
        .find(|key| format!("{}.{}", key.section, key.name) == dotted || key.name == dotted)
        .and_then(|key| config.value(key).map(|v| format!("{}.{} = {}", key.section, key.name, v.render())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_used_key_has_a_field_and_its_default_is_the_struct_default() {
        let config = AirshipConfig::DEFAULT;
        let mut fields = 0;
        for key in KEYS {
            match config.value(key) {
                Some(value) => {
                    assert!(key.used, "{}.{} has a field but is marked unused", key.section, key.name);
                    assert_eq!(value, key.default, "{}.{}", key.section, key.name);
                    fields += 1;
                }
                None => assert!(!key.used, "{}.{} is marked used but has no field", key.section, key.name),
            }
        }
        // Every field is reached by exactly one key.
        assert_eq!(fields, 80);
    }

    #[test]
    fn the_default_texts_read_back_as_the_defaults() {
        for file in File::ALL {
            let text = default_text(file);
            let mut changed = AirshipConfig::DEFAULT;
            changed.hot_air_strength = 9.0;
            changed.max_rope_range = 1.0;
            changed.wheel_mount_impact = 1.0;
            let back = changed.with_file(file, &text);
            for key in KEYS.iter().filter(|key| key.file == file && key.used) {
                assert_eq!(back.value(key), Some(key.default), "{}", key.name);
            }
            // Every key, used or not, is in the text once, under its section.
            let parsed = parse(&text);
            assert_eq!(parsed.len(), KEYS.iter().filter(|key| key.file == file).count());
            for key in KEYS.iter().filter(|key| key.file == file) {
                assert!(parsed.iter().any(|(s, n, v)| s == key.section && n == key.name && *v == key.default), "{}", key.name);
            }
        }
        assert!(default_text(File::Simulated).contains("\"Primary Disassembly\" = false"));
        assert!(default_text(File::Aeronautics).contains("[kinetics.stressValues.v2.impact]\n"));
    }

    #[test]
    fn overrides_apply_to_their_own_file_only() {
        let text = "[physics]\nhotAirStrength = 3.0 # stronger\nsteamStrength=2\n[blocks]\nhot_air_burner_max = 250\nbreak_blocks_on_levitite_crystallize = false\n";
        let c = AirshipConfig::DEFAULT.with_file(File::Aeronautics, text);
        assert_eq!(c.hot_air_strength, 3.0);
        assert_eq!(c.steam_strength, 2.0);
        assert_eq!(c.hot_air_burner_max, 250);
        assert!(!c.break_moulds);
        assert_eq!(c.wooden_propeller_thrust, 1.0);
        // The same text read as another file sets nothing.
        assert_eq!(AirshipConfig::DEFAULT.with_file(File::Simulated, text), AirshipConfig::DEFAULT);
    }

    #[test]
    fn nested_and_quoted_sections_and_keys() {
        let text = "[kinetics.stressValues.v2.impact]\nwheel_mount = 8\n[\"assembly\"]\n\"disallowMidAirDisassembly\" = false\n";
        let c = AirshipConfig::DEFAULT.with_file(File::Offroad, text);
        assert_eq!(c.wheel_mount_impact, 8.0);
        let c = AirshipConfig::DEFAULT.with_file(File::Simulated, text);
        assert!(!c.disallow_mid_air_disassembly);
        // `[kinetics.stressValues.v2.impact]` in Simulated's file is its own impacts, not the capacities.
        let c = AirshipConfig::DEFAULT.with_file(File::Simulated, "[kinetics.stressValues.v2.capacity]\ntorsion_spring = 4\n");
        assert_eq!(c.torsion_spring_capacity, 4.0);
        assert_eq!(c.torsion_spring_impact, 16.0);
    }

    #[test]
    fn bad_values_fall_back_and_unknown_keys_are_ignored() {
        let text = "[physics]\nhotAirStrength = \"lots\"\nsteamStrength = nan\nwoodenPropellerThrust = [1, 2]\nnot_a_key = 4\n\
                    garbage line\n[blocks]\nhot_air_burner_max = 2.5\nbreak_blocks_on_levitite_crystallize = 1\nsteam_vent_hot_air_amount = 4000.0\n";
        let c = AirshipConfig::DEFAULT.with_file(File::Aeronautics, text);
        assert_eq!(c.hot_air_strength, 1.5);
        assert_eq!(c.steam_strength, 1.5);
        assert_eq!(c.wooden_propeller_thrust, 1.0);
        assert_eq!(c.hot_air_burner_max, 500);
        assert!(c.break_moulds);
        assert_eq!(c.steam_vent_max, 4000);
        // A key taken out of the file goes back to its default.
        let set = AirshipConfig::DEFAULT.with_file(File::Aeronautics, "[physics]\nhotAirStrength = 3\n");
        assert_eq!(set.with_file(File::Aeronautics, "").hot_air_strength, 1.5);
        // Nothing reads: no panic, all defaults.
        assert_eq!(AirshipConfig::DEFAULT.with_file(File::Simulated, "[[x]]\n= 3\n[\n\"unterminated = 4\n"), AirshipConfig::DEFAULT);
    }

    #[test]
    fn each_portable_engine_has_its_own_capacity() {
        let text = "[kinetics.stressValues.v2.capacity]\nred_portable_engine = 128\nblack_portable_engine = -1\nteal_portable_engine = 5\n";
        let c = AirshipConfig::DEFAULT.with_file(File::Simulated, text);
        assert_eq!(c.engine_capacity("simulated:red_portable_engine"), 128.0);
        assert_eq!(c.engine_capacity("simulated:black_portable_engine"), 0.0);
        assert_eq!(c.engine_capacity("simulated:light_blue_portable_engine"), 64.0);
        assert_eq!(c.engine_capacity("simulated:teal_portable_engine"), 0.0);
        assert_eq!(c.steering_wheel_capacity, 16.0);
    }

    #[test]
    fn numbers_out_of_bounds_are_brought_back() {
        let text = "[assembly]\nhoneyGlueRange = 100000\n[blocks]\noptical_sensor_max_range = 0\n[equipment]\nmaxPlungerLauncherShots = -4\n";
        let c = AirshipConfig::DEFAULT.with_file(File::Simulated, text);
        assert_eq!((c.honey_range(), c.optical_top(), c.laser_top(), c.plunger_max_shots()), (128.0, 1, 100, 1));
    }

    #[test]
    fn paths_name_their_files() {
        assert_eq!(File::of_path("create_rs/simulated-server.toml"), Some(File::Simulated));
        assert_eq!(File::of_path("create_rs\\offroad-server.toml"), Some(File::Offroad));
        assert_eq!(File::of_path("serverconfig/create_rs/aeronautics-server.toml"), Some(File::Aeronautics));
        assert_eq!(File::of_path("create_rs/other.toml"), None);
    }

    #[test]
    fn describe_lists_what_differs() {
        assert!(describe(&AirshipConfig::DEFAULT).is_empty());
        let c = AirshipConfig::DEFAULT.with_file(File::Aeronautics, "[physics]\nhotAirStrength = 3.0\n");
        assert_eq!(describe(&c), ["create_rs/aeronautics-server.toml: physics.hotAirStrength = 3.0"]);
        assert_eq!(lookup(&c, "hotAirStrength").as_deref(), Some("physics.hotAirStrength = 3.0"));
        assert_eq!(lookup(&c, "blocks.max_rope_range").as_deref(), Some("blocks.max_rope_range = 40.0"));
        assert_eq!(lookup(&c, "nothing"), None);
    }
}
