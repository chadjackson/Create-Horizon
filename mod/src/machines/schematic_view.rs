//! What the client draws for the schematic items (`SchematicRenderer`, `SchematicHandler.render`,
//! `AABBOutline`, `SchematicAndQuillHandler.tick`): the hologram of a positioned Schematic in hand,
//! the box where an unpositioned one would go, and the Schematic and Quill's selection. The server
//! tells the client what the player holds (`schematic.rs`, channel `create:schematic`); the client
//! reads the file from its own `schematics/` folder.
//!
//! Known differences from Create, for the README:
//! - The hologram is **translucent boxes in each block's map colour** (`world_primitives` draws
//!   lines, boxes and text, not block models, and a mod can't draw a model in the world without a
//!   block entity), so stairs and slabs are shown as their bounding box and nothing is textured. A
//!   block hidden behind its neighbours is left out, the nearest 12,000 within 64 blocks are drawn,
//!   and the outline is Create's blue.
//! - The selection and the box a Schematic would take are plain blue outlines, with no checkered
//!   faces or face highlight.

use std::sync::{Arc, Mutex};

use create_kinetics::rules::contraption::State;
use create_kinetics::rules::contraption_facts::REPLACEABLE;
use create_kinetics::rules::map_color;
use create_kinetics::rules::schematic_printer::Layout;
use create_kinetics::rules::schematic_transform::{Mirror, Rotation, Transformation, transform_pos};
use crate::compat::{
    Adapter, Hooks, Host, NetFromServerEvent, WorldPrimitivesEvent,
    serde_json::{self, Value},
};

use crate::solid::shapes;
use mod_api::HostBlockStates;

use super::{schematic as items, schematic_files as files};

/// Create's `0x6886c5` outline.
const BLUE: u32 = 0xFF68_86C5;
/// Hologram boxes: the block's colour at about half strength.
const ALPHA: u32 = 0x78;
/// The most boxes drawn in a frame, and how far from the camera.
const MAX_BOXES: usize = 12_000;
const RANGE: f64 = 64.0;

/// A block with no map colour, or one the client doesn't know.
const GREY: u32 = 0x0090_9090;

struct View;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(View)
}

/// One block of the hologram, in world coordinates.
#[derive(Clone, Copy)]
struct Cell {
    min: [f64; 3],
    max: [f64; 3],
    colour: u32,
}

struct Hologram {
    file: String,
    cells: Vec<Cell>,
    outline: ([f64; 3], [f64; 3]),
}

#[derive(Clone, Debug, PartialEq)]
struct Spec {
    file: String,
    deployed: bool,
    anchor: [i32; 3],
    rotation: Rotation,
    mirror: Mirror,
    bounds: [i32; 3],
}

#[derive(Default)]
struct Shown {
    spec: Option<Spec>,
    /// The spec changed: `client_tick` builds its hologram.
    stale: bool,
    hologram: Option<Arc<Hologram>>,
    selection: Option<([i32; 3], Option<[i32; 3]>)>,
}

static STATE: Mutex<Shown> = Mutex::new(Shown { spec: None, stale: false, hologram: None, selection: None });

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn triple(value: Option<&Value>) -> Option<[i32; 3]> {
    let list = value?.as_array()?;
    Some([list.first()?.as_i64()? as i32, list.get(1)?.as_i64()? as i32, list.get(2)?.as_i64()? as i32])
}

fn spec_of(value: &Value) -> Option<Spec> {
    Some(Spec {
        file: value.get("file")?.as_str()?.to_owned(),
        deployed: value.get("deployed")?.as_bool()?,
        anchor: triple(value.get("anchor"))?,
        rotation: Rotation::from_name(value.get("rotation")?.as_str()?)?,
        mirror: Mirror::from_name(value.get("mirror")?.as_str()?)?,
        bounds: triple(value.get("bounds"))?,
    })
}

/// What a block looks like to the hologram.
#[derive(Clone)]
struct Look {
    colour: u32,
    /// Block-local box of what it fills (`None`: invisible).
    shape: Option<[f64; 6]>,
    full: bool,
}

/// Blocks with nothing to see (`RenderShape.INVISIBLE`).
const INVISIBLE: [&str; 4] =
    ["minecraft:barrier", "minecraft:light", "minecraft:moving_piston", "minecraft:structure_void"];

/// What a state draws as: its map colour and the box round its outline.
fn look_of(name: &str, map_colour: Option<u8>, outline: &[[f64; 6]]) -> Look {
    if INVISIBLE.contains(&name) {
        return Look { colour: 0, shape: None, full: false };
    }
    let colour = map_colour.and_then(map_color::rgb).unwrap_or(GREY);
    if outline.is_empty() {
        // Water and the like have no outline: a small box in the middle.
        return Look { colour, shape: Some([0.3, 0.0, 0.3, 0.7, 0.6, 0.7]), full: false };
    }
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for b in outline {
        for i in 0..3 {
            lo[i] = lo[i].min(b[i]);
            hi[i] = hi[i].max(b[i + 3]);
        }
    }
    let full = outline.len() == 1 && lo == [0.0; 3] && hi == [1.0; 3];
    Look { colour, shape: Some([lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]]), full }
}

/// The looks of the states a schematic uses, by the state's text, asked of the game once each.
fn looks<'a>(
    host: &dyn mod_api::ClientHost,
    states: impl Iterator<Item = &'a State>,
) -> std::collections::HashMap<String, Look> {
    let mut table = std::collections::HashMap::new();
    for state in states {
        if state.is_air() {
            continue;
        }
        table.entry(shapes::text(state)).or_insert_with_key(|text| {
            let id = host.block_state_id(text).or_else(|| host.block_state_id(&state.name));
            match id {
                Some(id) => look_of(
                    &state.name,
                    host.block_states().map_color(id),
                    &host.state_outline(id).unwrap_or_default(),
                ),
                // A block the client doesn't know: a grey cube.
                None => Look { colour: GREY, shape: Some([0.0, 0.0, 0.0, 1.0, 1.0, 1.0]), full: false },
            }
        });
    }
    table
}

/// Builds the hologram of a Schematic positioned since the last tick: the looks need the new API's client host, which
/// the message from the server doesn't come with.
pub fn client_tick(host: &dyn mod_api::ClientHost) {
    let spec = {
        let mut state = lock(&STATE);
        if !std::mem::take(&mut state.stale) {
            return;
        }
        state.spec.clone()
    };
    // Only a positioned Schematic has a hologram to build.
    let hologram = spec.as_ref().filter(|spec| spec.deployed).and_then(|spec| build(host, spec)).map(Arc::new);
    lock(&STATE).hologram = hologram;
}

fn build(host: &dyn mod_api::ClientHost, spec: &Spec) -> Option<Hologram> {
    let template = files::load(&Adapter::Client(host), &spec.file).ok()?;
    let layout = Layout::new(&template, spec.rotation, spec.mirror);
    let states: Vec<_> = layout.positions().map(|rel| (rel, layout.state(rel))).collect();
    let looks = looks(host, states.iter().map(|(_, state)| state));
    let mut full = std::collections::HashSet::new();
    for (rel, state) in &states {
        if looks.get(&shapes::text(state)).is_some_and(|look| look.full) {
            full.insert(*rel);
        }
    }
    let mut cells = Vec::new();
    for (rel, state) in states {
        // Air has no look.
        let Some(look) = looks.get(&shapes::text(&state)) else {
            continue;
        };
        let Some(shape) = look.shape else {
            continue;
        };
        // Hidden inside the schematic: every neighbour is a full block.
        if look.full {
            let hidden = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]]
                .iter()
                .all(|d| full.contains(&[rel[0] + d[0], rel[1] + d[1], rel[2] + d[2]]));
            if hidden {
                continue;
            }
        }
        let at = [
            f64::from(spec.anchor[0] + rel[0]),
            f64::from(spec.anchor[1] + rel[1]),
            f64::from(spec.anchor[2] + rel[2]),
        ];
        // A hair inside the cell so it doesn't fight the block that may stand there.
        const INSET: f64 = 0.01;
        cells.push(Cell {
            min: [at[0] + shape[0] + INSET, at[1] + shape[1] + INSET, at[2] + shape[2] + INSET],
            max: [at[0] + shape[3] - INSET, at[1] + shape[4] - INSET, at[2] + shape[5] - INSET],
            colour: (ALPHA << 24) | (look.colour & 0x00FF_FFFF),
        });
    }
    let b = layout.bounds;
    let outline = (
        [
            f64::from(spec.anchor[0] + b.min[0]),
            f64::from(spec.anchor[1] + b.min[1]),
            f64::from(spec.anchor[2] + b.min[2]),
        ],
        [
            f64::from(spec.anchor[0] + b.max[0] + 1),
            f64::from(spec.anchor[1] + b.max[1] + 1),
            f64::from(spec.anchor[2] + b.max[2] + 1),
        ],
    );
    Some(Hologram { file: spec.file.clone(), cells, outline })
}

/// The block under the cursor and the face it is hit on, from the hit point.
fn hit(host: &dyn Host) -> Option<([i32; 3], [i32; 3])> {
    let (_, hit) = host.view_hit()?;
    let pos = [hit.block_x, hit.block_y, hit.block_z];
    let local = [hit.x - f64::from(pos[0]), hit.y - f64::from(pos[1]), hit.z - f64::from(pos[2])];
    let mut best = (f64::MAX, [0, 1, 0]);
    for axis in 0..3 {
        for (edge, sign) in [(0.0, -1), (1.0, 1)] {
            let distance = (local[axis] - edge).abs();
            if distance < best.0 {
                let mut face = [0; 3];
                face[axis] = sign;
                best = (distance, face);
            }
        }
    }
    Some((pos, best.1))
}

/// Where the cursor would put an unpositioned Schematic: the box it would fill.
fn preview(host: &dyn Host, spec: &Spec) -> Option<([f64; 3], [f64; 3])> {
    let (pos, face) = hit(host)?;
    let replaceable = REPLACEABLE.binary_search(&host.block(pos).as_str()).is_ok();
    let selected = if replaceable { pos } else { [pos[0] + face[0], pos[1] + face[1], pos[2] + face[2]] };
    let mut t = Transformation::new([0; 3], spec.rotation, spec.mirror, spec.bounds);
    t.target = Transformation::deploy_target(selected, spec.bounds);
    let anchor = t.anchor();
    let far = [spec.bounds[0] - 1, spec.bounds[1] - 1, spec.bounds[2] - 1];
    let a = transform_pos([0, 0, 0], spec.mirror, spec.rotation);
    let b = transform_pos(far, spec.mirror, spec.rotation);
    let min = [a[0].min(b[0]), 0, a[2].min(b[2])];
    let max = [a[0].max(b[0]), far[1], a[2].max(b[2])];
    Some((
        [f64::from(anchor[0] + min[0]), f64::from(anchor[1]), f64::from(anchor[2] + min[2])],
        [f64::from(anchor[0] + max[0] + 1), f64::from(anchor[1] + max[1] + 1), f64::from(anchor[2] + max[2] + 1)],
    ))
}

impl Hooks for View {
    fn net_from_server(&self, _: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != items::CHANNEL {
            return;
        }
        let Ok(message) = serde_json::from_slice::<Value>(event.data) else {
            return;
        };
        let spec = message.get("holo").filter(|v| !v.is_null()).and_then(spec_of);
        let selection = message
            .get("sel")
            .filter(|v| !v.is_null())
            .and_then(|v| Some((triple(v.get("a"))?, triple(v.get("b")))));
        let mut state = lock(&STATE);
        if state.spec != spec {
            state.spec = spec;
            state.hologram = None;
            state.stale = true;
        }
        state.selection = selection;
    }

    fn world_primitives(&self, host: &dyn Host, event: &mut WorldPrimitivesEvent<'_>) {
        let state = lock(&STATE);
        let camera = event.camera;
        if let Some((a, b)) = state.selection {
            let (low, high) = match b {
                Some(b) => {
                    let (lo, hi) = super::schematic_world::corners(a, b);
                    (lo, hi)
                }
                None => (a, a),
            };
            event.primitives.box_outline(
                [f64::from(low[0]), f64::from(low[1]), f64::from(low[2])],
                [f64::from(high[0] + 1), f64::from(high[1] + 1), f64::from(high[2] + 1)],
                BLUE,
                2.0,
            );
            // The block the next click would take (`SchematicAndQuillHandler.tick`).
            if let Some((pos, face)) = hit(host) {
                let at = items::picked(host, pos, face);
                event.primitives.box_outline(
                    [f64::from(at[0]), f64::from(at[1]), f64::from(at[2])],
                    [f64::from(at[0] + 1), f64::from(at[1] + 1), f64::from(at[2] + 1)],
                    0x66FF_FFFF,
                    1.0,
                );
            }
        }
        let Some(spec) = state.spec.clone() else {
            return;
        };
        if !spec.deployed {
            if let Some((min, max)) = preview(host, &spec) {
                event.primitives.box_outline(min, max, BLUE, 2.0);
            }
            return;
        }
        let Some(hologram) = state.hologram.clone() else {
            return;
        };
        drop(state);
        event.primitives.box_outline(hologram.outline.0, hologram.outline.1, BLUE, 2.0);
        let mut drawn = 0;
        let limit = RANGE * RANGE;
        for cell in &hologram.cells {
            let centre = [
                (cell.min[0] + cell.max[0]) / 2.0 - camera[0],
                (cell.min[1] + cell.max[1]) / 2.0 - camera[1],
                (cell.min[2] + cell.max[2]) / 2.0 - camera[2],
            ];
            if centre[0] * centre[0] + centre[1] * centre[1] + centre[2] * centre[2] > limit {
                continue;
            }
            event.primitives.filled_box(cell.min, cell.max, cell.colour);
            drawn += 1;
            if drawn >= MAX_BOXES {
                break;
            }
        }
        let _ = hologram.file.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBE: [f64; 6] = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

    #[test]
    fn a_full_block_is_a_cube_in_its_map_colour() {
        let look = look_of("minecraft:stone", Some(11), &[CUBE]);
        assert!(look.full);
        assert_eq!((look.colour, look.shape), (0x70_7070, Some(CUBE)));
    }

    #[test]
    fn stairs_are_the_box_round_their_outline_and_hide_nothing() {
        let look = look_of(
            "minecraft:oak_stairs",
            Some(13),
            &[[0.0, 0.0, 0.0, 1.0, 0.5, 1.0], [0.5, 0.5, 0.0, 1.0, 1.0, 1.0]],
        );
        assert!(!look.full);
        assert_eq!(look.shape, Some(CUBE));
    }

    #[test]
    fn glass_is_grey_water_is_small_and_a_barrier_is_not_drawn() {
        assert_eq!(look_of("minecraft:glass", Some(0), &[CUBE]).colour, GREY);
        assert_eq!(look_of("minecraft:water", Some(12), &[]).shape, Some([0.3, 0.0, 0.3, 0.7, 0.6, 0.7]));
        assert!(look_of("minecraft:barrier", Some(0), &[CUBE]).shape.is_none());
    }
}
