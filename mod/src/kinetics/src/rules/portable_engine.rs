//! Simulated's Portable Engine (`simulated:<colour>_portable_engine`, sixteen dyed blocks): "generates rotational
//! force by burning fuel" (`docs`, its ponder). The rules here; the glue is `machines/portable_engine.rs`.
//!
//! - It burns a furnace fuel from its fuel slot, one item at a time, for the item's furnace burn time, and turns its
//!   shaft while it burns (`docs`: "Fuel can be inserted by automated means"; its lines "Fuel: %s", "Burn time: %s",
//!   "Byproduct: %s": a lava bucket leaves its bucket).
//! - A Blaze Cake superheats it "for additional power output" (`docs`) for 3200 ticks, the Blaze Burner's cake time
//!   (`assumed`); a Creative Blaze Cake makes it burn and stay superheated for ever (`docs`: "Infinite", `assumed`:
//!   what it applies to).
//! - "It can be configured to run in either direction" (`docs`): a Wrench reverses it here (`adapted`: the original's
//!   setting is not known).
//! - Its stress capacity is 64 per RPM (`config`: `stressValues.v2.capacity.<colour>_portable_engine` 64); its speed is
//!   16 RPM, 32 superheated (`assumed`).

/// `config`: stress units per RPM it adds to its network.
pub const CAPACITY: f32 = 64.0;
/// `assumed`: its speed while it burns.
pub const RPM: f32 = 16.0;
/// `assumed`: its speed while superheated.
pub const SUPERHEATED_RPM: f32 = 32.0;
/// `assumed`: ticks of superheat a Blaze Cake gives (the Blaze Burner's `SPECIAL_BURN_TIME`).
pub const CAKE_TICKS: i32 = 3200;

pub const COLOURS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan", "purple",
    "blue", "brown", "green", "red", "black",
];
pub const BLAZE_CAKE: &str = "create:blaze_cake";
pub const CREATIVE_CAKE: &str = "create:creative_blaze_cake";

/// `simulated:<colour>_portable_engine`.
pub fn is_engine(id: &str) -> bool {
    id.strip_prefix("simulated:")
        .and_then(|rest| rest.strip_suffix("_portable_engine"))
        .is_some_and(|colour| COLOURS.contains(&colour))
}

/// What an item is to the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fuel {
    /// A furnace fuel, burning this many ticks.
    Normal(i32),
    Cake,
    Creative,
}

/// What an engine keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Engine {
    /// Ticks left of the fuel item burning now.
    pub burn: i32,
    /// Ticks of superheat left.
    pub superheat: i32,
    /// A Creative Blaze Cake: burning and superheated for ever.
    pub creative: bool,
    /// Turning the other way.
    pub reversed: bool,
}

impl Engine {
    /// Whether it takes the next item of this kind from its slot now: a fuel when the last one burnt out, a cake when
    /// the superheat ran out, a creative cake when it isn't creative already.
    pub fn wants(&self, fuel: Fuel) -> bool {
        match fuel {
            Fuel::Normal(ticks) => !self.creative && self.burn <= 0 && ticks > 0,
            Fuel::Cake => !self.creative && self.superheat <= 0,
            Fuel::Creative => !self.creative,
        }
    }

    pub fn take(&mut self, fuel: Fuel) {
        match fuel {
            Fuel::Normal(ticks) => self.burn = ticks.max(0),
            Fuel::Cake => self.superheat = CAKE_TICKS,
            Fuel::Creative => self.creative = true,
        }
    }

    /// Burning: with fuel, or creative.
    pub fn lit(&self) -> bool {
        self.creative || self.burn > 0
    }

    pub fn superheated(&self) -> bool {
        self.lit() && (self.creative || self.superheat > 0)
    }

    /// The speed it drives its shaft at now, its sign its direction.
    pub fn speed(&self) -> f32 {
        let rpm = if !self.lit() {
            0.0
        } else if self.superheated() {
            SUPERHEATED_RPM
        } else {
            RPM
        };
        if self.reversed { -rpm } else { rpm }
    }

    /// One tick: the fuel and the superheat burn down while it runs (the superheat waits while it has no fuel).
    pub fn tick(&mut self) {
        if self.creative || self.burn <= 0 {
            return;
        }
        self.burn -= 1;
        if self.superheat > 0 {
            self.superheat -= 1;
        }
    }
}

/// Ticks as the lines show a time: `m:ss`, or `h:mm:ss` from an hour.
pub fn time_text(ticks: i64) -> String {
    let seconds = ticks.max(0) / 20;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// The burn time an engine holds in all: what is left of the item burning and the items waiting in its slot.
pub fn total_burn(engine: &Engine, waiting: i64, each: i32) -> i64 {
    i64::from(engine.burn.max(0)) + waiting.max(0) * i64::from(each.max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sixteen_engines_are_known() {
        assert!(is_engine("simulated:red_portable_engine"));
        assert!(is_engine("simulated:light_blue_portable_engine"));
        assert!(!is_engine("simulated:portable_engine"));
        assert!(!is_engine("simulated:teal_portable_engine"));
        assert!(!is_engine("create:red_portable_engine"));
    }

    #[test]
    fn it_turns_while_fuel_burns_and_stops_after() {
        let mut e = Engine::default();
        assert_eq!(e.speed(), 0.0);
        assert!(e.wants(Fuel::Normal(3)));
        e.take(Fuel::Normal(3));
        assert!(!e.wants(Fuel::Normal(3)));
        for _ in 0..3 {
            assert_eq!(e.speed(), RPM);
            e.tick();
        }
        assert_eq!(e.speed(), 0.0);
        assert!(e.wants(Fuel::Normal(1600)));
        assert!(!e.wants(Fuel::Normal(0)));
    }

    #[test]
    fn a_cake_superheats_it_only_while_it_burns() {
        let mut e = Engine::default();
        e.take(Fuel::Cake);
        assert!(!e.superheated());
        assert_eq!(e.speed(), 0.0);
        e.tick();
        assert_eq!(e.superheat, CAKE_TICKS);
        e.take(Fuel::Normal(10));
        assert_eq!(e.speed(), SUPERHEATED_RPM);
        e.tick();
        assert_eq!(e.superheat, CAKE_TICKS - 1);
        assert!(!e.wants(Fuel::Cake));
    }

    #[test]
    fn a_creative_cake_runs_it_for_ever_and_a_wrench_reverses_it() {
        let mut e = Engine { reversed: true, ..Engine::default() };
        e.take(Fuel::Creative);
        for _ in 0..10_000 {
            e.tick();
        }
        assert_eq!(e.speed(), -SUPERHEATED_RPM);
        assert!(!e.wants(Fuel::Normal(100)));
        assert!(!e.wants(Fuel::Creative));
    }

    #[test]
    fn times_read_as_the_lines_show_them() {
        assert_eq!(time_text(0), "0:00");
        assert_eq!(time_text(1600), "1:20");
        assert_eq!(time_text(20 * 3600 * 10 + 20 * 61), "10:01:01");
        assert_eq!(total_burn(&Engine { burn: 100, ..Engine::default() }, 2, 1600), 3300);
    }
}
