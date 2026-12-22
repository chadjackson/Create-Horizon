//! The first-person pose of a Sand Paper in use (`SandPaperItemRenderer`), as a list of pose-stack steps
//! (each acts on what is drawn after it, as `PoseStack` does) that the client's `render_hand` glue applies.
//!
//! Create's paper uses vanilla's eating animation, so the hand is posed by `ItemInHandRenderer`'s
//! `applyEatTransform` and `applyItemArmTransform`, then the flat item's `firstperson_*hand` display
//! (`item/generated`), and inside that Create's renderer turns the paper flat and to the side, and draws
//! the item it polishes with a bob of its own. Horizon leaves a hand's default geometry out when a mod
//! draws it itself, so all of it is written here: [`held`] up to the display, then [`polished_item`] for
//! the item on the paper and [`paper_turn`] for the paper.

/// One step of a pose stack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// `translate`, in blocks.
    Translate([f32; 3]),
    /// `mulPose(Axis.rotationDegrees)` about the origin, counter-clockwise seen from the axis' positive end.
    Rotate([f32; 3], f32),
    Scale([f32; 3]),
}

const X: [f32; 3] = [1.0, 0.0, 0.0];
const Y: [f32; 3] = [0.0, 1.0, 0.0];
const Z: [f32; 3] = [0.0, 0.0, 1.0];

/// Where a use stands this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Use {
    /// `getUseItemRemainingTicks`.
    pub remaining: f32,
    /// The paper's use duration (32).
    pub duration: f32,
    /// The part of the tick past.
    pub partial: f32,
}

impl Use {
    /// `getUseItemRemainingTicks() - partialTick + 1`, at most the whole use (the frame the use starts
    /// would otherwise read past it).
    fn time(self) -> f32 {
        (self.remaining - self.partial + 1.0).min(self.duration)
    }

    fn fraction(self) -> f32 {
        self.time() / self.duration.max(1.0)
    }

    /// The eating bob's height: `abs(cos(time / 4 * PI) * 0.1)` once a fifth of the use has passed (`time / duration < 0.8`;
    /// `time` counts down), none before.
    fn bob(self) -> f32 {
        if self.fraction() < 0.8 {
            ((self.time() / 4.0 * std::f32::consts::PI).cos() * 0.1).abs()
        } else {
            0.0
        }
    }
}

fn side(left: bool) -> f32 {
    if left { -1.0 } else { 1.0 }
}

/// The pose of the paper's hand up to the item's display transform: `applyEatTransform`,
/// `applyItemArmTransform` (`inverse_height` is `HandRender::equip`), then `item/generated`'s
/// `firstperson_righthand` (mirrored on the left arm as `ItemTransform.apply` does).
pub fn held(left: bool, inverse_height: f32, at: Use) -> Vec<Op> {
    let invert = side(left);
    let mut ops = Vec::with_capacity(10);
    let bob = at.bob();
    if bob != 0.0 {
        ops.push(Op::Translate([0.0, bob, 0.0]));
    }
    let jiggle = 1.0 - at.fraction().powi(27);
    ops.push(Op::Translate([jiggle * 0.6 * invert, jiggle * -0.5, 0.0]));
    ops.push(Op::Rotate(Y, invert * jiggle * 90.0));
    ops.push(Op::Rotate(X, jiggle * 10.0));
    ops.push(Op::Rotate(Z, invert * jiggle * 30.0));
    ops.push(Op::Translate([invert * 0.56, -0.52 - inverse_height * 0.6, -0.72]));
    ops.push(Op::Translate([invert * 1.13 / 16.0, 3.2 / 16.0, 1.13 / 16.0]));
    ops.push(Op::Rotate(Y, invert * -90.0));
    ops.push(Op::Rotate(Z, invert * 25.0));
    ops.push(Op::Scale([0.68; 3]));
    ops
}

/// `SandPaperItemRenderer` for the item being polished, from the paper's display space: turned 40 degrees
/// and bobbing the other way to the hand; draw it with the GUI display.
pub fn polished_item(left: bool, at: Use) -> Vec<Op> {
    let mut ops = vec![Op::Rotate(Y, side(left) * 40.0)];
    let bob = at.bob();
    if bob != 0.0 {
        ops.push(Op::Translate([0.0, -bob, 0.0]));
    }
    ops
}

/// `SandPaperItemRenderer` for the paper itself in first person while it is used: flat, to the side.
/// Draw it with no display transform after this.
pub fn paper_turn(left: bool) -> Vec<Op> {
    let m = side(left);
    vec![
        Op::Translate([m * 0.5, 0.0, -0.25]),
        Op::Rotate(Z, m * 40.0),
        Op::Rotate(X, m * 10.0),
        Op::Rotate(Y, m * 90.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where `ops` take `point` (the last op acts first).
    fn place(ops: &[Op], point: [f32; 3]) -> [f32; 3] {
        ops.iter().rev().fold(point, |p, op| match *op {
            Op::Translate(by) => [p[0] + by[0], p[1] + by[1], p[2] + by[2]],
            Op::Scale(by) => [p[0] * by[0], p[1] * by[1], p[2] * by[2]],
            Op::Rotate(axis, degrees) => {
                let (s, c) = degrees.to_radians().sin_cos();
                match axis {
                    X => [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c],
                    Y => [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c],
                    _ => [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]],
                }
            }
        })
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    const START: Use = Use { remaining: 32.0, duration: 32.0, partial: 0.0 };

    #[test]
    fn at_the_start_of_the_use_the_hand_is_where_it_is_held() {
        // jiggle 0 and no bob: only the arm's place and the display are left.
        let ops = held(false, 0.0, START);
        assert!(close(place(&ops, [0.0; 3]), [0.56 + 1.13 / 16.0, -0.52 + 3.2 / 16.0, -0.72 + 1.13 / 16.0]));
    }

    #[test]
    fn the_left_arm_holds_it_as_the_mirror_of_the_right() {
        let mid = Use { remaining: 13.0, duration: 32.0, partial: 0.4 };
        for point in [[0.0; 3], [0.3, -0.2, 0.1], [0.5, 0.5, 0.5]] {
            let right = place(&held(false, 0.2, mid), point);
            let mirrored = [-point[0], point[1], point[2]];
            let left = place(&held(true, 0.2, mid), mirrored);
            assert!(close([-left[0], left[1], left[2]], right), "{point:?}");
        }
    }

    #[test]
    fn the_hand_bobs_once_a_fifth_of_the_use_has_passed() {
        let early = Use { remaining: 29.0, duration: 32.0, partial: 0.0 };
        assert_eq!(early.bob(), 0.0);
        assert_eq!(polished_item(false, early).len(), 1);
        // 17 / 32 of the use left: cos(17 / 4 * PI) is cos(PI / 4).
        let later = Use { remaining: 16.0, duration: 32.0, partial: 0.0 };
        assert!((later.bob() - 0.1 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert!(matches!(held(false, 0.0, later)[0], Op::Translate([_, y, _]) if y > 0.0));
        assert!(matches!(polished_item(false, later)[1], Op::Translate([_, y, _]) if y < 0.0));
    }

    #[test]
    fn mid_use_the_hand_is_brought_in_towards_the_mouth() {
        let mid = Use { remaining: 16.0, duration: 32.0, partial: 0.0 };
        let held_at = place(&held(false, 0.0, mid), [0.0; 3]);
        let start_at = place(&held(false, 0.0, START), [0.0; 3]);
        assert!(held_at[0] < start_at[0], "{held_at:?} vs {start_at:?}");
    }

    #[test]
    fn the_paper_is_turned_flat_to_the_side() {
        // Its face (+z out of the sprite) no longer faces the viewer: it ends up in the screen's plane.
        let normal = place(&[Op::Rotate(Z, 40.0), Op::Rotate(X, 10.0), Op::Rotate(Y, 90.0)], [0.0, 0.0, 1.0]);
        assert!(normal[2].abs() < 1e-4, "{normal:?}");
        assert!(close(place(&paper_turn(false), [0.0; 3]), [0.5, 0.0, -0.25]));
    }
}
