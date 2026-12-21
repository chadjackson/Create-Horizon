//! Aeronautics' propeller scenes (Propeller Bearings, Gyroscopic Propeller Bearings, the propellers that produce
//! thrust) and the Mounted Potato Cannon.

use super::{Color, Face, Particle, Story, centre, top};

pub fn stories() -> Vec<Story> {
    vec![
        gyroscopic_propeller_bearing_stabilize(),
        gyroscopic_propeller_bearing_island(),
        gyroscopic_propeller_bearing_redstone(),
        propeller_bearing_size(),
        propeller_bearing_thrust(),
        mounted_potato_cannon(),
    ]
}

/// How fast a scene's rotor turns, in degrees a tick (54 rpm: a propeller at a glance, not a measured speed).
const SPIN: f32 = 18.0;

/// A rotor about the vertical turns for `ticks` and tilts by `tilt` degrees about z over the same time, in one
/// instruction: a section has one turn at a time, and a new one starts from where the last had got to. The scene then
/// waits those ticks.
fn spin(s: &mut Story, rotor: u32, ticks: u32, tilt: f32) {
    s.rotate_section(rotor, [0.0, SPIN * ticks as f32, tilt], ticks);
    s.idle(ticks);
}

/// `gyroscopic_propeller_bearing/helicopter` (9 x 6 x 9): a small helicopter on four stickers, its hull on layer 2,
/// an engine, gearbox and chain drives on layer 3, and on layer 4 a Propeller Bearing (4, 4, 4) with a Gyroscopic
/// Propeller Bearing beside it (5, 4, 4) on a Creative Motor. The rotor on layer 5 is a cross of eight symmetric sails
/// round a log, on the plain bearing.
fn gyroscopic_propeller_bearing_stabilize() -> Story {
    let mut s = Story::new(
        "aeronautics",
        "gyroscopic_propeller_bearing_stabilize",
        "gyroscopic_propeller_bearing/helicopter",
        [9, 6, 9],
    )
    .items(&["aeronautics:gyroscopic_propeller_bearing", "aeronautics:propeller_bearing"])
    .tags(&["simulated:thrust_blocks"])
    .adapted("the rotor slides from the plain bearing onto the gyroscopic one beside it; the flight is a short hover");
    let hull = s.layers(1, 4);
    let blades = s.layer(5);
    s.base_plate();
    s.idle(10);
    let body = s.show_independent(hull, Face::Down);
    s.idle(10);
    let rotor = s.show_independent(blades, Face::Down);
    s.pivot(body, [4.5, 5.0, 4.5]);
    s.pivot(rotor, [4.5, 5.0, 4.5]);
    s.idle(20);
    // It takes off on the plain Propeller Bearing.
    for section in [body, rotor] {
        s.move_section(section, [0.0, 1.5, 0.0], 40);
    }
    spin(&mut s, rotor, 40, 0.0);
    s.text_at(80, [4.5, 6.0, 4.5]);
    // The rotor is fixed to the hull: they tip over together and slide away.
    s.rotate_section(body, [0.0, 0.0, 20.0], 40);
    for section in [body, rotor] {
        s.move_section(section, [1.0, 0.0, 0.0], 40);
    }
    spin(&mut s, rotor, 40, 20.0);
    spin(&mut s, rotor, 20, 0.0);
    s.rotate_section(body, [0.0, 0.0, -20.0], 40);
    for section in [body, rotor] {
        s.move_section(section, [-1.0, 0.0, 0.0], 40);
    }
    spin(&mut s, rotor, 40, -20.0);
    s.marker();
    // The rotor goes onto the Gyroscopic Propeller Bearing.
    s.outline([5.0, 5.5, 4.0], [6.0, 6.5, 5.0], Color::Green, 70);
    s.text_at(70, [5.5, 6.0, 4.5]);
    s.move_section(rotor, [1.0, 0.0, 0.0], 30);
    spin(&mut s, rotor, 30, 0.0);
    spin(&mut s, rotor, 50, 0.0);
    s.marker();
    // The hull tips, the rotor stays level.
    s.pivot(body, [5.5, 5.0, 4.5]);
    s.text_at(90, [5.5, 7.0, 4.5]);
    s.rotate_section(body, [0.0, 0.0, 20.0], 40);
    spin(&mut s, rotor, 40, 0.0);
    spin(&mut s, rotor, 20, 0.0);
    s.rotate_section(body, [0.0, 0.0, -20.0], 40);
    spin(&mut s, rotor, 40, 0.0);
    for section in [body, rotor] {
        s.move_section(section, [0.0, -1.5, 0.0], 40);
    }
    spin(&mut s, rotor, 40, 0.0);
    s.idle(10);
    s
}

/// `gyroscopic_propeller_bearing/island` (9 x 11 x 9): a floating island of stone, grass and a house with a steam
/// engine (layers 4 to 10) on a Gyroscopic Propeller Bearing facing down (4, 4, 4); under it, on layer 3, a rotor of
/// symmetric sails round a casing.
fn gyroscopic_propeller_bearing_island() -> Story {
    let mut s = Story::new(
        "aeronautics",
        "gyroscopic_propeller_bearing_island",
        "gyroscopic_propeller_bearing/island",
        [9, 11, 9],
    )
    .items(&["aeronautics:gyroscopic_propeller_bearing"])
    .tags(&["simulated:thrust_blocks"])
    .scale(0.8)
    .adapted("the island tips once and rights itself; it doesn't fly");
    let land = s.layers_from(4);
    let blades = s.layer(3);
    s.base_plate();
    s.idle(10);
    let island = s.show_independent(land, Face::Down);
    s.idle(10);
    let rotor = s.show_independent(blades, Face::Up);
    s.pivot(island, [4.5, 3.5, 4.5]);
    s.pivot(rotor, [4.5, 3.5, 4.5]);
    s.idle(10);
    spin(&mut s, rotor, 20, 0.0);
    s.outline([4.0, 4.0, 4.0], [5.0, 5.0, 5.0], Color::Green, 70);
    s.text_at(70, centre(4, 4, 4));
    spin(&mut s, rotor, 80, 0.0);
    s.marker();
    // The heavy top tips; the rotor under it stays level and pulls it back up.
    s.text_at(90, centre(4, 8, 4));
    s.rotate_section(island, [0.0, 0.0, 12.0], 30);
    spin(&mut s, rotor, 30, 0.0);
    s.rotate_section(island, [0.0, 0.0, -12.0], 50);
    spin(&mut s, rotor, 50, 0.0);
    spin(&mut s, rotor, 30, 0.0);
    s
}

/// `gyroscopic_propeller_bearing/redstone` (9 x 5 x 9): a small craft on the plate, its hull and drive on layers 1 and
/// 2 (levitite at both ends, an engine, a floor lever at (1, 2, 2) with redstone dust beside it), a Gyroscopic
/// Propeller Bearing facing up at (4, 3, 4) and a rotor of symmetric sails round a log on layer 4.
fn gyroscopic_propeller_bearing_redstone() -> Story {
    let mut s = Story::new(
        "aeronautics",
        "gyroscopic_propeller_bearing_redstone",
        "gyroscopic_propeller_bearing/redstone",
        [9, 5, 9],
    )
    .items(&["aeronautics:gyroscopic_propeller_bearing"])
    .tags(&["simulated:thrust_blocks"])
    .adapted("the craft stays on the plate; only its rotor's tilt is shown");
    let hull = s.layers(1, 3);
    let blades = s.layer(4);
    s.base_plate();
    s.idle(10);
    s.show(hull, Face::Down);
    s.idle(10);
    let rotor = s.show_independent(blades, Face::Down);
    s.pivot(rotor, [4.5, 4.0, 4.5]);
    s.idle(10);
    spin(&mut s, rotor, 20, 0.0);
    s.text_at(70, centre(4, 4, 4));
    spin(&mut s, rotor, 30, 15.0);
    spin(&mut s, rotor, 50, 0.0);
    s.marker();
    s.control(top(1, 2, 2), 30);
    s.text_at(80, top(1, 2, 2));
    s.idle(20);
    s.toggle(Story::at(1, 2, 2));
    s.set_block(
        Story::at(1, 2, 3),
        "minecraft:redstone_wire",
        &[("east", "none"), ("south", "side"), ("north", "side"), ("west", "none"), ("power", "15")],
    );
    spin(&mut s, rotor, 30, -15.0);
    spin(&mut s, rotor, 60, 0.0);
    s
}

/// `propeller_bearing/size` (7 x 7 x 7): a Propeller Bearing facing up (3, 2, 3) on a gearbox driven along layer 1,
/// a log above it (3, 3, 3), and over that four layers of pinwheel arms: sails (layer 3), wool (4), wooden wings (5)
/// and phantom sails (6).
fn propeller_bearing_size() -> Story {
    let mut s = Story::new("aeronautics", "propeller_bearing_size", "propeller_bearing/size", [7, 7, 7])
        .items(&["aeronautics:propeller_bearing"])
        .tags(&["simulated:thrust_blocks"])
        .adapted("the four kinds of arms are stacked on one propeller instead of swapped");
    let hub = [3, 3, 3];
    let arms: Vec<_> = s.layer(3).into_iter().filter(|p| *p != hub).collect();
    let (first, rest): (Vec<_>, Vec<_>) = arms.into_iter().partition(|p| p[2] < 3);
    let drive = s.layer(1);
    s.base_plate();
    s.idle(10);
    s.show(drive, Face::Down);
    s.idle(5);
    s.show(Story::at(3, 2, 3), Face::Down);
    s.idle(15);
    let rotor = s.show_independent(vec![hub], Face::Down);
    s.pivot(rotor, [3.5, 3.5, 3.5]);
    s.idle(10);
    s.outline_blocks(&[hub], Color::Green, 60);
    s.text_at(70, centre(3, 3, 3));
    s.idle(80);
    s.marker();
    // Two arms turn slowly; four arms faster.
    s.show_merge(first, Face::Down, rotor);
    s.idle(15);
    s.rotate_section(rotor, [0.0, 360.0, 0.0], 60);
    s.idle(30);
    s.show_merge(rest, Face::Down, rotor);
    s.text_at(80, centre(5, 3, 2));
    s.idle(30);
    s.rotate_section(rotor, [0.0, 2.0 * SPIN * 70.0, 0.0], 70);
    s.idle(80);
    s.marker();
    // Wool, wings, phantom sails: anything with two sail-like blocks or more.
    for y in 4..=6 {
        let layer = s.layer(y);
        s.show_merge(layer, Face::Down, rotor);
        s.idle(10);
    }
    s.text_at(90, centre(3, 5, 3));
    s.rotate_section(rotor, [0.0, 2.0 * SPIN * 100.0, 0.0], 100);
    s.idle(100);
    s
}

/// `propeller_bearing/thrust` (56 x 11 x 12): two ships over the west plate and a field to the east. The north one
/// (x 2 to 9, z 0 to 4) floats on levitite and has a Wooden Propeller (2, 4, 0) and an Andesite Propeller (2, 4, 4)
/// facing west; the south one (x 3 to 10, z 7 to 11) is a balloon over a Hot Air Burner with a Propeller Bearing
/// facing west (3, 4, 9) turning eight sails round a log (2, 4, 9).
fn propeller_bearing_thrust() -> Story {
    let mut s = Story::new("aeronautics", "propeller_bearing_thrust", "propeller_bearing/thrust", [56, 11, 12])
        .items(&["aeronautics:propeller_bearing", "aeronautics:wooden_propeller", "aeronautics:andesite_propeller"])
        .tags(&["simulated:thrust_blocks"])
        .plate(0, 0, 12)
        .scale(0.8)
        .adapted("the ships move a few blocks over their plate instead of along the field");
    let blades = vec![
        [2, 2, 9],
        [2, 3, 9],
        [2, 5, 9],
        [2, 6, 9],
        [2, 4, 7],
        [2, 4, 8],
        [2, 4, 9],
        [2, 4, 10],
        [2, 4, 11],
    ];
    s.show(Story::cuboid([0, 0, 0], [11, 0, 11]), Face::Up);
    s.idle(10);
    let north = s.show_independent(Story::cuboid([2, 3, 0], [9, 5, 4]), Face::Down);
    s.idle(10);
    let south = s.show_independent(Story::cuboid([3, 3, 7], [10, 10, 11]), Face::Down);
    let props = s.show_independent(blades, Face::Down);
    s.pivot(props, [2.5, 4.5, 9.5]);
    s.idle(20);
    s.outline_blocks(&[[2, 4, 0]], Color::Green, 70);
    s.outline_blocks(&[[2, 4, 4]], Color::Green, 70);
    s.outline_blocks(&[[3, 4, 9]], Color::Green, 70);
    s.text_at(70, centre(2, 4, 4));
    s.idle(80);
    s.marker();
    let ships = [north, south, props];
    // Thrust pushes them east.
    s.text_at(70, centre(6, 4, 9));
    s.rotate_section(props, [SPIN * 70.0, 0.0, 0.0], 70);
    for ship in ships {
        s.move_section(ship, [2.0, 0.0, 0.0], 70);
    }
    s.idle(80);
    s.marker();
    // The other way round: back west.
    s.text_at(70, [5.5, 5.0, 9.5]);
    s.rotate_section(props, [-SPIN * 70.0, 0.0, 0.0], 70);
    for ship in ships {
        s.move_section(ship, [-2.0, 0.0, 0.0], 70);
    }
    s.idle(80);
    s.marker();
    // A wrench reverses a propeller block.
    s.control(centre(2, 4, 4), 30);
    s.text_at(70, centre(2, 4, 4));
    s.idle(20);
    s.set_block(Story::at(2, 4, 0), "aeronautics:wooden_propeller", &[("facing", "west"), ("reversed", "true")]);
    s.set_block(Story::at(2, 4, 4), "aeronautics:andesite_propeller", &[("facing", "west"), ("reversed", "true")]);
    s.move_section(north, [-1.0, 0.0, 0.0], 50);
    s.idle(60);
    s.marker();
    // Once moving, a propeller pushes against air that is already going its way: the ship gains speed slower.
    s.text_at(80, centre(6, 4, 9));
    s.rotate_section(props, [SPIN * 160.0, 0.0, 0.0], 160);
    s.particles(Particle::Smoke, [1.5, 4.5, 9.5], [-0.15, 0.0, 0.0], false, 1.0, 160);
    for ship in [south, props] {
        s.move_section(ship, [1.0, 0.0, 0.0], 60);
    }
    s.idle(90);
    s.text(60);
    for ship in [south, props] {
        s.move_section(ship, [0.75, 0.0, 0.0], 70);
    }
    s.idle(70);
    s.marker();
    s.outline([4.75, 3.0, 8.0], [5.75, 4.0, 9.0], Color::White, 70);
    s.text_at(80, [5.25, 4.5, 9.5]);
    s.idle(90);
    s
}

/// `mounted_potato_cannon/intro` (6 x 3 x 6): a Mounted Potato Cannon facing north (2, 2, 2) on copper scaffolding,
/// a belt with a funnel feeding it from the west, shafts and a gearbox bringing rotation from the east, and a lever on
/// copper casing to its south.
fn mounted_potato_cannon() -> Story {
    let mut s = Story::new("aeronautics", "mounted_potato_cannon", "mounted_potato_cannon/intro", [6, 3, 6])
        .items(&["aeronautics:mounted_potato_cannon"])
        .adapted("the ammo is shown as items; the charge isn't drawn");
    let cannon = [2, 2, 2];
    s.base_plate();
    s.idle(10);
    s.show(vec![[2, 1, 2], cannon], Face::Down);
    s.idle(20);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.marker();
    // Ammo by hand...
    s.control(top(2, 2, 2), 30);
    s.item("minecraft:potato", [2.5, 3.6, 2.5], [0.0, 0.0, 0.0], 20);
    s.text_at(70, top(2, 2, 2));
    s.idle(80);
    // ...or from a belt through a funnel.
    s.show(vec![[0, 1, 2], [1, 1, 2], [1, 1, 3], [1, 1, 4], [1, 1, 5]], Face::Down);
    s.idle(5);
    s.show(Story::at(1, 2, 2), Face::Down);
    s.speed(Story::at(2, 0, 5), 8.0);
    s.speed(vec![[1, 1, 5], [1, 1, 4], [1, 1, 3], [0, 1, 2], [1, 1, 2]], -16.0);
    s.idle(15);
    s.text_at(70, centre(1, 2, 2));
    s.item("minecraft:potato", [0.5, 1.95, 2.5], [0.04, 0.0, 0.0], 25);
    s.idle(80);
    s.marker();
    // Rotation charges it.
    s.show(vec![[5, 1, 2], [5, 2, 2], [4, 2, 2], [3, 2, 2]], Face::Down);
    s.idle(10);
    s.speed(vec![[5, 0, 2], [5, 1, 2], [5, 2, 2], [4, 2, 2], [3, 2, 2]], 32.0);
    s.text_at(70, centre(4, 2, 2));
    s.idle(80);
    s.marker();
    // Charged: a redstone signal fires it.
    s.show(vec![[2, 1, 3], [2, 2, 3]], Face::Down);
    s.idle(5);
    s.show(Story::at(1, 2, 3), Face::Down);
    s.idle(15);
    s.control(centre(1, 2, 3), 30);
    s.text_at(70, centre(1, 2, 3));
    s.idle(20);
    s.toggle(vec![[1, 2, 3], cannon]);
    fire(&mut s);
    s.idle(60);
    s.toggle(vec![[1, 2, 3], cannon]);
    s.idle(10);
    s.marker();
    // Held on, it keeps firing.
    s.toggle(vec![[1, 2, 3], cannon]);
    s.text_at(80, centre(1, 2, 3));
    for _ in 0..4 {
        fire(&mut s);
        s.idle(20);
    }
    s.toggle(vec![[1, 2, 3], cannon]);
    s.idle(20);
    s
}

/// A shot out of the cannon's north end.
fn fire(s: &mut Story) {
    s.particles(Particle::Smoke, [2.5, 2.5, 1.9], [0.0, 0.02, -0.1], false, 3.0, 4);
    s.item("minecraft:potato", [2.5, 2.5, 1.8], [0.0, 0.05, -0.6], 8);
}
