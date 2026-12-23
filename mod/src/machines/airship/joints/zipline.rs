//! Sliding along a rope with a Wrench (the rules, the evidence and what is `assumed` are
//! `create_kinetics::rules::zipline`).
//!
//! A right click with the Wrench, not sneaking, at a rope nearer than any block behind it takes the rope. From then on
//! the server gives the player, each tick, the velocity that keeps them hanging under their place on the rope (as a
//! Handle holds its player) and forgets their fall. The rope's place is read again every tick, so it can be reeled, or
//! tied to a ship that flies.
//!
//! Known limits: a rope in front of a flying ship's block can't be taken (the click is the ship's). As with the
//! Handles, a server that doesn't allow flight may take a player hanging still for a flying one.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use create_kinetics::Pos;
use create_kinetics::rules::airship_draw::rope_points;
use create_kinetics::rules::nixie_tube::look_vector;
use create_kinetics::rules::zipline::{self as rules, Slide};
use glam::DVec3;

use crate::compat::{Flow, Host, NativeServerPlayer};
use crate::util;

use super::super::lock;
use super::ropes::{self, Span};
use super::springs::say;

struct Rider {
    dimension: String,
    rope: u64,
    slide: Slide,
}

static RIDERS: LazyLock<Mutex<HashMap<u128, Rider>>> = LazyLock::new(Mutex::default);
/// How many are sliding, for the idle tick's first check.
static RIDING: AtomicUsize = AtomicUsize::new(0);

fn points(span: &Span) -> Vec<rules::V3> {
    rope_points(span.ends[0].0.to_array(), span.ends[1].0.to_array(), span.length)
}

/// A right click with `item` in hand, on the block at `clicked` or in the air. Taken when it is a Wrench at a rope.
pub(super) fn click(host: &mut dyn Host, item: &str, clicked: Option<Pos>) -> Flow {
    if item != util::WRENCH || host.window() {
        return Flow::Continue;
    }
    let Some(player) = host.acting_player() else { return Flow::Continue };
    if player.sneaking || player.game_mode == util::SPECTATOR {
        return Flow::Continue;
    }
    let dimension = host.dimension().to_owned();
    let now = util::game_time(&*host);
    let eye = [player.position[0], player.position[1] + f64::from(player.eye_height), player.position[2]];
    let look = look_vector(player.yaw, player.pitch);
    let found = ropes::spans(&dimension, now, None)
        .into_iter()
        .filter_map(|span| {
            let (s, far) = rules::looked_at(&points(&span), eye, look)?;
            Some((span, s, far))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2));
    let Some((span, s, far)) = found else { return Flow::Continue };
    let seen = host.pick_block(eye, look, rules::REACH + 1.0, false).map(|hit| rules::distance(eye, [hit.x, hit.y, hit.z]));
    let block = clicked.map(|pos| rules::distance(eye, util::centre(pos))).into_iter().chain(seen).fold(f64::INFINITY, f64::min);
    if far + rules::BLOCK_MARGIN > block {
        return Flow::Continue;
    }
    // Held down, or heard for the other hand too: the slide goes on.
    if lock(&RIDERS).contains_key(&player.uuid) {
        return Flow::Cancel;
    }
    let steepest = create_kinetics::rules::airship_config::current().max_zipline_angle;
    if !rules::slidable(span.ends[0].0.to_array(), span.ends[1].0.to_array(), steepest) {
        say(host, player.uuid, "simulated.rope.too_steep", "This rope is too steep to slide down", vec![]);
        return Flow::Cancel;
    }
    let mut riders = lock(&RIDERS);
    riders.insert(player.uuid, Rider { dimension, rope: span.id, slide: Slide { s, speed: 0.0 } });
    RIDING.store(riders.len(), Ordering::Relaxed);
    Flow::Cancel
}

/// How the rope moves where the player hangs, blocks a tick.
fn carried(span: &Span, points: &[rules::V3], s: f64) -> rules::V3 {
    let share = (s / rules::length(points).max(1e-9)).clamp(0.0, 1.0);
    let velocity: DVec3 = span.ends[0].1.lerp(span.ends[1].1, share);
    (velocity * create_kinetics::rules::airship::TICK).to_array()
}

/// This tick's velocity for `player`, or `None` when they let go.
fn ride(host: &dyn Host, player: &NativeServerPlayer, rider: &mut Rider) -> Option<rules::V3> {
    if player.sneaking
        || player.game_mode == util::SPECTATOR
        || player.dimension != rider.dimension
        || host.held_stack(player.uuid).is_none_or(|stack| &*stack.item != util::WRENCH)
    {
        return None;
    }
    let span = ropes::spans(&rider.dimension, util::game_time(host), Some(rider.rope)).pop()?;
    let points = points(&span);
    let carried = carried(&span, &points, rider.slide.s);
    rider.slide.tick(&points, player.position, carried)
}

pub(super) fn player_tick(host: &mut dyn Host) {
    if RIDING.load(Ordering::Relaxed) == 0 || host.window() {
        return;
    }
    let Some(player) = host.acting_player() else { return };
    // Out of the table while the host is asked.
    let Some(mut rider) = lock(&RIDERS).remove(&player.uuid) else { return };
    let velocity = ride(&*host, &player, &mut rider);
    {
        let mut riders = lock(&RIDERS);
        if velocity.is_some() {
            riders.insert(player.uuid, rider);
        }
        RIDING.store(riders.len(), Ordering::Relaxed);
    }
    let server = host.new_server();
    if let Some(p) = server.player(player.uuid) {
        if let Some(velocity) = velocity {
            p.set_velocity(server, velocity);
        }
        p.entity().reset_fall_distance(server);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rope_tied_to_a_ship_carries_its_rider_by_their_place_on_it() {
        let span = Span {
            id: 1,
            ends: [(DVec3::ZERO, DVec3::ZERO), (DVec3::new(10.0, 0.0, 0.0), DVec3::new(0.0, 4.0, 0.0))],
            length: 10.0,
        };
        let points = points(&span);
        let half = carried(&span, &points, 5.0);
        assert!((half[1] - 0.1).abs() < 1e-6 && half[0] == 0.0, "{half:?}");
        assert!((carried(&span, &points, 99.0)[1] - 0.2).abs() < 1e-6);
    }
}
