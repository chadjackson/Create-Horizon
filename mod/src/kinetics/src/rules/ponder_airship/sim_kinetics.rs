//! Simulated's kinetic scenes: the Analog Transmission, the Directional Gearshift, the Torsion Spring, the Auger Shaft
//! and the Steering Wheel.

use super::{Color, Face, Particle, Story, centre, top};
use crate::Pos;

pub fn stories() -> Vec<Story> {
    vec![
        analog_transmission(),
        directional_gearshift(),
        torsion_spring(),
        auger_shaft_intro(),
        auger_shaft_extracting(),
        steering_wheel_intro(),
        steering_wheel_comparator(),
    ]
}

/// A north-south redstone wire at `power`.
const fn wire_ns(power: &'static str) -> [(&'static str, &'static str); 5] {
    [("east", "none"), ("south", "side"), ("north", "side"), ("west", "none"), ("power", power)]
}

/// `analog_transmission` (6 x 3 x 6): on layer 1 a shaft line along x through the transmission at (2, 1, 2), driven
/// from the east by a large cogwheel under a cogwheel and read by a speedometer at its west end; the transmission's
/// cogwheel drives a cogwheel to its south, a gearbox and a line to a second large cogwheel, and a cogwheel above it
/// with a shaft to a second speedometer (layer 2). An Analog Lever with a wire to its north side powers it.
fn analog_transmission() -> Story {
    let mut s = Story::new("simulated", "analog_transmission", "analog_transmission", [6, 3, 6])
        .items(&["simulated:analog_transmission"])
        .adapted("speeds are set to what the captions say; the input stays where the structure has it");
    // The shaft side (the large cogwheel turns at half the cogwheel above it, the other way) and the cogwheel side.
    let shaft: [(Pos, f32); 6] =
        [([5, 0, 3], -0.5), ([5, 1, 2], 1.0), ([4, 1, 2], 1.0), ([3, 1, 2], 1.0), ([1, 1, 2], 1.0), ([0, 1, 2], 1.0)];
    let cog: [(Pos, f32); 8] = [
        ([2, 1, 3], 1.0),
        ([3, 1, 3], 1.0),
        ([3, 1, 4], 1.0),
        ([3, 1, 5], 1.0),
        ([4, 0, 5], -0.5),
        ([2, 2, 2], 1.0),
        ([1, 2, 2], 1.0),
        ([0, 2, 2], 1.0),
    ];
    let set = |s: &mut Story, side: &[(Pos, f32)], rpm: f32| {
        for &(pos, ratio) in side {
            s.speed(vec![pos], rpm * ratio);
        }
    };
    let wire = |s: &mut Story, power: &'static str| {
        s.set_block(Story::at(2, 1, 1), "minecraft:redstone_wire", &wire_ns(power));
    };
    s.base_plate();
    set(&mut s, &shaft, 32.0);
    set(&mut s, &cog, -32.0);
    s.idle(10);
    s.show(Story::cuboid([1, 1, 2], [5, 1, 5]), Face::Down);
    s.idle(5);
    s.show([Story::at(0, 1, 2), Story::at(0, 1, 3)].concat(), Face::Down);
    s.idle(5);
    s.show([Story::cuboid([0, 2, 2], [2, 2, 2]), Story::at(0, 2, 3)].concat(), Face::Down);
    s.idle(20);
    s.text_at(70, centre(2, 1, 2));
    s.idle(80);
    s.marker();
    s.show([Story::at(2, 1, 0), Story::at(3, 1, 0), Story::at(2, 1, 1), Story::at(3, 1, 1)].concat(), Face::Down);
    s.idle(20);
    s.control(top(2, 1, 0), 30);
    wire(&mut s, "7");
    s.particles(Particle::Redstone, centre(2, 1, 1), [0.0, 0.0, 0.0], true, 1.0, 10);
    set(&mut s, &cog, -10.0);
    s.text_at(70, centre(2, 1, 2));
    s.idle(80);
    s.text_at(50, centre(0, 2, 2));
    s.idle(60);
    s.marker();
    s.control(top(2, 1, 0), 30);
    wire(&mut s, "12");
    set(&mut s, &cog, -4.0);
    s.text_at(60, centre(2, 1, 2));
    s.idle(70);
    s.text_at(50, centre(0, 2, 2));
    s.idle(60);
    s.marker();
    // The input through the cogwheel: the shaft turns faster.
    set(&mut s, &cog, -32.0);
    set(&mut s, &shaft, 64.0);
    s.text_at(70, centre(2, 1, 3));
    s.idle(80);
    s.text_at(50, centre(0, 1, 2));
    s.idle(60);
    s.marker();
    s.control(top(2, 1, 0), 30);
    wire(&mut s, "15");
    set(&mut s, &shaft, 32.0);
    set(&mut s, &cog, 0.0);
    s.text_at(70, centre(2, 1, 2));
    s.idle(80);
    set(&mut s, &cog, 12.0);
    s.text(60);
    s.idle(70);
    s
}

/// `directional_gearshift` (6 x 2 x 5): a Directional Gearshift at (3, 1, 2) on a shaft line along x, driven from its
/// east end by a large cogwheel, with a lever and a wire to its north side and another pair to its south side.
fn directional_gearshift() -> Story {
    let mut s = Story::new("simulated", "directional_gearshift", "directional_gearshift", [6, 2, 5])
        .items(&["simulated:directional_gearshift"])
        .adapted("which side is the straight one (north here) is the port's guess");
    let output = Story::cuboid([1, 1, 2], [2, 1, 2]);
    let (north_lever, north_wire) = (Story::at(3, 1, 0), Story::at(3, 1, 1));
    let (south_lever, south_wire) = (Story::at(3, 1, 4), Story::at(3, 1, 3));
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([3, 1, 2], [5, 1, 2]), Face::Down);
    s.idle(5);
    s.show(output.clone(), Face::Down);
    s.idle(15);
    s.text_at(70, centre(3, 1, 2));
    s.idle(80);
    s.marker();
    s.show([north_lever.clone(), north_wire.clone()].concat(), Face::Down);
    s.show([south_lever.clone(), south_wire.clone()].concat(), Face::Down);
    s.idle(20);
    s.toggle(north_lever.clone());
    s.set_block(north_wire.clone(), "minecraft:redstone_wire", &wire_ns("15"));
    s.speed(output.clone(), 32.0);
    s.text_at(70, centre(3, 1, 1));
    s.idle(80);
    s.marker();
    s.toggle(north_lever.clone());
    s.set_block(north_wire.clone(), "minecraft:redstone_wire", &wire_ns("0"));
    s.toggle(south_lever);
    s.set_block(south_wire, "minecraft:redstone_wire", &wire_ns("15"));
    s.speed(output.clone(), -32.0);
    s.text_at(70, centre(3, 1, 3));
    s.idle(80);
    s.marker();
    s.toggle(north_lever);
    s.set_block(north_wire, "minecraft:redstone_wire", &wire_ns("15"));
    s.speed(output, 0.0);
    s.text_at(70, centre(3, 1, 2));
    s.idle(80);
    s
}

/// `torsion_spring` (7 x 4 x 5): a shaft line along x on layer 1 from a cogwheel over a large cogwheel (east) through a
/// Torsion Spring at (3, 1, 2) to a Mechanical Bearing facing west, which carries a log with two sails on it. A lever
/// and a wire stand north of the line's east end; comparators north and south of the spring feed nixie tubes.
fn torsion_spring() -> Story {
    let mut s = Story::new("simulated", "torsion_spring", "torsion_spring", [7, 4, 5])
        .items(&["simulated:torsion_spring"])
        .tags(&["simulated:physics_behavior"])
        .adapted("the angle limit is 90 degrees here (assumed) and the nixie tubes show no number");
    let input: [(Pos, f32); 4] = [([6, 0, 3], -0.5), ([6, 1, 2], 1.0), ([5, 1, 2], 1.0), ([4, 1, 2], 1.0)];
    let output = vec![[2, 1, 2], [1, 1, 2]];
    let drive = |s: &mut Story, rpm: f32| {
        for &(pos, ratio) in &input {
            s.speed(vec![pos], rpm * ratio);
        }
    };
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([1, 1, 2], [6, 1, 2]), Face::Down);
    s.idle(5);
    let sails = s.show_independent(Story::cuboid([0, 1, 2], [0, 3, 2]), Face::Down);
    s.pivot(sails, [0.5, 1.5, 2.5]);
    s.idle(20);
    // 32 rpm is 9.6 degrees a tick: a quarter turn in about ten ticks, then the spring holds the output.
    drive(&mut s, 32.0);
    s.speed(output.clone(), 32.0);
    s.rotate_section(sails, [90.0, 0.0, 0.0], 10);
    s.text_at(70, centre(3, 1, 2));
    s.idle(10);
    s.speed(output.clone(), 0.0);
    s.idle(70);
    s.marker();
    drive(&mut s, 0.0);
    s.speed(output.clone(), -32.0);
    s.rotate_section(sails, [-90.0, 0.0, 0.0], 10);
    s.text_at(70, centre(3, 1, 2));
    s.idle(10);
    s.speed(output.clone(), 0.0);
    s.idle(70);
    s.marker();
    s.outline([3.2, 2.0, 2.2], [3.8, 2.05, 2.8], Color::White, 60);
    s.text_at(60, top(3, 1, 2));
    s.idle(70);
    s.outline_blocks(&[[1, 1, 2]], Color::White, 60);
    s.text_at(60, centre(1, 1, 2));
    s.idle(70);
    s.marker();
    s.show(Story::cuboid([5, 1, 0], [5, 1, 1]), Face::Down);
    s.idle(15);
    s.toggle(Story::at(5, 1, 0));
    s.set_block(Story::at(5, 1, 1), "minecraft:redstone_wire", &wire_ns("15"));
    drive(&mut s, 32.0);
    s.speed(output.clone(), 32.0);
    s.rotate_section(sails, [90.0, 0.0, 0.0], 10);
    s.idle(10);
    s.speed(output, 0.0);
    s.idle(10);
    drive(&mut s, 0.0);
    s.text_at(70, centre(3, 1, 2));
    s.idle(80);
    s.marker();
    let readers = [Story::cuboid([2, 1, 0], [3, 1, 1]), Story::cuboid([3, 1, 3], [4, 1, 4])].concat();
    s.show(readers, Face::Down);
    s.idle(15);
    s.toggle(vec![[3, 1, 1], [3, 1, 3]]);
    s.set_block(
        Story::at(3, 1, 0),
        "minecraft:redstone_wire",
        &[("east", "none"), ("south", "side"), ("north", "none"), ("west", "side"), ("power", "7")],
    );
    s.set_block(
        Story::at(3, 1, 4),
        "minecraft:redstone_wire",
        &[("east", "side"), ("south", "none"), ("north", "side"), ("west", "none"), ("power", "7")],
    );
    s.text_at(70, centre(3, 1, 1));
    s.idle(80);
    s
}

/// `auger_shaft/intro` (5 x 4 x 6): an Auger Shaft four blocks long along z on andesite casings at x 2, layer 2, its
/// south end turned by a cogwheel over another and a large cogwheel; a depot beside its south part.
fn auger_shaft_intro() -> Story {
    let mut s = Story::new("simulated", "auger_shaft_intro", "auger_shaft/intro", [5, 4, 6])
        .items(&["simulated:auger_shaft", "simulated:auger_cog"])
        .adapted("the casing and the item flow indicator are pointed at, not shown");
    s.base_plate();
    s.idle(10);
    s.show([Story::cuboid([2, 1, 1], [2, 1, 4]), Story::at(1, 1, 4), Story::at(2, 1, 5)].concat(), Face::Down);
    s.idle(5);
    s.show(Story::cuboid([2, 2, 1], [2, 2, 5]), Face::Down);
    s.idle(20);
    s.item("minecraft:iron_ingot", [2.5, 2.6, 1.3], [0.0, 0.0, 0.05], 60);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.marker();
    s.control(top(2, 2, 2), 30);
    s.text_at(60, top(2, 2, 2));
    s.idle(20);
    s.set_block(Story::at(2, 2, 2), "simulated:auger_cog", &[("axis", "z"), ("section", "middle")]);
    s.idle(50);
    s.marker();
    s.item("create:industrial_iron_block", [2.5, 3.3, 3.5], [0.0, 0.0, 0.0], 40);
    s.outline_blocks(&[[2, 2, 3]], Color::White, 50);
    s.text_at(60, centre(2, 2, 3));
    s.idle(70);
    s.marker();
    s.item("minecraft:iron_ingot", [2.5, 2.6, 1.3], [0.0, 0.0, 0.05], 60);
    s.text_at(60, top(2, 2, 2));
    s.idle(70);
    s.text_at(60, centre(2, 2, 3));
    s.idle(70);
    s.marker();
    s.outline_blocks(&[[2, 2, 2]], Color::Red, 60);
    s.text_at(60, centre(2, 2, 2));
    s.idle(70);
    s.outline_blocks(&[[2, 2, 1]], Color::Red, 60);
    s.outline_blocks(&[[2, 2, 4]], Color::Red, 60);
    s.text_at(60, centre(2, 2, 4));
    s.idle(70);
    s
}

/// `auger_shaft/extracting` (8 x 3 x 7): a row of three Mechanical Drills over three Mechanical Ploughs facing north at
/// planks, with cogwheels and an Auger Cog behind each layer; a short auger runs south from each cog to a depot. A
/// line from a large cogwheel in the east turns them through a gearbox.
fn auger_shaft_extracting() -> Story {
    let mut s = Story::new("simulated", "auger_shaft_extracting", "auger_shaft/extracting", [8, 3, 7])
        .items(&["simulated:auger_shaft", "simulated:auger_cog"]);
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([2, 1, 3], [7, 2, 5]), Face::Down);
    s.idle(5);
    s.show(Story::cuboid([2, 1, 2], [4, 2, 2]), Face::South);
    s.idle(20);
    s.text_at(70, centre(3, 1, 3));
    s.idle(80);
    s.marker();
    s.outline_blocks(&Story::cuboid([2, 1, 2], [4, 2, 2]), Color::Green, 60);
    s.text_at(60, centre(2, 2, 2));
    s.idle(70);
    s.marker();
    s.show(Story::cuboid([2, 1, 1], [4, 2, 1]), Face::Down);
    s.idle(20);
    s.text_at(60, centre(3, 2, 1));
    s.idle(30);
    for x in 2..=4 {
        s.destroy([x, 2, 1]);
        s.idle(6);
    }
    for x in 2..=4 {
        s.destroy([x, 1, 1]);
        s.idle(6);
    }
    s.item("minecraft:oak_planks", [3.5, 2.6, 3.5], [0.0, 0.0, 0.05], 40);
    s.item("minecraft:oak_planks", [3.5, 1.6, 3.5], [0.0, 0.0, 0.05], 40);
    s.text_at(60, centre(3, 1, 5));
    s.idle(45);
    s.item("minecraft:oak_planks", [2.5, 1.95, 5.5], [0.0, 0.0, 0.0], 40);
    s.idle(25);
    s
}

/// `steering_wheel/intro` (5 x 6 x 5): a Steering Wheel on the floor at (2, 2, 2) over an encased chain drive, whose
/// second half turns a Mechanical Bearing facing up with a column of six sails on it.
fn steering_wheel_intro() -> Story {
    let mut s = Story::new("simulated", "steering_wheel_intro", "steering_wheel/intro", [5, 6, 5])
        .items(&["simulated:steering_wheel"])
        .adapted("the wheel itself isn't drawn turning, and its new planks are shown as an item");
    let drive = vec![[2, 1, 2], [2, 1, 3], [2, 2, 3]];
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([2, 1, 2], [2, 2, 3]), Face::Down);
    s.idle(10);
    let sails = s.show_independent(Story::cuboid([2, 3, 3], [2, 5, 4]), Face::Down);
    s.pivot(sails, [2.5, 3.0, 3.5]);
    s.idle(20);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.marker();
    s.control(top(2, 2, 2), 40);
    s.text_at(60, top(2, 2, 2));
    s.idle(70);
    // A quarter turn in a second: 15 rpm while the wheel turns.
    s.speed(drive.clone(), 15.0);
    s.rotate_section(sails, [0.0, 90.0, 0.0], 20);
    s.text_at(60, top(2, 2, 2));
    s.idle(20);
    s.speed(drive.clone(), 0.0);
    s.idle(50);
    s.marker();
    s.text_at(70, top(2, 2, 2));
    for _ in 0..2 {
        s.speed(drive.clone(), 15.0);
        s.rotate_section(sails, [0.0, -45.0, 0.0], 10);
        s.idle(10);
        s.speed(drive.clone(), 0.0);
        s.idle(20);
    }
    s.idle(20);
    s.marker();
    s.outline([2.2, 2.6, 1.95], [2.8, 2.9, 2.0], Color::White, 60);
    s.text_at(60, [2.5, 2.75, 2.0]);
    s.idle(70);
    s.outline_blocks(&[[2, 2, 3]], Color::White, 60);
    s.text_at(60, centre(2, 2, 3));
    s.idle(70);
    s.marker();
    s.item("minecraft:oak_planks", [2.5, 3.2, 2.5], [0.0, -0.01, 0.0], 40);
    s.control(top(2, 2, 2), 40);
    s.text_at(60, top(2, 2, 2));
    s.idle(70);
    s
}

/// `steering_wheel/comparator` (5 x 2 x 5): a Steering Wheel at (2, 1, 2) with a comparator on each side and one on its
/// back; nixie tubes beyond the side ones and a redstone lamp beyond the back one.
fn steering_wheel_comparator() -> Story {
    let mut s = Story::new("simulated", "steering_wheel_comparator", "steering_wheel/comparator", [5, 2, 5])
        .items(&["simulated:steering_wheel"])
        .adapted("the wheel isn't drawn turning and the nixie tubes show no number");
    s.base_plate();
    s.idle(10);
    s.show(Story::at(2, 1, 2), Face::Down);
    s.idle(10);
    s.show(Story::cuboid([0, 1, 2], [1, 1, 2]), Face::Down);
    s.show(Story::cuboid([3, 1, 2], [4, 1, 2]), Face::Down);
    s.idle(20);
    s.control(top(2, 1, 2), 30);
    s.idle(15);
    s.toggle(vec![[1, 1, 2]]);
    s.text_at(70, centre(1, 1, 2));
    s.idle(80);
    s.marker();
    s.outline([2.2, 1.6, 1.95], [2.8, 1.9, 2.0], Color::White, 60);
    s.text_at(70, [2.5, 1.75, 2.0]);
    s.idle(80);
    s.marker();
    s.show(Story::cuboid([2, 1, 3], [2, 1, 4]), Face::Down);
    s.idle(20);
    s.control(top(2, 1, 2), 30);
    s.toggle(vec![[2, 1, 3]]);
    s.set_block(Story::at(2, 1, 4), "minecraft:redstone_lamp", &[("lit", "true")]);
    s.text_at(70, centre(2, 1, 3));
    s.idle(80);
    s
}
