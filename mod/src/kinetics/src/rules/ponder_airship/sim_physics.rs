//! Simulated's scenes about making and handling Simulated Contraptions: the Physics Assembler, Honey Glue, the Docking
//! Connector and ropes.

use super::{Color, Face, Particle, Story, centre, top};

pub fn stories() -> Vec<Story> {
    vec![
        physics_assembler_intro(),
        physics_assembler_block_properties(),
        physics_assembler_simulated_contraptions(),
        physics_assembler_sub_level_splitting(),
        honey_glue_intro(),
        honey_glue_super_glue(),
        docking_connector(),
        rope_intro(),
        rope_connections(),
    ]
}

/// A contraption "assembles": it lifts a little and settles again (the player has no physics to drop it with).
fn hop(s: &mut Story, sections: &[u32]) {
    for &section in sections {
        s.move_section(section, [0.0, 0.5, 0.0], 10);
    }
    s.idle(10);
    for &section in sections {
        s.move_section(section, [0.0, -0.5, 0.0], 10);
    }
    s.idle(10);
}

/// `physics_assembler/intro` (5 x 5 x 5): three spruce planks in a row (x 3, layer 1) with a Physics Assembler on the
/// first, scaffolding on the last, and a staircase of andesite alloy blocks joined only by their edges climbing from
/// (1, 2, 3) to (3, 4, 3); a second assembler hangs on the side of the lowest alloy block.
fn physics_assembler_intro() -> Story {
    let mut s = Story::new("simulated", "physics_assembler_intro", "physics_assembler/intro", [5, 5, 5])
        .items(&["simulated:physics_assembler"])
        .tags(&["simulated:physics_behavior"])
        .adapted("the assembled contraption hops in place instead of settling under physics");
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([3, 1, 1], [3, 1, 3]), Face::Down);
    s.idle(5);
    s.show(Story::at(3, 2, 1), Face::Down);
    s.idle(15);
    s.text_at(70, centre(3, 2, 1));
    s.idle(80);
    s.marker();
    s.show(Story::at(3, 2, 3), Face::Down);
    s.show(Story::at(1, 2, 3), Face::Down);
    s.idle(5);
    s.show(Story::at(3, 3, 3), Face::Down);
    s.show(Story::at(2, 3, 3), Face::Down);
    s.idle(5);
    s.show(Story::at(3, 4, 3), Face::Down);
    s.show(Story::at(1, 2, 2), Face::South);
    s.idle(15);
    // Glue from one corner to the other.
    s.control(centre(3, 1, 1), 30);
    s.idle(15);
    s.control(centre(1, 4, 3), 30);
    s.outline([1.0, 1.0, 1.0], [4.0, 5.0, 4.0], Color::Green, 80);
    s.text_at(70, centre(3, 1, 2));
    s.idle(80);
    s.marker();
    s.control(top(3, 2, 1), 40);
    s.text_at(60, centre(3, 2, 1));
    s.idle(50);
    let ship = s.make_independent(Story::cuboid([1, 1, 1], [3, 4, 3]));
    hop(&mut s, &[ship]);
    s.idle(20);
    s.marker();
    for pos in [[1, 2, 3], [2, 3, 3], [3, 4, 3]] {
        s.outline_blocks(&[pos], Color::Green, 70);
    }
    s.text_at(70, centre(2, 3, 3));
    s.idle(80);
    s.marker();
    s.outline_blocks(&[[3, 2, 1]], Color::Red, 50);
    s.text_at(60, centre(3, 2, 1));
    s.idle(40);
    s.destroy([3, 2, 1]);
    s.idle(40);
    s.control(centre(1, 2, 2), 40);
    s.text_at(70, centre(1, 2, 2));
    s.idle(40);
    s.move_section(ship, [0.0, 0.25, 0.0], 5);
    s.idle(5);
    s.move_section(ship, [0.0, -0.25, 0.0], 5);
    s.idle(50);
    s
}

/// `physics_assembler/block_properties` (5 x 4 x 5): a beam of linear chassis (layer 2) balanced on a ridge of
/// andesite bars (x 2, layer 1), an andesite casing at each end and a Physics Assembler in its middle.
fn physics_assembler_block_properties() -> Story {
    let mut s = Story::new(
        "simulated",
        "physics_assembler_block_properties",
        "physics_assembler/block_properties",
        [5, 4, 5],
    )
    .items(&["simulated:physics_assembler"])
    .tags(&["simulated:physics_behavior"])
    .adapted("the blocks shown for each property and the beam's tilt are the port's choice");
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([2, 1, 0], [2, 1, 4]), Face::Down);
    s.idle(10);
    let beam = s.show_independent(Story::cuboid([0, 2, 2], [4, 3, 2]), Face::Down);
    s.pivot(beam, [2.5, 2.0, 2.5]);
    s.idle(20);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.marker();
    // Oak planks weigh 0.5 (Sable's `light`), a block of netherite 4 (`super_heavy`): the beam tips its way.
    s.set_block(Story::at(0, 3, 2), "minecraft:oak_planks", &[]);
    s.text_at(50, top(0, 3, 2));
    s.idle(60);
    s.set_block(Story::at(4, 3, 2), "minecraft:netherite_block", &[]);
    s.text_at(50, top(4, 3, 2));
    s.idle(10);
    s.rotate_section(beam, [0.0, 0.0, -12.0], 20);
    s.idle(60);
    s.marker();
    s.rotate_section(beam, [0.0, 0.0, 12.0], 20);
    s.restore(Story::at(0, 3, 2));
    s.restore(Story::at(4, 3, 2));
    s.idle(20);
    s.text_at(60, centre(2, 3, 2));
    s.idle(70);
    s.marker();
    // Packed ice has no friction; leaves break when they hit something.
    s.set_block(Story::at(0, 3, 2), "minecraft:packed_ice", &[]);
    s.text_at(50, top(0, 3, 2));
    s.idle(60);
    s.set_block(Story::at(4, 3, 2), "minecraft:oak_leaves", &[("persistent", "true")]);
    s.text_at(60, top(4, 3, 2));
    s.idle(20);
    s.rotate_section(beam, [0.0, 0.0, -12.0], 15);
    s.idle(15);
    s.destroy([4, 3, 2]);
    s.idle(50);
    s
}

/// `physics_assembler/simulated_contraptions` (15 x 14 x 15): four working machines stacked above a floor of blue ice
/// and three depots: a fan-driven sled on the ice (layers 2 and 3), a car with bearings on a chain drive (layers 4 to
/// 7), a platform of belts, a press and a seat (layers 8 to 10) and a sail plane with a fan (layers 11 to 13), each
/// with its own Physics Assembler.
fn physics_assembler_simulated_contraptions() -> Story {
    let mut s = Story::new(
        "simulated",
        "physics_assembler_simulated_contraptions",
        "physics_assembler/simulated_contraptions",
        [15, 14, 15],
    )
    .items(&["simulated:physics_assembler"])
    .tags(&["simulated:physics_behavior"])
    .scale(0.7)
    .adapted("the four contraptions are shown stacked as their structure has them, each with a small motion");
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([5, 1, 6], [9, 1, 10]), Face::Down);
    s.show(Story::cuboid([4, 1, 4], [10, 1, 4]), Face::Down);
    s.idle(15);
    let sled = s.show_independent(Story::cuboid([6, 2, 7], [11, 3, 9]), Face::Down);
    s.idle(15);
    let car = s.show_independent(Story::cuboid([5, 4, 5], [9, 7, 11]), Face::Down);
    s.idle(15);
    let deck = s.show_independent(Story::cuboid([4, 8, 3], [10, 10, 10]), Face::Down);
    s.idle(15);
    let plane = s.show_independent(Story::cuboid([3, 11, 4], [13, 13, 10]), Face::Down);
    s.idle(20);
    s.text_at(120, centre(7, 6, 6));
    s.move_section(sled, [-1.0, 0.0, 0.0], 40);
    s.move_section(car, [0.0, 0.0, 0.5], 40);
    s.move_section(deck, [0.0, 0.25, 0.0], 20);
    s.move_section(plane, [0.0, 0.5, 0.0], 40);
    s.idle(40);
    s.move_section(sled, [1.0, 0.0, 0.0], 40);
    s.move_section(car, [0.0, 0.0, -0.5], 40);
    s.move_section(deck, [0.0, -0.25, 0.0], 20);
    s.move_section(plane, [0.0, -0.5, 0.0], 40);
    s.idle(80);
    s
}

/// `physics_assembler/sub_level_splitting` (9 x 8 x 9): a raft of stripped oak logs (layer 2) on two rows of log legs,
/// a Physics Assembler on its east side, against a corner wall of snow and concrete (a water tank above is left out).
fn physics_assembler_sub_level_splitting() -> Story {
    let mut s = Story::new(
        "simulated",
        "physics_assembler_sub_level_splitting",
        "physics_assembler/sub_level_splitting",
        [9, 8, 9],
    )
    .items(&["simulated:physics_assembler", "minecraft:slime_ball"])
    .tags(&["simulated:physics_behavior"])
    .adapted("the split halves slide apart a little instead of falling under physics; the water above isn't shown");
    let west: Vec<_> = [Story::cuboid([2, 2, 2], [3, 2, 6]), Story::cuboid([3, 1, 3], [3, 1, 5])].concat();
    let east: Vec<_> =
        [Story::cuboid([5, 2, 2], [6, 2, 6]), Story::cuboid([5, 1, 3], [5, 1, 5]), Story::at(6, 3, 4)].concat();
    s.base_plate();
    s.idle(10);
    s.show([Story::cuboid([8, 1, 0], [8, 6, 8]), Story::cuboid([0, 1, 8], [7, 6, 8])].concat(), Face::Down);
    s.idle(10);
    s.show(Story::cuboid([2, 1, 2], [6, 2, 6]), Face::Down);
    s.idle(10);
    s.show(Story::at(6, 3, 4), Face::Down);
    s.idle(15);
    s.control(top(6, 3, 4), 30);
    s.idle(30);
    s.marker();
    let a = s.make_independent(west);
    let b = s.make_independent(east);
    s.idle(10);
    for z in 2..=6 {
        s.destroy([4, 2, z]);
    }
    s.idle(10);
    s.move_section(a, [-0.5, 0.0, 0.0], 15);
    s.move_section(b, [0.5, 0.0, 0.0], 15);
    s.pivot(a, [2.0, 2.0, 4.5]);
    s.rotate_section(a, [0.0, 0.0, 5.0], 15);
    s.text_at(80, centre(3, 2, 4));
    s.idle(90);
    s.marker();
    // A slime ball on a face of each: the west half comes over until the faces touch.
    s.control(centre(3, 2, 4), 30);
    s.idle(15);
    s.control(centre(5, 2, 4), 30);
    s.idle(20);
    s.rotate_section(a, [0.0, 0.0, -5.0], 20);
    s.move_section(a, [1.5, 0.0, 0.0], 20);
    s.move_section(b, [-0.5, 0.0, 0.0], 20);
    s.particles(Particle::Slime, [5.0, 2.5, 4.5], [0.0, 0.05, 0.0], false, 2.0, 10);
    s.text_at(80, centre(4, 2, 4));
    s.idle(90);
    s
}

/// `honey_glue/intro` (5 x 4 x 6): a column of spruce planks with a Physics Assembler, scaffolding and three andesite
/// casings on top (x 1 to 3); beside it a sticky Mechanical Piston on a shaft driven from a large cogwheel under the
/// plate, its head out.
fn honey_glue_intro() -> Story {
    let mut s = Story::new("simulated", "honey_glue_intro", "honey_glue/intro", [5, 4, 6])
        .items(&["simulated:honey_glue"])
        .tags(&["simulated:physics_behavior"])
        .plate(0, 0, 5)
        .adapted("the glued area is drawn as an outline; Ctrl-scrolling and the midair endpoint are shown as hints");
    let piston = Story::cuboid([1, 1, 2], [1, 1, 5]);
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([3, 1, 1], [3, 1, 3]), Face::Down);
    s.idle(5);
    s.show(Story::at(3, 2, 1), Face::Down);
    s.show(Story::at(3, 2, 3), Face::Down);
    s.idle(5);
    s.show(Story::cuboid([1, 3, 3], [3, 3, 3]), Face::Down);
    s.idle(15);
    s.text_at(70, centre(3, 1, 2));
    s.idle(80);
    s.marker();
    s.control(centre(3, 1, 1), 30);
    s.idle(15);
    s.control(centre(3, 2, 3), 30);
    s.outline([3.0, 1.0, 1.0], [4.0, 3.0, 4.0], Color::Output, 60);
    s.text_at(60, centre(3, 2, 2));
    s.idle(70);
    s.outline([1.0, 1.0, 1.0], [4.0, 4.0, 4.0], Color::Output, 70);
    s.text_at(60, centre(2, 3, 3));
    s.idle(70);
    s.marker();
    s.control([4.5, 3.5, 4.5], 40);
    s.outline([3.0, 1.0, 1.0], [4.5, 3.5, 4.5], Color::Output, 60);
    s.text_at(60, [4.5, 3.5, 4.5]);
    s.idle(70);
    s.marker();
    s.show(piston.clone(), Face::Down);
    s.idle(5);
    let head = s.show_independent(Story::at(2, 2, 2), Face::West);
    s.idle(15);
    s.text_at(50, centre(1, 1, 2));
    s.idle(60);
    s.speed(piston.clone(), 32.0);
    s.move_section(head, [-0.5, 0.0, 0.0], 20);
    s.outline_blocks(&[[2, 2, 2]], Color::Red, 60);
    s.text_at(60, centre(2, 2, 2));
    s.idle(30);
    s.move_section(head, [0.5, 0.0, 0.0], 20);
    s.idle(40);
    s.speed(piston, 0.0);
    s.marker();
    s.outline([1.0, 1.0, 1.0], [4.0, 4.0, 4.0], Color::Output, 70);
    s.text_at(60, centre(3, 1, 2));
    s.idle(20);
    s.control(top(3, 2, 1), 30);
    s.idle(30);
    let ship = s.make_independent([Story::cuboid([3, 1, 1], [3, 2, 3]), Story::cuboid([1, 3, 3], [3, 3, 3])].concat());
    hop(&mut s, &[ship]);
    s.idle(30);
    s
}

/// `honey_glue/super_glue` (9 x 8 x 9): a car (x 2 to 6, layers 2 to 4) whose four stair-block wheels turn on
/// Mechanical Bearings driven by an encased chain drive, with a Physics Assembler on top; above it two separate pads
/// of andesite casing (layer 6), each with a Physics Assembler.
fn honey_glue_super_glue() -> Story {
    let mut s = Story::new("simulated", "honey_glue_super_glue", "honey_glue/super_glue", [9, 8, 9])
        .items(&["simulated:honey_glue", "create:super_glue"])
        .tags(&["simulated:physics_behavior"])
        .adapted("glued areas are outlines (honey yellow, Super Glue red); assembling is a hop");
    let car = Story::cuboid([2, 2, 1], [6, 4, 7]);
    s.base_plate();
    s.idle(10);
    s.show(car.clone(), Face::Down);
    s.idle(20);
    s.text_at(60, centre(4, 4, 2));
    s.idle(70);
    s.outline([2.0, 2.0, 1.0], [7.0, 5.0, 8.0], Color::Red, 70);
    s.text_at(60, centre(2, 3, 2));
    s.idle(70);
    s.marker();
    // Honey Glue on the body only: the wheels stay free to turn.
    s.outline([3.0, 3.0, 2.0], [6.0, 5.0, 7.0], Color::Output, 70);
    s.text_at(60, centre(4, 3, 4));
    s.speed(Story::cuboid([3, 3, 2], [5, 3, 6]), 32.0);
    s.idle(80);
    s.hide(car, Face::Up);
    s.idle(20);
    s.marker();
    let left_pad = [Story::cuboid([1, 6, 2], [3, 6, 6]), Story::at(2, 7, 3)].concat();
    let right_pad = [Story::cuboid([5, 6, 2], [7, 6, 6]), Story::at(6, 7, 3)].concat();
    let left = s.show_independent(left_pad, Face::Down);
    let right = s.show_independent(right_pad, Face::Down);
    s.idle(20);
    // Honey on the left pad, Super Glue over the right one reaching into it: assembling the left takes both.
    s.outline([1.0, 6.0, 2.0], [4.0, 7.0, 7.0], Color::Output, 80);
    s.outline([3.0, 6.0, 2.0], [8.0, 7.0, 7.0], Color::Red, 80);
    s.text_at(70, centre(3, 6, 4));
    s.idle(30);
    s.control(top(2, 7, 3), 30);
    s.idle(30);
    hop(&mut s, &[left, right]);
    s.idle(30);
    s.marker();
    // Super Glue on the left pad reaching into honey on the right: only the left one goes.
    s.outline([1.0, 6.0, 2.0], [6.0, 7.0, 7.0], Color::Red, 80);
    s.outline([5.0, 6.0, 2.0], [8.0, 7.0, 7.0], Color::Output, 80);
    s.text_at(70, centre(5, 6, 4));
    s.idle(30);
    s.control(top(2, 7, 3), 30);
    s.idle(30);
    hop(&mut s, &[left]);
    s.idle(30);
    s
}

/// `docking_connector` (13 x 9 x 12): a small car (x 2 to 5) with a chest, a fluid tank, funnels, a pump and a Docking
/// Connector facing east, and a station (x 8 to 12) with a Docking Connector facing west, funnels, a pump, a lever and
/// a comparator into a Nixie tube. (A crane with a Swivel Bearing behind them is left out.)
fn docking_connector() -> Story {
    let mut s = Story::new("simulated", "docking_connector", "docking_connector", [13, 9, 12])
        .items(&["simulated:docking_connector"])
        .tags(&["simulated:physics_behavior"])
        .adapted("the car drives in on a straight line; items and fluids crossing are pointed at, not shown moving");
    let car = Story::cuboid([2, 1, 3], [5, 4, 7]);
    let connectors = vec![[5, 3, 5], [8, 3, 5]];
    let retract = |s: &mut Story, at: [i32; 3], facing: &'static str| {
        s.set_block(
            vec![at],
            "simulated:docking_connector",
            &[("extended", "false"), ("facing", facing), ("powered", "false")],
        );
    };
    retract(&mut s, [5, 3, 5], "east");
    retract(&mut s, [8, 3, 5], "west");
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([8, 1, 4], [12, 3, 7]), Face::Down);
    s.idle(10);
    let ship = s.show_independent(car, Face::Down);
    s.move_section(ship, [-2.0, 0.0, 0.0], 1);
    s.idle(20);
    for &pos in &connectors {
        s.outline_blocks(&[pos], Color::White, 60);
    }
    s.text_at(60, centre(8, 3, 5));
    s.idle(70);
    s.marker();
    s.move_section(ship, [1.5, 0.0, 0.0], 40);
    s.idle(40);
    s.restore(connectors.clone());
    s.text_at(60, [7.0, 3.5, 5.5]);
    s.move_section(ship, [0.5, 0.0, 0.0], 30);
    s.idle(70);
    s.marker();
    s.outline([5.0, 3.0, 5.0], [9.0, 4.0, 6.0], Color::Green, 60);
    s.text_at(60, [7.0, 3.5, 5.5]);
    s.idle(70);
    s.text_at(60, centre(3, 3, 5));
    s.idle(70);
    s.marker();
    s.text_at(60, centre(2, 3, 4));
    s.idle(70);
    for pos in [[3, 3, 4], [5, 3, 4], [9, 3, 5], [4, 3, 6], [9, 3, 6]] {
        s.outline_blocks(&[pos], Color::Input, 60);
    }
    s.text_at(60, centre(9, 3, 5));
    s.idle(70);
    s.marker();
    s.control(centre(8, 2, 4), 30);
    s.toggle(Story::at(8, 2, 4));
    retract(&mut s, [8, 3, 5], "west");
    s.text_at(60, centre(8, 3, 5));
    s.idle(20);
    s.move_section(ship, [-1.5, 0.0, 0.0], 30);
    s.idle(50);
    s.marker();
    s.outline_blocks(&[[9, 3, 4]], Color::White, 60);
    s.text_at(70, centre(9, 3, 4));
    s.idle(80);
    s
}

/// `rope` (7 x 16 x 11): Rope Winches and Rope Connectors on the ground (a winch facing up beside two connectors, and
/// two winches facing west under a Hand Crank beside a connector), and two tall girder towers at opposite corners, a
/// Rope Connector on top of each.
fn rope_intro() -> Story {
    let mut s = Story::new("simulated", "rope_intro", "rope", [7, 16, 11])
        .items(&["simulated:rope_winch", "simulated:rope_connector", "simulated:rope_coupling"])
        .tags(&["simulated:physics_behavior"])
        .scale(0.6)
        .adapted("ropes are drawn as straight lines; reeling is the crank and winch turning, sliding is a hint");
    let winch_top = [1.5, 2.0, 4.5];
    let tower_a = [0.5, 13.0, 10.5];
    let tower_b = [6.5, 16.0, 0.5];
    s.show(Story::cuboid([1, 0, 3], [5, 0, 7]), Face::Up);
    s.idle(10);
    s.show(Story::cuboid([1, 1, 4], [5, 3, 6]), Face::Down);
    s.idle(10);
    s.show(Story::cuboid([6, 0, 0], [6, 15, 0]), Face::Down);
    s.show(Story::cuboid([0, 0, 10], [0, 12, 10]), Face::Down);
    s.idle(20);
    s.control(centre(1, 1, 4), 30);
    s.idle(15);
    s.control(centre(0, 12, 10), 30);
    s.line(winch_top, tower_a, Color::White, 150);
    s.text_at(80, centre(1, 1, 4));
    s.idle(90);
    s.marker();
    let turning = vec![[4, 3, 4], [4, 2, 4], [4, 3, 5]];
    s.speed(turning.clone(), 32.0);
    s.line([4.0, 2.5, 4.5], tower_b, Color::White, 90);
    s.text_at(80, centre(4, 3, 4));
    s.idle(90);
    s.speed(turning, 0.0);
    s.marker();
    // Shears cut the first rope.
    s.control([1.0, 7.5, 7.5], 30);
    s.text_at(60, [1.0, 7.5, 7.5]);
    s.idle(30);
    s.particles(Particle::Item, [1.0, 7.5, 7.5], [0.0, 0.0, 0.0], false, 3.0, 5);
    s.idle(50);
    s.marker();
    // A rope between the towers: slide down it holding a wrench.
    s.line(tower_b, tower_a, Color::White, 90);
    s.control([5.0, 15.0, 3.0], 40);
    s.text_at(80, [3.5, 14.5, 5.5]);
    s.idle(90);
    s
}

/// `rope/connecting` (8 x 7 x 8): andesite casing pillars carrying Rope Connectors (three on the ground at x 2, one on
/// a pillar facing west, one on top of the tall corner pillar) and Rope Winches (two facing west on a pillar fed through
/// a clutch, and one on top of a pillar with a Hand Crank).
fn rope_connections() -> Story {
    let mut s = Story::new("simulated", "rope_connections", "rope/connecting", [8, 7, 8])
        .items(&["simulated:rope_connector", "simulated:rope_winch"])
        .tags(&["simulated:physics_behavior"])
        .plate(0, 0, 7)
        .adapted("ropes are drawn as straight lines, a refused one in red");
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([0, 1, 0], [7, 6, 7]), Face::Down);
    s.idle(20);
    s.line([2.5, 2.0, 3.5], [5.0, 2.5, 2.5], Color::White, 90);
    s.line([2.5, 2.0, 4.5], [7.5, 6.0, 0.5], Color::White, 90);
    s.text_at(80, centre(2, 1, 3));
    s.idle(90);
    s.marker();
    s.line([5.0, 3.5, 4.5], [1.5, 7.0, 6.5], Color::Red, 90);
    s.text_at(80, centre(5, 3, 4));
    s.idle(90);
    s
}
