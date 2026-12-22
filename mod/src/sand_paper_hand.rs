//! The Sand Paper in the first-person hand while it is used (`SandPaperItemRenderer`, client).
//!
//! Create's paper uses vanilla's eating animation (`UseAnim.EAT`), but its item renderer turns the
//! paper flat and to the side while the use lasts, and draws the item being polished on it with a
//! bob of its own. Vanilla's pose alone (what Horizon draws without this) is the paper held to the
//! mouth like food. Here `render_hand` leaves the default geometry out for the hand that holds the
//! paper in use and draws it again with the same eating pose (`ItemInHandRenderer.applyEatTransform`
//! and `applyItemArmTransform`, as Horizon's `first_person::item_pose`), the flat item's
//! `firstperson_*hand` display, and Create's turn on top. The numbers are
//! `create_kinetics::rules::sandpaper_hand`.
//!
//! Known differences from Create:
//! - Create keeps the item being polished in the paper (`SAND_PAPER_POLISHING`) and takes it out of
//!   the other hand; here it stays in the other hand until the polish is done (see `machines/sand_paper.rs`).
//!   The paper shows one of the other hand's items when that item polishes, and the other hand is left
//!   out while it holds just that one item. An item polished from the floor is not shown on the paper.
//! - The use's ticks are counted from the client's own use hooks (start, tick, stop), where Create reads
//!   `getUseItemRemainingTicks`; a use not heard of for half a second is left to the default pose.
//! - Only the paper's own item model display (`item/generated`) is used: a resource pack's display for
//!   the paper is not read.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use create_kinetics::rules::sandpaper as rules;
use create_kinetics::rules::sandpaper_hand::{self as pose, Op};

use crate::compat::adapter::Adapter;
use crate::compat::events;

/// The local player's use of a sand paper, as the client's use hooks told it.
#[derive(Clone, Copy)]
struct InUse {
    hand: mod_api::Hand,
    /// `getUseItemRemainingTicks` after the last tick heard.
    remaining: i32,
    duration: i32,
    heard: Instant,
}

static IN_USE: Mutex<Option<InUse>> = Mutex::new(None);
/// Whether each item polishes, by id: the recipes are asked once (they are reloaded rarely; a reload of a
/// data pack that changes them is seen after a restart).
static POLISHES: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
/// A use not heard of for this long is over (the stop hook was missed, or the world paused).
const STALE: Duration = Duration::from_millis(500);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn item_id(stack: &mod_api::ItemStack) -> Option<&'static str> {
    events::item_id(stack.item())
}

/// Create's items are noted by key at registration; anything else isn't the paper.
fn is_paper(stack: &mod_api::ItemStack) -> bool {
    item_id(stack).is_some_and(rules::is_sand_paper)
}

/// Whether one of `stack` would be polished (`SandPaperPolishingRecipe`), asked of the client's recipes.
fn polishes(host: &dyn mod_api::ClientHost, stack: &mod_api::ItemStack) -> bool {
    let Some(old) = events::stack_old(host, stack) else {
        return false;
    };
    if let Some(known) = lock(&POLISHES).get_or_insert_with(HashMap::new).get(&*old.item) {
        return *known;
    }
    let answer = crate::machines::sand_paper::polished(&Adapter::Client(host), &old).is_some();
    lock(&POLISHES).get_or_insert_with(HashMap::new).insert(old.item.to_string(), answer);
    answer
}

/// The local player's use of the paper, if one is going on.
fn in_use() -> Option<InUse> {
    let mut guard = lock(&IN_USE);
    match *guard {
        Some(state) if state.heard.elapsed() < STALE => Some(state),
        Some(_) => {
            *guard = None;
            None
        }
        None => None,
    }
}

fn is_client(host: &mod_api::HostSide<'_>) -> bool {
    matches!(host, mod_api::HostSide::Client(_))
}

/// `living_entity_use_item_start` on the client: the local player starts using a paper.
pub(crate) fn use_start(host: &mod_api::HostSide<'_>, event: &mod_api::LivingEntityUseItemStartEvent<'_>) {
    if !is_client(host) || event.entity.is_some() || item_id(event.stack).is_none_or(|id| !rules::is_sand_paper(id)) {
        return;
    }
    *lock(&IN_USE) = Some(InUse {
        hand: event.hand,
        remaining: event.duration,
        duration: event.duration.max(1),
        heard: Instant::now(),
    });
}

/// `living_entity_use_item_tick` on the client: one more tick of the use (`updatingUsingItem` counts down after it).
pub(crate) fn use_tick(host: &mod_api::HostSide<'_>, event: &mod_api::LivingEntityUseItemTickEvent<'_>) {
    if !is_client(host) || event.entity.is_some() || item_id(event.stack).is_none_or(|id| !rules::is_sand_paper(id)) {
        return;
    }
    let mut guard = lock(&IN_USE);
    let duration = guard.filter(|state| state.hand == event.hand).map_or(rules::USE_DURATION, |state| state.duration);
    *guard = Some(InUse {
        hand: event.hand,
        remaining: (event.duration - 1).max(0),
        duration,
        heard: Instant::now(),
    });
}

/// `living_entity_use_item_stop` and `_finish` on the client: the use is over.
pub(crate) fn use_over(host: &mod_api::HostSide<'_>, entity: Option<i32>) {
    if is_client(host) && entity.is_none() {
        *lock(&IN_USE) = None;
    }
}

/// What player `uuid` holds in `hand`.
fn held(host: &dyn mod_api::ClientHost, uuid: u128, hand: mod_api::Hand) -> Option<mod_api::ItemStack> {
    let slot = match hand {
        mod_api::Hand::Main => mod_api::EquipmentSlot::MainHand,
        mod_api::Hand::Off => mod_api::EquipmentSlot::OffHand,
    };
    host.living(host.player(uuid)?.entity())?.equipment(host, slot)
}

/// Applies `ops` to the hand's pose stack, in order.
fn apply(draw: &mut dyn mod_api::BlockEntityDrawContext, ops: &[Op]) {
    for op in ops {
        match *op {
            Op::Translate(by) => draw.translate(by),
            Op::Rotate(axis, degrees) => draw.rotate_about(axis, degrees, [0.0; 3]),
            Op::Scale(by) => draw.scale(by),
        }
    }
}

/// `render_hand`: draws the paper in use (and what it polishes) in place of the eating pose, and leaves out
/// the other hand's last item while it lies on the paper.
pub(crate) fn render_hand(host: &dyn mod_api::ClientHost, event: &mut mod_api::RenderHandEvent<'_, '_>) -> mod_api::Flow {
    let Some(stack) = event.render.stack else {
        return mod_api::Flow::Continue;
    };
    let Some(state) = in_use() else {
        return mod_api::Flow::Continue;
    };
    let hand = event.render.hand;
    let other_hand = if hand == mod_api::Hand::Main { mod_api::Hand::Off } else { mod_api::Hand::Main };
    if hand != state.hand {
        // The other hand: its item is on the paper, so its last one isn't in the hand.
        if stack.count() == 1 && !is_paper(stack) && polishes(host, stack) {
            return mod_api::Flow::Cancel;
        }
        return mod_api::Flow::Continue;
    }
    if !is_paper(stack) {
        return mod_api::Flow::Continue;
    }
    let left = host.gui_options().main_hand_left != (hand == mod_api::Hand::Off);
    let use_pose = pose::Use {
        remaining: state.remaining as f32,
        duration: state.duration as f32,
        partial: event.render.partial,
    };
    let draw = &mut *event.draw;
    draw.push();
    apply(draw, &pose::held(left, event.render.equip, use_pose));
    // `SandPaperItemRenderer`: the item being polished, a little turned, with a bob of its own.
    if let Some(target) = held(host, event.render.player, other_hand)
        && target.count() > 0
        && !is_paper(&target)
        && polishes(host, &target)
    {
        draw.push();
        apply(draw, &pose::polished_item(left, use_pose));
        let mut one = target.clone();
        if one.set_count(1).is_ok() {
            draw.item(&one, mod_api::ItemDisplayContext::Gui, None, 0);
        }
        draw.pop();
    }
    apply(draw, &pose::paper_turn(left));
    draw.item(stack, mod_api::ItemDisplayContext::None, None, 0);
    draw.pop();
    mod_api::Flow::Cancel
}
