//! What a locked pair of Docking Connectors passes, and what a comparator reads of one. No game types: the glue is
//! `machines/airship/joints/docking.rs`, the pulling and locking `airship_joints` and `joints/pulls.rs`.
//!
//! Evidence (no code of Simulated was read): `docs`, its ponder: items, fluids and energy pass through a connected
//! pair (the scene, `ponder_airship/sim_physics.rs`, points at blocks beside and behind the connectors, among a chest,
//! a tank, funnels and pumps), and a comparator reads the docking progress.
//!
//! `assumed`:
//! - What touches a connector on any face but its front reaches the block behind the other connector (behind: on the
//!   side opposite its front), through the face that touches it. Nothing is kept in the connectors themselves, so
//!   nothing is in transit when they part.
//! - Where that block is itself a connector, touched on any face but its front, the way goes on through its own pair;
//!   each connector is passed once, so a ring of them leads nowhere.
//! - The comparator's scale: 0 with no other connector in reach (or retracted), 1 to 14 as the fronts come from the
//!   edge of the reach to the locking distance, 15 only once locked.

use crate::rules::airship_joints::DOCKING_REACH;
use crate::{Dir, Pos};

/// A connector's locked pair, as seen from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    /// The way this connector's front looks.
    pub facing: Dir,
    /// The other connector, and the way its front looks.
    pub partner: Pos,
    pub partner_facing: Dir,
}

/// What stands at a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// Anything but a connector.
    Other,
    /// A connector, with its pair while it is locked.
    Connector(Option<Link>),
}

/// The block that is reached by touching the one at `pos` on its side `face` (`None`: on no particular side), and the
/// side it is reached through: itself, unless it is a connector. `None` for a connector that leads nowhere.
pub fn reach(pos: Pos, face: Option<Dir>, look: &mut dyn FnMut(Pos) -> Cell) -> Option<(Pos, Option<Dir>)> {
    let (mut pos, mut face) = (pos, face);
    let mut passed: Vec<Pos> = Vec::new();
    loop {
        let Cell::Connector(link) = look(pos) else { return Some((pos, face)) };
        let link = link?;
        if face == Some(link.facing) || passed.contains(&pos) {
            return None;
        }
        passed.push(pos);
        let n = link.partner_facing.normal();
        pos = [link.partner[0] - n[0], link.partner[1] - n[1], link.partner[2] - n[2]];
        face = Some(link.partner_facing);
    }
}

/// What a comparator reads of an extended connector whose front is `distance` blocks from the front of the one it is
/// drawn to: 1 at the edge of the reach to 14 where they lock, 0 past the reach. (A locked one reads [`LOCKED`].)
pub fn progress(distance: f64) -> i32 {
    progress_to(distance, super::airship_config::current().docking_connector_distance)
}

/// What a comparator reads of a locked connector.
pub const LOCKED: i32 = 15;

fn progress_to(distance: f64, lock: f64) -> i32 {
    if !(distance <= DOCKING_REACH) {
        return 0;
    }
    let span = DOCKING_REACH - lock;
    let way = if span > 0.0 { ((DOCKING_REACH - distance) / span).clamp(0.0, 1.0) } else { 1.0 };
    1 + (way * f64::from(LOCKED - 2)).floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Connectors by position: the way each looks, and its partner.
    struct World(HashMap<Pos, (Dir, Option<Pos>)>);

    impl World {
        fn reach(&self, pos: Pos, face: Option<Dir>) -> Option<(Pos, Option<Dir>)> {
            reach(pos, face, &mut |at| match self.0.get(&at) {
                None => Cell::Other,
                Some((facing, partner)) => Cell::Connector(partner.map(|partner| Link {
                    facing: *facing,
                    partner,
                    partner_facing: self.0[&partner].0,
                })),
            })
        }
    }

    /// A in the world looking east, B far away in a plot looking south: locked.
    const A: Pos = [0, 64, 0];
    const B: Pos = [1000, 70, 5];

    fn pair() -> World {
        World(HashMap::from([(A, (Dir::East, Some(B))), (B, (Dir::South, Some(A)))]))
    }

    #[test]
    fn a_locked_connector_leads_to_the_block_behind_the_other() {
        let world = pair();
        // Behind B, which looks south, is the block to its north, touched on its south side.
        assert_eq!(world.reach(A, Some(Dir::West)), Some(([1000, 70, 4], Some(Dir::South))));
        assert_eq!(world.reach(A, Some(Dir::Up)), Some(([1000, 70, 4], Some(Dir::South))));
        assert_eq!(world.reach(A, None), Some(([1000, 70, 4], Some(Dir::South))));
        // And back.
        assert_eq!(world.reach(B, Some(Dir::North)), Some(([-1, 64, 0], Some(Dir::East))));
    }

    #[test]
    fn a_connectors_front_and_an_unlocked_one_lead_nowhere_and_another_block_is_itself() {
        let mut world = pair();
        assert_eq!(world.reach(A, Some(Dir::East)), None);
        world.0.insert(A, (Dir::East, None));
        assert_eq!(world.reach(A, Some(Dir::West)), None);
        assert_eq!(world.reach([5, 5, 5], Some(Dir::Up)), Some(([5, 5, 5], Some(Dir::Up))));
    }

    #[test]
    fn a_connector_behind_a_connector_leads_on_and_a_ring_ends() {
        let mut world = pair();
        // Behind B stands C (touched on its south side), locked with D, which looks up: the block under D.
        let (c, d) = ([1000, 70, 4], [2000, 80, 0]);
        world.0.insert(c, (Dir::North, Some(d)));
        world.0.insert(d, (Dir::Up, Some(c)));
        assert_eq!(world.reach(A, Some(Dir::West)), Some(([2000, 79, 0], Some(Dir::Up))));
        // C with its front to B's back takes nothing.
        world.0.insert(c, (Dir::South, Some(d)));
        assert_eq!(world.reach(A, Some(Dir::West)), None);
        // D with A behind it: the ring is walked once.
        world.0.insert(c, (Dir::North, Some([-1, 64, 0])));
        world.0.insert([-1, 64, 0], (Dir::West, Some(c)));
        world.0.insert(A, (Dir::East, Some(B)));
        assert_eq!(world.reach(A, Some(Dir::Up)), None);
    }

    #[test]
    fn the_comparator_rises_as_the_fronts_meet_and_reads_full_only_locked() {
        let lock = 0.5;
        assert_eq!(progress_to(4.1, lock), 0);
        assert_eq!(progress_to(f64::NAN, lock), 0);
        assert_eq!(progress_to(4.0, lock), 1);
        assert_eq!(progress_to(0.5, lock), LOCKED - 1);
        assert_eq!(progress_to(0.0, lock), LOCKED - 1);
        let readings: Vec<i32> = (0..=40).rev().map(|d| progress_to(f64::from(d) / 10.0, lock)).collect();
        assert!(readings.windows(2).all(|w| w[0] <= w[1]), "{readings:?}");
        // A lock distance set past the reach still gives a reading.
        assert_eq!(progress_to(3.0, 5.0), LOCKED - 1);
    }
}
