//! Simulated's scenes of moving parts: the Swivel Bearing, nozzles, sails and Symmetric Sails, and the Portable Engine.

use super::{Color, Face, Particle, Story, centre, top};

pub fn stories() -> Vec<Story> {
    vec![
        swivel_bearing_intro(),
        swivel_bearing_passthrough(),
        swivel_bearing_unlocking(),
        nozzle(),
        symmetric_sail(),
        symmetric_sail_windmill(),
        portable_engine(),
    ]
}

/// `swivel_bearing/intro` (6 x 5 x 5): a Swivel Bearing facing up at (2, 1, 2) with its link block above it, a
/// beam of casing on layer 3 and a lever, redstone and a lamp on top of it; a small cogwheel beside the bearing, fed
/// by a large one (a large cogwheel on layer 0 meshing with another on layer 1).
fn swivel_bearing_intro() -> Story {
    let mut s = Story::new("simulated", "swivel_bearing_intro", "swivel_bearing/intro", [6, 5, 5])
        .items(&["simulated:swivel_bearing"])
        .tags(&["simulated:physics_behavior"]);
    let top_part = [Story::at(2, 2, 2), Story::cuboid([1, 3, 2], [5, 4, 2])].concat();
    let drive = [Story::at(5, 0, 3), Story::at(4, 1, 3), Story::at(3, 1, 2)].concat();
    s.base_plate();
    s.idle(10);
    s.show(Story::at(2, 1, 2), Face::Down);
    s.idle(10);
    s.show(Story::at(3, 1, 2), Face::Down);
    s.show(Story::at(4, 1, 3), Face::Down);
    s.idle(15);
    let swivel = s.show_independent(Story::at(2, 2, 2), Face::Down);
    s.pivot(swivel, [2.5, 2.0, 2.5]);
    s.idle(15);
    s.text_at(60, centre(2, 2, 2));
    s.idle(70);
    s.marker();
    s.show_merge(Story::cuboid([1, 3, 2], [5, 3, 2]), Face::Down, swivel);
    s.idle(5);
    s.show_merge(Story::cuboid([1, 4, 2], [5, 4, 2]), Face::Down, swivel);
    s.idle(15);
    // Super Glue from one corner to the other.
    s.control(centre(1, 4, 2), 40);
    s.outline_blocks(&top_part, Color::Green, 70);
    s.text_at(70, centre(3, 3, 2));
    s.idle(80);
    s.marker();
    // The large cogwheel under the plate drives the bearing's cogwheel (assumed: 8 rpm in, 16 rpm at the small one,
    // and the bearing turning its structure once in 150 ticks).
    s.speed(Story::at(5, 0, 3), 8.0);
    s.speed(Story::at(4, 1, 3), -8.0);
    s.speed(Story::at(3, 1, 2), 16.0);
    s.text_at(70, centre(3, 1, 2));
    s.idle(10);
    s.rotate_section(swivel, [0.0, 360.0, 0.0], 150);
    s.idle(160);
    s.speed(drive, 0.0);
    s.idle(10);
    s
}

/// `swivel_bearing/passthrough` (6 x 4 x 5): a Swivel Bearing facing west at (2, 3, 2), its link block and a gearbox
/// beyond it carrying a speedometer and a drill; shafts, gearboxes and a large cogwheel feed the bearing's cog and the
/// shaft through it, with a speedometer on the feeding side.
fn swivel_bearing_passthrough() -> Story {
    let mut s = Story::new("simulated", "swivel_bearing_passthrough", "swivel_bearing/passthrough", [6, 4, 5])
        .items(&["simulated:swivel_bearing"])
        .tags(&["simulated:physics_behavior"]);
    let feed = [
        Story::cuboid([0, 1, 2], [5, 1, 2]),
        Story::at(5, 1, 3),
        Story::at(0, 2, 2),
        Story::at(5, 2, 2),
        Story::cuboid([2, 2, 3], [5, 2, 3]),
        Story::at(5, 3, 2),
    ]
    .concat();
    let output = vec![[1, 3, 2], [0, 3, 2], [0, 3, 1], [0, 3, 0]];
    s.base_plate();
    s.idle(10);
    s.show(feed.clone(), Face::Down);
    s.idle(10);
    s.show(Story::at(2, 3, 2), Face::Down);
    s.idle(10);
    let swivel = s.show_independent(output.clone(), Face::Down);
    s.pivot(swivel, [1.0, 3.5, 2.5]);
    s.idle(20);
    // Rotation through the shaft (assumed 32 rpm).
    s.speed(feed, 32.0);
    s.speed(output, 32.0);
    s.text_at(70, centre(2, 3, 2));
    s.idle(80);
    s.marker();
    s.text_at(80, centre(0, 3, 1));
    s.idle(10);
    s.rotate_section(swivel, [90.0, 0.0, 0.0], 40);
    s.idle(50);
    s.rotate_section(swivel, [-90.0, 0.0, 0.0], 40);
    s.idle(50);
    s
}

/// `swivel_bearing/unlocking` (5 x 5 x 6): a Swivel Bearing facing north at (2, 4, 2) holding a pendulum (its link
/// block, two girders and a gold block below them); a stack of encased cogwheels drives its cog from a large
/// cogwheel at the back, and a lever sits on the top cogwheel, beside the bearing.
fn swivel_bearing_unlocking() -> Story {
    let mut s = Story::new("simulated", "swivel_bearing_unlocking", "swivel_bearing/unlocking", [5, 5, 6])
        .items(&["simulated:swivel_bearing"])
        .tags(&["simulated:physics_behavior"])
        .adapted("the free swing is a damped back and forth the port drew, not a simulation");
    let drive = [Story::at(1, 0, 5), Story::cuboid([2, 1, 2], [2, 1, 5]), Story::cuboid([2, 2, 2], [2, 3, 2])].concat();
    s.base_plate();
    s.idle(10);
    s.show(drive.clone(), Face::Down);
    s.idle(10);
    s.show(Story::at(2, 4, 2), Face::Down);
    s.idle(10);
    let pendulum = s.show_independent([Story::at(2, 4, 1), Story::cuboid([2, 2, 0], [2, 4, 0])].concat(), Face::Down);
    s.pivot(pendulum, [2.5, 4.5, 1.0]);
    s.idle(15);
    // The cogwheels turn the locked bearing, and the pendulum with it (assumed speeds).
    s.speed(Story::at(1, 0, 5), 8.0);
    s.speed(Story::cuboid([2, 1, 2], [2, 1, 5]), -16.0);
    s.speed(Story::at(2, 2, 2), 16.0);
    s.speed(Story::at(2, 3, 2), -16.0);
    s.rotate_section(pendulum, [0.0, 0.0, 60.0], 40);
    s.idle(40);
    s.speed(drive, 0.0);
    s.idle(10);
    s.marker();
    s.show(Story::at(1, 3, 2), Face::East);
    s.idle(10);
    s.toggle(Story::at(1, 3, 2));
    s.particles(Particle::Redstone, centre(1, 3, 2), [0.0, 0.0, 0.0], false, 1.0, 10);
    s.text_at(60, centre(1, 3, 2));
    s.idle(70);
    s.text_at(80, centre(2, 2, 0));
    for (swing, ticks) in [(-100.0, 24), (70.0, 22), (-45.0, 20), (25.0, 18), (-10.0, 14)] {
        s.rotate_section(pendulum, [0.0, 0.0, swing], ticks);
        s.idle(ticks);
    }
    s.idle(20);
    s.marker();
    s.outline([2.2, 4.2, 2.9], [2.8, 4.8, 3.0], Color::White, 60);
    s.text_at(70, [2.5, 4.5, 3.0]);
    s.idle(80);
    s
}

/// `nozzle` (15 x 5 x 9): a contraption on layers 2 to 4 with four fans facing down, a nozzle under each, driven
/// from a Portable Engine through a speed controller and gearboxes; a Physics Assembler and a seat on top. Water
/// fills the west of the floor and a wall stands on its east edge.
fn nozzle() -> Story {
    let mut s = Story::new("simulated", "nozzle", "nozzle", [15, 5, 9])
        .items(&["create:nozzle"])
        .tags(&["simulated:thrust_blocks"])
        .scale(0.8)
        .adapted("the contraption hovers and drifts as the port drew it, not by simulated thrust");
    let kinetic = [
        Story::cuboid([6, 3, 2], [6, 3, 6]),
        Story::cuboid([12, 3, 2], [12, 3, 6]),
        Story::cuboid([7, 3, 4], [11, 3, 4]),
        Story::at(10, 3, 3),
        Story::cuboid([9, 4, 3], [10, 4, 3]),
        Story::at(6, 4, 2),
        Story::at(6, 4, 6),
        Story::at(12, 4, 2),
        Story::at(12, 4, 6),
    ]
    .concat();
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([14, 1, 0], [14, 3, 8]), Face::West);
    s.idle(10);
    let ship = s.show_independent(Story::cuboid([6, 2, 0], [12, 4, 8]), Face::Down);
    s.idle(20);
    // The speed controller's saved setting: 64 rpm.
    s.speed(kinetic, 64.0);
    for [x, y, z] in [[6, 2, 2], [6, 2, 6], [12, 2, 2], [12, 2, 6]] {
        s.particles(Particle::Smoke, [x as f32 + 0.5, y as f32, z as f32 + 0.5], [0.0, -0.15, 0.0], false, 1.0, 60);
    }
    s.move_section(ship, [0.0, 0.5, 0.0], 20);
    s.text_at(70, centre(6, 2, 2));
    s.idle(80);
    s.marker();
    s.move_section(ship, [1.0, 0.0, 0.0], 20);
    s.idle(25);
    s.text_at(70, centre(14, 2, 4));
    s.move_section(ship, [-1.5, 0.0, 0.0], 30);
    s.idle(80);
    s.marker();
    s.move_section(ship, [-5.0, 0.0, 0.0], 60);
    s.idle(40);
    s.text_at(70, top(2, 0, 4));
    s.idle(80);
    s
}

/// `symmetric_sail/main` (97 x 5 x 9): a runway 80 blocks long and, at its east end (x 86 to 96), a glider: wings of
/// regular sails on layer 2 either side of a chassis spine, two fans facing east at the back driven from a Portable
/// Engine, a fin of Gray Symmetric Sails at its tail, grindstones under it as wheels.
fn symmetric_sail() -> Story {
    let mut s = Story::new("simulated", "symmetric_sail", "symmetric_sail/main", [97, 5, 9])
        .items(&["simulated:white_symmetric_sail"])
        .tags(&["simulated:physics_behavior", "simulated:thrust_blocks"])
        .plate(87, 0, 9)
        .scale(0.8)
        .adapted("only the glider's end of the 97 block runway is shown; it rises a little instead of flying its length");
    let fin = vec![[95, 2, 4], [95, 3, 4], [96, 3, 4], [95, 4, 4], [96, 4, 4]];
    let hull: Vec<_> = Story::cuboid([86, 1, 0], [96, 4, 8]).into_iter().filter(|p| !fin.contains(p)).collect();
    let fans = vec![[94, 2, 3], [94, 2, 5]];
    s.show(Story::cuboid([84, 0, 0], [96, 0, 8]), Face::Up);
    s.show(Story::at(85, 1, 4), Face::Down);
    s.idle(10);
    let glider = s.show_independent(hull, Face::Down);
    let tail = s.show_independent(fin.clone(), Face::Down);
    s.pivot(tail, [95.5, 3.0, 4.5]);
    s.idle(20);
    s.outline_blocks(&fin, Color::Blue, 50);
    s.text_at(40, centre(96, 4, 4));
    s.idle(50);
    s.outline_blocks(&Story::cuboid([88, 2, 1], [92, 2, 3]), Color::Green, 50);
    s.text_at(40, centre(90, 2, 2));
    s.idle(50);
    s.marker();
    // Under way: the fans push it west.
    s.speed(fans.clone(), 64.0);
    s.particles(Particle::Smoke, [95.2, 2.5, 4.5], [0.2, 0.0, 0.0], false, 1.0, 80);
    for section in [glider, tail] {
        s.move_section(section, [-1.0, 0.0, 0.0], 80);
    }
    s.text_at(70, centre(89, 2, 2));
    s.idle(80);
    // From here the glider sits one block west of where it began.
    s.line([88.5, 3.0, 2.5], [88.5, 4.5, 2.5], Color::Green, 70);
    s.text_at(70, [88.5, 3.0, 2.5]);
    s.idle(80);
    s.marker();
    // The forces on it, labelled.
    s.line([91.0, 2.5, 4.5], [88.0, 2.5, 4.5], Color::Blue, 130);
    s.text_at(40, [88.0, 2.5, 4.5]);
    s.idle(45);
    s.line([89.0, 2.5, 4.5], [89.0, 4.5, 4.5], Color::Green, 85);
    s.text_at(40, [89.0, 4.5, 4.5]);
    s.idle(45);
    s.line([89.0, 2.5, 4.5], [89.0, 0.8, 4.5], Color::Red, 40);
    s.text_at(40, [89.0, 0.8, 4.5]);
    s.idle(50);
    s.marker();
    s.text_at(50, centre(88, 2, 4));
    s.idle(55);
    s.line([93.0, 4.6, 4.5], [87.0, 4.6, 4.5], Color::White, 70);
    s.text_at(50, [87.0, 4.6, 4.5]);
    s.idle(30);
    for section in [glider, tail] {
        s.move_section(section, [-1.0, 1.5, 0.0], 60);
    }
    s.idle(30);
    s.text(60);
    s.idle(70);
    s.marker();
    // From here the glider sits at (-2, 1.5, 0) from where it began.
    s.outline([92.8, 3.4, 3.9], [95.0, 6.0, 5.1], Color::Blue, 60);
    s.text_at(70, [94.0, 5.5, 4.5]);
    s.idle(80);
    s.text_at(70, [94.0, 5.5, 4.5]);
    s.idle(80);
    s.rotate_section(tail, [0.0, 30.0, 0.0], 20);
    s.idle(10);
    s.text_at(70, [94.0, 5.5, 4.5]);
    s.line([93.0, 5.0, 4.5], [95.0, 5.0, 4.5], Color::Red, 60);
    s.idle(80);
    s.rotate_section(tail, [0.0, -60.0, 0.0], 30);
    s.idle(30);
    s.text_at(70, [94.0, 5.5, 4.5]);
    s.rotate_section(tail, [0.0, 30.0, 0.0], 20);
    s.idle(80);
    s.speed(fans, 0.0);
    s
}

/// `symmetric_sail/windmill` (5 x 5 x 5): a Windmill Bearing facing up at (2, 1, 2), a plank on it and four columns
/// of White Symmetric Sails round the plank, three high.
fn symmetric_sail_windmill() -> Story {
    let mut s = Story::new("simulated", "symmetric_sail_windmill", "symmetric_sail/windmill", [5, 5, 5])
        .items(&["simulated:white_symmetric_sail"])
        .tags(&["simulated:physics_behavior"]);
    let column = |x: i32, z: i32| Story::cuboid([x, 2, z], [x, 4, z]);
    s.base_plate();
    s.idle(10);
    s.show(Story::at(2, 1, 2), Face::Down);
    s.idle(10);
    let mill = s.show_independent(Story::at(2, 2, 2), Face::Down);
    s.pivot(mill, [2.5, 2.0, 2.5]);
    s.idle(10);
    s.text_at(60, centre(2, 1, 2));
    s.idle(70);
    s.marker();
    for (x, z, from) in [(2, 1, Face::North), (3, 2, Face::East), (2, 3, Face::South), (1, 2, Face::West)] {
        s.show_merge(column(x, z), from, mill);
        s.idle(8);
    }
    s.text_at(70, centre(1, 3, 2));
    s.idle(80);
    // Assembled with a click on the bearing, it turns (assumed 8 rpm: a whole turn in 150 ticks).
    s.control(centre(2, 1, 2), 30);
    s.idle(10);
    s.speed(Story::at(2, 1, 2), 8.0);
    s.rotate_section(mill, [0.0, 360.0, 0.0], 150);
    s.idle(160);
    s.speed(Story::at(2, 1, 2), 0.0);
    s.marker();
    // A dye on a sail paints it (and the sails joined to it in its column, here two columns).
    s.control(centre(3, 3, 2), 30);
    s.text_at(70, centre(3, 3, 2));
    s.idle(20);
    s.set_block(column(1, 2), "simulated:red_symmetric_sail", &[("axis", "z")]);
    s.set_block(column(3, 2), "simulated:red_symmetric_sail", &[("axis", "z")]);
    s.idle(70);
    s
}

/// `portable_engine` (5 x 3 x 5): a red Portable Engine facing south at (2, 2, 1) on a casing, a shaft and a
/// speedometer after it; beside it a short belt with a funnel over its east end, driven by a large cogwheel.
fn portable_engine() -> Story {
    let mut s = Story::new("simulated", "portable_engine", "portable_engine", [5, 3, 5])
        .items(&["simulated:red_portable_engine"])
        .adapted("the engine itself draws as a gray block: the port has no Portable Engine yet");
    let output = vec![[2, 2, 2], [2, 2, 3]];
    s.base_plate();
    s.idle(10);
    s.show(Story::at(2, 1, 1), Face::Down);
    s.show(Story::at(2, 1, 3), Face::Down);
    s.idle(5);
    s.show(Story::at(2, 2, 1), Face::Down);
    s.idle(5);
    s.show(output.clone(), Face::Down);
    s.idle(15);
    // Coal in: it burns and drives the shaft (32 rpm: the engine's `GeneratedSpeed` saved in `levitite/levitite`).
    s.control(top(2, 2, 1), 30);
    s.item("minecraft:coal", [2.5, 3.2, 1.5], [0.0, 0.0, 0.0], 10);
    s.idle(10);
    s.particles(Particle::Smoke, top(2, 2, 1), [0.0, 0.05, 0.0], false, 0.5, 300);
    s.speed(output.clone(), 32.0);
    s.text_at(70, centre(2, 2, 1));
    s.idle(80);
    s.marker();
    s.control(centre(2, 2, 1), 30);
    s.text_at(60, centre(2, 2, 1));
    s.idle(20);
    s.speed(output.clone(), -32.0);
    s.idle(60);
    s.marker();
    s.show(Story::cuboid([0, 1, 1], [1, 1, 2]), Face::Down);
    s.idle(5);
    s.show(Story::at(1, 2, 1), Face::Down);
    s.idle(10);
    s.speed(Story::cuboid([0, 1, 1], [1, 1, 2]), 16.0);
    s.item("minecraft:coal", [0.5, 1.9, 1.5], [0.03, 0.0, 0.0], 30);
    s.text_at(70, centre(1, 2, 1));
    s.idle(80);
    s.marker();
    // A Blaze Cake: superheated (assumed: twice the speed).
    s.control(top(2, 2, 1), 30);
    s.idle(10);
    s.particles(Particle::Smoke, top(2, 2, 1), [0.0, 0.1, 0.0], false, 2.0, 70);
    s.speed(output, -64.0);
    s.text_at(70, centre(2, 2, 1));
    s.idle(80);
    s
}
