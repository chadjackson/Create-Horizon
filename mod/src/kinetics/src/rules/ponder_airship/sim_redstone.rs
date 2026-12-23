//! Simulated's redstone scenes: the linked receivers, the Redstone Accumulator and Inductor, the Redstone Magnet and
//! the Throttle Lever.

use super::{Color, Face, Particle, Story, centre, top};

pub fn stories() -> Vec<Story> {
    vec![
        directional_receiver(),
        modulating_receiver(),
        redstone_accumulator(),
        redstone_inductor(),
        redstone_magnet(),
        throttle_lever(),
    ]
}

/// A redstone signal strength as a block state value.
pub(super) const POWER: [&str; 16] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15"];

/// A wire running east to west (its sides north, east, south, west).
pub(super) const EAST_WEST: [&str; 4] = ["none", "side", "none", "side"];
/// A wire running north to south.
pub(super) const NORTH_SOUTH: [&str; 4] = ["side", "none", "side", "none"];

/// A redstone wire's state: its four sides (north, east, south, west) as the structure saved them, and a power.
pub(super) fn wire(s: &mut Story, at: [i32; 3], sides: [&'static str; 4], power: usize) {
    let [north, east, south, west] = sides;
    s.set_block(
        vec![at],
        "minecraft:redstone_wire",
        &[("north", north), ("east", east), ("south", south), ("west", west), ("power", POWER[power.min(15)])],
    );
}

/// `redstone/directional_receiver` (7 x 3 x 7): a Directional Linked Receiver at (4, 1, 3) facing west on a column of
/// casing with a Nixie Tube on top, and four Redstone Links with a lever each: one straight in front (1, 1, 3), two to
/// the side at an angle (3, 1, 1) and (2, 1, 5), and one behind it (6, 1, 0).
fn directional_receiver() -> Story {
    let mut s = Story::new("simulated", "directional_receiver", "redstone/directional_receiver", [7, 3, 7])
        .items(&["simulated:directional_linked_receiver"])
        .adapted("the Nixie Tube doesn't show the strength the receiver gets");
    let receiver = [4, 1, 3];
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([5, 1, 2], [5, 2, 4]), Face::Down);
    s.idle(5);
    s.show(vec![receiver], Face::East);
    s.idle(15);
    s.text_at(70, centre(4, 1, 3));
    s.idle(80);
    s.marker();
    // Straight in front: full strength.
    s.show(Story::cuboid([0, 1, 3], [1, 1, 3]), Face::Down);
    s.idle(15);
    s.toggle(Story::cuboid([0, 1, 3], [1, 1, 3]));
    s.toggle(vec![receiver]);
    s.line(centre(4, 1, 3), centre(1, 1, 3), Color::Green, 60);
    s.text_at(70, centre(1, 1, 3));
    s.idle(80);
    s.toggle(Story::cuboid([0, 1, 3], [1, 1, 3]));
    s.toggle(vec![receiver]);
    s.marker();
    // At an angle: weaker.
    s.show(Story::cuboid([2, 1, 1], [3, 1, 1]), Face::Down);
    s.show(Story::cuboid([1, 1, 5], [2, 1, 5]), Face::Down);
    s.idle(15);
    s.toggle(Story::cuboid([2, 1, 1], [3, 1, 1]));
    s.toggle(vec![receiver]);
    s.line(centre(4, 1, 3), centre(3, 1, 1), Color::Output, 40);
    s.text_at(70, centre(3, 1, 1));
    s.idle(40);
    s.toggle(Story::cuboid([2, 1, 1], [3, 1, 1]));
    s.toggle(Story::cuboid([1, 1, 5], [2, 1, 5]));
    s.line(centre(4, 1, 3), centre(2, 1, 5), Color::Output, 40);
    s.idle(40);
    s.toggle(Story::cuboid([1, 1, 5], [2, 1, 5]));
    s.toggle(vec![receiver]);
    s.marker();
    // Behind: nothing.
    s.show(Story::cuboid([4, 1, 0], [6, 1, 0]), Face::Down);
    s.idle(15);
    s.toggle(vec![[4, 1, 0], [6, 1, 0]]);
    wire(&mut s, [5, 1, 0], EAST_WEST, 15);
    s.line(centre(4, 1, 3), centre(6, 1, 0), Color::Red, 60);
    s.text_at(70, centre(6, 1, 0));
    s.idle(80);
    s.toggle(vec![[4, 1, 0], [6, 1, 0]]);
    wire(&mut s, [5, 1, 0], EAST_WEST, 0);
    s.marker();
    // The frequency slots, on its front as on a Redstone Link.
    s.outline([3.95, 1.25, 3.2], [4.05, 1.75, 3.8], Color::White, 70);
    s.text_at(70, [4.0, 1.5, 3.5]);
    s.idle(80);
    s
}

/// `redstone/modulating_receiver` (7 x 3 x 7): a Modulating Linked Receiver at (1, 1, 3) facing up with a Nixie Tube
/// by its wire, and four Redstone Links at different distances, each with its lever: (1, 1, 1) close by, (5, 1, 4),
/// and (3, 1, 5) and (6, 1, 5) on a wall of casing with levers on its top.
fn modulating_receiver() -> Story {
    let mut s = Story::new("simulated", "modulating_receiver", "redstone/modulating_receiver", [7, 3, 7])
        .items(&["simulated:modulating_linked_receiver"])
        .adapted("the two ranges are drawn as boxes round the receiver, about 2.5 and 4 blocks out");
    let receiver = [1, 1, 3];
    let out = ["none", "side", "side", "none"];
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([0, 1, 3], [1, 1, 4]), Face::Down);
    s.idle(10);
    s.show(Story::cuboid([1, 1, 1], [3, 1, 1]), Face::Down);
    s.show(Story::cuboid([4, 1, 3], [5, 1, 4]), Face::Down);
    s.show(Story::cuboid([3, 1, 5], [6, 2, 6]), Face::Down);
    s.idle(15);
    s.text_at(70, centre(1, 1, 3));
    s.idle(80);
    s.marker();
    s.control(top(1, 1, 3), 40);
    s.text_at(60, top(1, 1, 3));
    s.idle(70);
    // The minimum range...
    s.outline([-1.0, 1.0, 1.0], [4.0, 1.1, 6.0], Color::Green, 70);
    s.text_at(60, [3.5, 1.1, 3.5]);
    s.idle(70);
    // ...and the maximum.
    s.outline([-2.0, 1.0, -0.5], [5.5, 1.1, 7.5], Color::Red, 70);
    s.text_at(60, [5.5, 1.1, 7.5]);
    s.idle(80);
    s.marker();
    // Close by: full strength.
    s.toggle(vec![[3, 1, 1], [1, 1, 1], receiver]);
    wire(&mut s, [2, 1, 1], EAST_WEST, 15);
    wire(&mut s, [0, 1, 3], out, 15);
    s.line(centre(1, 1, 3), centre(1, 1, 1), Color::Green, 60);
    s.text_at(70, centre(1, 1, 1));
    s.idle(80);
    s.toggle(vec![[3, 1, 1], [1, 1, 1], receiver]);
    wire(&mut s, [2, 1, 1], EAST_WEST, 0);
    wire(&mut s, [0, 1, 3], out, 0);
    s.marker();
    // Beyond the maximum: nothing.
    s.toggle(vec![[6, 2, 6], [6, 1, 5]]);
    s.line(centre(1, 1, 3), centre(6, 1, 5), Color::Red, 60);
    s.text_at(70, centre(6, 1, 5));
    s.idle(80);
    s.toggle(vec![[6, 2, 6], [6, 1, 5]]);
    s.marker();
    // In between: a part of it.
    s.toggle(vec![[4, 1, 3], [5, 1, 4], receiver]);
    wire(&mut s, [5, 1, 3], ["none", "none", "side", "side"], 15);
    wire(&mut s, [0, 1, 3], out, 8);
    s.line(centre(1, 1, 3), centre(5, 1, 4), Color::Output, 60);
    s.text_at(70, centre(5, 1, 4));
    s.idle(80);
    s.toggle(vec![[4, 1, 3], [5, 1, 4], receiver]);
    wire(&mut s, [5, 1, 3], ["none", "none", "side", "side"], 0);
    wire(&mut s, [0, 1, 3], out, 0);
    s.marker();
    // The frequency slots, on its top.
    s.outline([1.2, 2.0, 3.2], [1.8, 2.05, 3.8], Color::White, 70);
    s.text_at(70, top(1, 1, 3));
    s.idle(80);
    s
}

/// `redstone/redstone_accumulator` (5 x 2 x 5): a Redstone Accumulator at (2, 1, 2) facing north, a lever behind it
/// (north, by a wire), another at its west side (by a wire), and its output wired south to a Nixie Tube.
fn redstone_accumulator() -> Story {
    let mut s = Story::new("simulated", "redstone_accumulator", "redstone/redstone_accumulator", [5, 2, 5])
        .items(&["simulated:redstone_accumulator"])
        .adapted("its output climbs and falls in a few steps; the Nixie Tube doesn't show the number");
    let accumulator = |s: &mut Story, back: &'static str, side: &'static str, powering: &'static str| {
        s.set_block(
            Story::at(2, 1, 2),
            "simulated:redstone_accumulator",
            &[("facing", "north"), ("powered", back), ("side_powered", side), ("powering", powering)],
        );
    };
    s.base_plate();
    s.idle(10);
    s.show(Story::at(2, 1, 2), Face::Down);
    s.idle(5);
    s.show(Story::cuboid([2, 1, 3], [2, 1, 4]), Face::Down);
    s.idle(15);
    s.text_at(70, centre(2, 1, 2));
    s.idle(80);
    s.marker();
    // Behind: the output climbs while the signal lasts.
    s.show(Story::cuboid([2, 1, 0], [2, 1, 1]), Face::Down);
    s.idle(15);
    s.toggle(Story::at(2, 1, 0));
    wire(&mut s, [2, 1, 1], NORTH_SOUTH, 15);
    accumulator(&mut s, "true", "false", "true");
    s.text_at(70, centre(2, 1, 0));
    for power in [3, 6, 9, 12] {
        wire(&mut s, [2, 1, 3], NORTH_SOUTH, power);
        s.idle(20);
    }
    s.toggle(Story::at(2, 1, 0));
    wire(&mut s, [2, 1, 1], NORTH_SOUTH, 0);
    accumulator(&mut s, "false", "false", "true");
    s.idle(20);
    s.marker();
    // From the side: it falls.
    s.show(Story::cuboid([0, 1, 2], [1, 1, 2]), Face::Down);
    s.idle(15);
    s.toggle(Story::at(0, 1, 2));
    wire(&mut s, [1, 1, 2], EAST_WEST, 15);
    accumulator(&mut s, "false", "true", "true");
    s.text_at(70, centre(0, 1, 2));
    for power in [9, 6, 3] {
        wire(&mut s, [2, 1, 3], NORTH_SOUTH, power);
        s.idle(20);
    }
    s.toggle(Story::at(0, 1, 2));
    wire(&mut s, [1, 1, 2], EAST_WEST, 0);
    accumulator(&mut s, "false", "false", "true");
    s.idle(30);
    s.marker();
    s.outline([2.25, 1.125, 2.25], [2.75, 1.25, 2.75], Color::White, 70);
    s.text_at(70, [2.5, 1.2, 2.5]);
    s.idle(80);
    s.text_at(70, [2.5, 1.2, 2.5]);
    s.idle(80);
    s
}

/// `redstone/redstone_inductor` (5 x 2 x 5): an Analog Lever at (2, 1, 0) wired into a Redstone Inductor at
/// (2, 1, 2) facing north, a Nixie Tube on the input wire and one at the output (2, 1, 4).
fn redstone_inductor() -> Story {
    let mut s = Story::new("simulated", "redstone_inductor", "redstone/redstone_inductor", [5, 2, 5])
        .items(&["simulated:redstone_inductor"])
        .adapted("the output follows the input in a few steps; the Nixie Tubes don't show the numbers");
    let input = ["side", "side", "side", "none"];
    let inductor = |s: &mut Story, powered: &'static str| {
        s.set_block(
            Story::at(2, 1, 2),
            "simulated:redstone_inductor",
            &[("facing", "north"), ("powered", powered), ("inverted", "false")],
        );
    };
    s.base_plate();
    s.idle(10);
    s.show(Story::at(2, 1, 2), Face::Down);
    s.idle(5);
    s.show(Story::cuboid([2, 1, 0], [3, 1, 1]), Face::Down);
    s.show(Story::cuboid([2, 1, 3], [2, 1, 4]), Face::Down);
    s.idle(15);
    // The lever goes to 12: the output creeps up to it.
    s.control(top(2, 1, 0), 30);
    wire(&mut s, [2, 1, 1], input, 12);
    inductor(&mut s, "true");
    s.text_at(80, centre(2, 1, 2));
    for power in [3, 6, 9, 12] {
        wire(&mut s, [2, 1, 3], NORTH_SOUTH, power);
        s.idle(20);
    }
    s.idle(10);
    // Back to 0: it creeps down again.
    wire(&mut s, [2, 1, 1], input, 0);
    inductor(&mut s, "false");
    for power in [8, 4, 0] {
        wire(&mut s, [2, 1, 3], NORTH_SOUTH, power);
        s.idle(20);
    }
    s.marker();
    s.outline([2.25, 1.125, 2.25], [2.75, 1.25, 2.75], Color::White, 70);
    s.text_at(70, [2.5, 1.2, 2.5]);
    s.idle(80);
    s.text_at(70, [2.5, 1.2, 2.5]);
    s.idle(80);
    s
}

/// `redstone/redstone_magnet` (9 x 4 x 9): a little cart (x 1 to 4, grindstone wheels, a seat, a lever and a Physics
/// Assembler) with a Redstone Magnet at its east end (4, 3, 4) facing east, and a post of casing on stairs at x 7 with
/// a second magnet on top (7, 3, 4), also facing east, and a lever on its side.
fn redstone_magnet() -> Story {
    let mut s = Story::new("simulated", "redstone_magnet", "redstone/redstone_magnet", [9, 4, 9])
        .items(&["simulated:redstone_magnet"])
        .tags(&["simulated:physics_behavior", "simulated:navigation_items"])
        .adapted("the cart slides and turns as a set motion, not by the magnets' forces");
    let magnet = |s: &mut Story, facing: &'static str| {
        s.set_block(Story::at(7, 3, 4), "simulated:redstone_magnet", &[("facing", facing), ("powered", "true")]);
    };
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([7, 1, 3], [8, 3, 5]), Face::Down);
    s.idle(10);
    let cart = s.show_independent(Story::cuboid([1, 1, 3], [4, 3, 5]), Face::Down);
    s.pivot(cart, [2.5, 2.0, 4.5]);
    s.idle(20);
    s.text_at(70, centre(4, 3, 4));
    s.idle(80);
    s.marker();
    // Both on: the cart's front meets the post's back, opposite poles.
    s.toggle(vec![[3, 3, 4], [4, 3, 4], [7, 2, 3]]);
    magnet(&mut s, "east");
    s.particles(Particle::Redstone, centre(4, 3, 4), [0.0; 3], true, 1.0, 20);
    s.text_at(60, centre(6, 3, 4));
    s.idle(20);
    s.move_section(cart, [2.0, 0.0, 0.0], 30);
    s.idle(50);
    s.marker();
    // The post's magnet turned round: like poles, pushed away.
    magnet(&mut s, "west");
    s.text_at(60, centre(7, 3, 4));
    s.idle(10);
    s.move_section(cart, [-3.0, 0.0, 0.0], 25);
    s.idle(60);
    s.marker();
    // Turned back, and the cart askew: it lines up as it comes.
    magnet(&mut s, "east");
    s.rotate_section(cart, [0.0, 25.0, 0.0], 15);
    s.idle(20);
    s.text_at(70, centre(4, 3, 4));
    s.move_section(cart, [3.0, 0.0, 0.0], 40);
    s.rotate_section(cart, [0.0, -25.0, 0.0], 40);
    s.idle(80);
    s
}

/// `redstone/throttle_lever` (5 x 3 x 5): a Throttle Lever on a block of brass casing in the middle, and a wire from
/// the casing round the edge of the plate to a Redstone Lamp in the north-west corner, fifteen blocks of it.
fn throttle_lever() -> Story {
    let mut s =
        Story::new("simulated", "throttle_lever", "redstone/throttle_lever", [5, 3, 5]).items(&["simulated:throttle_lever"]);
    // The wire from the casing to the lamp, with the sides each piece was saved with.
    let path: [([i32; 3], [&'static str; 4]); 15] = [
        ([2, 1, 1], NORTH_SOUTH),
        ([2, 1, 0], ["none", "side", "side", "none"]),
        ([3, 1, 0], EAST_WEST),
        ([4, 1, 0], ["none", "none", "side", "side"]),
        ([4, 1, 1], NORTH_SOUTH),
        ([4, 1, 2], NORTH_SOUTH),
        ([4, 1, 3], NORTH_SOUTH),
        ([4, 1, 4], ["side", "none", "none", "side"]),
        ([3, 1, 4], EAST_WEST),
        ([2, 1, 4], EAST_WEST),
        ([1, 1, 4], EAST_WEST),
        ([0, 1, 4], ["side", "side", "none", "none"]),
        ([0, 1, 3], NORTH_SOUTH),
        ([0, 1, 2], NORTH_SOUTH),
        ([0, 1, 1], NORTH_SOUTH),
    ];
    // The lever at `level`: each piece of wire a step weaker; the lamp lights only if some reaches the end.
    let set = |s: &mut Story, level: usize| {
        for (i, (at, sides)) in path.iter().enumerate() {
            wire(s, *at, *sides, level.saturating_sub(i));
        }
        let lit = if level >= path.len() { "true" } else { "false" };
        s.set_block(Story::at(0, 1, 0), "minecraft:redstone_lamp", &[("lit", lit)]);
    };
    s.base_plate();
    s.idle(10);
    s.show(Story::cuboid([0, 1, 0], [4, 1, 4]), Face::Down);
    s.idle(10);
    s.show(Story::at(2, 2, 2), Face::Down);
    s.idle(15);
    s.text_at(70, centre(2, 2, 2));
    s.idle(80);
    s.marker();
    s.control(top(2, 2, 2), 60);
    s.text_at(80, centre(2, 2, 2));
    for level in [4, 8, 12, 15] {
        set(&mut s, level);
        s.idle(20);
    }
    s.idle(10);
    set(&mut s, 7);
    s.idle(20);
    s.marker();
    // Inverted with a wrench: 7 becomes 8, then a lever at 0 gives 15.
    s.control(top(2, 2, 2), 40);
    s.text_at(70, centre(2, 2, 2));
    set(&mut s, 8);
    s.idle(40);
    set(&mut s, 15);
    s.idle(40);
    s
}
