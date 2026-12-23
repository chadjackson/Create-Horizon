//! How long a big ship takes on the server, without the game: `cargo test --release --lib -- --ignored --nocapture
//! airship_bench` (from the package's check copy, `tools/check_module.sh`). A filled plank hull of about 2 000,
//! 5 000 and 10 000 blocks with a 7 × 7 × 7 envelope balloon over a burner, four propellers, a Propeller Bearing with
//! sails and a few levitite, resting on a stone floor. Each line is the median of several runs, in milliseconds:
//! building its body (`body_desc` and `spawn_body`, what assembly and `rebuild_body` do), one tick's forces
//! (`apply_forces` and `water::apply`), one physics step, the terrain read round it (`solid_cells`, a fresh read and
//! a box moved by one block), and the client's per-frame structure check (`engine::parsed`'s NBT compare).

use std::time::Instant;

use super::*;
use crate::machines::contraption::MovedBlock;

/// The world as the ship sees it: stone up to `FLOOR`, air above.
struct Terrain;

const FLOOR: i32 = 63;

impl Host for Terrain {
    fn dimension(&self) -> &'static str {
        "minecraft:overworld"
    }
    fn block(&self, pos: Pos) -> String {
        if pos[1] <= FLOOR { "minecraft:stone".to_owned() } else { "minecraft:air".to_owned() }
    }
    fn block_property(&self, _: Pos, _: &str) -> Option<String> {
        None
    }
}

/// A hull `w` × `h` × `w` of planks, a balloon on it, propellers, a bearing with sails and levitite.
pub(super) fn big_ship(w: i32, h: i32) -> Moving {
    let mut blocks = Vec::new();
    let mut put = |local: Pos, state: State| blocks.push(MovedBlock { local, state, data: None });
    for x in 0..w {
        for y in 0..h {
            for z in 0..w {
                put([x, y, z], State::new("minecraft:oak_planks"));
            }
        }
    }
    // The balloon: a hollow 7-cube of envelopes on the hull's top, its floor's middle a burner.
    let (bx, bz) = (w / 2 - 3, w / 2 - 3);
    for x in 0..7 {
        for y in 0..7 {
            for z in 0..7 {
                let edge = |v: i32| v == 0 || v == 6;
                if !(edge(x) || edge(y) || edge(z)) {
                    continue;
                }
                let at = [bx + x, h + y, bz + z];
                if (x, y, z) == (3, 0, 3) {
                    put(at, State::new(rules::BURNER).with("powered", "true"));
                } else {
                    put(at, State::new("aeronautics:white_envelope"));
                }
            }
        }
    }
    // Four propellers on the hull's sides, pointing out.
    for (at, facing) in [([-1, 1, w / 2], "west"), ([w, 1, w / 2], "east"), ([w / 2, 1, -1], "north"), ([w / 2, 1, w], "south")] {
        put(at, State::new("aeronautics:wooden_propeller").with("facing", facing));
    }
    // A Propeller Bearing on the top corner, pointing up, with a cross of sails above it.
    put([0, h, 0], State::new(rules::PROPELLER_BEARING).with("facing", "up"));
    for s in [[0, h + 1, 0], [1, h + 1, 0], [0, h + 1, 1]] {
        put(s, State::new("create:white_sail"));
    }
    // Levitite in a row along the hull's top edge.
    for x in 2..6 {
        put([x, h, w - 1], State::new(create_kinetics::rules::levitite_blend::LEVITITE));
    }
    Moving { anchor: [0, 0, 0], blocks, glue: Vec::new(), sails: 0, disabled: None }
}

/// A ship made from `moving` over the floor (`split_off` builds every part assembly builds), burners on, the
/// propellers turning.
pub(super) fn ship_over_floor(world: &mut SableWorld, moving: Moving) -> Ship {
    let at = DVec3::new(0.0, f64::from(FLOOR + 1), 0.0);
    let mut ship = split_off(world, "minecraft:overworld", moving, (at, DQuat::IDENTITY), DVec3::ZERO, DVec3::ZERO).unwrap();
    for b in &mut ship.burners {
        b.on = true;
    }
    for p in &mut ship.propellers {
        p.rpm = 64.0;
        p.on = true;
    }
    ship
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn time<T>(runs: usize, mut f: impl FnMut() -> T) -> f64 {
    let mut out = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = Instant::now();
        std::hint::black_box(f());
        out.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    median(out)
}

#[test]
#[ignore = "a benchmark: run with --release --ignored --nocapture"]
fn airship_bench() {
    let host = Terrain;
    println!("blocks | colliders | body ms | forces ms | step ms (a collider a block) | terrain ms (fresh / moved) | frame check ms | drawn");
    for (w, h) in [(13, 12), (17, 17), (22, 21)] {
        let moving = big_ship(w, h);
        let n = moving.blocks.len();
        let at = DVec3::new(0.0, f64::from(FLOOR + 1), 0.0);
        // Building its body.
        let mut world = new_world();
        let body_ms = time(5, || {
            let body = world.spawn_body(body_desc(&moving, at, DQuat::IDENTITY)).unwrap();
            world.despawn(body);
        });
        let colliders = body_desc(&moving, at, DQuat::IDENTITY).blocks.len();
        // What a client draws of it a frame (planks and envelopes taken as opaque, as the game says they are).
        let opaque: HashMap<Pos, bool> = moving
            .blocks
            .iter()
            .map(|b| (b.local, b.state.name == "minecraft:oak_planks" || b.state.name == "aeronautics:white_envelope"))
            .collect();
        let drawn = n - create_kinetics::rules::airship_draw::hidden_cells(&opaque, &HashSet::new()).len();
        // The ship on its floor, settled.
        let mut world = new_world();
        let mut ship = ship_over_floor(&mut world, moving.clone());
        let (position, rotation) = world.body_world_transform(ship.body).unwrap();
        let b = world_box(ship.min, ship.max, position, rotation, TERRAIN_MARGIN);
        read_terrain(&mut world, &host, b, None);
        for _ in 0..40 {
            let (p, q) = world.body_world_transform(ship.body).unwrap();
            apply_forces(&mut world, &mut ship, p, q);
            world.advance(rules::TICK);
        }
        let forces_ms = time(21, || {
            let (p, q) = world.body_world_transform(ship.body).unwrap();
            apply_forces(&mut world, &mut ship, p, q);
            water::apply(&host, &mut world, &ship, p, q, 0)
        });
        let step_ms = time(21, || {
            let (p, q) = world.body_world_transform(ship.body).unwrap();
            apply_forces(&mut world, &mut ship, p, q);
            world.advance(rules::TICK)
        });
        // The same with a collider a block, as before they were merged.
        let mut single = new_world();
        let mut old = ship_over_floor(&mut single, moving.clone());
        single.despawn(old.body);
        old.body = single.spawn_body(body_desc_merged(&moving, at, DQuat::IDENTITY, false)).unwrap();
        read_terrain(&mut single, &host, b, None);
        for _ in 0..40 {
            let (p, q) = single.body_world_transform(old.body).unwrap();
            apply_forces(&mut single, &mut old, p, q);
            single.advance(rules::TICK);
        }
        let single_ms = time(21, || {
            let (p, q) = single.body_world_transform(old.body).unwrap();
            apply_forces(&mut single, &mut old, p, q);
            single.advance(rules::TICK)
        });
        let single_y = single.body_world_transform(old.body).unwrap().0.y;
        let (position, rotation) = world.body_world_transform(ship.body).unwrap();
        let rest_y = position.y;
        let b = world_box(ship.min, ship.max, position, rotation, TERRAIN_MARGIN);
        let fresh_ms = time(5, || {
            world.clear_terrain();
            read_terrain(&mut world, &host, b, None);
        });
        // The box moved a block along x, as `level_tick` reads it then (from the box before).
        let mut shift = 0;
        let moved_ms = time(5, || {
            let old = [b[0] + shift, b[1], b[2], b[3] + shift, b[4], b[5]];
            shift += 1;
            let moved = [b[0] + shift, b[1], b[2], b[3] + shift, b[4], b[5]];
            read_terrain(&mut world, &host, moved, Some(old));
        });
        // The client's check that the anchor's structure hasn't changed, each frame.
        let nbt = ship.moving.to_nbt(false);
        let copy = nbt.clone();
        let frame_ms = time(21, || nbt == copy);
        println!(
            "{n} | {colliders} | {body_ms:.2} | {forces_ms:.3} | {step_ms:.2} ({single_ms:.2}) | {fresh_ms:.2} / {moved_ms:.2} | {frame_ms:.3} | {drawn}  (rests at y {rest_y:.3}, {single_y:.3} a collider a block)"
        );
    }
}
