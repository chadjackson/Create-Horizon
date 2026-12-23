//! Which blocks have value boxes, and what each box is: the table of every `addBehaviours` that adds a
//! `FilteringBehaviour`, `ScrollValueBehaviour` or `ScrollOptionBehaviour` of Create's blocks that this port
//! has, with the slot, label, range, default and option list taken from them. The shared machinery
//! (`value_box`, `value_box_board`, the glue in `native/api/src/machines/value_box*.rs`) works on this table
//! alone, so a block is moved over by adding its row here.
//!
//! What is in Create 6.0.10 and not in the brief this was done from: the Brass Funnel has a filter slot but no
//! "mode" box (its `Mode` enum is its working state), the Mechanical Arm has one option box (the selection
//! mode) and no range, and the Sequenced Gearshift, the Display Link and the Stockpile Switch's thresholds are
//! screens (`SequencedGearshiftScreen`, `DisplayLinkScreen`, `ThresholdSwitchScreen`), not value boxes: only the
//! Stockpile Switch's filter slot is one. Those screens keep their stand-ins (see the README).

use std::sync::{PoisonError, RwLock};

use super::value_box::{Props, Sides, Slot, Vec3};
use super::sim_panels as panels;
use super::value_box_board::Behaviour;
use crate::Dir;

/// Create's `ScrollValue`, where a block's one value box keeps its number.
pub const SCROLL: &str = panels::SCROLL;

/// What a filter slot filters (`FilteringBehaviour.forRecipes`, `forFluids`): its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterKind {
    Items,
    Recipes,
    Fluids,
    /// `RollerBlockEntity`'s filter: the block to pave with.
    Paving,
    /// `TrackObserverBlockEntity`'s filter: the cargo to look for.
    Cargo,
}

impl FilterKind {
    /// `FilteringBehaviour.getLabel`.
    pub fn label(self) -> &'static str {
        match self {
            FilterKind::Items => "create.logistics.filter",
            FilterKind::Recipes => "create.logistics.recipe_filter",
            FilterKind::Fluids => "create.logistics.fluid_filter",
            FilterKind::Paving => super::roller::FILTER_LABEL,
            FilterKind::Cargo => "create.logistics.train_observer.cargo_filter",
        }
    }
}

/// What a box holds.
#[derive(Clone, Copy)]
pub enum Kind {
    /// A filter slot: an item to filter by (`Filter`), and, where `count` says so, an amount (`FilterAmount`,
    /// `UpTo`): `FilteringBehaviour.showCountWhen`.
    Filter { kind: FilterKind, count: fn(&Props) -> bool },
    /// A number or an option, kept in the block entity under `key` (Create's `ScrollValue`, [`SCROLL`]; a block with
    /// more than one keeps each under its own).
    Value { key: &'static str, label: &'static str, behaviour: Behaviour },
}

/// One value box of a block.
#[derive(Clone, Copy)]
pub struct BoxDef {
    /// `ValueSettingsBehaviour.netId`: 0 for a scroll value or option, 1 for a filter. Says which of a block's
    /// boxes a message is about.
    pub net_id: u8,
    pub slot: Slot,
    pub kind: Kind,
    /// `isActive` (`onlyActiveWhen`): whether the box is there at all in this state.
    pub active: fn(&Props) -> bool,
}

impl BoxDef {
    /// The language key of the box's label.
    pub fn label(&self) -> &'static str {
        match self.kind {
            Kind::Filter { kind, .. } => kind.label(),
            Kind::Value { label, .. } => label,
        }
    }

    pub fn is_filter(&self) -> bool {
        matches!(self.kind, Kind::Filter { .. })
    }

    /// `FilteringBehaviour.isCountVisible` apart from the stack size: whether the box takes an amount.
    pub fn shows_count(&self, p: &Props) -> bool {
        match self.kind {
            Kind::Filter { count, .. } => count(p),
            Kind::Value { .. } => false,
        }
    }

    /// The block entity key a number or option box keeps its value under (none for a filter).
    pub fn key(&self) -> Option<&'static str> {
        match self.kind {
            Kind::Value { key, .. } => Some(key),
            Kind::Filter { .. } => None,
        }
    }

    /// The board's behaviour for a box that opens one.
    pub fn behaviour(&self) -> Option<Behaviour> {
        match self.kind {
            Kind::Filter { .. } => Some(Behaviour::Amount),
            Kind::Value { behaviour, .. } => Some(behaviour),
        }
    }
}

fn always(_: &Props) -> bool {
    true
}

fn never(_: &Props) -> bool {
    false
}

/// `SmartChuteBlockEntity.isExtracting`, which the glue works out (the block it pulls from is not a chute and
/// is not replaceable).
fn smart_chute_extracts(p: &Props) -> bool {
    p.flag("fact:extracting")
}

/// `FunnelBlockEntity.supportsAmountOnFilter`: an extracting funnel, or a belt funnel that pushes or that has a
/// belt under it.
fn funnel_supports_amount(p: &Props) -> bool {
    if p.block.ends_with("belt_funnel") {
        p.is("shape", "pushing") || p.flag("fact:belt_below")
    } else {
        p.flag("extracting")
    }
}

/// `BrassTunnelBlockEntity.hasDistributionBehaviour`, which the glue reads from the tunnel's flaps and joins.
fn tunnel_distributes(p: &Props) -> bool {
    p.flag("fact:distribution")
}

/// `BrassTunnelBlockEntity.SelectionMode`, by `INamedIconOptions.getTranslationKey`.
pub const TUNNEL_MODES: &[&str] = &[
    "create.tunnel.selection_mode.split",
    "create.tunnel.selection_mode.forced_split",
    "create.tunnel.selection_mode.round_robin",
    "create.tunnel.selection_mode.forced_round_robin",
    "create.tunnel.selection_mode.prefer_nearest",
    "create.tunnel.selection_mode.randomize",
    "create.tunnel.selection_mode.synchronize",
];

/// `ArmBlockEntity.SelectionMode`.
pub const ARM_MODES: &[&str] = &[
    "create.mechanical_arm.selection_mode.round_robin",
    "create.mechanical_arm.selection_mode.forced_round_robin",
    "create.mechanical_arm.selection_mode.prefer_first",
];

/// `CreativeMotorBlockEntity` and `SpeedControllerBlockEntity`: -256 to 256, 16 to start
/// (`MAX_SPEED`, `DEFAULT_SPEED`; the controller's maximum is the config's `maxRotationSpeed`, 256).
const SPEED: Behaviour = Behaviour::Kinetic { min: -256, max: 256, default: 16 };

const fn filter(slot: Slot, kind: FilterKind, count: fn(&Props) -> bool, active: fn(&Props) -> bool) -> BoxDef {
    BoxDef { net_id: 1, slot, kind: Kind::Filter { kind, count }, active }
}

static SMART_CHUTE: [BoxDef; 1] = [filter(Slot::SmartChute, FilterKind::Items, smart_chute_extracts, always)];
// `FunnelBlockEntity`: only the brass ones filter (`supportsFiltering`), so the andesite funnels have no row.
static BRASS_FUNNEL: [BoxDef; 1] = [filter(Slot::Funnel, FilterKind::Items, funnel_supports_amount, always)];
static BRASS_TUNNEL: [BoxDef; 2] = [
    // `BrassTunnelBlockEntity.selectionMode`: `ScrollOptionBehaviour`, active only with a distribution.
    BoxDef {
        net_id: 0,
        slot: Slot::BrassTunnelMode,
        kind: Kind::Value {
        key: SCROLL,
            label: "create.logistics.when_multiple_outputs_available",
            behaviour: Behaviour::Options { options: TUNNEL_MODES },
        },
        active: tunnel_distributes,
    },
    // `BrassTunnelBlockEntity.filtering`: a `SidedFilteringBehaviour`, one filter for each open side.
    filter(Slot::BrassTunnelFilter, FilterKind::Items, never, always),
];
static SAW: [BoxDef; 1] = [filter(Slot::Saw, FilterKind::Recipes, never, always)];
static MOTOR: [BoxDef; 1] = [BoxDef {
    net_id: 0,
    slot: Slot::Motor,
    kind: Kind::Value { key: SCROLL, label: "create.kinetics.creative_motor.rotation_speed", behaviour: SPEED },
    active: always,
}];
static SPEED_CONTROLLER: [BoxDef; 1] = [BoxDef {
    net_id: 0,
    slot: Slot::SpeedController,
    kind: Kind::Value { key: SCROLL, label: "create.kinetics.speed_controller.rotation_speed", behaviour: SPEED },
    active: always,
}];
static ARM: [BoxDef; 1] = [BoxDef {
    net_id: 0,
    slot: Slot::Arm,
    kind: Kind::Value {
        key: SCROLL,
        label: "create.logistics.when_multiple_outputs_available",
        behaviour: Behaviour::Options { options: ARM_MODES },
    },
    active: always,
}];
// `CartAssemblerBlockEntity.movementMode`: a `ScrollOptionBehaviour<CartMovementMode>`.
static CART_ASSEMBLER: [BoxDef; 1] = [BoxDef {
    net_id: 0,
    slot: Slot::CartAssembler,
    kind: Kind::Value {
        key: SCROLL,
        label: super::cart_assembler::MODE_LABEL,
        behaviour: Behaviour::Options { options: &super::cart_assembler::MODE_KEYS },
    },
    active: always,
}];
static DEPLOYER: [BoxDef; 1] = [filter(Slot::Deployer, FilterKind::Items, never, always)];
static OBSERVER: [BoxDef; 1] = [filter(Slot::FilteredDetector { bottom: false }, FilterKind::Items, never, always)];
static STOCKPILE_SWITCH: [BoxDef; 1] =
    [filter(Slot::FilteredDetector { bottom: true }, FilterKind::Items, never, always)];
static SMART_FLUID_PIPE: [BoxDef; 1] = [filter(Slot::SmartPipe, FilterKind::Fluids, never, always)];
// `RollerBlockEntity.addBehaviours`: the paving filter (`RollerValueBox(3)`) and the mode (`RollerValueBox(-3)`), a
// `ScrollOptionBehaviour<RollingMode>`.
static ROLLER: [BoxDef; 2] = [
    filter(Slot::Roller { h_offset: 3 }, FilterKind::Paving, never, always),
    BoxDef {
        net_id: 0,
        slot: Slot::Roller { h_offset: -3 },
        kind: Kind::Value {
        key: SCROLL,
            label: super::roller::MODE_LABEL,
            behaviour: Behaviour::Options { options: &super::roller::MODE_KEYS },
        },
        active: always,
    },
];

// `TrackObserverBlockEntity.addBehaviours`: the cargo filter (`logistics.train_observer.cargo_filter`), on top.
static TRACK_OBSERVER: [BoxDef; 1] = [filter(Slot::TrackObserver, FilterKind::Cargo, never, always)];

// Aeronautics' Hot Air Burner and Steam Vent: "The input panel can be used to select the maximum Hot Air output" and
// "...the maximum Steam output" (`docs`, their ponders), labelled `aeronautics.scroll_option.hot_air_amount`; from 0 to
// the config's `hot_air_burner_max` (500) and `steam_vent_hot_air_amount` (5000) (`config`), set to the top when
// placed and on the four sides (`assumed`). The ship reads it (`rules::airship::panel_output`).
static HOT_AIR_BURNER: [BoxDef; 1] = [BoxDef {
    net_id: 0,
    slot: Slot::Centered(Sides::Horizontal),
    kind: Kind::Value {
        key: SCROLL,
        label: super::airship::PANEL_LABEL,
        behaviour: Behaviour::Scroll { min: 0, max: super::airship::BURNER_MAX as i32, default: super::airship::BURNER_DEFAULT as i32 },
    },
    active: always,
}];
static STEAM_VENT: [BoxDef; 1] = [BoxDef {
    net_id: 0,
    slot: Slot::Centered(Sides::Horizontal),
    kind: Kind::Value {
        key: SCROLL,
        label: super::airship::PANEL_LABEL,
        behaviour: Behaviour::Scroll { min: 0, max: super::airship::VENT_MAX as i32, default: super::airship::VENT_DEFAULT as i32 },
    },
    active: always,
}];

// Simulated's and Offroad's panels (`rules::sim_panels` says what each is and where its numbers come from). Where a
// panel sits is `assumed`: on the sides round a bearing's or spring's axis, a sensor's sides or top, a diode's top,
// either side of a Modulating Linked Receiver's frequency slots, and a Laser Pointer's back (`docs`: "adjusted on the
// back").
const fn value(net_id: u8, slot: Slot, key: &'static str, label: &'static str, behaviour: Behaviour) -> BoxDef {
    BoxDef { net_id, slot, kind: Kind::Value { key, label, behaviour }, active: always }
}

const fn scroll(min: i32, max: i32, default: i32) -> Behaviour {
    Behaviour::Scroll { min, max, default }
}

/// Half pixels on the south face: the left of a face (4 px in), its middle, its right (12 px in).
const LEFT: i8 = 8;
const RIGHT: i8 = 24;

static SWIVEL_BEARING: [BoxDef; 1] = [value(
    0,
    Slot::Centered(Sides::AcrossFacing),
    SCROLL,
    panels::SWIVEL_LABEL,
    Behaviour::Options { options: &panels::SWIVEL_MODES },
)];
static TORSION_SPRING: [BoxDef; 1] = [value(
    0,
    Slot::Centered(Sides::AcrossFacing),
    SCROLL,
    panels::TORSION_LABEL,
    scroll(panels::TORSION_MIN, panels::TORSION_MAX, panels::TORSION_DEFAULT),
)];
// The wheel's rim is 2 pixels in from the block's sides.
static STEERING_WHEEL: [BoxDef; 1] = [value(
    0,
    Slot::Spot { sides: Sides::AcrossFacing, at: [16, 16, 29] },
    panels::STEERING_KEY,
    panels::STEERING_LABEL,
    scroll(panels::STEERING_MIN, panels::STEERING_MAX, panels::STEERING_DEFAULT),
)];
static WHEEL_MOUNT: [BoxDef; 1] = [value(
    0,
    Slot::Centered(Sides::Top),
    SCROLL,
    panels::SUSPENSION_LABEL,
    scroll(panels::SUSPENSION_MIN, panels::SUSPENSION_MAX, super::offroad::DEFAULT_SUSPENSION),
)];
// A diode's top is 2 pixels up.
static SIM_DIODE: [BoxDef; 1] = [value(
    0,
    Slot::Spot { sides: Sides::Top, at: [16, 16, 5] },
    SCROLL,
    panels::INTERVAL_LABEL,
    Behaviour::Timer {
        min: super::diodes::MIN_VALUE,
        max: super::diodes::MAX_VALUE,
        default: super::sim_diodes::DEFAULT_DELAY,
    },
)];
static ALTITUDE_SENSOR: [BoxDef; 3] = [
    value(
        0,
        Slot::Spot { sides: Sides::Horizontal, at: [LEFT, 16, 31] },
        panels::ALTITUDE_LOW,
        panels::ALTITUDE_LOW_LABEL,
        Behaviour::Range { min: panels::ALTITUDE_FLOOR, max: panels::ALTITUDE_CEILING, default: panels::ALTITUDE_FLOOR },
    ),
    value(
        2,
        Slot::Spot { sides: Sides::Horizontal, at: [RIGHT, 16, 31] },
        panels::ALTITUDE_HIGH,
        panels::ALTITUDE_HIGH_LABEL,
        Behaviour::Range { min: panels::ALTITUDE_FLOOR, max: panels::ALTITUDE_CEILING, default: panels::ALTITUDE_CEILING },
    ),
    value(
        3,
        Slot::Centered(Sides::Top),
        panels::ALTITUDE_FALLING,
        panels::ALTITUDE_WAY_LABEL,
        Behaviour::Options { options: &panels::ALTITUDE_WAYS },
    ),
];
static VELOCITY_SENSOR: [BoxDef; 2] = [
    value(
        0,
        Slot::Spot { sides: Sides::AcrossFacing, at: [LEFT, 16, 31] },
        SCROLL,
        panels::VELOCITY_LABEL,
        scroll(panels::VELOCITY_MIN, panels::VELOCITY_MAX, panels::VELOCITY_DEFAULT),
    ),
    value(
        2,
        Slot::Spot { sides: Sides::AcrossFacing, at: [RIGHT, 16, 31] },
        panels::VELOCITY_TOWARDS,
        panels::VELOCITY_SIDE_LABEL,
        Behaviour::Options { options: &panels::VELOCITY_SIDES },
    ),
];
static GIMBAL_SENSOR: [BoxDef; 2] = [
    value(
        0,
        Slot::Centered(Sides::Horizontal),
        SCROLL,
        panels::GIMBAL_LABEL,
        scroll(panels::GIMBAL_MIN, panels::GIMBAL_MAX, panels::GIMBAL_DEFAULT),
    ),
    value(
        2,
        Slot::Centered(Sides::Top),
        panels::GIMBAL_INVERTED,
        panels::GIMBAL_WAY_LABEL,
        Behaviour::Options { options: &panels::GIMBAL_WAYS },
    ),
];
/// The panel for a beam's reach on a sensor's back, up to `top` blocks, which the config sets. Each panel made is kept for
/// good (a box is `'static`): one for every top the config has had.
fn beam_panel(label: &'static str, min: i32, top: i32, default: i32) -> &'static [BoxDef] {
    type Made = Vec<((&'static str, i32), &'static [BoxDef])>;
    static MADE: RwLock<Made> = RwLock::new(Vec::new());
    let find = |made: &Made| made.iter().find(|(key, _)| *key == (label, top)).map(|(_, boxes)| *boxes);
    if let Some(boxes) = find(&MADE.read().unwrap_or_else(PoisonError::into_inner)) {
        return boxes;
    }
    let mut made = MADE.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(boxes) = find(&made) {
        return boxes;
    }
    let boxes: &'static [BoxDef] =
        Box::leak(Box::new([value(0, Slot::Centered(Sides::Back), SCROLL, label, scroll(min, top, default.min(top)))]));
    made.push(((label, top), boxes));
    boxes
}

// The tablet's front is 3 pixels out; its frequency slots run down its middle.
static MODULATING_RECEIVER: [BoxDef; 2] = [
    value(
        0,
        Slot::Spot { sides: Sides::Front, at: [7, 16, 7] },
        panels::RECEIVER_MIN,
        panels::RECEIVER_MIN_LABEL,
        scroll(0, panels::RECEIVER_RANGE, super::sim_receivers::DEFAULT_MIN),
    ),
    value(
        2,
        Slot::Spot { sides: Sides::Front, at: [25, 16, 7] },
        panels::RECEIVER_MAX,
        panels::RECEIVER_MAX_LABEL,
        scroll(0, panels::RECEIVER_RANGE, super::sim_receivers::DEFAULT_MAX),
    ),
];

/// The value boxes of block `block`, none for a block without any.
pub fn boxes(block: &str) -> &'static [BoxDef] {
    match block {
        "create:smart_chute" => &SMART_CHUTE,
        "create:brass_funnel" | "create:brass_belt_funnel" => &BRASS_FUNNEL,
        "create:brass_tunnel" => &BRASS_TUNNEL,
        "create:mechanical_saw" => &SAW,
        "create:creative_motor" => &MOTOR,
        "create:rotation_speed_controller" => &SPEED_CONTROLLER,
        "create:mechanical_arm" => &ARM,
        "create:cart_assembler" => &CART_ASSEMBLER,
        "create:deployer" => &DEPLOYER,
        "create:content_observer" => &OBSERVER,
        "create:stockpile_switch" => &STOCKPILE_SWITCH,
        "create:smart_fluid_pipe" => &SMART_FLUID_PIPE,
        "create:mechanical_roller" => &ROLLER,
        "create:track_observer" => &TRACK_OBSERVER,
        super::airship::BURNER => &HOT_AIR_BURNER,
        super::airship::STEAM_VENT => &STEAM_VENT,
        super::airship_joints::SWIVEL => &SWIVEL_BEARING,
        super::torsion_spring::ID => &TORSION_SPRING,
        panels::STEERING_WHEEL => &STEERING_WHEEL,
        super::offroad::WHEEL_MOUNT => &WHEEL_MOUNT,
        panels::ACCUMULATOR | panels::INDUCTOR => &SIM_DIODE,
        super::sensors::ALTITUDE => &ALTITUDE_SENSOR,
        super::sensors::VELOCITY => &VELOCITY_SENSOR,
        super::sensors::GIMBAL => &GIMBAL_SENSOR,
        super::sensors::OPTICAL => {
            beam_panel(panels::OPTICAL_LABEL, panels::OPTICAL_MIN, super::airship_config::current().optical_top(), panels::OPTICAL_DEFAULT)
        }
        super::sensors::LASER_POINTER => {
            beam_panel(panels::LASER_LABEL, panels::LASER_MIN, super::airship_config::current().laser_top(), panels::LASER_DEFAULT)
        }
        panels::MODULATING_RECEIVER => &MODULATING_RECEIVER,
        _ => &[],
    }
}

/// Every block id that has a box, for the glue to test a looked-at block cheaply.
pub fn has_boxes(block: &str) -> bool {
    !boxes(block).is_empty()
}

/// The first of the block's boxes that `local_hit` (on the face `side`) lands on and that is active
/// (`ValueSettingsInputHandler.onBlockActivated`: the behaviours in order, the first that is active and hit).
pub fn hit_box(block: &str, p: &Props, side: Dir, local_hit: Vec3) -> Option<&'static BoxDef> {
    boxes(block).iter().find(|def| (def.active)(p) && def.slot.test_hit(p, side, local_hit))
}

/// `BlockState.canBeReplaced` for the blocks that matter to `SmartChuteBlockEntity.isExtracting`: air, fluids and the
/// plants a placed block takes the place of. (Horizon can't ask a block this at run time; this is the list
/// of vanilla's `replaceable` blocks a chute can sit next to.)
pub fn is_replaceable(block: &str) -> bool {
    const BASE: &[&str] = &[
        "air", "cave_air", "void_air", "water", "lava", "short_grass", "tall_grass", "fern", "large_fern",
        "dead_bush", "vine", "seagrass", "tall_seagrass", "snow", "fire", "soul_fire", "light", "bubble_column",
        "glow_lichen", "hanging_roots",
    ];
    block.strip_prefix("minecraft:").is_some_and(|name| BASE.contains(&name))
}

/// The value a box starts with before anything is saved: `ScrollValueBehaviour`'s `value` (0 unless the block
/// sets it).
pub fn default_value(def: &BoxDef) -> i32 {
    match def.kind {
        Kind::Value {
            behaviour:
                Behaviour::Scroll { default, .. }
                | Behaviour::Kinetic { default, .. }
                | Behaviour::Range { default, .. }
                | Behaviour::Timer { default, .. },
            ..
        } => default,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props<'a>(block: &'a str, get: &'a dyn Fn(&str) -> Option<String>) -> Props<'a> {
        Props::new(block, get)
    }

    #[test]
    fn every_listed_block_has_boxes_and_others_none() {
        for block in [
            "create:smart_chute",
            "create:brass_funnel",
            "create:brass_belt_funnel",
            "create:brass_tunnel",
            "create:mechanical_saw",
            "create:creative_motor",
            "create:rotation_speed_controller",
            "create:mechanical_arm",
            "create:cart_assembler",
            "create:deployer",
            "create:content_observer",
            "create:stockpile_switch",
            "create:smart_fluid_pipe",
            "create:mechanical_roller",
            "create:track_observer",
        ] {
            assert!(has_boxes(block), "{block}");
        }
        assert!(!has_boxes("create:andesite_funnel"));
        assert!(!has_boxes("create:shaft"));
    }

    #[test]
    fn a_beams_panel_ends_where_the_config_says() {
        let ends = |boxes: &'static [BoxDef]| match boxes {
            [BoxDef { kind: Kind::Value { behaviour: Behaviour::Scroll { min, max, default }, .. }, .. }] => (*min, *max, *default),
            _ => panic!("one scrolled value"),
        };
        assert_eq!(ends(boxes("simulated:optical_sensor")), (1, 15, 15));
        assert_eq!(ends(boxes("simulated:laser_pointer")), (1, 100, 32));
        // A lower top lowers what it starts at; the same panel comes back for the same top.
        let low = beam_panel(panels::LASER_LABEL, panels::LASER_MIN, 8, panels::LASER_DEFAULT);
        assert_eq!(ends(low), (1, 8, 8));
        assert!(std::ptr::eq(low, beam_panel(panels::LASER_LABEL, panels::LASER_MIN, 8, panels::LASER_DEFAULT)));
    }

    #[test]
    fn the_cart_assembler_has_a_mode_box_across_its_rail() {
        let defs = boxes("create:cart_assembler");
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].label(), "create.contraptions.cart_movement_mode");
        let Kind::Value { behaviour: Behaviour::Options { options }, .. } = defs[0].kind else {
            panic!("an option box")
        };
        assert_eq!(options.len(), 3);
        assert_eq!(options[2], "create.contraptions.cart_movement_mode.rotation_locked");
        let get = |key: &str| (key == "shape").then(|| "east_west".to_owned());
        let p = props("create:cart_assembler", &get);
        let slot = defs[0].slot;
        assert!(slot.side_active(&p, Dir::North));
        assert!(!slot.side_active(&p, Dir::East));
        assert!(!slot.side_active(&p, Dir::Up));
        // Half a block out of the face, 7 pixels up.
        let at = slot.offset(&p, Dir::North).unwrap();
        assert!((at[1] - 7.0 / 16.0).abs() < 1e-9);
        assert!(at[2] < 0.0, "outside the block");
    }

    #[test]
    fn the_motor_and_the_controller_start_at_16_and_go_to_256() {
        let get = |_: &str| None;
        let p = props("create:creative_motor", &get);
        let def = &boxes("create:creative_motor")[0];
        assert_eq!(default_value(def), 16);
        assert!(!def.is_filter());
        assert_eq!(def.label(), "create.kinetics.creative_motor.rotation_speed");
        let Kind::Value { behaviour: Behaviour::Kinetic { min, max, .. }, .. } = def.kind else {
            panic!("a kinetic value")
        };
        assert_eq!((min, max), (-256, 256));
        assert_eq!(
            boxes("create:rotation_speed_controller")[0].label(),
            "create.kinetics.speed_controller.rotation_speed"
        );
        assert!(!def.shows_count(&p));
    }

    #[test]
    fn the_roller_has_a_paving_filter_and_a_three_option_mode() {
        let defs = boxes("create:mechanical_roller");
        assert_eq!(defs.len(), 2);
        assert!(defs[0].is_filter());
        assert_eq!(defs[0].net_id, 1);
        assert_eq!(defs[0].label(), "create.contraptions.mechanical_roller.pave_material");
        assert_eq!(defs[1].net_id, 0);
        assert_eq!(defs[1].label(), "create.contraptions.roller_mode");
        let Kind::Value { behaviour: Behaviour::Options { options }, .. } = defs[1].kind else {
            panic!("an option box")
        };
        assert_eq!(options.len(), 3);
        // The filter shows no amount.
        let get = |_: &str| None;
        assert!(!defs[0].shows_count(&props("create:mechanical_roller", &get)));
    }

    #[test]
    fn the_roller_boxes_are_hit_on_top_whatever_face_the_ray_names() {
        let get = |key: &str| (key == "facing").then(|| "north".to_owned());
        let p = props("create:mechanical_roller", &get);
        let filter = hit_box("create:mechanical_roller", &p, Dir::Up, [11.0 / 16.0, 15.5 / 16.0, 11.0 / 16.0]).unwrap();
        assert_eq!(filter.net_id, 1);
        let mode = hit_box("create:mechanical_roller", &p, Dir::Up, [5.0 / 16.0, 15.5 / 16.0, 11.0 / 16.0]).unwrap();
        assert_eq!(mode.net_id, 0);
        assert!(hit_box("create:mechanical_roller", &p, Dir::Up, [0.5, 15.5 / 16.0, 0.5]).is_none());
    }

    #[test]
    fn the_option_lists_are_createss_in_order() {
        assert_eq!(TUNNEL_MODES.len(), 7);
        assert_eq!(TUNNEL_MODES[6], "create.tunnel.selection_mode.synchronize");
        assert_eq!(ARM_MODES.len(), 3);
        assert_eq!(ARM_MODES[2], "create.mechanical_arm.selection_mode.prefer_first");
    }

    #[test]
    fn a_funnel_takes_an_amount_when_it_extracts_or_pushes() {
        let state = |extracting: bool, shape: &'static str, belt: bool| {
            move |key: &str| match key {
                "extracting" => Some(extracting.to_string()),
                "shape" => Some(shape.to_owned()),
                "fact:belt_below" => Some(belt.to_string()),
                _ => None,
            }
        };
        let def = &boxes("create:brass_funnel")[0];
        let get = state(true, "retracted", false);
        assert!(def.shows_count(&props("create:brass_funnel", &get)));
        let get = state(false, "retracted", false);
        assert!(!def.shows_count(&props("create:brass_funnel", &get)));
        let get = state(false, "pushing", false);
        assert!(def.shows_count(&props("create:brass_belt_funnel", &get)));
        let get = state(false, "retracted", true);
        assert!(def.shows_count(&props("create:brass_belt_funnel", &get)));
        let get = state(false, "retracted", false);
        assert!(!def.shows_count(&props("create:brass_belt_funnel", &get)));
    }

    #[test]
    fn the_first_box_hit_wins() {
        // A Brass Tunnel with an opening on the south: the mode box on top, the filter on the south face.
        let get = |key: &str| match key {
            "fact:side_south" => Some("true".to_owned()),
            "fact:distribution" => Some("true".to_owned()),
            _ => None,
        };
        let p = props("create:brass_tunnel", &get);
        let top = hit_box("create:brass_tunnel", &p, Dir::Up, [0.5, 1.0, 0.5]).unwrap();
        assert_eq!(top.net_id, 0);
        let south = hit_box("create:brass_tunnel", &p, Dir::South, [0.5, 13.0 / 16.0, 1.0]).unwrap();
        assert_eq!(south.net_id, 1);
        // No opening on the west: no filter box there.
        assert!(hit_box("create:brass_tunnel", &p, Dir::West, [0.0, 13.0 / 16.0, 0.5]).is_none());
        // Without a distribution the mode box is inactive.
        let none = |_: &str| None;
        let p = props("create:brass_tunnel", &none);
        assert!(hit_box("create:brass_tunnel", &p, Dir::Up, [0.5, 1.0, 0.5]).is_none());
    }

    #[test]
    fn air_and_plants_are_replaceable_and_chests_are_not() {
        assert!(is_replaceable("minecraft:air"));
        assert!(is_replaceable("minecraft:water"));
        assert!(is_replaceable("minecraft:short_grass"));
        assert!(!is_replaceable("minecraft:chest"));
        assert!(!is_replaceable("create:chute"));
    }

    #[test]
    fn simulated_and_offroad_blocks_have_their_panels() {
        for (block, count) in [
            ("simulated:swivel_bearing", 1),
            ("simulated:torsion_spring", 1),
            ("simulated:steering_wheel", 1),
            ("offroad:wheel_mount", 1),
            ("simulated:redstone_accumulator", 1),
            ("simulated:redstone_inductor", 1),
            ("simulated:altitude_sensor", 3),
            ("simulated:velocity_sensor", 2),
            ("simulated:gimbal_sensor", 2),
            ("simulated:optical_sensor", 1),
            ("simulated:laser_pointer", 1),
            ("simulated:modulating_linked_receiver", 2),
        ] {
            let defs = boxes(block);
            assert_eq!(defs.len(), count, "{block}");
            // Each box of a block has its own message id and its own key.
            for (i, a) in defs.iter().enumerate() {
                for b in &defs[i + 1..] {
                    assert_ne!(a.net_id, b.net_id, "{block}");
                    assert_ne!(a.key(), b.key(), "{block}");
                }
                assert_ne!(a.net_id, 1, "1 is a filter's");
            }
        }
        assert!(!has_boxes("simulated:directional_linked_receiver"));
        assert!(!has_boxes("simulated:laser_sensor"));
        assert_eq!(default_value(&boxes("offroad:wheel_mount")[0]), 10);
        assert_eq!(default_value(&boxes("simulated:altitude_sensor")[1]), 320);
        assert_eq!(default_value(&boxes("simulated:redstone_inductor")[0]), 10);
        assert_eq!(boxes("simulated:modulating_linked_receiver")[1].key(), Some("MaxRange"));
        // The wheel's `ScrollValue` is the angle a click turns it by: its limit is kept apart.
        assert_eq!(boxes("simulated:steering_wheel")[0].key(), Some("MaxAngle"));
    }

    #[test]
    fn a_swivel_and_a_springs_panels_are_round_their_axis() {
        let up = |key: &str| (key == "facing").then(|| "up".to_owned());
        let p = props("simulated:swivel_bearing", &up);
        let slot = boxes("simulated:swivel_bearing")[0].slot;
        assert!(slot.side_active(&p, Dir::North) && slot.side_active(&p, Dir::East));
        assert!(!slot.side_active(&p, Dir::Up) && !slot.side_active(&p, Dir::Down));
        // The Laser Pointer's is on its back only.
        let east = |key: &str| (key == "facing").then(|| "east".to_owned());
        let p = props("simulated:laser_pointer", &east);
        let slot = boxes("simulated:laser_pointer")[0].slot;
        assert!(slot.side_active(&p, Dir::West));
        assert!(!slot.side_active(&p, Dir::East) && !slot.side_active(&p, Dir::North));
    }

    #[test]
    fn two_panels_on_a_face_are_hit_apart_and_a_diodes_sits_on_its_top() {
        let none = |_: &str| None;
        let p = props("simulated:altitude_sensor", &none);
        // On the south face: the low height on the left (x 4 px), the high on the right (x 12 px).
        let low = hit_box("simulated:altitude_sensor", &p, Dir::South, [4.0 / 16.0, 0.5, 1.0]).unwrap();
        let high = hit_box("simulated:altitude_sensor", &p, Dir::South, [12.0 / 16.0, 0.5, 1.0]).unwrap();
        assert_eq!((low.key(), high.key()), (Some("MinHeight"), Some("MaxHeight")));
        assert!(hit_box("simulated:altitude_sensor", &p, Dir::Up, [0.5, 1.0, 0.5]).is_some());
        // The diode's box is at its top, 2 pixels up.
        let at = boxes("simulated:redstone_accumulator")[0].slot.offset(&p, Dir::Up).unwrap();
        assert!((at[1] - 2.5 / 16.0).abs() < 1e-9 && (at[0] - 0.5).abs() < 1e-9 && (at[2] - 0.5).abs() < 1e-9);
        // The receiver's two, either side of its slots on a tablet facing up, 3 pixels thick.
        let up = |key: &str| (key == "facing").then(|| "up".to_owned());
        let p = props("simulated:modulating_linked_receiver", &up);
        let defs = boxes("simulated:modulating_linked_receiver");
        let a = defs[0].slot.offset(&p, Dir::Up).unwrap();
        let b = defs[1].slot.offset(&p, Dir::Up).unwrap();
        assert!((a[1] - 3.5 / 16.0).abs() < 1e-9 && (b[1] - 3.5 / 16.0).abs() < 1e-9);
        assert!((a[0] - 3.5 / 16.0).abs() < 1e-9 && (b[0] - 12.5 / 16.0).abs() < 1e-9);
        assert!(!defs[0].slot.side_active(&p, Dir::North));
    }

    #[test]
    fn a_smart_chute_shows_its_amount_only_when_it_pulls() {
        let def = &boxes("create:smart_chute")[0];
        let yes = |key: &str| (key == "fact:extracting").then(|| "true".to_owned());
        assert!(def.shows_count(&props("create:smart_chute", &yes)));
        let no = |_: &str| None;
        assert!(!def.shows_count(&props("create:smart_chute", &no)));
    }
}
