//! Where a moved section of a Ponder scene takes a point of a block: the pose `ponder/render.rs` draws the block under.
//!
//! The game turns a spinning part after everything else, about a pivot in the block's own cell, so a part of a block that
//! a scene moved has to be told where its pivot and axis went, or it circles the place the block came from.

/// A block's shift and its turn about its centre: roll about z, then yaw about y, then pitch about x, in degrees, as the
/// renderer pushes them (the last pushed is the first a point meets).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub shift: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

impl Pose {
    /// Where a direction points under the pose.
    pub fn direction(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.pitch.to_radians().sin_cos();
        let (y, z) = (y * c - z * s, y * s + z * c);
        let (s, c) = self.yaw.to_radians().sin_cos();
        let (x, z) = (x * c + z * s, z * c - x * s);
        let (s, c) = self.roll.to_radians().sin_cos();
        [x * c - y * s, x * s + y * c, z]
    }

    /// Where a point of the block's cell is under the pose.
    pub fn point(&self, p: [f32; 3]) -> [f32; 3] {
        let turned = self.direction(p.map(|v| v - 0.5));
        std::array::from_fn(|i| turned[i] + 0.5 + self.shift[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: Pose = Pose { shift: [0.0; 3], pitch: 0.0, yaw: 0.0, roll: 0.0 };

    fn close(a: [f32; 3], b: [f32; 3]) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-5), "{a:?} {b:?}");
    }

    #[test]
    fn a_sliding_shaft_turns_about_where_it_is() {
        let pose = Pose { shift: [0.0, 0.75, -0.25], ..STILL };
        close(pose.point([0.5; 3]), [0.5, 1.25, 0.25]);
        close(pose.direction([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn turns_are_right_handed_about_the_blocks_centre() {
        close(Pose { yaw: 90.0, ..STILL }.direction([0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]);
        close(Pose { pitch: 90.0, ..STILL }.direction([0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
        close(Pose { roll: 90.0, ..STILL }.direction([1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]);
        close(Pose { yaw: 37.0, roll: 12.0, ..STILL }.point([0.5; 3]), [0.5; 3]);
    }

    #[test]
    fn a_point_is_pitched_before_it_is_yawed() {
        // y goes to z by the pitch, and then to x by the yaw.
        close(Pose { pitch: 90.0, yaw: 90.0, ..STILL }.direction([0.0, 1.0, 0.0]), [1.0, 0.0, 0.0]);
    }
}
