//! Create's connected textures: which piece of a "connected" sheet a block face shows, given which of
//! its neighbours join it, and the quad that draws that piece. No game types: the glue says which
//! neighbours connect and draws the quads this answers.
//!
//! Ported from Create `foundation/block/connected/ConnectedTextureBehaviour` (`buildContext`,
//! `getUpDirection`, `getRightDirection`, `reverseUVs*`), `AllCTTypes` (every type's sheet size,
//! context requirement and `getTextureIndex`), `CTSpriteShiftEntry` (`getTargetU`/`getTargetV`),
//! `CTModel` (a face's quad keeps its UVs, moved into the chosen tile), `AllSpriteShifts`
//! (`VAULT_TOP/FRONT/SIDE/BOTTOM`) and `content/logistics/vault/ItemVaultCTBehaviour`; the quads
//! follow vanilla's `FaceBakery` (`FaceInfo` vertex order, `BlockFaceUV.getU/getV` with the face's
//! `rotation`) and `BlockModelRotation` (a blockstate's `x` then `y`), since Create moves the UVs
//! of the quads vanilla baked.
//!
//! Known differences from Create:
//! - `CTModel` skips the faces `Block.shouldRenderFace` hides (any full neighbour). [`vault_faces`]
//!   leaves out only the faces against another block of the same vault; the rest are drawn and
//!   hidden by whatever stands there.
//! - `connectsTo` gets the neighbour's offset only (no `primaryOffset`/`secondaryOffset`): none of
//!   the behaviours ported here reads them.

use crate::rules::item_vault::{self, Axis as VaultAxis};
use crate::{Axis, Dir, Pos};

// --- the types -------------------------------------------------------------------------------------

/// `AllCTTypes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtType {
    Horizontal,
    HorizontalKryppers,
    Vertical,
    Omnidirectional,
    Roof,
    RoofStair,
    Cross,
    Rectangle,
}

/// `ConnectedTextureBehaviour.ContextRequirement`: which neighbours a type asks about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Requirement {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub top_left: bool,
    pub top_right: bool,
    pub bottom_left: bool,
    pub bottom_right: bool,
}

/// `ConnectedTextureBehaviour.CTContext`: which neighbours connect, seen from the face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub top_left: bool,
    pub top_right: bool,
    pub bottom_left: bool,
    pub bottom_right: bool,
}

const HORIZONTAL: Requirement = Requirement { left: true, right: true, ..NONE };
const VERTICAL: Requirement = Requirement { up: true, down: true, ..NONE };
const AXIS_ALIGNED: Requirement = Requirement { up: true, down: true, left: true, right: true, ..NONE };
const ALL: Requirement = Requirement {
    up: true,
    down: true,
    left: true,
    right: true,
    top_left: true,
    top_right: true,
    bottom_left: true,
    bottom_right: true,
};
const NONE: Requirement = Requirement {
    up: false,
    down: false,
    left: false,
    right: false,
    top_left: false,
    top_right: false,
    bottom_left: false,
    bottom_right: false,
};

impl CtType {
    /// `getSheetSize`: the sheet is this many tiles a side.
    pub const fn sheet_size(self) -> i32 {
        match self {
            CtType::Horizontal | CtType::HorizontalKryppers | CtType::Vertical => 2,
            CtType::Omnidirectional => 8,
            CtType::Roof | CtType::RoofStair | CtType::Cross | CtType::Rectangle => 4,
        }
    }

    /// `getContextRequirement`.
    pub const fn requirement(self) -> Requirement {
        match self {
            CtType::Horizontal | CtType::HorizontalKryppers => HORIZONTAL,
            CtType::Vertical => VERTICAL,
            CtType::Omnidirectional | CtType::Roof => ALL,
            CtType::RoofStair | CtType::Cross | CtType::Rectangle => AXIS_ALIGNED,
        }
    }

    /// `getTextureIndex`: the tile, counted along rows of `sheet_size`.
    pub fn texture_index(self, c: &Context) -> i32 {
        let b = |v: bool| i32::from(v);
        match self {
            CtType::Horizontal => b(c.right) + b(c.left) * 2,
            CtType::HorizontalKryppers => match (c.left, c.right) {
                (false, false) => 0,
                (_, false) => 3,
                (false, _) => 2,
                _ => 1,
            },
            CtType::Vertical => b(c.up) + b(c.down) * 2,
            CtType::Omnidirectional => omnidirectional(c),
            CtType::Roof => roof(c),
            CtType::RoofStair => {
                const MAPPING: [[i32; 4]; 4] = [[1, 6, 9, 4], [14, 12, 13, 15], [2, 10, 8, 0], [5, 5, 5, 5]];
                let kind = b(c.up) * 2 + b(c.right);
                let rot = b(c.left) * 2 + b(c.down);
                MAPPING[kind as usize][rot as usize]
            }
            CtType::Cross => b(c.up) + b(c.down) * 2 + b(c.left) * 4 + b(c.right) * 8,
            CtType::Rectangle => {
                let x = match (c.left, c.right) {
                    (true, true) => 2,
                    (true, false) => 3,
                    (false, true) => 1,
                    (false, false) => 0,
                };
                let y = match (c.up, c.down) {
                    (true, true) => 1,
                    (true, false) => 2,
                    (false, true) => 0,
                    (false, false) => 3,
                };
                x + y * 4
            }
        }
    }

    /// The tile `index` as a rectangle (u0, v0, u1, v1) in texels, 16 a side of the sheet.
    pub fn tile(self, index: i32) -> [f32; 4] {
        let size = self.sheet_size();
        let side = 16.0 / size as f32;
        let (col, row) = ((index % size) as f32, (index / size) as f32);
        [col * side, row * side, (col + 1.0) * side, (row + 1.0) * side]
    }

    /// `CTSpriteShiftEntry.getTargetU/getTargetV`: a point of the original sprite (texels, 0 to 16)
    /// moved into tile `index` of the sheet (texels, 0 to 16 over the whole sheet).
    pub fn target_uv(self, local: [f32; 2], index: i32) -> [f32; 2] {
        let size = self.sheet_size();
        let (col, row) = ((index % size) as f32, (index / size) as f32);
        let n = size as f32;
        [(local[0] / 16.0 + col) / n * 16.0, (local[1] / 16.0 + row) / n * 16.0]
    }
}

/// `AllCTTypes.OMNIDIRECTIONAL.getTextureIndex`.
fn omnidirectional(c: &Context) -> i32 {
    let b = |v: bool| i32::from(v);
    let (mut x, mut y) = (0, 0);
    let borders = b(!c.up) + b(!c.down) + b(!c.left) + b(!c.right);
    x += b(c.up) + b(c.down) * 2;
    y += b(c.left) + b(c.right) * 2;
    if borders == 0 {
        x += b(c.top_right) + b(c.top_left) * 2;
        y += b(c.bottom_right) * 2 + b(c.bottom_left);
    }
    if borders == 1 {
        if !c.right && (c.top_left || c.bottom_left) {
            y = 4;
            x = -1 + b(c.bottom_left) + b(c.top_left) * 2;
        }
        if !c.left && (c.top_right || c.bottom_right) {
            y = 5;
            x = -1 + b(c.bottom_right) + b(c.top_right) * 2;
        }
        if !c.down && (c.top_left || c.top_right) {
            y = 6;
            x = -1 + b(c.top_left) + b(c.top_right) * 2;
        }
        if !c.up && (c.bottom_left || c.bottom_right) {
            y = 7;
            x = -1 + b(c.bottom_left) + b(c.bottom_right) * 2;
        }
    }
    if borders == 2
        && ((c.up && c.left && c.top_left)
            || (c.down && c.left && c.bottom_left)
            || (c.up && c.right && c.top_right)
            || (c.down && c.right && c.bottom_right))
    {
        x += 3;
    }
    x + 8 * y
}

/// `AllCTTypes.ROOF.getTextureIndex`.
fn roof(c: &Context) -> i32 {
    let up_drops = c.down && !c.up && (c.left || c.right);
    let down_drops = !c.down && c.up && (c.left || c.right);
    let left_drops = !c.left && c.right && (c.up || c.down);
    let right_drops = c.left && !c.right && (c.up || c.down);
    if up_drops {
        if left_drops {
            return if c.bottom_right { 0 } else { 5 };
        }
        if right_drops {
            return if c.bottom_left { 2 } else { 5 };
        }
        return 1;
    }
    if down_drops {
        if left_drops {
            return if c.top_right { 8 } else { 5 };
        }
        if right_drops {
            return if c.top_left { 10 } else { 5 };
        }
        return 9;
    }
    if left_drops {
        return 4;
    }
    if right_drops {
        return 6;
    }
    if !c.up || !c.down || !c.left || !c.right {
        return 5;
    }
    if c.bottom_left && c.top_right {
        if c.top_left && !c.bottom_right {
            return 12;
        }
        if c.bottom_right && !c.top_left {
            return 15;
        }
        if !c.bottom_right && !c.top_left {
            return 7;
        }
    }
    if c.bottom_right && c.top_left {
        if c.top_right && !c.bottom_left {
            return 13;
        }
        if c.bottom_left && !c.top_right {
            return 14;
        }
        if !c.bottom_left && !c.top_right {
            return 11;
        }
    }
    5
}

/// Every connected sheet a shift here names. They are Create's art: the game reads them from
/// the player's own jar (`[[jar]]`), and the package never carries them.
pub const SHEETS: [&str; 8] = [
    "create:block/vault/vault_top_medium",
    "create:block/vault/vault_top_large",
    "create:block/vault/vault_front_medium",
    "create:block/vault/vault_front_large",
    "create:block/vault/vault_side_medium",
    "create:block/vault/vault_side_large",
    "create:block/vault/vault_bottom_medium",
    "create:block/vault/vault_bottom_large",
];

/// `CTSpriteShiftEntry`: faces drawn with `original` take their tile from the `target` sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    pub ty: CtType,
    pub original: &'static str,
    pub target: &'static str,
}

// --- which neighbours count --------------------------------------------------------------------------

/// How a behaviour looks at one face: `getUpDirection`, `getRightDirection`,
/// `reverseUVsHorizontally` and `reverseUVsVertically`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub up: Dir,
    pub right: Dir,
    pub flip_h: bool,
    pub flip_v: bool,
}

/// `ConnectedTextureBehaviour.getUpDirection`'s default.
pub const fn default_up(face: Dir) -> Dir {
    match face.axis() {
        Axis::Y => Dir::North,
        _ => Dir::Up,
    }
}

/// `ConnectedTextureBehaviour.getRightDirection`'s default.
pub const fn default_right(face: Dir) -> Dir {
    match face.axis() {
        Axis::X => Dir::South,
        _ => Dir::West,
    }
}

/// The default frame (`SimpleCTBehaviour`, `EncasedCTBehaviour`).
pub const fn default_frame(face: Dir) -> Frame {
    Frame { up: default_up(face), right: default_right(face), flip_h: false, flip_v: false }
}

fn offset(a: Dir, sa: i32, b: Dir, sb: i32) -> Pos {
    let (na, nb) = (a.normal(), b.normal());
    [na[0] * sa + nb[0] * sb, na[1] * sa + nb[1] * sb, na[2] * sa + nb[2] * sb]
}

/// `ConnectedTextureBehaviour.buildContext`: asks `connects` (Create's `connectsTo`) about the block
/// at each offset from the face's block that `need` names.
pub fn build_context(face: Dir, frame: Frame, need: Requirement, mut connects: impl FnMut(Pos) -> bool) -> Context {
    let positive = face.sign() > 0;
    let mut h = if positive { frame.right.opposite() } else { frame.right };
    let mut v = frame.up;
    if face == Dir::Down {
        v = v.opposite();
        h = h.opposite();
    }
    let sh = if frame.flip_h { -1 } else { 1 };
    let sv = if frame.flip_v { -1 } else { 1 };
    let mut test = |dh: i32, dv: i32| connects(offset(h, dh, v, dv));
    let mut c = Context::default();
    if need.up {
        c.up = test(0, sv);
    }
    if need.down {
        c.down = test(0, -sv);
    }
    if need.left {
        c.left = test(-sh, 0);
    }
    if need.right {
        c.right = test(sh, 0);
    }
    if need.top_left {
        c.top_left = c.up && c.left && test(-sh, sv);
    }
    if need.top_right {
        c.top_right = c.up && c.right && test(sh, sv);
    }
    if need.bottom_left {
        c.bottom_left = c.down && c.left && test(-sh, -sv);
    }
    if need.bottom_right {
        c.bottom_right = c.down && c.right && test(sh, -sv);
    }
    c
}

// --- quads --------------------------------------------------------------------------------------------

/// One face of a full-cube model element as its JSON writes it (`uv` in texels, `rotation` in
/// degrees).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelFace {
    pub dir: Dir,
    pub uv: [f32; 4],
    pub rotation: i32,
}

/// `FaceInfo`: the unit cube's corners for each face, in `Dir::ALL` order, in vertex order (top
/// left, bottom left, bottom right, top right seen from the front).
const CORNERS: [[[f32; 3]; 4]; 6] = [
    [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]],
    [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
    [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]],
    [[0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
    [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
];

const fn dir_index(d: Dir) -> usize {
    match d {
        Dir::Down => 0,
        Dir::Up => 1,
        Dir::North => 2,
        Dir::South => 3,
        Dir::West => 4,
        Dir::East => 5,
    }
}

/// `BlockFaceUV.getU/getV(vertex)`: the uv of vertex `i` of a face with `uv` turned by `rotation`.
pub fn vertex_uv(uv: [f32; 4], rotation: i32, i: usize) -> [f32; 2] {
    let shifted = (i + (rotation.rem_euclid(360) / 90) as usize) % 4;
    let u = if shifted == 0 || shifted == 1 { uv[0] } else { uv[2] };
    let v = if shifted == 0 || shifted == 3 { uv[1] } else { uv[3] };
    [u, v]
}

/// `BlockModelRotation`: a point of the block (0 to 1) turned about its centre by a blockstate's
/// `x` and then its `y` (degrees, multiples of 90).
pub fn rotate_point(p: [f32; 3], x: i32, y: i32) -> [f32; 3] {
    let [mut px, mut py, mut pz] = [p[0] - 0.5, p[1] - 0.5, p[2] - 0.5];
    for _ in 0..x.rem_euclid(360) / 90 {
        (py, pz) = (pz, -py);
    }
    for _ in 0..y.rem_euclid(360) / 90 {
        (px, pz) = (-pz, px);
    }
    [px + 0.5, py + 0.5, pz + 0.5]
}

/// The direction a model face points to once a blockstate's `x` and `y` turned it.
pub fn rotate_dir(d: Dir, x: i32, y: i32) -> Dir {
    let n = d.normal().map(|c| c as f32 * 0.5 + 0.5);
    let r = rotate_point(n, x, y).map(|c| ((c - 0.5) * 2.0).round() as i32);
    Dir::from_normal(r).unwrap_or(d)
}

/// A face vanilla baked: the direction it points to, its corners (vertex order) and each corner's
/// uv in texels of its sprite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Baked {
    pub dir: Dir,
    pub corners: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
}

/// `FaceBakery.bakeQuad` for a full-cube element turned by a blockstate's `x` and `y` (no uvlock).
pub fn bake(face: &ModelFace, x: i32, y: i32) -> Baked {
    let corners = CORNERS[dir_index(face.dir)].map(|c| rotate_point(c, x, y));
    let uvs = [0, 1, 2, 3].map(|i| vertex_uv(face.uv, face.rotation, i));
    Baked { dir: rotate_dir(face.dir, x, y), corners, uvs }
}

/// A quad in the form a block entity draws it: corners in vertex order and one uv rectangle (u0,
/// v0, u1, v1 in texels) laid on them as (u0, v0), (u0, v1), (u1, v1), (u1, v0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [[f32; 3]; 4],
    pub uv: [f32; 4],
}

/// The corners of `baked` with `uvs` in place of its own, started at the corner that makes the
/// uvs fit a [`Quad`]'s rectangle (the order keeps going round the same way, so the face still
/// faces out). None when the uvs are no rectangle.
pub fn as_quad(corners: [[f32; 3]; 4], uvs: [[f32; 2]; 4]) -> Option<Quad> {
    (0..4).find_map(|k| {
        let w = |i: usize| uvs[(k + i) % 4];
        let fits = w(0)[0] == w(1)[0] && w(1)[1] == w(2)[1] && w(2)[0] == w(3)[0] && w(3)[1] == w(0)[1];
        fits.then(|| Quad {
            corners: [0, 1, 2, 3].map(|i| corners[(k + i) % 4]),
            uv: [w(0)[0], w(0)[1], w(2)[0], w(2)[1]],
        })
    })
}

/// `CTModel.getQuads`: `baked` with every uv moved into tile `index` of the sheet of `ty`.
pub fn shifted(baked: &Baked, ty: CtType, index: i32) -> Option<Quad> {
    as_quad(baked.corners, baked.uvs.map(|uv| ty.target_uv(uv, index)))
}

// --- the Item Vault ---------------------------------------------------------------------------------

/// Which of Create's vault textures a face of `create:block/item_vault` carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultSheet {
    Top,
    Front,
    Side,
    Bottom,
}

impl VaultSheet {
    /// `AllSpriteShifts.vault(name)`: the sprite the model names (`_small`) and the sheet a vault
    /// takes its tiles from: `_medium` for a vault that isn't `large`, `_large` for one that is.
    pub const fn shift(self, large: bool) -> Shift {
        macro_rules! sheet {
            ($n:literal) => {
                Shift {
                    ty: CtType::Rectangle,
                    original: concat!("create:block/vault/vault_", $n, "_small"),
                    target: if large {
                        concat!("create:block/vault/vault_", $n, "_large")
                    } else {
                        concat!("create:block/vault/vault_", $n, "_medium")
                    },
                }
            };
        }
        match self {
            VaultSheet::Top => sheet!("top"),
            VaultSheet::Front => sheet!("front"),
            VaultSheet::Side => sheet!("side"),
            VaultSheet::Bottom => sheet!("bottom"),
        }
    }
}

/// `models/block/item_vault.json`: its one element's faces and the texture each names.
pub const VAULT_MODEL: [(ModelFace, VaultSheet); 6] = [
    (ModelFace { dir: Dir::North, uv: [0.0, 0.0, 16.0, 16.0], rotation: 0 }, VaultSheet::Front),
    (ModelFace { dir: Dir::East, uv: [0.0, 0.0, 16.0, 16.0], rotation: 90 }, VaultSheet::Side),
    (ModelFace { dir: Dir::South, uv: [0.0, 0.0, 16.0, 16.0], rotation: 0 }, VaultSheet::Front),
    (ModelFace { dir: Dir::West, uv: [0.0, 16.0, 16.0, 0.0], rotation: 90 }, VaultSheet::Side),
    (ModelFace { dir: Dir::Up, uv: [0.0, 0.0, 16.0, 16.0], rotation: 0 }, VaultSheet::Top),
    (ModelFace { dir: Dir::Down, uv: [0.0, 0.0, 16.0, 16.0], rotation: 0 }, VaultSheet::Bottom),
];

/// `blockstates/item_vault.json`: the model's `y` turn for an axis (`x` turns it 90).
pub const fn vault_model_y(axis: VaultAxis) -> i32 {
    match axis {
        VaultAxis::X => 90,
        VaultAxis::Z => 0,
    }
}

fn horizontal_axis(axis: VaultAxis) -> Axis {
    match axis {
        VaultAxis::X => Axis::X,
        VaultAxis::Z => Axis::Z,
    }
}

/// `ItemVaultCTBehaviour.getShift`: the sheet a world face of a vault block takes.
pub fn vault_sheet(axis: VaultAxis, face: Dir) -> VaultSheet {
    if face.axis() == horizontal_axis(axis) {
        VaultSheet::Front
    } else if face == Dir::Up {
        VaultSheet::Top
    } else if face == Dir::Down {
        VaultSheet::Bottom
    } else {
        VaultSheet::Side
    }
}

/// `ItemVaultCTBehaviour.getUpDirection` and `getRightDirection` (no UV reversal).
pub fn vault_frame(axis: VaultAxis, face: Dir) -> Frame {
    let along = horizontal_axis(axis);
    let along_x = axis == VaultAxis::X;
    let vertical = face.axis() == Axis::Y;
    let up = if vertical && along_x {
        default_up(face).clockwise_about(Axis::Y)
    } else if face.axis() == along || vertical {
        default_up(face)
    } else if along_x {
        Dir::East
    } else {
        Dir::North
    };
    let right = if vertical && along_x {
        default_right(face).clockwise_about(Axis::Y)
    } else if face.axis() == along || vertical {
        default_right(face)
    } else if face.sign() > 0 {
        Dir::Up
    } else {
        Dir::Down
    };
    Frame { up, right, flip_h: false, flip_v: false }
}

/// One face of a vault block to draw: the quad on the connected sheet (`sprite`), and the same face
/// on the model's own texture (`plain` on `original`) for when the sheet isn't there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VaultFace {
    pub dir: Dir,
    pub sprite: &'static str,
    pub quad: Quad,
    pub original: &'static str,
    pub plain: Quad,
}

/// The faces of the vault block at `pos`, of the vault led by `controller` (`width` wide, `length`
/// long along `axis`; `large` is the block's state). Two blocks connect when both belong to that
/// vault (`ItemVaultCTBehaviour.connectsTo`: `ConnectivityHandler.isConnected`, one controller); a
/// face against another block of the vault is left out.
pub fn vault_faces(pos: Pos, controller: Pos, axis: VaultAxis, width: i32, length: i32, large: bool) -> Vec<VaultFace> {
    let inside = |at: Pos| item_vault::contains(controller, axis, width, length, at);
    let y = vault_model_y(axis);
    let mut out = Vec::new();
    for (model, _) in VAULT_MODEL {
        let baked = bake(&model, 0, y);
        let dir = baked.dir;
        let n = dir.normal();
        if inside([pos[0] + n[0], pos[1] + n[1], pos[2] + n[2]]) {
            continue;
        }
        let shift = vault_sheet(axis, dir).shift(large);
        let context = build_context(dir, vault_frame(axis, dir), shift.ty.requirement(), |o| {
            inside([pos[0] + o[0], pos[1] + o[1], pos[2] + o[2]])
        });
        let index = shift.ty.texture_index(&context);
        let (Some(quad), Some(plain)) = (shifted(&baked, shift.ty, index), as_quad(baked.corners, baked.uvs)) else {
            continue;
        };
        out.push(VaultFace { dir, sprite: shift.target, quad, original: shift.original, plain });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(up: bool, down: bool, left: bool, right: bool) -> Context {
        Context { up, down, left, right, ..Context::default() }
    }

    #[test]
    fn a_rectangle_picks_its_tile_by_the_four_sides() {
        let r = CtType::Rectangle;
        assert_eq!(r.texture_index(&ctx(false, false, false, false)), 12);
        assert_eq!(r.texture_index(&ctx(true, true, true, true)), 6);
        assert_eq!(r.texture_index(&ctx(false, true, false, true)), 1);
        assert_eq!(r.texture_index(&ctx(true, false, true, false)), 11);
        assert_eq!(r.tile(6), [8.0, 4.0, 12.0, 8.0]);
        assert_eq!(r.tile(12), [0.0, 12.0, 4.0, 16.0]);
    }

    #[test]
    fn omnidirectional_tiles_follow_creates_table() {
        let o = CtType::Omnidirectional;
        assert_eq!(o.texture_index(&Context::default()), 0);
        let all = Context {
            up: true,
            down: true,
            left: true,
            right: true,
            top_left: true,
            top_right: true,
            bottom_left: true,
            bottom_right: true,
        };
        assert_eq!(o.texture_index(&all), 6 + 8 * 6);
        // Surrounded but for the top left corner: tileX 1 + 2 + 1 (top right), tileY 3 + 3.
        assert_eq!(o.texture_index(&Context { top_left: false, ..all }), 4 + 8 * 6);
        // A border on the right with both left corners: row 4.
        let c = Context { right: false, top_right: false, bottom_right: false, ..all };
        assert_eq!(o.texture_index(&c), 2 + 8 * 4);
        assert_eq!(o.tile(54), [12.0, 12.0, 14.0, 14.0]);
    }

    #[test]
    fn small_types_and_the_target_uv() {
        assert_eq!(CtType::Horizontal.texture_index(&ctx(false, false, true, true)), 3);
        assert_eq!(CtType::HorizontalKryppers.texture_index(&ctx(false, false, true, false)), 3);
        assert_eq!(CtType::Vertical.texture_index(&ctx(false, true, false, false)), 2);
        assert_eq!(CtType::Cross.texture_index(&ctx(true, false, false, true)), 9);
        assert_eq!(CtType::Roof.texture_index(&ctx(true, true, true, true)), 5);
        assert_eq!(CtType::RoofStair.texture_index(&ctx(true, true, false, false)), 10);
        // An omnidirectional sheet's tiles are an eighth of it.
        assert_eq!(CtType::Omnidirectional.target_uv([16.0, 0.0], 9), [4.0, 2.0]);
        // The sprite's corners land on the tile's.
        assert_eq!(CtType::Rectangle.target_uv([0.0, 0.0], 6), [8.0, 4.0]);
        assert_eq!(CtType::Rectangle.target_uv([16.0, 16.0], 6), [12.0, 8.0]);
    }

    #[test]
    fn the_default_frame_looks_from_the_front() {
        // Seen from the north, right is west and up is up; from the south, right is east.
        let mut seen = Vec::new();
        build_context(Dir::North, default_frame(Dir::North), AXIS_ALIGNED, |o| {
            seen.push(o);
            false
        });
        assert_eq!(seen, vec![[0, 1, 0], [0, -1, 0], [1, 0, 0], [-1, 0, 0]]);
        let c = build_context(Dir::South, default_frame(Dir::South), AXIS_ALIGNED, |o| o == [1, 0, 0]);
        assert_eq!(c, ctx(false, false, false, true));
        // The bottom face turns both ways round.
        let c = build_context(Dir::Down, default_frame(Dir::Down), AXIS_ALIGNED, |o| o == [0, 0, 1]);
        assert_eq!(c, ctx(true, false, false, false));
        // A corner is asked only when both its sides connect.
        let c = build_context(Dir::North, default_frame(Dir::North), ALL, |o| o == [0, 1, 0] || o == [-1, 1, 0]);
        assert!(!c.top_right && c.up);
    }

    #[test]
    fn a_vault_looks_along_its_axis() {
        // Create's frames, face by face.
        assert_eq!(vault_frame(VaultAxis::Z, Dir::East).up, Dir::North);
        assert_eq!(vault_frame(VaultAxis::Z, Dir::East).right, Dir::Up);
        assert_eq!(vault_frame(VaultAxis::Z, Dir::West).right, Dir::Down);
        assert_eq!(vault_frame(VaultAxis::Z, Dir::North), default_frame(Dir::North));
        assert_eq!(vault_frame(VaultAxis::Z, Dir::Up), default_frame(Dir::Up));
        assert_eq!(vault_frame(VaultAxis::X, Dir::Up).up, Dir::East);
        assert_eq!(vault_frame(VaultAxis::X, Dir::Up).right, Dir::North);
        assert_eq!(vault_frame(VaultAxis::X, Dir::North).up, Dir::East);
        assert_eq!(vault_frame(VaultAxis::X, Dir::East), default_frame(Dir::East));
        assert_eq!(vault_sheet(VaultAxis::X, Dir::West), VaultSheet::Front);
        assert_eq!(vault_sheet(VaultAxis::X, Dir::South), VaultSheet::Side);
        assert_eq!(vault_sheet(VaultAxis::Z, Dir::Down), VaultSheet::Bottom);
        assert_eq!(VaultSheet::Top.shift(false).target, "create:block/vault/vault_top_medium");
        assert_eq!(VaultSheet::Side.shift(true).target, "create:block/vault/vault_side_large");
        assert_eq!(VaultSheet::Front.shift(true).original, "create:block/vault/vault_front_small");
    }

    #[test]
    fn every_vault_sheet_is_listed() {
        for sheet in [VaultSheet::Top, VaultSheet::Front, VaultSheet::Side, VaultSheet::Bottom] {
            for large in [false, true] {
                assert!(SHEETS.contains(&sheet.shift(large).target), "{sheet:?} {large}");
            }
        }
    }

    #[test]
    fn blockstate_turns_match_vanilla() {
        // y 90 takes north to east; x 90 takes north down and x 270 takes it up (a piston).
        assert_eq!(rotate_dir(Dir::North, 0, 90), Dir::East);
        assert_eq!(rotate_dir(Dir::East, 0, 90), Dir::South);
        assert_eq!(rotate_dir(Dir::North, 90, 0), Dir::Down);
        assert_eq!(rotate_dir(Dir::North, 270, 0), Dir::Up);
        assert_eq!(rotate_dir(Dir::North, 270, 90), Dir::Up);
        let b = bake(&ModelFace { dir: Dir::North, uv: [0.0, 0.0, 16.0, 16.0], rotation: 0 }, 0, 90);
        assert_eq!(b.dir, Dir::East);
        assert!(b.corners.iter().all(|c| c[0] == 1.0));
    }

    #[test]
    fn a_turned_face_keeps_each_corners_uv() {
        let face = ModelFace { dir: Dir::East, uv: [0.0, 0.0, 16.0, 16.0], rotation: 90 };
        let b = bake(&face, 0, 0);
        assert_eq!(b.uvs, [[0.0, 16.0], [16.0, 16.0], [16.0, 0.0], [0.0, 0.0]]);
        let q = as_quad(b.corners, b.uvs).unwrap();
        let drawn = |i: usize| match i {
            0 => [q.uv[0], q.uv[1]],
            1 => [q.uv[0], q.uv[3]],
            2 => [q.uv[2], q.uv[3]],
            _ => [q.uv[2], q.uv[1]],
        };
        for i in 0..4 {
            let at = b.corners.iter().position(|c| *c == q.corners[i]).unwrap();
            assert_eq!(drawn(i), b.uvs[at]);
        }
        // Still round the same way: the face points east.
        let [a, bb, c, _] = q.corners;
        let (e, f) = ([bb[0] - a[0], bb[1] - a[1], bb[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let normal = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
        assert!(normal[0] > 0.0);
    }

    #[test]
    fn a_lone_vault_block_shows_the_whole_small_vault_tile() {
        let faces = vault_faces([0, 0, 0], [0, 0, 0], VaultAxis::Z, 1, 1, false);
        assert_eq!(faces.len(), 6);
        let north = faces.iter().find(|f| f.dir == Dir::North).unwrap();
        assert_eq!(north.sprite, "create:block/vault/vault_front_medium");
        assert_eq!(north.quad.uv, [0.0, 12.0, 4.0, 16.0]);
        assert_eq!(north.plain.uv, [0.0, 0.0, 16.0, 16.0]);
        assert_eq!(north.original, "create:block/vault/vault_front_small");
    }

    #[test]
    fn a_long_vault_runs_its_sides_together() {
        // One wide, three long along z, controller at the north end.
        let faces = |z| vault_faces([0, 0, z], [0, 0, 0], VaultAxis::Z, 1, 3, false);
        let middle = faces(1);
        assert_eq!(middle.len(), 4, "the faces between blocks are hidden");
        let east = middle.iter().find(|f| f.dir == Dir::East).unwrap();
        // Up is north and down south along the side: both connect.
        let index = CtType::Rectangle.texture_index(&ctx(true, true, false, false));
        let tile = CtType::Rectangle.tile(index);
        let mut us = [east.quad.uv[0], east.quad.uv[2]];
        let mut vs = [east.quad.uv[1], east.quad.uv[3]];
        us.sort_by(f32::total_cmp);
        vs.sort_by(f32::total_cmp);
        assert_eq!([us[0], vs[0], us[1], vs[1]], tile);
        // The north end's side connects only south (down).
        let end = faces(0);
        let east = end.iter().find(|f| f.dir == Dir::East).unwrap();
        let tile = CtType::Rectangle.tile(CtType::Rectangle.texture_index(&ctx(false, true, false, false)));
        assert!(east.quad.uv.iter().all(|t| [tile[0], tile[2]].contains(t) || [tile[1], tile[3]].contains(t)));
        assert_eq!(end.len(), 5);
    }

    #[test]
    fn the_middle_of_a_wide_vaults_front_connects_all_round() {
        // Three wide and long along x, controller at the low corner: the front (west) face of the
        // block in the middle of the end layer.
        let faces = vault_faces([0, 1, 1], [0, 0, 0], VaultAxis::X, 3, 3, true);
        let west = faces.iter().find(|f| f.dir == Dir::West).unwrap();
        assert_eq!(west.sprite, "create:block/vault/vault_front_large");
        let tile = CtType::Rectangle.tile(6);
        let mut us = [west.quad.uv[0], west.quad.uv[2]];
        let mut vs = [west.quad.uv[1], west.quad.uv[3]];
        us.sort_by(f32::total_cmp);
        vs.sort_by(f32::total_cmp);
        assert_eq!([us[0], vs[0], us[1], vs[1]], tile);
        // Only that face is outside: it has blocks of the vault on five sides.
        assert_eq!(faces.len(), 1);
    }
}
