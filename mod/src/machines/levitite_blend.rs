//! Levitite Blend crystallising into Levitite (`rules/levitite_blend.rs` has the behaviour and its evidence).
//!
//! The `block_changed` hook (in `lib.rs`) notes every blend block and every heat source that appears, cheaply; the
//! level tick then looks round each for the other, starts a reaction where they meet, and moves every reaction a
//! step along every [`rules::STEP_TICKS`] ticks. A flint and steel, a fire charge or a torch used by the blend
//! places fire or a torch next to it, which starts it the same way.

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use create_kinetics::rules::levitite_blend as rules;
use create_kinetics::rules::levitite_blend::{Crystal, Pos, Reach};

use crate::compat::{Hooks, Host, LevelTickPostEvent};
use crate::util;

struct Blend;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Blend)
}

/// Positions to look round, by dimension: a blend block or a catalyst that appeared.
static NOTED: LazyLock<Mutex<Vec<(String, Pos)>>> = LazyLock::new(Mutex::default);
static REACTIONS: LazyLock<Mutex<Vec<Reaction>>> = LazyLock::new(Mutex::default);
/// The most positions kept for a look (a huge fill of blend is looked at in part).
const NOTED_CAP: usize = 4096;

struct Reaction {
    dimension: String,
    crystal: Crystal,
    seen: HashSet<Pos>,
    frontier: Vec<Pos>,
    next_at: i64,
}

fn lock<T>(m: &'static LazyLock<Mutex<T>>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The `block_changed` hook's part: a block named `name` was set at `pos`. Cheap for every other block.
pub fn changed(dimension: &str, pos: Pos, name: &str) {
    if name != rules::BLEND && !rules::may_catalyse(name) {
        return;
    }
    let mut noted = lock(&NOTED);
    if noted.len() < NOTED_CAP {
        noted.push((dimension.to_owned(), pos));
    }
}

fn is_blend(host: &dyn Host, at: Pos) -> bool {
    host.block(at) == rules::BLEND
}

fn catalyst_at(host: &dyn Host, at: Pos) -> Option<(Crystal, Reach)> {
    let name = host.block(at);
    let lit = host.block_property(at, "lit").is_none_or(|v| v == "true");
    rules::catalyst(&name, lit)
}

/// Where a noted position starts a reaction, and of what: blend with a catalyst in reach, or a catalyst with blend in
/// its reach.
fn starts(host: &dyn Host, at: Pos) -> Vec<(Pos, Crystal)> {
    let mut out = Vec::new();
    if is_blend(host, at) {
        // Anything within the farthest reach that reaches back.
        for (dx, dy, dz) in cube(rules::NEARBY) {
            let c = [at[0] + dx, at[1] + dy, at[2] + dz];
            if let Some((crystal, reach)) = catalyst_at(host, c)
                && rules::reached(c, reach).contains(&at)
            {
                out.push((at, crystal));
                break;
            }
        }
    } else if let Some((crystal, reach)) = catalyst_at(host, at) {
        for p in rules::reached(at, reach) {
            if is_blend(host, p) {
                out.push((p, crystal));
            }
        }
    }
    out
}

fn cube(r: i32) -> impl Iterator<Item = (i32, i32, i32)> {
    (-r..=r).flat_map(move |x| (-r..=r).flat_map(move |y| (-r..=r).map(move |z| (x, y, z))))
}

fn set(host: &mut dyn Host, dimension: &str, at: Pos, block: &str) {
    if let Some(state) = host.default_state(block) {
        host.set_block(dimension, at, state, 3);
    }
}

/// One step of a reaction: its frontier turns (sources to crystal, flowing blend to air), moulds next to the new
/// crystal break, and the blend next to it is the next frontier.
fn step(host: &mut dyn Host, r: &mut Reaction) {
    let frontier = std::mem::take(&mut r.frontier);
    let break_moulds = create_kinetics::rules::airship_config::current().break_moulds;
    let mut turned = Vec::new();
    for &p in &frontier {
        if !is_blend(&*host, p) {
            continue;
        }
        let source = host.block_property(p, "level").is_none_or(|v| v == "0");
        match rules::turns_into(source, r.crystal) {
            Some(block) => set(host, &r.dimension, p, block),
            None => set(host, &r.dimension, p, "minecraft:air"),
        }
        turned.push(p);
        for q in rules::faces(p) {
            // `config`: `blocks.break_blocks_on_levitite_crystallize`.
            if break_moulds && rules::breakable(&host.block(q)) {
                set(host, &r.dimension, q, "minecraft:air");
            }
        }
    }
    if let Some(&first) = turned.first() {
        let at = [f64::from(first[0]) + 0.5, f64::from(first[1]) + 0.5, f64::from(first[2]) + 0.5];
        // Its own sound is the mod's art: an amethyst chime in its place (`assumed`).
        host.play_sound("minecraft:block.amethyst_block.resonate", at, 4, 1.0, 1.0);
    }
    // The blend next to what turned: read after the change, so flowing blend that drained away is not counted.
    let read = &*host;
    r.frontier = rules::spread(&turned, &mut r.seen, |q| is_blend(read, q));
}

impl Hooks for Blend {
    fn level_tick_post(&self, host: &mut dyn Host, event: &mut LevelTickPostEvent<'_>) {
        if host.window() {
            return;
        }
        let dimension = event.dimension;
        let now = util::game_time(&*host);
        let noted: Vec<Pos> = {
            let mut noted = lock(&NOTED);
            if noted.is_empty() && lock(&REACTIONS).is_empty() {
                return;
            }
            let (mine, rest): (Vec<_>, Vec<_>) = noted.drain(..).partition(|(d, _)| d == dimension);
            *noted = rest;
            mine.into_iter().map(|(_, p)| p).collect()
        };
        let mut reactions = std::mem::take(&mut *lock(&REACTIONS));
        for at in noted {
            for (cell, crystal) in starts(&*host, at) {
                if reactions.iter().any(|r| r.dimension == dimension && r.seen.contains(&cell)) {
                    continue;
                }
                reactions.push(Reaction {
                    dimension: dimension.to_owned(),
                    crystal,
                    seen: HashSet::from([cell]),
                    frontier: vec![cell],
                    next_at: now + rules::STEP_TICKS,
                });
            }
        }
        for r in reactions.iter_mut().filter(|r| r.dimension == dimension && r.next_at <= now) {
            step(host, r);
            r.next_at = now + rules::STEP_TICKS;
        }
        reactions.retain(|r| !r.frontier.is_empty());
        // Reactions started meanwhile (none: the lock is ours alone here) are kept with these.
        lock(&REACTIONS).extend(reactions);
    }
}
