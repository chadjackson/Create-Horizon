//! Value panels on a flying ship (Create's value boxes on a block a ship carries): the hooks of `airship/panels.rs`,
//! which lives beside the ships it reads.

use crate::compat::Hooks;

pub fn hooks() -> Box<dyn Hooks> {
    super::airship::panels::hooks()
}
