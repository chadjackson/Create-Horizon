//! Ponder scenes for the airship stage's three mods (Simulated, Aeronautics and Offroad), as storyboards the scene
//! player (`mod/src/ponder/archive.rs`) plays like Create's own.
//!
//! What a scene shows comes from two things only: its texts (the mods' language files name every scene and its
//! captions, `<ns>.ponder.<scene>.header` and `.text_N`) and what its structure file contains
//! (`assets/<ns>/ponder/<path>.nbt` in the mods' jar). Neither is in this repository: the captions are language keys
//! and the structure is a path, both read at run time from the player's own copy (`tools/aeronautics_art.py` puts
//! them in the player's private resource pack). The mods' code, and so their own storyboards, was never read: the
//! timing, the reveals and the motion here are this port's, written to show what the texts say with the blocks the
//! structures hold. A scene the player can't show faithfully (the motion of a flying contraption, a block this port
//! doesn't draw) is kept short and says so in `adapted`.
//!
//! The builder mirrors Ponder's scene API (`idle`, `showSection`, `overlay.showText`...) so a storyboard reads like
//! one; [`Story::scene_json`] writes the rows the scene player decodes (`archive::decode`), in the same form as the
//! port's translated Create scenes (`tools/ponder_storyboards.json`).

mod aero_hot_air;
mod aero_propellers;
mod aeronautics;
mod offroad;
mod sim_kinetics;
mod sim_motion;
mod sim_physics;
mod sim_redstone;
mod sim_sensors;

use crate::Pos;

pub type V3 = [f32; 3];

/// Every scene the mods' language files name: the namespace, the scene's key and how many captions (`text_N`) it
/// has. The set the stories must cover, one each (`tests::every_scene_in_the_language_has_one_story`).
pub const LANG_SCENES: &[(&str, &str, u32)] = &[
    ("simulated", "altitude_sensor_into", 6),
    ("simulated", "analog_transmission", 9),
    ("simulated", "auger_shaft_extracting", 4),
    ("simulated", "auger_shaft_intro", 7),
    ("simulated", "directional_gearshift", 4),
    ("simulated", "directional_receiver", 5),
    ("simulated", "docking_connector", 8),
    ("simulated", "gimbal_sensor_intro", 5),
    ("simulated", "honey_glue_intro", 7),
    ("simulated", "honey_glue_super_glue", 5),
    ("simulated", "laser_pointer", 8),
    ("simulated", "modulating_receiver", 8),
    ("simulated", "navigation_table", 5),
    ("simulated", "nozzle", 3),
    ("simulated", "optical_sensor", 6),
    ("simulated", "physics_assembler_block_properties", 6),
    ("simulated", "physics_assembler_intro", 6),
    ("simulated", "physics_assembler_simulated_contraptions", 1),
    ("simulated", "physics_assembler_sub_level_splitting", 2),
    ("simulated", "portable_engine", 4),
    ("simulated", "redstone_accumulator", 5),
    ("simulated", "redstone_inductor", 3),
    ("simulated", "redstone_magnet", 4),
    ("simulated", "rope_connections", 2),
    ("simulated", "rope_intro", 4),
    ("simulated", "steering_wheel_comparator", 3),
    ("simulated", "steering_wheel_intro", 7),
    ("simulated", "swivel_bearing_intro", 3),
    ("simulated", "swivel_bearing_passthrough", 2),
    ("simulated", "swivel_bearing_unlocking", 3),
    ("simulated", "symmetric_sail", 14),
    ("simulated", "symmetric_sail_windmill", 3),
    ("simulated", "throttle_lever", 3),
    ("simulated", "torsion_spring", 6),
    ("simulated", "velocity_sensor", 5),
    ("aeronautics", "burner_pressure", 5),
    ("aeronautics", "envelope", 6),
    ("aeronautics", "gyro_pressure", 5),
    ("aeronautics", "gyroscopic_propeller_bearing_island", 2),
    ("aeronautics", "gyroscopic_propeller_bearing_redstone", 2),
    ("aeronautics", "gyroscopic_propeller_bearing_stabilize", 3),
    ("aeronautics", "hot_air_burner", 7),
    ("aeronautics", "levitite", 6),
    ("aeronautics", "levitite_blend", 7),
    ("aeronautics", "miniprop_pressure", 3),
    ("aeronautics", "mounted_potato_cannon", 6),
    ("aeronautics", "propeller_bearing_size", 3),
    ("aeronautics", "propeller_bearing_thrust", 7),
    ("aeronautics", "propeller_pressure", 3),
    ("aeronautics", "steam_vent", 9),
    ("aeronautics", "vent_pressure", 5),
    ("offroad", "borehead_bearing_efficiency", 2),
    ("offroad", "borehead_bearing_excavating", 1),
    ("offroad", "borehead_bearing_intro", 9),
];

/// A Ponder tag of the mods: its language keys are `<ns>.ponder.tag.<id>` and `.description`. Which items each
/// holds is from the mods' data tags where there is one, else chosen here from the tag's description (`assumed`,
/// docs/airships.md).
pub struct Tag {
    pub ns: &'static str,
    pub id: &'static str,
    pub icon: &'static str,
    pub items: &'static [&'static str],
}

impl Tag {
    /// The id the scene player keys the tag by: namespaced, so it can't meet one of Create's.
    pub fn key(&self) -> String {
        format!("{}:{}", self.ns, self.id)
    }

    pub fn title_key(&self) -> String {
        format!("{}.ponder.tag.{}", self.ns, self.id)
    }

    pub fn description_key(&self) -> String {
        format!("{}.ponder.tag.{}.description", self.ns, self.id)
    }
}

pub const TAGS: &[Tag] = &[
    // `#aeronautics:levitite_breakable` (data): the blocks a crystallizing blend breaks.
    Tag {
        ns: "aeronautics",
        id: "levitite_breakable",
        icon: "aeronautics:levitite",
        items: &["minecraft:clay", "minecraft:mud", "minecraft:packed_mud", "minecraft:coarse_dirt"],
    },
    // `#simulated:rotate_with_nav_arrow` (data): what a Navigation Table takes as its target.
    Tag {
        ns: "simulated",
        id: "navigation_items",
        icon: "simulated:navigation_table",
        items: &["simulated:redstone_magnet", "minecraft:compass", "minecraft:recovery_compass"],
    },
    // "Components which have unique physics behavior or interactions": chosen here (assumed).
    Tag {
        ns: "simulated",
        id: "physics_behavior",
        icon: "simulated:physics_assembler",
        items: &[
            "simulated:physics_assembler",
            "simulated:honey_glue",
            "aeronautics:levitite",
            "simulated:docking_connector",
            "simulated:rope_connector",
            "simulated:swivel_bearing",
            "simulated:spring",
            "simulated:torsion_spring",
            "simulated:white_symmetric_sail",
        ],
    },
    // "Components which provide dynamic information about the world around them": chosen here (assumed).
    Tag {
        ns: "simulated",
        id: "physics_sensors",
        icon: "simulated:altitude_sensor",
        items: &[
            "simulated:altitude_sensor",
            "simulated:gimbal_sensor",
            "simulated:velocity_sensor",
            "simulated:navigation_table",
            "simulated:optical_sensor",
            "simulated:laser_pointer",
            "simulated:laser_sensor",
        ],
    },
    // "Components which produce thrust on Simulated Contraptions": chosen here (assumed).
    Tag {
        ns: "simulated",
        id: "thrust_blocks",
        icon: "aeronautics:propeller_bearing",
        items: &[
            "aeronautics:propeller_bearing",
            "aeronautics:gyroscopic_propeller_bearing",
            "aeronautics:andesite_propeller",
            "aeronautics:wooden_propeller",
            "aeronautics:smart_propeller",
            "create:nozzle",
            "simulated:white_symmetric_sail",
        ],
    },
];

/// Every story, in the order the library lists them.
pub fn stories() -> Vec<Story> {
    let mut all = Vec::new();
    all.extend(aeronautics::stories());
    all.extend(aero_hot_air::stories());
    all.extend(aero_propellers::stories());
    all.extend(sim_physics::stories());
    all.extend(sim_motion::stories());
    all.extend(sim_kinetics::stories());
    all.extend(sim_redstone::stories());
    all.extend(sim_sensors::stories());
    all.extend(offroad::stories());
    all
}

/// The way blocks come in or go out, as Ponder's `Direction` argument: `Down` falls into place from above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Face {
    pub const fn vector(self) -> Pos {
        match self {
            Face::Down => [0, -1, 0],
            Face::Up => [0, 1, 0],
            Face::North => [0, 0, -1],
            Face::South => [0, 0, 1],
            Face::West => [-1, 0, 0],
            Face::East => [1, 0, 0],
        }
    }
}

/// Ponder's palette for outlines and lines (`archive::decode` knows these names).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    White,
    Red,
    Green,
    Blue,
    Input,
    Output,
}

impl Color {
    const fn name(self) -> &'static str {
        match self {
            Color::White => "white",
            Color::Red => "red",
            Color::Green => "green",
            Color::Blue => "blue",
            Color::Input => "input",
            Color::Output => "output",
        }
    }
}

/// A particle the scene player draws (`ponder_particles::Kind::from_name`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Particle {
    Smoke,
    Redstone,
    Terrain,
    Honey,
    Slime,
    Item,
}

impl Particle {
    const fn name(self) -> &'static str {
        match self {
            Particle::Smoke => "smoke",
            Particle::Redstone => "redstone",
            Particle::Terrain => "terrain",
            Particle::Honey => "honey",
            Particle::Slime => "slime",
            Particle::Item => "item",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Blocks appear (into section 0, the scene, or an independent section that can move), coming from `from`.
    Show { section: u32, at: Vec<Pos>, from: Option<Face> },
    Hide { at: Vec<Pos>, to: Option<Face> },
    HideSection { section: u32, to: Option<Face> },
    /// A section moves by this many blocks over `ticks`.
    Move { section: u32, by: V3, ticks: u32 },
    /// A section turns by these degrees about x, y and z over `ticks`, about its pivot.
    Rotate { section: u32, by: V3, ticks: u32 },
    Pivot { section: u32, at: V3 },
    /// Kinetic blocks turn at this many rpm from now.
    Speed { at: Vec<Pos>, rpm: f32 },
    /// Blocks become this state (`minecraft:air` removes them).
    Block { at: Vec<Pos>, id: &'static str, props: Vec<(&'static str, &'static str)> },
    /// Blocks go back to what the structure holds.
    Restore { at: Vec<Pos> },
    /// A block breaks: its crumbs fly (the block itself goes with a `Block` to air).
    Destroy { at: Pos },
    /// A block's `powered` flips (a lever pulled, a lamp lit).
    Toggle { at: Vec<Pos> },
    /// Caption `text_<text>` for `ticks`, pointing at `target` when there is one.
    Caption { text: u32, ticks: u32, target: Option<V3> },
    Outline { from: V3, to: V3, color: Color, ticks: u32 },
    Line { from: V3, to: V3, color: Color, ticks: u32 },
    /// The hint that the player clicks here.
    Control { at: V3, ticks: u32 },
    Particles { kind: Particle, at: V3, motion: V3, within: bool, rate: f32, ticks: u32 },
    /// An item entity: where, its motion and how long it stays.
    Item { id: &'static str, at: V3, motion: V3, life: u32 },
    /// The camera turns about the vertical by this many degrees.
    Yaw(f32),
    /// A key frame the timeline marks.
    Marker,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub tick: u32,
    pub op: Op,
}

/// One scene: what it is about and its storyboard.
#[derive(Clone, Debug)]
pub struct Story {
    pub ns: &'static str,
    pub key: &'static str,
    /// The structure file's path under `assets/<ns>/ponder/`, without `.nbt`.
    pub structure: &'static str,
    /// The structure's size, as its file says: every position the storyboard names lies inside.
    pub size: Pos,
    pub items: Vec<&'static str>,
    pub tags: Vec<&'static str>,
    /// Why the scene isn't the mods' own, when it can't be (docs/airships.md lists them).
    pub adapted: Option<&'static str>,
    /// The base plate: its corner (x, z) and its span.
    pub bounds: [i32; 3],
    pub scale: f32,
    /// How far the view sits below the plate's top, in blocks (`setSceneOffsetY`).
    pub offset: f32,
    pub events: Vec<Event>,
    cursor: u32,
    next_text: u32,
    next_section: u32,
}

impl Story {
    pub fn new(ns: &'static str, key: &'static str, structure: &'static str, size: Pos) -> Self {
        Self {
            ns,
            key,
            structure,
            size,
            items: Vec::new(),
            tags: Vec::new(),
            adapted: None,
            bounds: [0, 0, size[0].max(size[2])],
            scale: 1.0,
            offset: 0.0,
            events: Vec::new(),
            cursor: 0,
            next_text: 1,
            next_section: 1,
        }
    }

    pub fn items(mut self, items: &[&'static str]) -> Self {
        self.items = items.to_vec();
        self
    }

    /// The tags by their namespaced id (`simulated:physics_sensors`).
    pub fn tags(mut self, tags: &[&'static str]) -> Self {
        self.tags = tags.to_vec();
        self
    }

    pub fn adapted(mut self, why: &'static str) -> Self {
        self.adapted = Some(why);
        self
    }

    pub fn plate(mut self, x: i32, z: i32, span: i32) -> Self {
        self.bounds = [x, z, span];
        self
    }

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    pub fn header_key(&self) -> String {
        format!("{}.ponder.{}.header", self.ns, self.key)
    }

    pub fn text_key(&self, text: u32) -> String {
        format!("{}.ponder.{}.text_{text}", self.ns, self.key)
    }

    /// The tick the next instruction lands on.
    pub fn now(&self) -> u32 {
        self.cursor
    }

    fn push(&mut self, op: Op) -> &mut Self {
        self.events.push(Event { tick: self.cursor, op });
        self
    }

    // --- selections --------------------------------------------------------------------------------------------

    /// One block.
    pub fn at(x: i32, y: i32, z: i32) -> Vec<Pos> {
        vec![[x, y, z]]
    }

    /// Every block of the box between two corners, both included (`util.select.fromTo`).
    pub fn cuboid(a: Pos, b: Pos) -> Vec<Pos> {
        let (lo, hi) = (std::array::from_fn::<i32, 3, _>(|i| a[i].min(b[i])), std::array::from_fn::<i32, 3, _>(|i| a[i].max(b[i])));
        let mut all = Vec::new();
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    all.push([x, y, z]);
                }
            }
        }
        all
    }

    /// The structure's whole layer `y` (`util.select.layer`).
    pub fn layer(&self, y: i32) -> Vec<Pos> {
        Self::cuboid([0, y, 0], [self.size[0] - 1, y, self.size[2] - 1])
    }

    /// The structure's layers from `y` up, `height` of them (`util.select.layersFrom` when it runs to the top).
    pub fn layers(&self, y: i32, height: i32) -> Vec<Pos> {
        Self::cuboid([0, y, 0], [self.size[0] - 1, y + height - 1, self.size[2] - 1])
    }

    /// The structure's layers from `y` to its top.
    pub fn layers_from(&self, y: i32) -> Vec<Pos> {
        self.layers(y, self.size[1] - y)
    }

    // --- time --------------------------------------------------------------------------------------------------

    pub fn idle(&mut self, ticks: u32) -> &mut Self {
        self.cursor += ticks;
        self
    }

    pub fn idle_seconds(&mut self, seconds: u32) -> &mut Self {
        self.idle(seconds * 20)
    }

    /// A key frame here (`attachKeyFrame`).
    pub fn marker(&mut self) -> &mut Self {
        self.push(Op::Marker)
    }

    // --- the world ---------------------------------------------------------------------------------------------

    /// `showBasePlate`: layer 0 rises into place.
    pub fn base_plate(&mut self) -> &mut Self {
        let plate = self.layer(0);
        self.show(plate, Face::Up)
    }

    /// `showSection`: blocks join the scene.
    pub fn show(&mut self, at: Vec<Pos>, from: Face) -> &mut Self {
        self.push(Op::Show { section: 0, at, from: Some(from) })
    }

    /// `showIndependentSection`: blocks come in as a section of their own, which can move. Its link is returned.
    pub fn show_independent(&mut self, at: Vec<Pos>, from: Face) -> u32 {
        let section = self.next_section;
        self.next_section += 1;
        self.push(Op::Show { section, at, from: Some(from) });
        section
    }

    /// `showSectionAndMerge`: blocks come in and join an independent section already shown.
    pub fn show_merge(&mut self, at: Vec<Pos>, from: Face, section: u32) -> &mut Self {
        self.push(Op::Show { section, at, from: Some(from) })
    }

    /// `makeSectionIndependent`: shown blocks become a section of their own, in place. Its link is returned.
    pub fn make_independent(&mut self, at: Vec<Pos>) -> u32 {
        let section = self.next_section;
        self.next_section += 1;
        self.push(Op::Hide { at: at.clone(), to: None });
        self.push(Op::Show { section, at, from: None });
        section
    }

    pub fn hide(&mut self, at: Vec<Pos>, to: Face) -> &mut Self {
        self.push(Op::Hide { at, to: Some(to) })
    }

    pub fn hide_section(&mut self, section: u32, to: Face) -> &mut Self {
        self.push(Op::HideSection { section, to: Some(to) })
    }

    pub fn move_section(&mut self, section: u32, by: V3, ticks: u32) -> &mut Self {
        self.push(Op::Move { section, by, ticks })
    }

    pub fn rotate_section(&mut self, section: u32, by: V3, ticks: u32) -> &mut Self {
        self.push(Op::Rotate { section, by, ticks })
    }

    /// `configureCenterOfRotation`.
    pub fn pivot(&mut self, section: u32, at: V3) -> &mut Self {
        self.push(Op::Pivot { section, at })
    }

    /// `setKineticSpeed`.
    pub fn speed(&mut self, at: Vec<Pos>, rpm: f32) -> &mut Self {
        self.push(Op::Speed { at, rpm })
    }

    /// `setBlocks`: these blocks become `id` with `props` (the rest of its state as the game's default).
    pub fn set_block(&mut self, at: Vec<Pos>, id: &'static str, props: &[(&'static str, &'static str)]) -> &mut Self {
        self.push(Op::Block { at, id, props: props.to_vec() })
    }

    /// Back to what the structure holds.
    pub fn restore(&mut self, at: Vec<Pos>) -> &mut Self {
        self.push(Op::Restore { at })
    }

    /// `destroyBlock`: the block breaks with its crumbs.
    pub fn destroy(&mut self, at: Pos) -> &mut Self {
        self.push(Op::Destroy { at });
        self.push(Op::Block { at: vec![at], id: "minecraft:air", props: Vec::new() })
    }

    /// `toggleRedstonePower`: `powered` flips on these blocks.
    pub fn toggle(&mut self, at: Vec<Pos>) -> &mut Self {
        self.push(Op::Toggle { at })
    }

    // --- the overlay -------------------------------------------------------------------------------------------

    /// `overlay.showText(ticks)`: the next caption (`text_1`, `text_2`...), not pointing anywhere.
    pub fn text(&mut self, ticks: u32) -> &mut Self {
        let text = self.next_text;
        self.next_text += 1;
        self.push(Op::Caption { text, ticks, target: None })
    }

    /// `overlay.showText(ticks).pointAt(target).placeNearTarget()`: the next caption, pointing at `target`.
    pub fn text_at(&mut self, ticks: u32, target: V3) -> &mut Self {
        let text = self.next_text;
        self.next_text += 1;
        self.push(Op::Caption { text, ticks, target: Some(target) })
    }

    /// A box outline from corner to corner, in blocks.
    pub fn outline(&mut self, from: V3, to: V3, color: Color, ticks: u32) -> &mut Self {
        self.push(Op::Outline { from, to, color, ticks })
    }

    /// The outline round a selection's bounding box (`overlay.showOutline`).
    pub fn outline_blocks(&mut self, at: &[Pos], color: Color, ticks: u32) -> &mut Self {
        let lo = std::array::from_fn(|i| at.iter().map(|p| p[i]).min().unwrap_or(0) as f32);
        let hi = std::array::from_fn(|i| at.iter().map(|p| p[i] + 1).max().unwrap_or(1) as f32);
        self.outline(lo, hi, color, ticks)
    }

    pub fn line(&mut self, from: V3, to: V3, color: Color, ticks: u32) -> &mut Self {
        self.push(Op::Line { from, to, color, ticks })
    }

    /// `overlay.showControls`: a click here.
    pub fn control(&mut self, at: V3, ticks: u32) -> &mut Self {
        self.push(Op::Control { at, ticks })
    }

    /// `effects.emitParticles`: `rate` a tick for `ticks`, at `at` (within its block's space when `within`).
    pub fn particles(&mut self, kind: Particle, at: V3, motion: V3, within: bool, rate: f32, ticks: u32) -> &mut Self {
        self.push(Op::Particles { kind, at, motion, within, rate, ticks })
    }

    /// `world.createItemEntity`.
    pub fn item(&mut self, id: &'static str, at: V3, motion: V3, life: u32) -> &mut Self {
        self.push(Op::Item { id, at, motion, life })
    }

    /// `rotateCameraY`.
    pub fn yaw(&mut self, degrees: f32) -> &mut Self {
        self.push(Op::Yaw(degrees))
    }

    // --- the scene file ----------------------------------------------------------------------------------------

    /// When the scene ends: after its last instruction, its last caption and its last overlay.
    pub fn duration(&self) -> u32 {
        let ends = self.events.iter().map(|event| {
            event.tick
                + match &event.op {
                    Op::Caption { ticks, .. }
                    | Op::Outline { ticks, .. }
                    | Op::Line { ticks, .. }
                    | Op::Control { ticks, .. }
                    | Op::Move { ticks, .. }
                    | Op::Rotate { ticks, .. }
                    | Op::Particles { ticks, .. } => *ticks,
                    _ => 0,
                }
        });
        ends.chain(std::iter::once(self.cursor)).max().unwrap_or(0).max(80)
    }

    /// The scene file the player reads (`archive::SceneFile`): the structure as `<ns>:<path>`, the plate, the scale,
    /// and a row an instruction (`archive::decode`); captions name their language key.
    pub fn scene_json(&self) -> String {
        let rows: Vec<String> = self.events.iter().map(|event| self.row(event)).collect();
        format!(
            "{{\"structure\":\"{}:{}\",\"bounds\":{},\"scale\":{},\"offset\":{},\"duration\":{},\"events\":[{}]}}",
            self.ns,
            self.structure,
            ints(&self.bounds),
            num(self.scale),
            num(self.offset),
            self.duration(),
            rows.join(",")
        )
    }

    fn row(&self, event: &Event) -> String {
        let tick = event.tick;
        let face = |face: &Option<Face>| face.map_or("null".to_owned(), |f| ints(&f.vector()));
        let body = match &event.op {
            Op::Show { section, at, from } => format!("\"show\",{section},{},{}", positions(at), face(from)),
            Op::Hide { at, to } => format!("\"hide\",{},{}", positions(at), face(to)),
            Op::HideSection { section, to } => format!("\"hide_section\",{section},{}", face(to)),
            Op::Move { section, by, ticks } => format!("\"move\",{section},{},{ticks}", floats(by)),
            Op::Rotate { section, by, ticks } => format!("\"rotate\",{section},{},{ticks}", floats(by)),
            Op::Pivot { section, at } => format!("\"pivot\",{section},{}", floats(at)),
            Op::Speed { at, rpm } => format!("\"speed\",{},{}", positions(at), num(*rpm)),
            Op::Block { at, id, props } => {
                let props: Vec<String> = props.iter().map(|(k, v)| format!("\"{k}\":\"{v}\"")).collect();
                format!("\"block\",{},\"{id}\",{{{}}}", positions(at), props.join(","))
            }
            Op::Restore { at } => format!("\"restore\",{}", positions(at)),
            Op::Destroy { at } => format!("\"destroy\",{}", ints(at)),
            Op::Toggle { at } => format!("\"toggle\",{}", positions(at)),
            Op::Caption { text, ticks, target } => {
                let style = target.map_or("{}".to_owned(), |t| format!("{{\"near\":true,\"target\":{}}}", floats(&t)));
                format!("\"caption\",\"{}\",{ticks},{style}", self.text_key(*text))
            }
            Op::Outline { from, to, color, ticks } => {
                format!("\"outline\",{},{},\"{}\",{ticks}", floats(from), floats(to), color.name())
            }
            Op::Line { from, to, color, ticks } => {
                format!("\"line\",{},{},\"{}\",{ticks}", floats(from), floats(to), color.name())
            }
            Op::Control { at, ticks } => format!("\"control\",{},{ticks}", floats(at)),
            Op::Particles { kind, at, motion, within, rate, ticks } => format!(
                "\"particles\",\"{}\",{},{},{within},{},{ticks}",
                kind.name(),
                floats(at),
                floats(motion),
                num(*rate)
            ),
            Op::Item { id, at, motion, life } => format!("\"item\",\"{id}\",{},{},{life}", floats(at), floats(motion)),
            Op::Yaw(degrees) => format!("\"yaw\",{}", num(*degrees)),
            Op::Marker => "\"marker\"".to_owned(),
        };
        format!("[{tick},{body}]")
    }
}

/// A float as JSON: Rust writes a whole one without its point, which JSON reads as the same number.
fn num(value: f32) -> String {
    if value.is_finite() { format!("{value}") } else { "0".to_owned() }
}

fn ints(values: &[i32; 3]) -> String {
    format!("[{},{},{}]", values[0], values[1], values[2])
}

fn floats(values: &V3) -> String {
    format!("[{},{},{}]", num(values[0]), num(values[1]), num(values[2]))
}

fn positions(at: &[Pos]) -> String {
    let all: Vec<String> = at.iter().map(ints).collect();
    format!("[{}]", all.join(","))
}

/// A block's centre, for pointing at it.
pub fn centre(x: i32, y: i32, z: i32) -> V3 {
    [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5]
}

/// A block's top face, for pointing at it.
pub fn top(x: i32, y: i32, z: i32) -> V3 {
    [x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn inside(story: &Story, pos: Pos) -> bool {
        (0..3).all(|i| pos[i] >= 0 && pos[i] < story.size[i])
    }

    /// A point an overlay names may sit a little outside the structure (a caption pointing at a face's edge).
    fn near(story: &Story, point: V3) -> bool {
        (0..3).all(|i| point[i] >= -2.0 && point[i] <= story.size[i] as f32 + 2.0)
    }

    #[test]
    fn every_scene_in_the_language_has_one_story() {
        let mut seen = BTreeSet::new();
        for story in stories() {
            assert!(seen.insert((story.ns, story.key)), "{}:{} twice", story.ns, story.key);
            assert!(
                LANG_SCENES.iter().any(|(ns, key, _)| (*ns, *key) == (story.ns, story.key)),
                "{}:{} is not a scene of the language",
                story.ns,
                story.key
            );
        }
        for (ns, key, _) in LANG_SCENES {
            assert!(seen.contains(&(*ns, *key)), "no story for {ns}:{key}");
        }
    }

    #[test]
    fn every_caption_of_a_scene_is_shown_once_in_order() {
        for story in stories() {
            let (_, _, count) = LANG_SCENES.iter().find(|(ns, key, _)| (*ns, *key) == (story.ns, story.key)).unwrap();
            let captions: Vec<(u32, u32)> = story
                .events
                .iter()
                .filter_map(|e| match e.op {
                    Op::Caption { text, .. } => Some((e.tick, text)),
                    _ => None,
                })
                .collect();
            let texts: Vec<u32> = captions.iter().map(|(_, text)| *text).collect();
            assert_eq!(texts, (1..=*count).collect::<Vec<_>>(), "{}", story.key);
            assert!(captions.windows(2).all(|w| w[0].0 < w[1].0), "{}: two captions at once", story.key);
        }
    }

    #[test]
    fn a_story_begins_at_its_first_tick_and_moves_forwards() {
        for story in stories() {
            assert!(story.events.windows(2).all(|w| w[0].tick <= w[1].tick), "{}", story.key);
            assert!(story.events.iter().any(|e| matches!(e.op, Op::Show { .. })), "{} shows nothing", story.key);
            assert!(story.duration() >= story.events.last().map_or(0, |e| e.tick), "{}", story.key);
            // A scene the player can sit through: Create's longest are about a minute and a half.
            assert!(story.duration() <= 20 * 120, "{} runs {} ticks", story.key, story.duration());
        }
    }

    #[test]
    fn every_block_a_story_names_is_in_its_structure() {
        for story in stories() {
            for event in &story.events {
                let named: Vec<Pos> = match &event.op {
                    Op::Show { at, .. }
                    | Op::Hide { at, .. }
                    | Op::Speed { at, .. }
                    | Op::Block { at, .. }
                    | Op::Restore { at }
                    | Op::Toggle { at } => at.clone(),
                    Op::Destroy { at } => vec![*at],
                    _ => Vec::new(),
                };
                for pos in named {
                    assert!(inside(&story, pos), "{}: {pos:?} is outside its {:?} structure", story.key, story.size);
                }
                let points: Vec<V3> = match &event.op {
                    Op::Caption { target: Some(t), .. } => vec![*t],
                    Op::Outline { from, to, .. } | Op::Line { from, to, .. } => vec![*from, *to],
                    Op::Control { at, .. } | Op::Particles { at, .. } | Op::Item { at, .. } => vec![*at],
                    _ => Vec::new(),
                };
                for point in points {
                    assert!(near(&story, point), "{}: {point:?} is far outside its structure", story.key);
                }
            }
        }
    }

    #[test]
    fn a_section_moves_only_once_it_is_shown_and_until_it_is_hidden() {
        for story in stories() {
            let mut live = BTreeSet::new();
            for event in &story.events {
                match &event.op {
                    Op::Show { section, .. } if *section != 0 => {
                        live.insert(*section);
                    }
                    Op::Move { section, .. } | Op::Rotate { section, .. } | Op::Pivot { section, .. } => {
                        assert!(live.contains(section), "{}: section {section} moves before it is shown", story.key)
                    }
                    Op::HideSection { section, .. } => {
                        assert!(live.remove(section), "{}: section {section} hidden twice", story.key)
                    }
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn items_and_tags_are_known() {
        let tags: BTreeSet<String> = TAGS.iter().map(Tag::key).collect();
        let mut by_item = BTreeMap::<&str, usize>::new();
        for story in stories() {
            assert!(!story.items.is_empty(), "{} has no item", story.key);
            for item in &story.items {
                assert!(item.contains(':'), "{item}");
                *by_item.entry(item).or_default() += 1;
            }
            for tag in &story.tags {
                assert!(tags.contains(*tag), "{}: unknown tag {tag}", story.key);
            }
        }
        for tag in TAGS {
            assert!(!tag.items.is_empty());
            assert!(tag.title_key().ends_with(tag.id) && tag.description_key().ends_with(".description"));
        }
        // The blocks the brief names have a scene each.
        for item in [
            "aeronautics:levitite",
            "aeronautics:levitite_blend_bucket",
            "aeronautics:propeller_bearing",
            "simulated:physics_assembler",
            "simulated:swivel_bearing",
            "simulated:altitude_sensor",
        ] {
            assert!(by_item.contains_key(item), "{item} has no scene");
        }
    }

    #[test]
    fn the_scene_file_names_the_structure_and_each_caption_key() {
        let mut story = Story::new("aeronautics", "levitite_blend", "levitite/blend", [7, 6, 7]);
        story.base_plate();
        story.idle(10).text_at(60, top(3, 1, 3)).idle(70).marker();
        let section = story.show_independent(Story::at(3, 1, 3), Face::Down);
        story.move_section(section, [0.0, 1.5, 0.0], 20);
        let json = story.scene_json();
        assert!(json.starts_with("{\"structure\":\"aeronautics:levitite/blend\",\"bounds\":[0,0,7],\"scale\":1,\"offset\":0"));
        assert!(json.contains("[10,\"caption\",\"aeronautics.ponder.levitite_blend.text_1\",60,{\"near\":true,\"target\":[3.5,2,3.5]}]"));
        assert!(json.contains("[80,\"show\",1,[[3,1,3]],[0,-1,0]]"));
        assert!(json.contains("[80,\"move\",1,[0,1.5,0],20]"));
        assert!(json.contains("[80,\"marker\"]"));
        assert_eq!(json.matches('[').count(), json.matches(']').count());
        assert_eq!(json.matches('{').count(), json.matches('}').count());
    }

    #[test]
    fn selections_cover_the_box_between_two_corners() {
        assert_eq!(Story::cuboid([1, 0, 2], [0, 0, 3]).len(), 4);
        let story = Story::new("simulated", "x", "x", [3, 2, 4]);
        assert_eq!(story.layer(1).len(), 12);
        assert_eq!(story.layers_from(0).len(), 24);
        assert!(story.layer(1).iter().all(|p| p[1] == 1));
    }

    #[test]
    fn destroying_a_block_breaks_it_and_removes_it() {
        let mut story = Story::new("aeronautics", "x", "x", [3, 3, 3]);
        story.destroy([1, 1, 1]);
        assert_eq!(story.events.len(), 2);
        assert!(matches!(&story.events[1].op, Op::Block { id: "minecraft:air", .. }));
    }
}
