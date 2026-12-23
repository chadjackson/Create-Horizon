//! Simulated's sensor scenes: the Altitude, Gimbal and Velocity Sensors, the Navigation Table, the Laser Pointer
//! and Laser Sensor, and the Optical Sensor.

use super::sim_redstone::{EAST_WEST, NORTH_SOUTH, POWER, wire};
use super::{Color, Face, Story, centre, top};

pub fn stories() -> Vec<Story> {
    vec![altitude_sensor(), gimbal_sensor(), velocity_sensor(), navigation_table(), laser_pointer(), optical_sensor()]
}

/// `sensor/altitude_sensor` (8 x 5 x 9): a platform (x and z 1 to 5, casing in its middle) with an Altitude Sensor at
/// (2, 1, 3) wired to a Nixie Tube at (4, 1, 3), the wire at strength 5; puffs of wool and concrete clouds in the
/// corners of layers 2 to 4.
fn altitude_sensor() -> Story {
    let mut s = Story::new("simulated", "altitude_sensor_into", "sensor/altitude_sensor", [8, 5, 9])
        .items(&["simulated:altitude_sensor"])
        .tags(&["simulated:physics_sensors"])
        .adapted("the platform rises a little while the clouds sink past it; the Nixie Tube doesn't count");
    s.yaw(-20.0);
    let platform = s.show_independent(Story::cuboid([1, 0, 1], [5, 1, 5]), Face::Up);
    s.idle(20);
    let clouds = s.show_independent(Story::cuboid([0, 2, 0], [7, 4, 8]), Face::Down);
    s.idle(15);
    s.text_at(70, centre(2, 1, 3));
    s.idle(80);
    s.marker();
    // Going up: stronger.
    s.text_at(70, centre(2, 1, 3));
    s.move_section(platform, [0.0, 0.5, 0.0], 60);
    s.move_section(clouds, [0.0, -1.5, 0.0], 60);
    for power in [6, 7, 8] {
        s.idle(20);
        wire(&mut s, [3, 1, 3], EAST_WEST, power);
    }
    s.idle(30);
    s.marker();
    s.control(top(2, 1, 3), 40);
    s.text_at(70, top(2, 1, 3));
    s.idle(80);
    s.marker();
    // Turned round: going up, weaker.
    s.text_at(70, centre(2, 1, 3));
    s.move_section(platform, [0.0, 0.5, 0.0], 60);
    s.move_section(clouds, [0.0, -1.5, 0.0], 60);
    for power in [7, 6, 5] {
        s.idle(20);
        wire(&mut s, [3, 1, 3], EAST_WEST, power);
    }
    s.idle(30);
    s.marker();
    s.outline_blocks(&[[2, 1, 3]], Color::White, 70);
    s.text_at(70, centre(2, 1, 3));
    s.idle(80);
    s.control(top(2, 1, 3), 40);
    s.text_at(70, top(2, 1, 3));
    s.idle(80);
    s
}

/// `sensor/gimbal_sensor` (5 x 4 x 5): a cross of casing and scaffolding on layer 2 with a Gimbal Sensor in its middle
/// on layer 3, a wire out of each of its four sides to a Nixie Tube at the edge, and a Redstone Lamp under each tube.
fn gimbal_sensor() -> Story {
    let mut s = Story::new("simulated", "gimbal_sensor_intro", "sensor/gimbal_sensor", [5, 4, 5])
        .items(&["simulated:gimbal_sensor"])
        .tags(&["simulated:physics_sensors"])
        .adapted("the lamps under the tubes show the side that is powered; the strengths are the port's");
    let west = [1, 3, 2];
    let east = [3, 3, 2];
    let north = [2, 3, 1];
    let lamp = |s: &mut Story, at: [i32; 3], lit: &'static str| {
        s.set_block(vec![at], "minecraft:redstone_lamp", &[("lit", lit)]);
    };
    s.base_plate();
    s.idle(10);
    let platform = s.show_independent(Story::cuboid([0, 2, 0], [4, 3, 4]), Face::Down);
    s.pivot(platform, [2.5, 2.5, 2.5]);
    s.idle(20);
    s.text_at(70, centre(2, 3, 2));
    s.idle(80);
    s.marker();
    // Tilted, west side down: the west side is powered.
    s.rotate_section(platform, [0.0, 0.0, 15.0], 20);
    s.idle(20);
    wire(&mut s, west, EAST_WEST, 15);
    lamp(&mut s, [0, 2, 2], "true");
    s.text_at(70, centre(1, 3, 2));
    s.idle(80);
    s.marker();
    s.outline([2.25, 4.0, 2.25], [2.75, 4.05, 2.75], Color::White, 140);
    s.text_at(70, top(2, 3, 2));
    s.idle(80);
    // Inverted: the uphill side instead.
    wire(&mut s, west, EAST_WEST, 0);
    lamp(&mut s, [0, 2, 2], "false");
    wire(&mut s, east, EAST_WEST, 15);
    lamp(&mut s, [4, 2, 2], "true");
    s.text_at(60, centre(3, 3, 2));
    s.idle(70);
    s.marker();
    // Tilted about the other axis too: its side answers on its own.
    s.rotate_section(platform, [15.0, 0.0, 0.0], 20);
    s.idle(20);
    wire(&mut s, north, NORTH_SOUTH, 15);
    lamp(&mut s, [2, 2, 0], "true");
    s.text_at(70, centre(2, 3, 1));
    s.idle(80);
    s
}

/// `sensor/velocity_sensor` (9 x 8 x 43): a plate (z 2 to 6) and then a long track of ice to the south; on the plate
/// a sled of casing with a Velocity Sensor on top (2, 2, 4) between two Nixie Tubes, north and south of it; north of
/// it an arm of industrial iron and girders on a Swivel Bearing.
fn velocity_sensor() -> Story {
    let mut s = Story::new("simulated", "velocity_sensor", "sensor/velocity_sensor", [9, 8, 43])
        .items(&["simulated:velocity_sensor"])
        .tags(&["simulated:physics_sensors"])
        .plate(0, 0, 9)
        .adapted("the sled slides a few blocks down the start of the ice; the track beyond isn't shown");
    let sensor = |s: &mut Story, power: usize| {
        s.set_block(
            Story::at(2, 2, 4),
            "simulated:velocity_sensor",
            &[("facing", "up"), ("axis_along_first", "false"), ("powered", POWER[power])],
        );
    };
    s.show(Story::cuboid([0, 0, 0], [8, 0, 10]), Face::Up);
    s.idle(10);
    s.show(Story::cuboid([1, 1, 0], [8, 4, 2]), Face::Down);
    s.idle(10);
    let sled = s.show_independent(Story::cuboid([1, 1, 3], [3, 2, 5]), Face::Down);
    s.idle(20);
    s.text_at(70, centre(2, 2, 4));
    s.idle(80);
    s.marker();
    // Sliding south: the signal goes out of its north side.
    sensor(&mut s, 9);
    s.move_section(sled, [0.0, 0.0, 3.0], 40);
    s.text_at(70, centre(2, 2, 4));
    s.idle(40);
    s.outline_blocks(&[[2, 2, 6]], Color::Output, 30);
    s.idle(30);
    sensor(&mut s, 0);
    s.idle(20);
    s.marker();
    s.outline([2.25, 3.0, 7.25], [2.75, 3.05, 7.75], Color::White, 70);
    s.text_at(70, top(2, 2, 7));
    s.idle(80);
    s.move_section(sled, [0.0, 0.0, -3.0], 20);
    s.idle(30);
    s.marker();
    // Turned towards the motion: out of its south side.
    sensor(&mut s, 9);
    s.move_section(sled, [0.0, 0.0, 3.0], 40);
    s.text_at(70, centre(2, 2, 6));
    s.idle(40);
    s.outline_blocks(&[[2, 2, 8]], Color::Output, 30);
    s.idle(30);
    sensor(&mut s, 0);
    s.idle(20);
    s.marker();
    // Pushed sideways: not along its axis, nothing.
    s.move_section(sled, [1.0, 0.0, 0.0], 30);
    s.text_at(70, centre(3, 2, 7));
    s.idle(80);
    s
}

/// `sensor/navigation_table` (8 x 4 x 8): a round platform of casing and scaffolding on a Swivel Bearing (layers 2
/// and 3) with a Navigation Table in its middle (3, 3, 3), a wire out of each side, Redstone Lamps at its edges; a
/// second table on the ground (1, 1, 1) wired to two lamps; to the south a girder post with a lodestone on top
/// (3, 3, 7), by a poppy and a sign.
fn navigation_table() -> Story {
    let mut s = Story::new("simulated", "navigation_table", "sensor/navigation_table", [8, 4, 8])
        .items(&["simulated:navigation_table"])
        .tags(&["simulated:physics_sensors", "simulated:navigation_items"])
        .adapted("the platform turns by a set angle; the strengths are the port's (15, then 11 at 45 degrees)");
    let lamp = |s: &mut Story, at: [i32; 3], lit: &'static str| {
        s.set_block(vec![at], "minecraft:redstone_lamp", &[("lit", lit)]);
    };
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([1, 1, 1], [6, 1, 5]), Face::Down);
    s.idle(10);
    let platform = s.show_independent(Story::cuboid([1, 2, 1], [5, 3, 5]), Face::Down);
    s.pivot(platform, [3.5, 2.5, 3.5]);
    s.idle(20);
    s.text_at(70, centre(3, 3, 3));
    s.idle(80);
    s.marker();
    // A compass on it, a lodestone to the south.
    s.control(top(3, 3, 3), 40);
    s.text_at(60, top(3, 3, 3));
    s.idle(70);
    s.show(Story::cuboid([2, 1, 6], [3, 3, 7]), Face::Down);
    s.idle(15);
    s.outline_blocks(&[[3, 3, 7]], Color::Green, 70);
    wire(&mut s, [3, 3, 4], NORTH_SOUTH, 15);
    lamp(&mut s, [3, 2, 5], "true");
    wire(&mut s, [1, 1, 2], NORTH_SOUTH, 15);
    lamp(&mut s, [1, 1, 3], "true");
    s.text_at(70, centre(3, 3, 4));
    s.idle(80);
    s.marker();
    // Turned 45 degrees: the two sides nearest it share a weaker signal.
    s.rotate_section(platform, [0.0, 45.0, 0.0], 30);
    s.idle(30);
    wire(&mut s, [3, 3, 4], NORTH_SOUTH, 11);
    wire(&mut s, [2, 3, 3], EAST_WEST, 11);
    lamp(&mut s, [1, 2, 3], "true");
    s.text_at(70, centre(3, 3, 3));
    s.idle(80);
    s.marker();
    // Another item, another target: east.
    s.rotate_section(platform, [0.0, -45.0, 0.0], 30);
    wire(&mut s, [3, 3, 4], NORTH_SOUTH, 0);
    wire(&mut s, [2, 3, 3], EAST_WEST, 0);
    lamp(&mut s, [3, 2, 5], "false");
    lamp(&mut s, [1, 2, 3], "false");
    wire(&mut s, [1, 1, 2], NORTH_SOUTH, 0);
    lamp(&mut s, [1, 1, 3], "false");
    s.idle(30);
    s.control(top(3, 3, 3), 40);
    s.idle(20);
    wire(&mut s, [4, 3, 3], EAST_WEST, 15);
    lamp(&mut s, [5, 2, 3], "true");
    wire(&mut s, [2, 1, 1], EAST_WEST, 15);
    lamp(&mut s, [3, 1, 1], "true");
    s.line(centre(3, 3, 3), [9.0, 3.5, 3.5], Color::Green, 60);
    s.text_at(70, centre(4, 3, 3));
    s.idle(80);
    s
}

/// `sensor/lasers/laser_pointer` (5 x 2 x 5): a Laser Pointer at (3, 1, 4) facing north, fed by an Analog Lever and a
/// wire with a Nixie Tube; an iron block at (3, 1, 2) in its way; a Laser Sensor at (3, 1, 0) facing south, wired to
/// a second Nixie Tube.
fn laser_pointer() -> Story {
    let mut s = Story::new("simulated", "laser_pointer", "sensor/lasers/laser_pointer", [5, 2, 5])
        .items(&["simulated:laser_pointer", "simulated:laser_sensor"])
        .tags(&["simulated:physics_sensors"])
        .adapted("the laser is drawn as a line; its colour in the filter part is the port's");
    let pointer = |s: &mut Story, powered: &'static str| {
        s.set_block(
            Story::at(3, 1, 4),
            "simulated:laser_pointer",
            &[("facing", "north"), ("powered", powered), ("inverted", "false")],
        );
    };
    let sensor = |s: &mut Story, powered: &'static str| {
        s.set_block(Story::at(3, 1, 0), "simulated:laser_sensor", &[("facing", "south"), ("powered", powered), ("target", "wall")]);
    };
    let muzzle = [3.5, 1.5, 4.0];
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([0, 1, 4], [3, 1, 4]), Face::Down);
    s.idle(10);
    s.show(Story::at(3, 1, 2), Face::Down);
    s.idle(15);
    s.control(top(1, 1, 4), 30);
    wire(&mut s, [2, 1, 4], EAST_WEST, 8);
    pointer(&mut s, "true");
    s.line(muzzle, [3.5, 1.5, 3.0], Color::Red, 160);
    s.text_at(70, centre(3, 1, 4));
    s.idle(80);
    s.marker();
    s.text_at(70, centre(3, 1, 2));
    s.idle(80);
    s.marker();
    // Out of the way: the sensor sees it.
    s.hide(Story::at(3, 1, 2), Face::Up);
    s.show(Story::cuboid([1, 1, 0], [3, 1, 0]), Face::Down);
    s.idle(15);
    s.line(muzzle, [3.5, 1.5, 1.0], Color::Red, 160);
    sensor(&mut s, "true");
    wire(&mut s, [2, 1, 0], EAST_WEST, 8);
    s.text_at(70, centre(3, 1, 0));
    s.idle(80);
    s.control(top(1, 1, 4), 30);
    wire(&mut s, [2, 1, 4], EAST_WEST, 15);
    wire(&mut s, [2, 1, 0], EAST_WEST, 15);
    s.text_at(70, centre(1, 1, 0));
    s.idle(80);
    s.marker();
    // A filter on the sensor: a laser of another colour no longer counts.
    s.control(top(3, 1, 0), 40);
    s.text_at(60, top(3, 1, 0));
    s.idle(70);
    s.line(muzzle, [3.5, 1.5, 1.0], Color::Blue, 60);
    sensor(&mut s, "false");
    wire(&mut s, [2, 1, 0], EAST_WEST, 0);
    s.text_at(70, centre(3, 1, 0));
    s.idle(80);
    s.marker();
    // A wrench on its front or back: the output inverted.
    s.line(muzzle, [3.5, 1.5, 1.0], Color::Red, 160);
    s.control([3.5, 1.5, 1.0], 40);
    s.text_at(70, centre(3, 1, 0));
    s.idle(80);
    s.outline([3.2, 1.2, 4.95], [3.8, 1.8, 5.05], Color::White, 70);
    s.text_at(70, [3.5, 1.5, 5.0]);
    s.idle(80);
    s
}

/// `sensor/lasers/optical_sensor` (5 x 3 x 5): two Optical Sensors facing north at (1, 1, 3) and (3, 1, 3), each with
/// a Nixie Tube on top; an oak trapdoor at (1, 1, 1) before the first; before the second a wire and a third sensor at
/// (3, 1, 1) facing west, with a Redstone Lamp behind it.
fn optical_sensor() -> Story {
    let mut s = Story::new("simulated", "optical_sensor", "sensor/lasers/optical_sensor", [5, 3, 5])
        .items(&["simulated:optical_sensor"])
        .tags(&["simulated:physics_sensors"])
        .adapted("the beam is drawn as a line; the Nixie Tubes don't count");
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([1, 1, 3], [1, 2, 3]), Face::Down);
    s.idle(15);
    s.line([1.5, 1.5, 3.0], [1.5, 1.5, -1.0], Color::Red, 70);
    s.text_at(70, centre(1, 1, 3));
    s.idle(80);
    s.marker();
    s.show(Story::at(1, 1, 1), Face::Down);
    s.idle(15);
    s.line([1.5, 1.5, 3.0], [1.5, 1.5, 2.0], Color::Red, 70);
    s.set_block(Story::at(1, 1, 3), "simulated:optical_sensor", &[("facing", "north"), ("powered", "true"), ("target", "wall")]);
    s.text_at(70, centre(1, 1, 1));
    s.idle(80);
    s.marker();
    // The second one sees a block two away: a weaker signal.
    s.show(Story::cuboid([3, 1, 1], [3, 2, 3]), Face::Down);
    s.idle(15);
    s.line([3.5, 1.5, 3.0], [3.5, 1.5, 2.0], Color::Red, 70);
    s.text_at(70, centre(3, 2, 3));
    s.idle(80);
    s.outline([1.2, 1.2, 3.95], [1.8, 1.8, 4.05], Color::White, 70);
    s.text_at(70, [1.5, 1.5, 4.0]);
    s.idle(80);
    s.marker();
    // A filter on the third: only the trapdoor counts.
    s.show(Story::at(3, 1, 0), Face::Down);
    s.idle(10);
    s.control(top(3, 1, 1), 40);
    s.text_at(60, top(3, 1, 1));
    s.idle(70);
    s.line([3.0, 1.5, 1.5], [2.0, 1.5, 1.5], Color::Red, 70);
    s.set_block(Story::at(3, 1, 1), "simulated:optical_sensor", &[("facing", "west"), ("powered", "true"), ("target", "wall")]);
    s.set_block(Story::at(3, 1, 0), "minecraft:redstone_lamp", &[("lit", "true")]);
    s.text_at(70, centre(1, 1, 1));
    s.idle(80);
    s
}
