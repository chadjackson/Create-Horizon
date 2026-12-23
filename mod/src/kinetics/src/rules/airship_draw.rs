//! What the client draws of Simulated's, Aeronautics' and Offroad's moving parts, as plain geometry: the rope between
//! its two ends, the Laser Pointer's beam, the tire on a Wheel Mount, and the sails a Propeller Bearing turns on a ship.
//! The glue that draws them is `machines/airship/draw.rs` (ropes and ship parts), `machines/airship/mod.rs` (a ship's
//! blocks), `machines/wheel_mount.rs` (the tire) and `machines/airship/draw.rs` again for the beam.
//!
//! The mods' own models are All Rights Reserved, so every shape here is a placeholder and every size is `assumed`,
//! except the tires' radii, which are the measured ones (`offroad-core`: 0.75, 1, 1.25 and 2 blocks).
//!
//! It also holds the two small messages the server sends for them (the ropes of a dimension, the turning parts of a
//! ship), since the client can't read either: a rope's ends are on blocks that don't know each other, and a ship's
//! blocks are drawn from its structure, which carries no block entity data.

use std::collections::{HashMap, HashSet};

use crate::{Axis, Dir, Pos};

pub type V3 = [f64; 3];

// --- ropes ----------------------------------------------------------------------------------------------------------

/// `assumed`: the rope's half thickness, in blocks (2 pixels thick).
pub const ROPE_RADIUS: f64 = 1.0 / 16.0;
/// `assumed`: the deepest a slack rope is drawn hanging, in blocks.
pub const MAX_SAG: f64 = 12.0;
/// `assumed`: the most segments a rope is drawn in.
pub const MAX_ROPE_SEGMENTS: usize = 48;

/// How far below the straight line the middle of a rope of `length` hangs between ends `distance` apart: none when
/// it is taut; else the larger of a shallow parabola's sag of that arc length (`√(3·d·(L−d)/8)`) and half the slack
/// (a rope whose ends are close hangs as a loop). `assumed`: the shape is drawn, not simulated.
pub fn rope_sag(distance: f64, length: f64) -> f64 {
    if !(distance.is_finite() && length.is_finite()) || length <= distance || distance < 0.0 {
        return 0.0;
    }
    let parabola = (3.0 * distance * (length - distance) / 8.0).sqrt();
    let loop_ = (length - distance) / 2.0;
    parabola.max(loop_).min(MAX_SAG)
}

/// The points a rope from `a` to `b` of `length` is drawn through: a parabola hanging [`rope_sag`] below the straight
/// line (straight down, in the frame `a` and `b` are given in), a segment a block or so long, `a` first and `b` last.
pub fn rope_points(a: V3, b: V3, length: f64) -> Vec<V3> {
    let d = (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
    let sag = rope_sag(d, length);
    let n = ((d.max(length.min(d + 2.0 * MAX_SAG))).ceil() as usize).clamp(2, MAX_ROPE_SEGMENTS);
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let drop = 4.0 * sag * t * (1.0 - t);
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t - drop, a[2] + (b[2] - a[2]) * t]
        })
        .collect()
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalised(v: V3) -> Option<V3> {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (n > 1e-9).then(|| [v[0] / n, v[1] / n, v[2] / n])
}

/// Two crossed strips `radius` wide on each side of the line from `from` to `to` (one across it sideways, one across
/// it "up"), each as a quad in a model face's corner order (top left, bottom left, bottom right, top right), for
/// `draw_quad`; the caller draws each again reversed for its back. `None` for a segment of no length.
pub fn strip_quads(from: V3, to: V3, radius: f64) -> Option<[[[f32; 3]; 4]; 2]> {
    let u = normalised([to[0] - from[0], to[1] - from[1], to[2] - from[2]])?;
    // Sideways: horizontal and across the line; for an upright line, along x.
    let side = normalised([u[2], 0.0, -u[0]]).unwrap_or([1.0, 0.0, 0.0]);
    let up = cross(u, side);
    let at = |p: V3, across: V3, k: f64| [(p[0] + across[0] * k) as f32, (p[1] + across[1] * k) as f32, (p[2] + across[2] * k) as f32];
    let quad = |across: V3| [at(to, across, -radius), at(from, across, -radius), at(from, across, radius), at(to, across, radius)];
    Some([quad(side), quad(up)])
}

/// `data`: the mods' models of a rope (a strand up the middle of its block), of the knot on a tied Rope Connector (flat
/// across z) and of the rope on a tied Rope Winch's spool (round x). The port has placeholders under the same names,
/// which the player's art pack replaces.
pub const ROPE_MODEL: &str = "simulated:block/rope/rope";
pub const KNOT_MODEL: &str = "simulated:block/rope_connector/knot";
pub const COIL_MODEL: &str = "simulated:block/rope_winch/rope_coil";

/// The turn (axis, degrees) that lays a model standing along y onto the line from `from` to `to`, and the line's
/// length. `None` for a segment of no length.
pub fn lay_along(from: V3, to: V3) -> Option<([f32; 3], f32, f32)> {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let u = normalised(d)?;
    // y × u; for a line straight up or down any level axis will do.
    let axis = normalised([u[2], 0.0, -u[0]]).unwrap_or([1.0, 0.0, 0.0]);
    let degrees = u[1].clamp(-1.0, 1.0).acos().to_degrees();
    Some((axis.map(|v| v as f32), degrees as f32, length as f32))
}

/// The quarter turn (axis, degrees) that takes a model made along `from` onto `to`, or `None` if it is along it.
pub fn turn_onto(from: Axis, to: Axis) -> Option<([f32; 3], f32)> {
    // About the third axis.
    let about = [Axis::X, Axis::Y, Axis::Z].into_iter().find(|a| *a != from && *a != to)?;
    (from != to).then(|| (about.unit(), 90.0))
}

/// Where a rope end is, as the server tells a client: a block in the world, or a cell of a ship drawn from the anchor
/// at `anchor` (the cell is the ship's own, as its structure has it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RopeEnd {
    World(Pos),
    Ship { anchor: Pos, local: Pos },
}

impl RopeEnd {
    /// The block whose drawing draws the rope: a world end's own block, a ship end's anchor.
    pub fn drawer(self) -> Pos {
        match self {
            RopeEnd::World(p) => p,
            RopeEnd::Ship { anchor, .. } => anchor,
        }
    }
}

/// One rope as a client draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopeLine {
    pub id: u64,
    pub length: f64,
    pub ends: [RopeEnd; 2],
}

impl RopeLine {
    /// The one block that draws the rope, so it is drawn once: its first world end, else its first end's anchor.
    pub fn drawer(&self) -> Pos {
        match self.ends {
            [RopeEnd::World(p), _] | [_, RopeEnd::World(p)] => p,
            [a, _] => a.drawer(),
        }
    }
}

fn put_pos(out: &mut Vec<u8>, p: Pos) {
    for v in p {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let bytes = self.data.get(self.at..self.at + N)?.try_into().ok()?;
        self.at += N;
        Some(bytes)
    }
    fn i32(&mut self) -> Option<i32> {
        self.take::<4>().map(i32::from_le_bytes)
    }
    fn pos(&mut self) -> Option<Pos> {
        Some([self.i32()?, self.i32()?, self.i32()?])
    }
    fn f32(&mut self) -> Option<f32> {
        self.take::<4>().map(f32::from_le_bytes).filter(|v| v.is_finite())
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take::<2>().map(u16::from_le_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.take::<8>().map(u64::from_le_bytes)
    }
}

/// The most ropes one message carries.
pub const MAX_ROPES: usize = 512;

/// The ropes of a dimension as one message.
pub fn encode_ropes(ropes: &[RopeLine]) -> Vec<u8> {
    let ropes = &ropes[..ropes.len().min(MAX_ROPES)];
    let mut out = Vec::with_capacity(2 + ropes.len() * 62);
    out.extend_from_slice(&(ropes.len() as u16).to_le_bytes());
    for r in ropes {
        out.extend_from_slice(&r.id.to_le_bytes());
        out.extend_from_slice(&(r.length as f32).to_le_bytes());
        for end in r.ends {
            match end {
                RopeEnd::World(p) => {
                    out.push(0);
                    put_pos(&mut out, p);
                    put_pos(&mut out, [0; 3]);
                }
                RopeEnd::Ship { anchor, local } => {
                    out.push(1);
                    put_pos(&mut out, anchor);
                    put_pos(&mut out, local);
                }
            }
        }
    }
    out
}

pub fn decode_ropes(data: &[u8]) -> Option<Vec<RopeLine>> {
    let mut r = Reader { data, at: 0 };
    let n = usize::from(r.u16()?);
    if n > MAX_ROPES {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let id = r.u64()?;
        let length = f64::from(r.f32()?);
        let mut end = || -> Option<RopeEnd> {
            let kind = r.u8()?;
            let a = r.pos()?;
            let b = r.pos()?;
            match kind {
                0 => Some(RopeEnd::World(a)),
                1 => Some(RopeEnd::Ship { anchor: a, local: b }),
                _ => None,
            }
        };
        let ends = [end()?, end()?];
        out.push(RopeLine { id, length, ends });
    }
    (r.at == data.len()).then_some(out)
}

// --- the Laser Pointer's beam ---------------------------------------------------------------------------------------

/// `assumed`: the beam's half thickness, in pixels (2 pixels across).
pub const BEAM_HALF_PX: f32 = 1.0;
/// `assumed`: the beam's colour (its colour filters aren't ported): red.
pub const BEAM_COLOUR: u32 = 0xFF_2020;

/// The beam of a pointer facing `facing` that reaches `length` blocks from its face, as a box in pixels of the
/// pointer's block (from its lower north-west corner): from the middle of its front face out along `facing`. `None`
/// for a beam of no length.
pub fn beam_box(facing: Dir, length: f64) -> Option<([f32; 3], [f32; 3])> {
    if !(length.is_finite() && length > 0.0) {
        return None;
    }
    let n = facing.normal();
    let len = (length * 16.0) as f32;
    let mut from = [8.0 - BEAM_HALF_PX; 3];
    let mut to = [8.0 + BEAM_HALF_PX; 3];
    let i = facing.axis().index();
    if n[i] > 0 {
        from[i] = 16.0;
        to[i] = 16.0 + len;
    } else {
        from[i] = -len;
        to[i] = 0.0;
    }
    Some((from, to))
}

// --- the tire on a Wheel Mount ---------------------------------------------------------------------------------------

/// The radius of a tire item, in blocks (`measured`: `offroad-core`'s tyres, 0.75, 1, 1.25 and 2).
pub fn tire_radius(item: &str) -> Option<f64> {
    use super::offroad::{LARGE_TIRE, MONSTROUS_TIRE, SMALL_TIRE, TIRE};
    match item {
        SMALL_TIRE => Some(0.75),
        TIRE => Some(1.0),
        LARGE_TIRE => Some(1.25),
        MONSTROUS_TIRE => Some(2.0),
        _ => None,
    }
}

/// A tire's code in a ship's parts message (0 for none), and back.
pub fn tire_code(item: &str) -> u8 {
    use super::offroad::TIRES;
    TIRES.iter().position(|t| *t == item).map_or(0, |i| i as u8 + 1)
}

pub fn tire_of_code(code: u8) -> Option<&'static str> {
    super::offroad::TIRES.get(usize::from(code).checked_sub(1)?).copied()
}

/// `assumed`: the tire's width along its axle, in pixels (3/4 of a block).
pub const TIRE_WIDTH_PX: f32 = 12.0;

/// One piece of the placeholder tire: a box in pixels, about a block's middle with the axle along x, turned
/// `angle` degrees about that axle (through the block's middle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TirePiece {
    pub angle: f32,
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// The one piece drawn in another colour, so the turning shows.
    pub marked: bool,
}

/// The placeholder tire of `radius` blocks: a ring of tread pieces round the axle (a polygon of 8 to 24 sides, its
/// pieces' outer edge on the radius, `assumed` a third of the radius thick, at most 5 pixels), and a hub across the
/// middle, all [`TIRE_WIDTH_PX`] wide.
pub fn tire_pieces(radius: f64) -> Vec<TirePiece> {
    let r = (radius.clamp(0.25, 4.0) * 16.0) as f32;
    let sides = ((radius * 12.0).round() as usize).clamp(8, 24);
    let thick = (r / 3.0).min(5.0);
    let chord = 2.0 * r * (std::f32::consts::PI / sides as f32).tan();
    let half_w = TIRE_WIDTH_PX / 2.0;
    let mut out: Vec<TirePiece> = (0..sides)
        .map(|k| TirePiece {
            angle: k as f32 * 360.0 / sides as f32,
            from: [8.0 - half_w, 8.0 + r - thick, 8.0 - chord / 2.0],
            to: [8.0 + half_w, 8.0 + r, 8.0 + chord / 2.0],
            marked: k == 0,
        })
        .collect();
    // The hub: a square across the middle, two spokes' worth.
    let hub = (r - thick).max(2.0);
    out.push(TirePiece { angle: 0.0, from: [8.0 - half_w + 1.0, 6.0, 8.0 - hub], to: [8.0 + half_w - 1.0, 10.0, 8.0 + hub], marked: false });
    out.push(TirePiece { angle: 90.0, from: [8.0 - half_w + 1.0, 6.0, 8.0 - hub], to: [8.0 + half_w - 1.0, 10.0, 8.0 + hub], marked: false });
    out
}

/// The turn about the vertical, in degrees, that puts the tire's axle (x in [`tire_pieces`]) along a mount facing
/// `facing` (one of the four horizontal ways).
pub fn axle_turn(facing: Dir) -> f32 {
    if facing.axis() == Axis::Z { 90.0 } else { 0.0 }
}

/// `measured` (`offroad-core`): the steering angle at full lock, radians.
pub const FULL_LOCK: f64 = 0.6;

/// The turn about the vertical, in degrees, that a steered tire is drawn with: `steer` (`-1..=1`, positive towards
/// the wheel's right, `rules::offroad::steer`) at [`FULL_LOCK`]. A heading turned right is a turn clockwise seen from
/// above, so negative. `assumed`: the fade with speed isn't drawn.
pub fn steer_turn(steer: f64) -> f32 {
    (-steer.clamp(-1.0, 1.0) * FULL_LOCK).to_degrees() as f32
}

// --- a Propeller Bearing's sails on a ship ---------------------------------------------------------------------------

/// The cells a Propeller Bearing at `bearing` facing `facing` turns on a ship (`docs`: "Propeller Bearings attach to
/// the block in front of them"): the block in front, and the sails joined to it through sails (the ones
/// `rules::airship::propeller_sails` counts), at most `MAX_SAILS` and the front block.
pub fn propeller_parts(cells: &HashMap<Pos, String>, bearing: Pos, facing: Dir) -> Vec<Pos> {
    let n = facing.normal();
    let front = [bearing[0] + n[0], bearing[1] + n[1], bearing[2] + n[2]];
    if !cells.contains_key(&front) {
        return Vec::new();
    }
    let mut seen = HashSet::from([bearing, front]);
    let mut out = vec![front];
    let mut queue = vec![front];
    while let Some(at) = queue.pop() {
        for d in Dir::ALL {
            let m = d.normal();
            let next = [at[0] + m[0], at[1] + m[1], at[2] + m[2]];
            if seen.contains(&next) || cells.get(&next).is_none_or(|b| !super::airship::is_sail(b)) {
                continue;
            }
            seen.insert(next);
            out.push(next);
            if out.len() > super::airship::MAX_SAILS as usize {
                return out;
            }
            queue.push(next);
        }
    }
    out
}

/// One turning part of a ship, as the server tells a client: a Propeller Bearing's, Rope Winch's or Wheel Mount's cell,
/// its speed (RPM) and, for a mount, its tire ([`tire_code`]) and steering (`-1..=1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShipPart {
    pub local: Pos,
    pub rpm: f32,
    pub tire: u8,
    pub steer: f32,
}

/// The most parts one ship's message carries.
pub const MAX_PARTS: usize = 1024;

/// A ship's turning parts as a message, for the anchor at `anchor`.
pub fn encode_parts(anchor: Pos, parts: &[ShipPart]) -> Vec<u8> {
    let parts = &parts[..parts.len().min(MAX_PARTS)];
    let mut out = Vec::with_capacity(14 + parts.len() * 21);
    put_pos(&mut out, anchor);
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    for p in parts {
        put_pos(&mut out, p.local);
        out.extend_from_slice(&p.rpm.to_le_bytes());
        out.push(p.tire);
        out.extend_from_slice(&p.steer.to_le_bytes());
    }
    out
}

pub fn decode_parts(data: &[u8]) -> Option<(Pos, Vec<ShipPart>)> {
    let mut r = Reader { data, at: 0 };
    let anchor = r.pos()?;
    let n = usize::from(r.u16()?);
    if n > MAX_PARTS {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(ShipPart { local: r.pos()?, rpm: r.f32()?, tire: r.u8()?, steer: r.f32()? });
    }
    (r.at == data.len()).then_some((anchor, out))
}

/// The degrees a part turning at `rpm` turns a tick (Create's kinetic blocks: `speed · 3/10`).
pub fn degrees_per_tick(rpm: f32) -> f32 {
    if rpm.is_finite() { rpm * 0.3 } else { 0.0 }
}

/// `perf`: the cells of a drawn ship nobody can see. A cell is hidden when each of its six neighbours is on the ship,
/// an opaque whole cube (`opaque`: `BlockState.isSolidRender`) and drawn still (not in `moving`, the parts a bearing
/// turns): none of its faces can show from anywhere. The cells in `moving` are never hidden themselves.
pub fn hidden_cells(opaque: &HashMap<Pos, bool>, moving: &HashSet<Pos>) -> HashSet<Pos> {
    let covers = |p: Pos| opaque.get(&p).copied().unwrap_or(false) && !moving.contains(&p);
    opaque
        .keys()
        .copied()
        .filter(|p| !moving.contains(p))
        .filter(|p| Dir::ALL.iter().all(|d| {
            let n = d.normal();
            covers([p[0] + n[0], p[1] + n[1], p[2] + n[2]])
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned(axis: [f32; 3], degrees: f32, v: V3) -> V3 {
        // Rodrigues' formula.
        let k = axis.map(f64::from);
        let (s, c) = f64::from(degrees).to_radians().sin_cos();
        let kv = cross(k, v);
        let dot = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
        [0, 1, 2].map(|i| v[i] * c + kv[i] * s + k[i] * dot * (1.0 - c))
    }

    #[test]
    fn a_rope_segments_model_is_laid_from_one_point_to_the_next() {
        let from = [0.5, 0.5, 0.5];
        for to in [[0.5, 3.5, 0.5], [0.5, -2.5, 0.5], [4.5, 0.5, 0.5], [0.5, 0.5, -3.5], [2.0, -1.0, 4.0], [-3.0, 2.0, 1.0]] {
            let (axis, degrees, length) = lay_along(from, to).unwrap();
            let top = turned(axis, degrees, [0.0, f64::from(length), 0.0]);
            for i in 0..3 {
                assert!((from[i] + top[i] - to[i]).abs() < 1e-5, "{to:?}: {top:?}");
            }
        }
        assert_eq!(lay_along(from, from), None);
    }

    #[test]
    fn a_knot_and_a_coil_are_turned_onto_their_axis() {
        for from in [Axis::X, Axis::Z] {
            for to in [Axis::X, Axis::Y, Axis::Z] {
                let v = from.unit().map(f64::from);
                let got = turn_onto(from, to).map_or(v, |(axis, degrees)| turned(axis, degrees, v));
                assert!((got[to.index()].abs() - 1.0).abs() < 1e-6, "{from:?} {to:?}: {got:?}");
            }
        }
    }

    #[test]
    fn a_taut_rope_is_straight_and_a_slack_one_hangs() {
        assert_eq!(rope_sag(10.0, 10.0), 0.0);
        assert_eq!(rope_sag(10.0, 8.0), 0.0);
        let s = rope_sag(10.0, 12.0);
        assert!((s - (3.0 * 10.0 * 2.0 / 8.0f64).sqrt()).abs() < 1e-9, "{s}");
        // Ends close together: it hangs as a loop, half the slack.
        assert!((rope_sag(1.0, 11.0) - 5.0).abs() < 1e-9);
        assert_eq!(rope_sag(1.0, 100.0), MAX_SAG);
        let pts = rope_points([0.0, 10.0, 0.0], [10.0, 10.0, 0.0], 12.0);
        assert_eq!(pts.first(), Some(&[0.0, 10.0, 0.0]));
        assert_eq!(*pts.last().unwrap(), [10.0, 10.0, 0.0]);
        let lowest = pts.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        assert!((10.0 - lowest - s).abs() < 0.1, "the middle hangs the sag: {lowest}");
        // A taut rope's points are on the line.
        assert!(rope_points([0.0; 3], [0.0, 5.0, 0.0], 5.0).iter().all(|p| p[0] == 0.0 && p[2] == 0.0));
        assert!(rope_points([0.0; 3], [40.0, 0.0, 0.0], 40.0).len() <= MAX_ROPE_SEGMENTS + 1);
    }

    #[test]
    fn a_strip_lies_along_its_segment_and_an_upright_one_has_sides() {
        let [a, b] = strip_quads([0.0; 3], [2.0, 0.0, 0.0], 0.1).unwrap();
        // Across a line along x: the sideways strip spreads in z, the other in y.
        assert!(a.iter().all(|c| c[1] == 0.0) && a.iter().any(|c| (c[2].abs() - 0.1).abs() < 1e-6));
        assert!(b.iter().all(|c| c[2].abs() < 1e-6));
        assert_eq!(a[0][0], 2.0);
        assert_eq!(a[1][0], 0.0);
        assert!(strip_quads([0.0; 3], [0.0, 3.0, 0.0], 0.1).is_some());
        assert!(strip_quads([1.0; 3], [1.0; 3], 0.1).is_none());
    }

    #[test]
    fn ropes_go_through_their_message_and_are_drawn_from_a_world_end_first() {
        let ropes = vec![
            RopeLine { id: 7, length: 12.5, ends: [RopeEnd::Ship { anchor: [1, 2, 3], local: [0, -1, 4] }, RopeEnd::World([5, 64, -9])] },
            RopeLine { id: 9, length: 3.0, ends: [RopeEnd::Ship { anchor: [1, 2, 3], local: [0, 0, 0] }, RopeEnd::Ship { anchor: [8, 8, 8], local: [1, 1, 1] }] },
        ];
        let back = decode_ropes(&encode_ropes(&ropes)).unwrap();
        assert_eq!(back, ropes);
        assert_eq!(back[0].drawer(), [5, 64, -9]);
        assert_eq!(back[1].drawer(), [1, 2, 3]);
        assert!(decode_ropes(&encode_ropes(&ropes)[..10]).is_none());
        assert_eq!(decode_ropes(&encode_ropes(&[])), Some(vec![]));
    }

    #[test]
    fn a_beam_leaves_the_front_face_along_its_facing() {
        let (from, to) = beam_box(Dir::East, 3.0).unwrap();
        assert_eq!(from, [16.0, 7.0, 7.0]);
        assert_eq!(to, [64.0, 9.0, 9.0]);
        let (from, to) = beam_box(Dir::Down, 1.5).unwrap();
        assert_eq!((from[1], to[1]), (-24.0, 0.0));
        assert!(beam_box(Dir::North, 0.0).is_none());
    }

    #[test]
    fn a_tire_is_a_ring_at_its_radius_with_one_marked_piece() {
        for (item, radius) in [("offroad:small_tire", 0.75), ("offroad:tire", 1.0), ("offroad:large_tire", 1.25), ("offroad:monstrous_tire", 2.0)] {
            assert_eq!(tire_radius(item), Some(radius));
            assert_eq!(tire_of_code(tire_code(item)), Some(item));
            let pieces = tire_pieces(radius);
            let tread: Vec<_> = pieces.iter().filter(|p| p.to[1] - 8.0 == (radius * 16.0) as f32).collect();
            assert!(tread.len() >= 8, "{item}");
            assert_eq!(pieces.iter().filter(|p| p.marked).count(), 1);
            // The tread goes all the way round.
            let last = tread.last().unwrap().angle;
            assert!((last + 360.0 / tread.len() as f32 - 360.0).abs() < 1e-3);
        }
        assert_eq!(tire_code("minecraft:stone"), 0);
        assert_eq!(tire_of_code(0), None);
        assert_eq!(axle_turn(Dir::East), 0.0);
        assert_eq!(axle_turn(Dir::North), 90.0);
        assert!((steer_turn(1.0) + 34.377).abs() < 0.01);
    }

    #[test]
    fn a_bearing_turns_the_block_in_front_and_its_sails_but_not_other_sails() {
        let mut cells = HashMap::new();
        cells.insert([0, 0, 0], "aeronautics:propeller_bearing".to_owned());
        cells.insert([0, 1, 0], "minecraft:oak_planks".to_owned());
        cells.insert([1, 1, 0], "create:white_sail".to_owned());
        cells.insert([-1, 1, 0], "create:white_sail".to_owned());
        cells.insert([2, 1, 0], "create:white_sail".to_owned());
        // A sail beside the bearing, not joined through sails to the front: stays.
        cells.insert([5, 0, 0], "create:white_sail".to_owned());
        cells.insert([1, 0, 0], "minecraft:stone".to_owned());
        let mut parts = propeller_parts(&cells, [0, 0, 0], Dir::Up);
        parts.sort();
        assert_eq!(parts, vec![[-1, 1, 0], [0, 1, 0], [1, 1, 0], [2, 1, 0]]);
        assert!(propeller_parts(&cells, [0, 0, 0], Dir::Down).is_empty());
    }

    #[test]
    fn ship_parts_go_through_their_message() {
        let parts = vec![
            ShipPart { local: [0, 0, 0], rpm: 128.0, tire: 0, steer: 0.0 },
            ShipPart { local: [-3, 1, 2], rpm: -16.0, tire: 4, steer: -0.5 },
        ];
        let (anchor, back) = decode_parts(&encode_parts([4, 5, 6], &parts)).unwrap();
        assert_eq!(anchor, [4, 5, 6]);
        assert_eq!(back, parts);
        assert!(decode_parts(&[0; 5]).is_none());
        assert_eq!(degrees_per_tick(10.0), 3.0);
    }

    #[test]
    fn only_cells_walled_in_by_still_opaque_cubes_are_hidden() {
        // A solid 3 x 3 x 3 cube of stone: only its middle is hidden.
        let mut opaque: HashMap<Pos, bool> = HashMap::new();
        for x in 0..3 {
            for y in 0..3 {
                for z in 0..3 {
                    opaque.insert([x, y, z], true);
                }
            }
        }
        assert_eq!(hidden_cells(&opaque, &HashSet::new()), HashSet::from([[1, 1, 1]]));
        // A glass face beside it shows it; so does a neighbour a bearing turns.
        opaque.insert([1, 2, 1], false);
        assert!(hidden_cells(&opaque, &HashSet::new()).is_empty());
        opaque.insert([1, 2, 1], true);
        assert!(hidden_cells(&opaque, &HashSet::from([[0, 1, 1]])).is_empty());
    }
}
