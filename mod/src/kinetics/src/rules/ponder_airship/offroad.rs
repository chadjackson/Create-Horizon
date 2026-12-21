//! Offroad's scenes: the Borehead Bearing and its Rock Cutting Wheels. The port has neither block yet, so they show as
//! the scene player's stand-in; the wheels turn as a section.

use super::{Color, Face, Particle, Story, centre, top};

pub fn stories() -> Vec<Story> {
    vec![borehead_bearing_intro(), borehead_bearing_efficiency(), borehead_bearing_excavating()]
}

/// Turns `section` about z at `degrees` a tick for `ticks`.
fn spin(s: &mut Story, section: u32, degrees: f32, ticks: u32) {
    s.rotate_section(section, [0.0, 0.0, degrees * ticks as f32], ticks);
}

/// `borehead_bearing/intro` (6 x 16 x 5): a Borehead Bearing facing north at (2, 2, 3) on a girder, a barrel in front of
/// it between two Rock Cutting Wheels, shafts into its sides from cogwheels and a vertical belt to the east, and a
/// brass funnel on its back. A three-wide face of stone stands one block north of the wheels (and runs on far above).
fn borehead_bearing_intro() -> Story {
    let mut s = Story::new("offroad", "borehead_bearing_intro", "borehead_bearing/intro", [6, 16, 5])
        .items(&["offroad:borehead_bearing", "offroad:rockcutting_wheel"])
        .adapted("only the lowest three layers of rock are shown, and the drill stops at once when its storage is full");
    let drive = vec![
        [0, 2, 3],
        [1, 2, 3],
        [3, 2, 3],
        [4, 2, 3],
        [0, 4, 3],
        [1, 4, 3],
        [3, 4, 3],
        [4, 4, 3],
        [5, 1, 3],
        [5, 2, 3],
        [5, 3, 3],
        [5, 4, 3],
    ];
    let rock = Story::cuboid([1, 1, 1], [3, 3, 1]);
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([2, 1, 3], [2, 2, 3]), Face::Down);
    s.idle(15);
    s.show(Story::at(2, 2, 2), Face::South);
    s.idle(10);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.marker();
    s.show([Story::at(1, 2, 2), Story::at(3, 2, 2)].concat(), Face::Down);
    s.idle(15);
    s.text_at(70, centre(1, 2, 2));
    s.idle(80);
    s.outline_blocks(&Story::cuboid([1, 2, 2], [3, 2, 2]), Color::Green, 60);
    s.text_at(60, centre(3, 2, 2));
    s.idle(70);
    s.marker();
    let head = s.make_independent(Story::cuboid([1, 2, 2], [3, 2, 2]));
    s.pivot(head, [2.5, 2.5, 2.5]);
    s.show([Story::cuboid([0, 2, 3], [1, 2, 3]), Story::cuboid([3, 2, 3], [4, 2, 3])].concat(), Face::Down);
    s.show([Story::cuboid([0, 4, 3], [5, 4, 3]), Story::cuboid([5, 1, 3], [5, 3, 3])].concat(), Face::Down);
    s.idle(20);
    // 32 rpm in; the bearing turns the other way at a quarter of it, 8 rpm: 2.4 degrees a tick.
    s.speed(drive.clone(), 32.0);
    spin(&mut s, head, -2.4, 160);
    s.text_at(70, centre(2, 2, 3));
    s.idle(80);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.marker();
    s.show(rock.clone(), Face::Down);
    s.idle(10);
    s.speed(drive.clone(), 64.0);
    spin(&mut s, head, -4.8, 120);
    s.text_at(70, centre(1, 2, 1));
    s.idle(20);
    for (i, pos) in rock.iter().enumerate() {
        s.destroy(*pos);
        s.particles(Particle::Terrain, centre(pos[0], pos[1], pos[2]), [0.0, 0.0, 0.0], true, 2.0, 4);
        if i % 3 == 2 {
            s.idle(12);
        }
    }
    s.idle(20);
    s.item("minecraft:cobblestone", [2.5, 2.5, 1.5], [0.0, 0.0, 0.03], 20);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.marker();
    s.restore(rock);
    s.outline_blocks(&[[2, 2, 2]], Color::Red, 70);
    s.speed(drive.clone(), 0.0);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.show(Story::at(2, 2, 4), Face::North);
    s.idle(15);
    s.item("minecraft:cobblestone", [2.5, 2.4, 4.6], [0.0, 0.0, 0.04], 25);
    s.text_at(70, centre(2, 2, 4));
    s.idle(80);
    s
}

/// `borehead_bearing/efficiency` (7 x 7 x 10): two walls of stone (z 0 to 1 and z 3 to 4); a seven-wide head on layer 4
/// at z 6 (wheels, two item vaults and an industrial iron block in the middle) in front of one Borehead Bearing at
/// (3, 4, 7) with gearboxes on vertical shafts; behind, at z 9, two bearings at x 1 and 5 on a shaft line with gearboxes
/// on vertical shafts at its ends.
fn borehead_bearing_efficiency() -> Story {
    let mut s = Story::new("offroad", "borehead_bearing_efficiency", "borehead_bearing/efficiency", [7, 7, 10])
        .items(&["offroad:borehead_bearing"])
        .adapted("the speeds are the port's (a seven-wide head at a quarter of two three-wide ones), and the near wall falls row by row");
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([1, 1, 0], [5, 5, 4]), Face::Down);
    s.idle(10);
    let one = [Story::cuboid([2, 1, 7], [2, 3, 7]), Story::cuboid([4, 1, 7], [4, 3, 7]), Story::cuboid([2, 4, 7], [4, 4, 7])].concat();
    s.show(one.clone(), Face::Down);
    let left = s.show_independent(Story::cuboid([0, 4, 6], [2, 4, 6]), Face::Down);
    let middle = s.show_independent(Story::at(3, 4, 6), Face::Down);
    let right = s.show_independent(Story::cuboid([4, 4, 6], [6, 4, 6]), Face::Down);
    for section in [left, middle, right] {
        s.pivot(section, [3.5, 4.5, 6.5]);
    }
    s.idle(20);
    let shafts_one = [Story::cuboid([2, 0, 7], [2, 3, 7]), Story::cuboid([4, 0, 7], [4, 3, 7]), Story::cuboid([2, 4, 7], [4, 4, 7])].concat();
    s.speed(shafts_one, 32.0);
    // One bearing breaking a whole wall: a full turn in twelve seconds (assumed).
    for section in [left, middle, right] {
        spin(&mut s, section, 1.5, 240);
    }
    s.text_at(80, centre(3, 4, 7));
    for y in (1..=5).rev() {
        s.idle(40);
        for x in 1..=5 {
            s.destroy([x, y, 4]);
        }
    }
    s.idle(40);
    s.marker();
    s.hide_section(middle, Face::Up);
    s.hide(one, Face::Up);
    s.idle(15);
    let two = [Story::cuboid([0, 4, 9], [6, 4, 9]), Story::cuboid([0, 1, 9], [0, 3, 9]), Story::cuboid([6, 1, 9], [6, 3, 9])].concat();
    let behind = s.show_independent(two, Face::Down);
    s.idle(15);
    s.move_section(behind, [0.0, 0.0, -2.0], 20);
    s.idle(25);
    s.pivot(left, [1.5, 4.5, 6.5]);
    s.pivot(right, [5.5, 4.5, 6.5]);
    s.speed(Story::cuboid([0, 1, 9], [6, 4, 9]), 32.0);
    for section in [left, right] {
        spin(&mut s, section, 6.0, 120);
    }
    s.text_at(80, centre(1, 4, 7));
    for y in (1..=5).rev() {
        s.idle(10);
        for x in 1..=5 {
            s.destroy([x, y, 3]);
        }
    }
    s.idle(80);
    s
}

/// `borehead_bearing/excavating` (9 x 9 x 13): a tunnel frame and a rock face (stone with zinc and copper ore) at z 7;
/// south of it a small drilling machine on belt tracks: a Borehead Bearing facing north at (4, 3, 9) with four Rock
/// Cutting Wheels round an item vault in front, driven through a gearbox, an Analog Transmission and an encased
/// cogwheel from a Stirling Engine at its back, with a Physics Assembler on top.
fn borehead_bearing_excavating() -> Story {
    let mut s = Story::new("offroad", "borehead_bearing_excavating", "borehead_bearing/excavating", [9, 9, 13])
        .items(&["offroad:rockcutting_wheel", "offroad:borehead_bearing"])
        .adapted("the machine is moved a block into the cut rather than driven; the cut is five by five (assumed)");
    let machine = Story::cuboid([3, 1, 8], [5, 4, 12]);
    let head = vec![[3, 3, 8], [4, 3, 8], [5, 3, 8], [4, 2, 8], [4, 4, 8]];
    let body: Vec<_> = machine.iter().copied().filter(|p| !head.contains(p)).collect();
    let rest: Vec<_> = s.layers_from(1).into_iter().filter(|p| !machine.contains(p)).collect();
    s.base_plate();
    s.idle(10);
    s.show(rest, Face::Down);
    s.idle(15);
    let cart = s.show_independent(body, Face::North);
    let wheels = s.show_independent(head, Face::North);
    s.pivot(wheels, [4.5, 3.5, 8.5]);
    s.idle(20);
    s.speed(vec![[4, 2, 10], [4, 3, 10], [4, 2, 11], [4, 3, 11]], 32.0);
    spin(&mut s, wheels, -2.4, 200);
    s.text_at(90, centre(4, 3, 7));
    s.idle(30);
    for y in 1..=5 {
        for x in 2..=6 {
            s.destroy([x, y, 7]);
        }
        s.particles(Particle::Terrain, [4.5, y as f32 + 0.5, 7.5], [0.0, 0.0, 0.0], true, 3.0, 6);
        s.idle(10);
    }
    s.idle(10);
    s.outline([2.0, 1.0, 7.0], [7.0, 6.0, 8.0], Color::Green, 60);
    s.speed(Story::cuboid([3, 1, 8], [3, 1, 12]), 16.0);
    s.speed(Story::cuboid([5, 1, 8], [5, 1, 12]), 16.0);
    for section in [cart, wheels] {
        s.move_section(section, [0.0, 0.0, -1.0], 30);
    }
    s.idle(40);
    s.speed([Story::cuboid([3, 1, 8], [3, 1, 12]), Story::cuboid([5, 1, 8], [5, 1, 12])].concat(), 0.0);
    s.control(top(4, 4, 9), 30);
    s.idle(40);
    s
}
