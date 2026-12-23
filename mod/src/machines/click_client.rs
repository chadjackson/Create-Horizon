//! The client's half of a click a Create block takes from a block item (`useItemOn` answering SUCCESS on both sides): planks on
//! a Water Wheel, a casing on a shaft, cogwheel, belt or pipe. Without it the game predicts the item placed at the face
//! clicked and one fewer in the hand; the server puts the block right, but not the count. The rule is `rules::click::block_takes`.
//! A click on a value box is the box's in the same way, whatever is in the hand (`value_box::right_click`): a block predicted
//! in front of the box would come between it and the crosshair, and end the hold that sets a filter or opens the board.
//!
//! `lib.rs`'s `right_click_block` calls it. The packet still goes to the server, which decides.

use create_kinetics::rules::click::block_takes;

use super::value_box_draw::{looked_at, shown};
use crate::compat::{Adapter, Hooks};

/// The module list wants a `Hooks` of every file; this one is called from `lib.rs`.
struct Shared;
impl Hooks for Shared {}

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Shared)
}

/// `right_click_block` on a client: consumed with `Success` when the block, or a value box on it, takes the held item.
pub(crate) fn right_click_block(
    host: &mod_api::HostSide<'_>,
    event: &mut mod_api::RightClickBlockEvent<'_>,
) -> mod_api::Flow {
    let mod_api::HostSide::Client(host) = host else { return mod_api::Flow::Continue };
    let host: &dyn mod_api::ClientHost = &**host;
    if taken(host, event.click).unwrap_or(false) {
        *event.cancellation_result = mod_api::InteractionResult::Success;
        return mod_api::Flow::Cancel;
    }
    mod_api::Flow::Continue
}

fn taken(host: &dyn mod_api::ClientHost, click: &mod_api::BlockClick<'_>) -> Option<bool> {
    let item = click.stack?.item().id(host);
    // A sneaking player's item skips the block's `useItemOn`.
    if host.camera_entity().and_then(|entity| entity.is_shift_key_down(host)).unwrap_or(false) {
        return Some(false);
    }
    let adapter = Adapter::Client(host);
    if looked_at(&adapter).is_some_and(|looked| looked.pos == click.pos && shown(&adapter, &looked).iter().any(|b| b.hovered)) {
        return Some(true);
    }
    let block = host.level(host.dimension())?.block_state(host, click.pos)?.block().id(host);
    Some(block_takes(&block, &item))
}
