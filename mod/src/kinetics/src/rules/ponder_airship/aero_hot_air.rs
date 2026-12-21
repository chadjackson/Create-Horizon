//! Aeronautics' hot air scenes (the Hot Air Burner, balloons, the Steam Vent) and its air pressure scenes.

use super::{Color, Face, Particle, Story, V3, centre, top};
use crate::Pos;

pub fn stories() -> Vec<Story> {
    vec![
        hot_air_burner(),
        envelope(),
        steam_vent(),
        burner_pressure(),
        vent_pressure(),
        gyro_pressure(),
        miniprop_pressure(),
        propeller_pressure(),
    ]
}

/// Every colour of Hot Air Envelope and of Envelope Encased Shaft (the port has all sixteen of each).
const ENVELOPES: &[&str] = &[
    "aeronautics:white_envelope", "aeronautics:orange_envelope", "aeronautics:magenta_envelope",
    "aeronautics:light_blue_envelope", "aeronautics:yellow_envelope", "aeronautics:lime_envelope",
    "aeronautics:pink_envelope", "aeronautics:gray_envelope", "aeronautics:light_gray_envelope",
    "aeronautics:cyan_envelope", "aeronautics:purple_envelope", "aeronautics:blue_envelope",
    "aeronautics:brown_envelope", "aeronautics:green_envelope", "aeronautics:red_envelope",
    "aeronautics:black_envelope", "aeronautics:white_envelope_encased_shaft",
    "aeronautics:orange_envelope_encased_shaft", "aeronautics:magenta_envelope_encased_shaft",
    "aeronautics:light_blue_envelope_encased_shaft", "aeronautics:yellow_envelope_encased_shaft",
    "aeronautics:lime_envelope_encased_shaft", "aeronautics:pink_envelope_encased_shaft",
    "aeronautics:gray_envelope_encased_shaft", "aeronautics:light_gray_envelope_encased_shaft",
    "aeronautics:cyan_envelope_encased_shaft", "aeronautics:purple_envelope_encased_shaft",
    "aeronautics:blue_envelope_encased_shaft", "aeronautics:brown_envelope_encased_shaft",
    "aeronautics:green_envelope_encased_shaft", "aeronautics:red_envelope_encased_shaft",
    "aeronautics:black_envelope_encased_shaft",
];

/// The space inside the balloon of `hot_air/adjustable_burner` and `hot_air/steam_vent` (walls on layers 6 and 7
/// round x 2 to 6, z 3 to 5, a roof on layer 8, open below): its top layer, then all of it.
const BALLOON_TOP: (V3, V3) = ([2.0, 7.0, 3.0], [7.0, 8.0, 6.0]);
const BALLOON: (V3, V3) = ([2.0, 6.0, 3.0], [7.0, 8.0, 6.0]);

/// `hot_air/adjustable_burner` (9 x 9 x 9): a small ship (a deck on layers 1 and 2 from x 1 to 7, z 3 to 5) with two
/// Hot Air Burners at (4, 3, 4) and (5, 3, 4), an Analog Lever beside each (west of the first, north of the second), a
/// seat, a Physics Assembler, fence posts and a balloon of white envelopes on layers 6 to 8, open at its bottom.
fn hot_air_burner() -> Story {
    let mut s = Story::new("aeronautics", "hot_air_burner", "hot_air/adjustable_burner", [9, 9, 9])
        .items(&["aeronautics:adjustable_burner"])
        .adapted("the hot air is drawn as outlines filling the balloon; the lever's level and the panel's value aren't shown");
    let first = [4, 3, 4];
    let second = [5, 3, 4];
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([1, 1, 3], [7, 2, 5]), Face::Down);
    s.idle(5);
    let posts: Vec<Pos> =
        Story::cuboid([1, 3, 4], [7, 5, 4]).into_iter().filter(|p| ![first, second, [3, 3, 4]].contains(p)).collect();
    s.show(posts, Face::Down);
    s.idle(5);
    s.show(vec![first], Face::Down);
    s.idle(15);
    s.text_at(70, centre(4, 3, 4));
    s.idle(10);
    let balloon = s.layers(6, 3);
    s.show(balloon, Face::Down);
    s.idle(70);
    s.marker();
    s.show(Story::at(3, 3, 4), Face::Down);
    s.idle(10);
    s.control(top(3, 3, 4), 30);
    s.text_at(80, centre(3, 3, 4));
    s.toggle(vec![first]);
    s.particles(Particle::Smoke, top(4, 3, 4), [0.0, 0.1, 0.0], false, 1.0, 100);
    s.idle(25);
    s.outline(BALLOON_TOP.0, BALLOON_TOP.1, Color::Output, 30);
    s.idle(30);
    s.outline(BALLOON.0, BALLOON.1, Color::Output, 40);
    s.idle(40);
    s.marker();
    // The burner's input panel (where on the block is assumed: its top).
    s.outline([4.2, 3.95, 4.2], [4.8, 4.05, 4.8], Color::White, 60);
    s.control(top(4, 3, 4), 40);
    s.text_at(70, top(4, 3, 4));
    s.idle(80);
    s.control(top(3, 3, 4), 40);
    s.text_at(70, centre(3, 3, 4));
    s.idle(80);
    s.marker();
    s.outline(BALLOON.0, BALLOON.1, Color::Green, 70);
    s.text_at(70, centre(4, 7, 4));
    s.idle(80);
    s.marker();
    s.show(vec![second], Face::Down);
    s.idle(5);
    s.show(Story::at(5, 3, 3), Face::Down);
    s.idle(10);
    s.toggle(vec![second]);
    s.particles(Particle::Smoke, top(5, 3, 4), [0.0, 0.1, 0.0], false, 1.0, 80);
    s.text_at(70, centre(5, 3, 4));
    s.idle(80);
    s.marker();
    // A Soul-Infused item on each burner: its fire turns soulful.
    s.control(top(4, 3, 4), 30);
    s.text_at(70, top(4, 3, 4));
    s.idle(20);
    s.set_block(vec![first, second], "aeronautics:adjustable_burner", &[("powered", "true"), ("variant", "soulful")]);
    s.idle(70);
    s
}

/// `hot_air/envelope` (9 x 9 x 9): a deck on layers 1 and 2 (x 1 to 7, z 2 to 6) with a Hot Air Burner at (4, 2, 4), an
/// Analog Lever, a seat and a Physics Assembler; corner posts, and a balloon of white envelopes on layers 5 to 8 with an
/// orange band on layer 6; a shaft at (0, 7, 4) against its west wall. In the north-west corner, a propeller driven
/// through an Envelope Encased Shaft, which this scene leaves out.
fn envelope() -> Story {
    let mut s = Story::new("aeronautics", "envelope", "hot_air/envelope", [9, 9, 9])
        .items(ENVELOPES)
        .adapted("the filling is drawn as outlines; the gap, the block inside and the encased shaft are made by the scene");
    let band: Vec<Pos> = [2, 6].into_iter().flat_map(|z| (3..=5).map(move |x| [x, 6, z])).collect();
    let burner = [4, 2, 4];
    // The band starts white; the dye paints it at the end.
    s.set_block(band.clone(), "aeronautics:white_envelope", &[]);
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([1, 1, 2], [7, 1, 6]), Face::Down);
    s.idle(5);
    let deck: Vec<Pos> = Story::cuboid([1, 2, 2], [7, 4, 6]).into_iter().filter(|p| *p != burner).collect();
    s.show(deck, Face::Down);
    s.idle(5);
    s.show(vec![burner], Face::Down);
    s.idle(10);
    s.show(Story::cuboid([1, 5, 2], [7, 8, 6]), Face::Down);
    s.idle(20);
    s.outline([2.0, 5.0, 3.0], [7.0, 8.0, 6.0], Color::White, 70);
    s.text_at(70, centre(4, 8, 4));
    s.idle(80);
    s.marker();
    s.control(top(3, 2, 4), 30);
    s.toggle(vec![burner]);
    s.particles(Particle::Smoke, top(4, 2, 4), [0.0, 0.1, 0.0], false, 1.0, 90);
    s.text_at(90, centre(4, 7, 4));
    s.idle(10);
    s.outline([3.0, 7.0, 3.0], [6.0, 8.0, 6.0], Color::Output, 25);
    s.idle(25);
    s.outline([2.0, 6.0, 3.0], [7.0, 8.0, 6.0], Color::Output, 25);
    s.idle(25);
    s.outline([2.0, 5.0, 3.0], [7.0, 8.0, 6.0], Color::Output, 40);
    s.idle(50);
    s.marker();
    // A gap in the wall lets the hot air out; an envelope closes it.
    s.destroy([7, 6, 4]);
    s.idle(5);
    s.outline_blocks(&[[7, 6, 4]], Color::Red, 60);
    s.text_at(70, centre(7, 6, 4));
    s.idle(60);
    s.set_block(Story::at(7, 6, 4), "aeronautics:white_envelope", &[]);
    s.idle(20);
    s.marker();
    // A shaft through the wall, encased in an envelope.
    s.show(Story::at(0, 7, 4), Face::East);
    s.idle(10);
    s.set_block(Story::at(1, 7, 4), "aeronautics:white_envelope_encased_shaft", &[("axis", "x")]);
    s.speed(vec![[0, 7, 4], [1, 7, 4]], 16.0);
    s.text_at(70, centre(1, 7, 4));
    s.idle(80);
    s.marker();
    // A block inside takes room from the balloon.
    s.set_block(Story::at(4, 6, 4), "create:andesite_casing", &[]);
    s.show(Story::at(4, 6, 4), Face::Down);
    s.idle(10);
    s.outline_blocks(&[[4, 6, 4]], Color::Red, 60);
    s.text_at(70, centre(4, 6, 4));
    s.idle(80);
    s.marker();
    s.control(centre(4, 6, 2), 30);
    s.text_at(70, centre(4, 6, 2));
    s.idle(20);
    s.restore(band);
    s.idle(70);
    s
}

/// `hot_air/steam_vent` (9 x 9 x 9): a boiler of nine Fluid Tanks (layer 2, x 3 to 5, z 3 to 5) over two kindled Blaze
/// Burners, a Mechanical Pump in a pool of water feeding it and an engine driving the pump; two Steam Vents on the
/// boiler at (4, 3, 4) and (5, 3, 4), each with an Analog Lever; a seat, a Physics Assembler, posts, and the same
/// balloon as the Hot Air Burner's on layers 6 to 8.
fn steam_vent() -> Story {
    let mut s = Story::new("aeronautics", "steam_vent", "hot_air/steam_vent", [9, 9, 9])
        .items(&["aeronautics:steam_vent"])
        .adapted("the steam is drawn as outlines filling the balloon; the lever's level and the panel's value aren't shown");
    let first = [4, 3, 4];
    let second = [5, 3, 4];
    s.base_plate();
    s.idle(10);
    let burners = s.layer(1);
    s.show(burners, Face::Down);
    s.idle(5);
    let boiler = s.layer(2);
    s.show(boiler, Face::Down);
    s.idle(5);
    let deck: Vec<Pos> =
        s.layers(3, 3).into_iter().filter(|p| ![first, second, [3, 3, 4], [5, 3, 3]].contains(p)).collect();
    s.show(deck, Face::Down);
    s.idle(5);
    s.show(vec![first], Face::Down);
    s.idle(15);
    s.text_at(70, centre(4, 3, 4));
    s.idle(10);
    let balloon = s.layers(6, 3);
    s.show(balloon, Face::Down);
    s.idle(70);
    s.marker();
    s.show(Story::at(3, 3, 4), Face::Down);
    s.idle(10);
    s.control(top(3, 3, 4), 30);
    s.toggle(vec![first]);
    s.particles(Particle::Smoke, top(4, 3, 4), [0.0, 0.12, 0.0], false, 1.0, 100);
    s.text_at(80, centre(3, 3, 4));
    s.idle(25);
    s.outline(BALLOON_TOP.0, BALLOON_TOP.1, Color::Output, 30);
    s.idle(30);
    s.outline(BALLOON.0, BALLOON.1, Color::Output, 40);
    s.idle(40);
    s.marker();
    // The boiler: its tanks, the burners' heat under it, the pump's water.
    s.outline([3.0, 2.0, 3.0], [6.0, 3.0, 6.0], Color::Blue, 70);
    s.text_at(70, centre(3, 2, 3));
    s.idle(80);
    s.marker();
    // The vent's input panel (where on the block is assumed: its top).
    s.outline([4.2, 3.95, 4.2], [4.8, 4.05, 4.8], Color::White, 60);
    s.control(top(4, 3, 4), 40);
    s.text_at(70, top(4, 3, 4));
    s.idle(80);
    s.control(top(3, 3, 4), 40);
    s.text_at(70, centre(3, 3, 4));
    s.idle(80);
    s.marker();
    s.outline(BALLOON.0, BALLOON.1, Color::Green, 70);
    s.text_at(70, centre(4, 7, 4));
    s.idle(80);
    s.marker();
    s.show(vec![second], Face::Down);
    s.idle(5);
    s.show(Story::at(5, 3, 3), Face::Down);
    s.idle(10);
    s.toggle(vec![second]);
    s.particles(Particle::Smoke, top(5, 3, 4), [0.0, 0.12, 0.0], false, 1.0, 120);
    s.text_at(70, centre(5, 3, 4));
    s.idle(80);
    s.outline([3.0, 2.0, 3.0], [6.0, 3.0, 6.0], Color::Red, 70);
    s.text_at(70, centre(5, 2, 5));
    s.idle(80);
    s.marker();
    // An Iron Sheet on each vent: its metal turns iron.
    s.control(top(4, 3, 4), 30);
    s.text_at(70, top(4, 3, 4));
    s.idle(20);
    s.set_block(vec![first], "aeronautics:steam_vent", &[("facing", "west"), ("powered", "true"), ("variant", "iron")]);
    s.set_block(vec![second], "aeronautics:steam_vent", &[("facing", "east"), ("powered", "true"), ("variant", "iron")]);
    s.idle(70);
    s
}

/// The air pressure scenes (`airpressure/*`, 9 wide, 10 deep): a small floating platform over x 2 to 6, z 2 to 6
/// (casing in a checker rim on layer 0, the machine on top, an Altitude Sensor at its north-west) and loose clouds of
/// white wool and concrete round it on layers 0 to 2. The platform climbing is shown by the clouds sinking past it.
struct Pressure {
    key: &'static str,
    structure: &'static str,
    height: i32,
    items: &'static [&'static str],
    tags: &'static [&'static str],
    /// The block the first captions point at.
    subject: Pos,
    /// Where the lift is changed (an Analog Lever, a motor), if the scene says it can be.
    control: Option<Pos>,
    /// A rotor of sails on top, turning about the vertical (the propeller bearings').
    rotor: Vec<Pos>,
    /// Five captions (pressure, weakening, balance, changing, sensor) or three (pressure, weakening, sensor).
    long: bool,
    sensor: Pos,
}

fn pressure(p: Pressure) -> Story {
    let mut s = Story::new("aeronautics", p.key, p.structure, [9, p.height, 10])
        .items(p.items)
        .tags(p.tags)
        .adapted("the platform stays put and the clouds sink past it as it climbs");
    let on_platform = |q: &Pos| (2..=6).contains(&q[0]) && (2..=6).contains(&q[2]);
    let clouds: Vec<Pos> = Story::cuboid([0, 0, 0], [8, 2, 9]).into_iter().filter(|q| !on_platform(q)).collect();
    let platform: Vec<Pos> = Story::cuboid([2, 1, 2], [6, p.height - 1, 6])
        .into_iter()
        .filter(|q| !p.rotor.contains(q))
        .collect();
    let cloud = s.show_independent(clouds, Face::Up);
    s.show(Story::cuboid([2, 0, 2], [6, 0, 6]), Face::Up);
    s.idle(10);
    s.show(platform, Face::Down);
    if !p.rotor.is_empty() {
        s.idle(5);
        let rotor = s.show_independent(p.rotor.clone(), Face::Down);
        s.pivot(rotor, [4.5, 3.5, 4.5]);
        // About 9 degrees a tick, for the rest of the scene (assumed: a propeller at speed).
        let ticks = if p.long { 480 } else { 300 };
        s.rotate_section(rotor, [0.0, 9.0 * ticks as f32, 0.0], ticks);
    }
    s.idle(20);
    let [x, y, z] = p.subject;
    s.text_at(70, centre(x, y, z));
    s.idle(80);
    s.marker();
    // Climbing: fast at first, slower as the air thins.
    s.text_at(80, centre(x, y, z));
    s.move_section(cloud, [0.0, -1.5, 0.0], 50);
    s.idle(50);
    s.move_section(cloud, [0.0, -0.6, 0.0], 50);
    s.idle(50);
    s.move_section(cloud, [0.0, -0.15, 0.0], 40);
    s.idle(40);
    s.marker();
    if p.long {
        s.text(70);
        s.idle(80);
        s.marker();
        if let Some([cx, cy, cz]) = p.control {
            s.control(top(cx, cy, cz), 30);
        }
        s.text_at(80, centre(x, y, z));
        s.idle(10);
        s.move_section(cloud, [0.0, -1.0, 0.0], 50);
        s.idle(80);
        s.marker();
    }
    let [sx, sy, sz] = p.sensor;
    s.outline_blocks(&[p.sensor], Color::White, 70);
    s.text_at(70, centre(sx, sy, sz));
    s.idle(80);
    s
}

/// `airpressure/burner` (9 x 8 x 10): a lit Hot Air Burner at (4, 1, 4) with an Analog Lever west of it, posts and a
/// balloon of envelopes on layers 4 to 7.
fn burner_pressure() -> Story {
    pressure(Pressure {
        key: "burner_pressure",
        structure: "airpressure/burner",
        height: 8,
        items: &["aeronautics:adjustable_burner"],
        tags: &[],
        subject: [4, 1, 4],
        control: Some([3, 1, 4]),
        rotor: Vec::new(),
        long: true,
        sensor: [4, 1, 3],
    })
}

/// `airpressure/vent` (9 x 8 x 10): a Steam Vent at (4, 1, 4) on a boiler of nine tanks in the platform, an Analog
/// Lever west of it, posts and a balloon of envelopes on layers 4 to 7.
fn vent_pressure() -> Story {
    pressure(Pressure {
        key: "vent_pressure",
        structure: "airpressure/vent",
        height: 8,
        items: &["aeronautics:steam_vent"],
        tags: &[],
        subject: [4, 1, 4],
        control: Some([3, 1, 4]),
        rotor: Vec::new(),
        long: true,
        sensor: [4, 1, 3],
    })
}

/// The sails of `airpressure/gyro` and `airpressure/propeller`: a cross of white sails round a log at (4, 3, 4).
fn sail_cross() -> Vec<Pos> {
    vec![[4, 3, 2], [4, 3, 3], [2, 3, 4], [3, 3, 4], [4, 3, 4], [5, 3, 4], [6, 3, 4], [4, 3, 5], [4, 3, 6]]
}

/// `airpressure/gyro` (9 x 4 x 10): a Gyroscopic Propeller Bearing facing up at (4, 2, 4), driven by a Creative Motor
/// at (5, 2, 5) through cogwheels, with a cross of sails on top.
fn gyro_pressure() -> Story {
    pressure(Pressure {
        key: "gyro_pressure",
        structure: "airpressure/gyro",
        height: 4,
        items: &["aeronautics:gyroscopic_propeller_bearing"],
        tags: &["simulated:thrust_blocks"],
        subject: [4, 2, 4],
        control: Some([5, 2, 5]),
        rotor: sail_cross(),
        long: true,
        sensor: [3, 1, 3],
    })
}

/// `airpressure/miniprop` (9 x 3 x 10): an Andesite Propeller and a Wooden Propeller facing up, at (3, 2, 5) and
/// (5, 2, 3), turned by a Creative Motor through a large cogwheel and encased cogwheels.
fn miniprop_pressure() -> Story {
    pressure(Pressure {
        key: "miniprop_pressure",
        structure: "airpressure/miniprop",
        height: 3,
        items: &["aeronautics:andesite_propeller", "aeronautics:wooden_propeller"],
        tags: &["simulated:thrust_blocks"],
        subject: [3, 2, 5],
        control: None,
        rotor: Vec::new(),
        long: false,
        sensor: [3, 1, 3],
    })
}

/// `airpressure/propeller` (9 x 4 x 10): as the gyro scene's, with a Propeller Bearing at (4, 2, 4).
fn propeller_pressure() -> Story {
    pressure(Pressure {
        key: "propeller_pressure",
        structure: "airpressure/propeller",
        height: 4,
        items: &["aeronautics:propeller_bearing"],
        tags: &["simulated:thrust_blocks"],
        subject: [4, 2, 4],
        control: None,
        rotor: sail_cross(),
        long: false,
        sensor: [3, 1, 3],
    })
}
