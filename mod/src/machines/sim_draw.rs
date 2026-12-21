//! What the client draws of Simulated's, Aeronautics' and Offroad's moving parts (ropes, the Laser Pointer's beam, a
//! ship's turning sails and tires): the hooks of `airship/draw.rs`, which lives beside the ships it reads.

use crate::compat::Hooks;

pub fn hooks() -> Box<dyn Hooks> {
    super::airship::draw::hooks()
}
