//! Simulated's joints between ships (the Swivel Bearing, Merging Glue): the hooks of `airship/joints.rs`, which lives
//! beside the ships it joins.

use crate::compat::Hooks;

pub fn hooks() -> Box<dyn Hooks> {
    super::airship::joints::hooks()
}
