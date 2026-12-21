//! Aeronautics' scenes: levitite, hot air, propellers, air pressure and the Mounted Potato Cannon.

use super::{Color, Face, Particle, Story, centre, top};

pub fn stories() -> Vec<Story> {
    vec![levitite_blend(), levitite()]
}

/// The blend in `levitite/blend` (7 x 6 x 7): a 5 x 5 pool on layer 1 in a ring of clay, and a column of it in a
/// glass case on layers 2 to 4 with a torch on a post, a campfire and a magma block beside the case.
fn levitite_blend() -> Story {
    let mut s = Story::new("aeronautics", "levitite_blend", "levitite/blend", [7, 6, 7])
        .items(&["aeronautics:levitite_blend_bucket", "aeronautics:levitite"])
        .tags(&["aeronautics:levitite_breakable"])
        .adapted("the order of the reactions is the port's: the pool is lit by hand, then the column by its heat");
    let ring: Vec<_> = Story::cuboid([0, 1, 0], [6, 1, 6])
        .into_iter()
        .filter(|p| (p[0] == 0 || p[0] == 6 || p[2] == 0 || p[2] == 6) && !(p[0] % 6 == 0 && p[2] % 6 == 0))
        .collect();
    let pool = Story::cuboid([1, 1, 1], [5, 1, 5]);
    // The pool by distance from its middle: the crystal spreads ring by ring.
    let ring_of = |d: i32| -> Vec<_> {
        pool.iter().copied().filter(|p| (p[0] - 3).abs().max((p[2] - 3).abs()) == d).collect()
    };
    s.base_plate();
    s.idle(10);
    s.show(ring.clone(), Face::Down);
    s.idle(5);
    s.show(pool.clone(), Face::Down);
    s.idle(20);
    s.text_at(70, top(3, 1, 3));
    s.idle(80);
    s.marker();
    // A flint and steel on the pool (`#aeronautics:levitite_catalyzer` holds it).
    s.control(top(3, 1, 3), 40);
    s.text_at(60, top(3, 1, 3));
    s.idle(30);
    s.particles(Particle::Smoke, top(3, 1, 3), [0.0, 0.05, 0.0], false, 2.0, 10);
    s.set_block(Story::at(3, 1, 3), "aeronautics:levitite", &[]);
    s.idle(40);
    s.text_at(70, centre(3, 1, 3));
    s.idle(80);
    s.marker();
    // The column, in its case, with heat beside it (`#aeronautics:levitite_catalyzer` blocks).
    s.show(Story::cuboid([0, 2, 2], [6, 2, 4]), Face::Down);
    s.idle(5);
    s.show(Story::cuboid([1, 3, 2], [5, 3, 4]), Face::Down);
    s.idle(5);
    s.show(Story::cuboid([1, 4, 2], [4, 4, 4]), Face::Down);
    s.idle(20);
    s.text_at(70, centre(4, 3, 4));
    s.particles(Particle::Smoke, top(4, 3, 4), [0.0, 0.08, 0.0], false, 1.0, 70);
    s.idle(40);
    s.set_block(Story::at(3, 4, 3), "aeronautics:levitite", &[]);
    s.idle(40);
    s.marker();
    s.text_at(70, centre(3, 2, 3));
    for (step, positions) in [
        Story::at(3, 3, 3),
        [Story::at(3, 2, 3), ring_of(1)].concat(),
        [Story::at(1, 2, 3), Story::at(5, 2, 3), ring_of(2)].concat(),
    ]
    .into_iter()
    .enumerate()
    {
        if step > 0 {
            s.idle(8);
        }
        s.set_block(positions, "aeronautics:levitite", &[]);
    }
    s.idle(70);
    s.marker();
    s.outline_blocks(&ring, Color::Red, 60);
    s.text_at(60, centre(0, 1, 3));
    s.idle(70);
    for (i, side) in [0, 6].into_iter().enumerate() {
        if i > 0 {
            s.idle(6);
        }
        for z in 1..=5 {
            s.destroy([side, 1, z]);
        }
    }
    for side in [0, 6] {
        s.idle(6);
        for x in 1..=5 {
            s.destroy([x, 1, side]);
        }
    }
    s.text_at(70, centre(3, 1, 0));
    s.idle(80);
    s
}

/// `levitite/levitite` (49 x 6 x 9): a small ship (x 1 to 7, layers 2 to 5) over the west plate, four levitite blocks
/// at its corners and blend in barrier tanks, a propeller on its west end (a Propeller Bearing facing west with four
/// sails round a casing) and an Andesite Propeller on top. The rest is a field to the east and a second plate.
fn levitite() -> Story {
    let mut s = Story::new("aeronautics", "levitite", "levitite/levitite", [49, 6, 9])
        .items(&["aeronautics:levitite"])
        .tags(&["simulated:physics_behavior"])
        .plate(0, 0, 9)
        .adapted("the ship moves a few blocks over its plate instead of along the field, and bobs rather than floats");
    let blades = vec![[1, 2, 4], [1, 3, 3], [1, 3, 4], [1, 3, 5], [1, 4, 4]];
    let hull: Vec<_> = Story::cuboid([1, 2, 0], [7, 5, 8]).into_iter().filter(|p| !blades.contains(p)).collect();
    let levitite = [[2, 3, 2], [6, 3, 2], [2, 3, 6], [6, 3, 6]];
    s.show(Story::cuboid([0, 0, 0], [8, 0, 8]), Face::Up);
    s.idle(10);
    let ship = s.show_independent(hull, Face::Down);
    let props = s.show_independent(blades, Face::Down);
    s.pivot(props, [1.5, 3.5, 4.5]);
    s.idle(20);
    for pos in levitite {
        s.outline_blocks(&[pos], Color::Green, 70);
    }
    s.text_at(70, centre(2, 3, 2));
    s.idle(80);
    s.marker();
    for _ in 0..2 {
        for section in [ship, props] {
            s.move_section(section, [0.0, 0.125, 0.0], 20);
        }
        s.idle(20);
        for section in [ship, props] {
            s.move_section(section, [0.0, -0.125, 0.0], 20);
        }
        s.idle(20);
    }
    s.text_at(60, centre(4, 4, 4));
    s.idle(70);
    s.marker();
    s.text_at(70, centre(4, 4, 4));
    s.idle(80);
    // The Andesite Propeller on top lifts it.
    s.outline_blocks(&[[4, 5, 4]], Color::White, 60);
    s.text_at(60, centre(4, 5, 4));
    s.particles(Particle::Smoke, [4.5, 6.2, 4.5], [0.0, -0.1, 0.0], false, 2.0, 50);
    s.idle(10);
    for section in [ship, props] {
        s.move_section(section, [0.0, 1.0, 0.0], 40);
    }
    s.idle(60);
    s.marker();
    // The west propeller pushes it east: slowly at first, held back by the levitite...
    s.rotate_section(props, [720.0, 0.0, 0.0], 160);
    s.text_at(70, centre(4, 4, 4));
    for section in [ship, props] {
        s.move_section(section, [0.5, 0.0, 0.0], 70);
    }
    s.idle(80);
    // ...then faster once it gets going.
    s.text(60);
    for section in [ship, props] {
        s.move_section(section, [2.5, 0.0, 0.0], 50);
    }
    s.idle(70);
    s
}
