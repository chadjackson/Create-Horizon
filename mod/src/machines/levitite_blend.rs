//! Levitite Blend crystallising into Levitite (`rules/levitite_blend.rs` has the behaviour and its evidence).
//!
//! The `block_changed` hook (in `lib.rs`) notes every blend block and every heat source that appears, cheaply; the
//! level tick then looks round each for the other, starts a reaction where they meet, and moves every reaction a
//! step along every [`rules::STEP_TICKS`] ticks. The blend is read as the game holds the fluid
//! (`LevelRef::fluid_state`): a source crystallises, flowing blend vanishes.
//!
//! A catalyst item (`#aeronautics:levitite_catalyzer`: flint and steel, a fire charge, a torch, a campfire, and their
//! soul twins) used on the blend starts it there ([`click`], from the global `right_click_block` and
//! `right_click_item`). A click never targets a fluid (it meets the block behind it, or the air), so the player's look
//! is cast again, stopping at any fluid within their reach, and the click is the blend's when the first thing it
//! meets is blend (`assumed`: how the original finds the blend clicked).

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use create_kinetics::rules::levitite_blend as rules;
use create_kinetics::rules::levitite_blend::{Crystal, Pos, Reach};

use crate::compat::{Adapter, Hooks, Host, LevelRef, LevelTickPostEvent};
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

/// The blend at `at`, read from the fluid there: `Some(true)` a source, `Some(false)` flowing blend, `None` none.
fn blend_at(host: &dyn mod_api::Host, level: LevelRef, at: Pos) -> Option<bool> {
    let fluid = level.fluid_state(host, at).filter(|f| !f.is_empty())?;
    rules::blend_cell(&fluid.fluid.id(host), fluid.source)
}

fn is_blend(host: &dyn Host, level: LevelRef, at: Pos) -> bool {
    blend_at(host.new_host(), level, at).is_some()
}

fn catalyst_at(host: &dyn Host, at: Pos) -> Option<(Crystal, Reach)> {
    let name = host.block(at);
    let lit = host.block_property(at, "lit").is_none_or(|v| v == "true");
    rules::catalyst(&name, lit)
}

/// Where a noted position starts a reaction, and of what: blend with a catalyst in reach, or a catalyst with blend in
/// its reach.
fn starts(host: &dyn Host, level: LevelRef, at: Pos) -> Vec<(Pos, Crystal)> {
    let mut out = Vec::new();
    if is_blend(host, level, at) {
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
            if is_blend(host, level, p) {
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
fn step(host: &mut dyn Host, level: LevelRef, r: &mut Reaction) {
    let frontier = std::mem::take(&mut r.frontier);
    let break_moulds = create_kinetics::rules::airship_config::current().break_moulds;
    let mut turned = Vec::new();
    for &p in &frontier {
        let Some(source) = blend_at(host.new_host(), level, p) else { continue };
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
    r.frontier = rules::spread(&turned, &mut r.seen, |q| is_blend(read, level, q));
}

/// A reaction starting at `cell` with `crystal`, unless one has reached it already.
fn start(reactions: &mut Vec<Reaction>, dimension: &str, cell: Pos, crystal: Crystal, now: i64) {
    if reactions.iter().any(|r| r.dimension == dimension && r.seen.contains(&cell)) {
        return;
    }
    reactions.push(Reaction {
        dimension: dimension.to_owned(),
        crystal,
        seen: HashSet::from([cell]),
        frontier: vec![cell],
        next_at: now + rules::STEP_TICKS,
    });
}

/// `SoundSource.PLAYERS`.
const PLAYERS: usize = 7;

/// A catalyst item in `hand` used on Levitite Blend (the global right clicks, on the server): starts the reaction at
/// the blend the player looks at and spends the item (flint and steel wears, a fire charge goes, torches and campfires
/// stay). True when the click was the blend's, and taken.
pub fn click(host: &mut dyn mod_api::ServerHost, who: u128, hand: mod_api::Hand, stack: &mod_api::ItemStack) -> bool {
    // The cheapest test first: most clicks hold no catalyst.
    let item = stack.item().id(&*host);
    let Some((crystal, spend)) = rules::catalyst_item(&item) else { return false };
    let (dimension, eye, look, game_mode) = {
        let adapter = Adapter::Server(&mut *host);
        let players = Host::server_players(&adapter);
        let Some(p) = players.iter().find(|p| p.uuid == who) else { return false };
        let eye = [p.position[0], p.position[1] + f64::from(p.eye_height), p.position[2]];
        (p.dimension.clone(), eye, create_kinetics::rules::nixie_tube::look_vector(p.yaw, p.pitch), p.game_mode)
    };
    if game_mode == util::SPECTATOR {
        return false;
    }
    let reach = super::structure_click::reach_of(&*host, who, game_mode);
    let to = [eye[0] + look[0] * reach, eye[1] + look[1] * reach, eye[2] + look[2] * reach];
    let Some(level) = host.level(&dimension) else { return false };
    let Some(hit) = level.clip(&*host, eye, to, mod_api::ClipBlock::Outline, mod_api::ClipFluid::Any) else { return false };
    if hit.miss || blend_at(&*host, level, hit.block).is_none() {
        return false;
    }
    let now = level.game_time(&*host).unwrap_or(0);
    {
        let mut reactions = lock(&REACTIONS);
        start(&mut reactions, &dimension, hit.block, crystal, now);
    }
    let living = crate::compat::player_or_stand_in(&*host, who).and_then(|player| host.living(player.entity()));
    let creative = game_mode == util::CREATIVE;
    // A creative player's item is neither worn nor used up (`Player.hasInfiniteMaterials`).
    match (spend, living) {
        (rules::Spend::Wear, Some(living)) if !creative => {
            let slot = match hand {
                mod_api::Hand::Main => mod_api::EquipmentSlot::MainHand,
                _ => mod_api::EquipmentSlot::OffHand,
            };
            let _ = living.hurt_and_break(host, slot, 1);
        }
        (rules::Spend::UseUp, Some(living)) if !creative => {
            let _ = living.set_hand_item(host, hand, stack.clone().shrink(1));
        }
        _ => {}
    }
    let sound = match spend {
        rules::Spend::Wear => Some("minecraft:item.flintandsteel.use"),
        rules::Spend::UseUp => Some("minecraft:item.firecharge.use"),
        rules::Spend::Keep => None,
    };
    if let Some(sound) = sound {
        // `assumed`: the item's own use sound, as lighting a fire with it makes.
        let at = [f64::from(hit.block[0]) + 0.5, f64::from(hit.block[1]) + 0.5, f64::from(hit.block[2]) + 0.5];
        Host::play_sound(&mut Adapter::Server(&mut *host), sound, at, PLAYERS, 1.0, 1.0);
    }
    true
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
        let Some(level) = host.level(dimension) else { return };
        let mut reactions = std::mem::take(&mut *lock(&REACTIONS));
        for at in noted {
            for (cell, crystal) in starts(&*host, level, at) {
                start(&mut reactions, dimension, cell, crystal, now);
            }
        }
        for r in reactions.iter_mut().filter(|r| r.dimension == dimension && r.next_at <= now) {
            step(host, level, r);
            r.next_at = now + rules::STEP_TICKS;
        }
        reactions.retain(|r| !r.frontier.is_empty());
        // Reactions started meanwhile (none: the lock is ours alone here) are kept with these.
        lock(&REACTIONS).extend(reactions);
    }
}
