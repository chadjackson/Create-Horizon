//! Simulated's and Aeronautics' items that are no block and need little glue:
//!
//! - the Gyroscopic Mechanism and the Engine Assembly, with their incomplete forms: crafting parts made by sequenced
//!   assembly (`data`: the mod's `create:sequenced_assembly` recipes, read by `sequenced.rs` like Create's own; the
//!   incomplete forms show the assembly's progress bar and tooltip there);
//! - Aviator's Goggles (`aeronautics:aviators_goggles`): worn on the head they show what Engineer's Goggles show
//!   (`docs`: its tooltip is the goggles'; `goggles.rs` takes either);
//! - the Contraption Diagram (`simulated:contraption_diagram`): read on a ship by `airship/diagram.rs`; anywhere else
//!   used on a block of the world it says it must be on a Simulated Contraption (in the air it does nothing: a click
//!   at a flying ship is a click in the air to the client).

use crate::compat::{Flow, Hooks, Host, UseItemOnEvent};

pub const GYROSCOPIC_MECHANISM: &str = "simulated:gyroscopic_mechanism";
pub const INCOMPLETE_GYROSCOPIC_MECHANISM: &str = "simulated:incomplete_gyroscopic_mechanism";
pub const ENGINE_ASSEMBLY: &str = "simulated:engine_assembly";
pub const INCOMPLETE_ENGINE_ASSEMBLY: &str = "simulated:incomplete_engine_assembly";
pub const AVIATORS_GOGGLES: &str = "aeronautics:aviators_goggles";
pub const DIAGRAM: &str = super::airship::diagram::ITEM;

/// The items registered with no block.
pub const ITEMS: &[&str] = &[
    GYROSCOPIC_MECHANISM,
    INCOMPLETE_GYROSCOPIC_MECHANISM,
    ENGINE_ASSEMBLY,
    INCOMPLETE_ENGINE_ASSEMBLY,
    AVIATORS_GOGGLES,
    DIAGRAM,
];

/// Whether `item` on the head shows the goggles' overlay: Engineer's or Aviator's Goggles.
pub fn is_goggles(item: &str) -> bool {
    item == "create:goggles" || item == AVIATORS_GOGGLES
}

struct Items;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Items)
}

fn refuse(host: &mut dyn Host) -> Flow {
    if let Some(player) = host.acting_player()
        && !host.window()
    {
        super::airship::diagram::cannot_use(host, player.uuid);
    }
    Flow::Continue
}

impl Hooks for Items {
    /// A diagram used on a block of the world, not a ship's.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if &*event.stack.item != DIAGRAM {
            return Flow::Continue;
        }
        refuse(host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn either_goggles_count() {
        assert!(is_goggles("create:goggles"));
        assert!(is_goggles("aeronautics:aviators_goggles"));
        assert!(!is_goggles("minecraft:leather_helmet"));
        assert_eq!(ITEMS.len(), 6);
    }
}
