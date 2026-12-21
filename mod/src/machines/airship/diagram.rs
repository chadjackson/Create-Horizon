//! Simulated's Contraption Diagram (`simulated:contraption_diagram`): "A _visual diagram_ with detailed information
//! about a _Simulated Contraption_", which shows "_Visualize forces_ acting on the _Simulated Contraption_" when
//! right-clicked on one (`docs`, its tooltip).
//!
//! `adapted`: a click on a flying ship's block with the diagram tells, in the mod's own lines, the ship's total mass
//! ("Total mass: " in kpg, this port's mass unit) and its centre of mass in the world; the diagram isn't hung on the
//! ship as an entity, and its force arrows and their settings ("Configure Diagram") aren't drawn. A click anywhere
//! else says "This Diagram must be on a Simulated Contraption to be inspected...".

use glam::DVec3;

use crate::compat::{Host, Text};

use super::{LEVELS, SHIPS, lock};

pub const ITEM: &str = "simulated:contraption_diagram";

/// Mass and centre of mass, as the lines show them.
pub fn lines(mass: f64, centre: [f64; 3]) -> (String, String) {
    (format!("{mass:.2}"), format!("{:.2}, {:.2}, {:.2}", centre[0], centre[1], centre[2]))
}

/// A click with the diagram on ship `id` (whose anchor is `anchor`). Always taken.
pub(super) fn clicked(host: &mut dyn Host, id: u64, who: u128) -> bool {
    let dimension = host.dimension().to_owned();
    let found = {
        let levels = lock(&LEVELS);
        let ships = lock(&SHIPS);
        let world = levels.get(&dimension).and_then(|l| l.world.as_ref());
        ships.get(&id).zip(world).and_then(|(ship, world)| {
            let mass = world.body_mass_properties(ship.body)?;
            let (p, q) = world.body_world_transform(ship.body)?;
            Some((mass.mass, p + q * mass.centre_of_mass))
        })
    };
    let Some((mass, centre)) = found else {
        cannot_use(host, who);
        return true;
    };
    let (mass_text, centre_text) = lines(mass, DVec3::to_array(&centre));
    let mass_line = Text::translate_with_fallback(
        "simulated.contraption_diagram.mass",
        "%s kpg",
        vec![Text::literal(mass_text)],
    );
    let total = Text::translate_with_fallback("simulated.contraption_diagram.total_mass", "Total mass: ", vec![]);
    let com = Text::translate_with_fallback("simulated.contraption_diagram.center_of_mass", "Center of Mass: ", vec![]);
    host.tell(who, Text::translate_with_fallback("simulated.contraption_diagram.inspected", "%s%s", vec![total, mass_line]));
    host.tell(
        who,
        Text::translate_with_fallback("simulated.contraption_diagram.inspected", "%s%s", vec![com, Text::literal(centre_text)]),
    );
    true
}

pub(crate) fn cannot_use(host: &mut dyn Host, who: u128) {
    host.action_bar(
        who,
        Text::translate_with_fallback(
            "simulated.contraption_diagram.cannot_use",
            "This Diagram must be on a Simulated Contraption to be inspected...",
            vec![],
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_read_two_decimals() {
        assert_eq!(lines(24.5, [1.0, 2.25, -3.126]), ("24.50".to_owned(), "1.00, 2.25, -3.13".to_owned()));
    }
}
