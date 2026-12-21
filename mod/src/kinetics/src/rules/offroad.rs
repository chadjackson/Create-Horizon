//! Offroad (the third part of the Create Aeronautics 1.3.3 bundle): the Wheel Mount and its tires, as the rules of a
//! wheel on a ship, with no game types. The glue is `machines/wheel_mount.rs` (the block) and
//! `machines/airship/wheels.rs` (the wheels pushing a ship); the suspension and tyre laws themselves are the Cogtopia
//! port's measured `offroad-core` (vendored, `mod/src/vendor/offroad-core`).
//!
//! Where each number comes from (as `docs/airships.md` says it):
//! - `docs`: the mod's in-game texts (the mount's and the tires' tooltips);
//! - `data`: its block states and data files;
//! - `measured`: the Cogtopia port's Java lab on Offroad 1.3.0 (`reports/workstreams/java-offroad.md` there);
//! - `config`: its server config's defaults, as that lab read them;
//! - `assumed`: chosen here, each saying why.

use crate::{Axis, Dir, Pos};

pub const WHEEL_MOUNT: &str = "offroad:wheel_mount";
pub const SMALL_TIRE: &str = "offroad:small_tire";
pub const TIRE: &str = "offroad:tire";
pub const LARGE_TIRE: &str = "offroad:large_tire";
pub const MONSTROUS_TIRE: &str = "offroad:monstrous_tire";
/// The four tires, smallest first (`docs`: each "Places the tire on the mount" when right-clicked on one).
pub const TIRES: [&str; 4] = [SMALL_TIRE, TIRE, LARGE_TIRE, MONSTROUS_TIRE];

/// `config`: the Wheel Mount's stress impact (`wheel_mount = 16` in `offroad-server.toml`, as the lab read it).
pub const MOUNT_IMPACT: f32 = 16.0;
/// `measured`: a Wheel Mount weighs 2.0 mass units (it is in `#sable:heavy`, as stone is); a tire adds nothing.
pub const MOUNT_MASS: f64 = 2.0;
/// `measured`: the block entity's `ScrollValue` (Suspension Strength) starts at 10. Its value panel isn't ported, so
/// it stays there unless set in the block entity's data.
pub const DEFAULT_SUSPENSION: i32 = 10;
/// `assumed`: the tire's centre, where its suspension ray starts, is one block in front of the mount (the tire sits
/// on the mount's front face, `docs`: "Must be placed on the front of a Wheel Mount"), at the mount's height (the lab
/// measured the axle at the mount block's centre height at full extension).
pub const TIRE_OFFSET: f64 = 1.0;
/// `assumed`: a turning tire holds the ground along its heading as strongly as the measured tyre holds it sideways
/// (7.624 per second): the grip that pulls the contact toward the rim's speed.
pub const DRIVE_GRIP_PER_S: f64 = 7.624;

/// `assumed`: a driven or braked tire pushes the ground no harder than 0.4 of its share of the ship's weight, the
/// measured tyre's equivalent friction at 5 blocks/s (its drag there over its load). At 1 g (`offroad-core`'s brake) a
/// car as tall as it is long tips over onto its nose when it brakes or its wheels reverse.
pub const DRIVE_TRACTION: f64 = 0.4;

/// Whether `item` is one of the four tires.
pub fn is_tire(item: &str) -> bool {
    TIRES.contains(&item)
}

/// The model the mount draws for tire `tire` (`offroad:item/<tire>/<tire>`, the mod's own name for it, `data`): a
/// wheel about its middle, its axle along y. The package has no such model; the player's art pack
/// (`tools/aeronautics_art.py`) brings it, and without it the mount draws its placeholder.
pub fn tire_model(tire: &str) -> Option<String> {
    let path = tire.strip_prefix("offroad:").filter(|_| is_tire(tire))?;
    Some(format!("offroad:item/{path}/{path}"))
}

/// `data`: a Wheel Mount faces one of the four horizontal directions (its block states have no vertical one).
pub fn mount_facing(facing: Option<&str>) -> Dir {
    match facing.and_then(Dir::from_name) {
        Some(d) if d.axis() != Axis::Y => d,
        _ => Dir::North,
    }
}

/// `assumed`: a placed Wheel Mount faces away from the face it was put against when that face is a side (on a
/// ship's side, its tire outward and its back to the ship), else the way the player looks (`horizontal`).
pub fn placement_facing(against: Dir, horizontal: Dir) -> Dir {
    if against.axis() == Axis::Y { mount_facing(Some(horizontal.name())) } else { against }
}

fn unit(d: Dir) -> [f64; 3] {
    let n = d.normal();
    [f64::from(n[0]), f64::from(n[1]), f64::from(n[2])]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The way a tire on a mount facing `facing` rolls the ship when the mount turns at a positive speed, ship-local.
///
/// `measured`: the tire's axle runs along the mount's facing (the lab's car had its mounts facing east and west and
/// rolled north-south). `assumed`: a positive speed turns it right-handed about the positive end of that axis, as
/// Create's speeds are signed, so the bottom of the tire moves one way and the ship the other: `axis × up`.
pub fn rolling_direction(facing: Dir) -> [f64; 3] {
    let axis = match facing.axis() {
        Axis::X => Dir::East,
        Axis::Z => Dir::South,
        Axis::Y => Dir::Up,
    };
    cross(unit(axis), [0.0, 1.0, 0.0])
}

/// The frame `offroad-core` reads a wheel in (`+X` forward, `+Y` up, `+Z` right), as ship-local unit vectors: forward
/// is [`rolling_direction`], right is `forward × up`.
pub fn wheel_frame(facing: Dir) -> [[f64; 3]; 3] {
    let forward = rolling_direction(facing);
    let up = [0.0, 1.0, 0.0];
    [forward, up, cross(forward, up)]
}

/// Where a mount's suspension ray starts, local to the ship's origin corner: [`TIRE_OFFSET`] in front of the mount's
/// centre.
pub fn axle(mount: Pos, facing: Dir) -> [f64; 3] {
    let n = unit(facing);
    [0, 1, 2].map(|i| f64::from(mount[i]) + 0.5 + n[i] * TIRE_OFFSET)
}

/// The two sides of a mount that steer it (`docs`: "When Powered From Side: Steers the wheel toward the side the signal
/// is from"): the faces across its facing in the level, first the one the tire rolls toward at a positive speed.
pub fn steering_sides(facing: Dir) -> [Dir; 2] {
    let f = rolling_direction(facing);
    let ahead = Dir::ALL.into_iter().find(|d| unit(*d) == f).unwrap_or(Dir::South);
    [ahead, ahead.opposite()]
}

/// The steering input `offroad-core` takes (`-1..=1`, positive turning the wheel's heading toward its frame's right),
/// from the redstone on the two [`steering_sides`] (`ahead`, `behind`: their signal strengths).
///
/// `docs`: the wheel turns toward the side the signal is from: the tire, on the mount's front, swings toward that
/// side. Right is `-axis` in the frame (`forward × up`), so a mount facing the positive end of its axis has its tire
/// on the left and turns it ahead by steering right; one facing the negative end the other way round. `assumed`: the
/// angle scales with the signal's strength, the full lock at 15, and the stronger side wins.
pub fn steer(facing: Dir, ahead: i32, behind: i32) -> f64 {
    let net = f64::from(ahead.clamp(0, 15) - behind.clamp(0, 15)) / 15.0;
    if facing.sign() > 0 { net } else { -net }
}

/// The rim's speed of a tire of `radius` blocks turning at `rpm`, in blocks per second.
pub fn rim_speed(rpm: f64, radius: f64) -> f64 {
    let v = rpm * std::f64::consts::TAU / 60.0 * radius;
    if v.is_finite() { v } else { 0.0 }
}

/// The push of a turning tire on the ground along its heading, in newtons (mass units · blocks/s²), for `share` of
/// the ship's mass on it, the contact moving at `v_long` along the heading.
///
/// The measured tyre drags a free wheel back at `rolling · share · v` (`offroad-core` applies that); a driven one
/// rolls at its rim's speed instead, so this adds `rolling · share · rim` and a grip (per second; the drive grip
/// [`DRIVE_GRIP_PER_S`], `assumed`, made safe by [`stable_drag`]) toward the rim's speed: together the contact is
/// pulled to `rim` and settles there. It pushes no harder than [`DRIVE_TRACTION`] times the tire's load `normal` (N, its
/// share of the ship's weight).
pub fn drive_force(rim: f64, v_long: f64, share: f64, rolling: f64, grip: f64, normal: f64) -> f64 {
    if rim == 0.0 || !share.is_finite() || share <= 0.0 || !v_long.is_finite() || !normal.is_finite() {
        return 0.0;
    }
    let limit = DRIVE_TRACTION * normal.max(0.0);
    (rolling * share * rim + grip * share * (rim - v_long)).clamp(-limit, limit)
}

/// A drag of `lambda` per second on `share` of the ship's mass, at a point that moves like `moved` along the drag
/// (its share of the effective mass there): no more than takes that point's speed away in one step of `dt`.
///
/// `adapted`: one physics step a tick; past that the drag would overshoot and turn the ship back and forth (the
/// heading drag of wide-set driven tires does, about the vertical). The measured car keeps its measured drags.
pub fn stable_drag(lambda: f64, share: f64, moved: f64, dt: f64) -> f64 {
    let lambda = if lambda.is_finite() { lambda.max(0.0) } else { 0.0 };
    if !(share.is_finite() && share > 0.0 && moved.is_finite() && moved > 0.0 && dt.is_finite() && dt > 0.0) {
        return lambda;
    }
    lambda.min(moved / (share * dt))
}

/// `docs`: redstone on a mount's top "Brakes the attached wheel, increasing friction". The brake is `offroad-core`'s
/// (`assumed` there: the lab published no law): a pull on the wheel's `share` against the contact's motion along the
/// tire, of `g` there and [`DRIVE_TRACTION`] times `g` here. And (`adapted`) no more than stops a point that moves like
/// `moved` in one step of `dt`, so a braked wheel comes to rest instead of shaking about it.
pub fn brake_force(v_long: f64, share: f64, moved: f64, dt: f64, g: f64) -> f64 {
    if !(v_long.is_finite() && share.is_finite() && share > 0.0 && moved.is_finite() && moved > 0.0 && dt > 0.0) {
        return 0.0;
    }
    -v_long.signum() * (DRIVE_TRACTION * share * g).min(moved * v_long.abs() / dt)
}

/// One wheel's spring and damper where it touches the ground, for [`suspension`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strut {
    /// The ground's normal at the contact (unit; the spring pushes the ship along it).
    pub normal: [f64; 3],
    /// From the ship's centre of mass to the contact.
    pub arm: [f64; 3],
    /// N per block of compression (`offroad-core`: `400 · ScrollValue`).
    pub stiffness: f64,
    /// N per block/s (`offroad-core`: `0.0265 · stiffness`).
    pub damping: f64,
    /// Blocks, `0..=` the strut's travel.
    pub compression: f64,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn mul(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

/// Solves `a x = b` for a small square system by Gaussian elimination with partial pivoting; `None` when singular.
fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for col in 0..N {
        let pivot = (col..N).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if !(a[pivot][col].abs() > 1e-12) {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..N {
            let f = a[row][col] / a[col][col];
            for k in col..N {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0; N];
    for row in (0..N).rev() {
        let mut s = b[row];
        for k in row + 1..N {
            s -= a[row][k] * x[k];
        }
        x[row] = s / a[row][row];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// The push of each strut on a ship for one step of `dt` (N along its normal, never pulling), its springs and
/// dampers stepped implicitly together with the ship's body.
///
/// `adapted`: the ship takes one physics step a tick (`dt` 0.05 s), and the measured spring (4 000 N per block per
/// wheel) on ships of a few dozen mass units is far too stiff for that step pushed explicitly: a light raft, or the
/// roll of one with its tires set wide, rings up and flies apart. So the springs are solved as backward Euler solves
/// them, all at once with the body they push (its `mass`, its `inertia` about the centre of mass in world axes,
/// moving at `velocity` and turning at `spin`, with the other forces on it this step: `external` through the centre
/// of mass, its weight and the tyres' pushes, and their `torque` about it): the force each strut gives is the one it
/// will have at the end of the step, so a wheel pushing hard on the ground (driving, braking) is answered by the
/// springs in the same step instead of pitching the ship over its travel first. That never rings up, and at rest it is the measured
/// spring's own (`stiffness · compression` carries the load), so the ship sits at the measured height.
pub fn suspension(
    mass: f64,
    inertia: [[f64; 3]; 3],
    velocity: [f64; 3],
    spin: [f64; 3],
    external: [f64; 3],
    torque: [f64; 3],
    struts: &[Strut],
    dt: f64,
) -> Vec<f64> {
    let mut forces = vec![0.0; struts.len()];
    if !(mass.is_finite() && mass > 0.0 && dt.is_finite() && dt > 0.0) || struts.is_empty() {
        return forces;
    }
    // Each strut's row: the contact's speed along the normal is `j · [v, ω]`.
    let rows: Vec<[f64; 6]> = struts
        .iter()
        .map(|s| {
            let w = cross(s.arm, s.normal);
            [s.normal[0], s.normal[1], s.normal[2], w[0], w[1], w[2]]
        })
        .collect();
    let mut active: Vec<bool> = struts.iter().map(|s| s.stiffness > 0.0 || s.damping > 0.0).collect();
    // Struts that would pull are let go and the rest solved again.
    for _ in 0..=struts.len() {
        let mut a = [[0.0; 6]; 6];
        for i in 0..3 {
            a[i][i] = mass;
            for k in 0..3 {
                a[3 + i][3 + k] = inertia[i][k];
            }
        }
        let iw = mul(&inertia, spin);
        let mut b = [
            mass * velocity[0] + dt * external[0],
            mass * velocity[1] + dt * external[1],
            mass * velocity[2] + dt * external[2],
            iw[0] + dt * torque[0],
            iw[1] + dt * torque[1],
            iw[2] + dt * torque[2],
        ];
        for (s, (j, on)) in struts.iter().zip(rows.iter().zip(&active)) {
            if !on {
                continue;
            }
            let soft = dt * (s.damping.max(0.0) + dt * s.stiffness.max(0.0));
            let push = dt * s.stiffness.max(0.0) * s.compression.max(0.0);
            for r in 0..6 {
                for c in 0..6 {
                    a[r][c] += soft * j[r] * j[c];
                }
                b[r] += push * j[r];
            }
        }
        let Some(next) = solve(a, b) else { return vec![0.0; struts.len()] };
        let mut pulled = false;
        for (i, s) in struts.iter().enumerate() {
            if !active[i] {
                forces[i] = 0.0;
                continue;
            }
            let along: f64 = (0..6).map(|r| rows[i][r] * next[r]).sum();
            let f = s.stiffness.max(0.0) * s.compression.max(0.0)
                - (s.damping.max(0.0) + dt * s.stiffness.max(0.0)) * along;
            if f < 0.0 {
                active[i] = false;
                pulled = true;
            }
            forces[i] = f.max(0.0);
        }
        if !pulled {
            break;
        }
    }
    forces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tire_has_the_mods_model_name() {
        assert_eq!(tire_model(TIRE).as_deref(), Some("offroad:item/tire/tire"));
        assert_eq!(tire_model(MONSTROUS_TIRE).as_deref(), Some("offroad:item/monstrous_tire/monstrous_tire"));
        assert_eq!(tire_model("offroad:wheel_mount"), None);
        assert_eq!(TIRES.iter().filter_map(|t| tire_model(t)).count(), 4);
    }

    #[test]
    fn a_tire_rolls_across_its_mounts_facing() {
        // The lab's car: mounts facing east and west, rolling north-south.
        assert_eq!(rolling_direction(Dir::East), [0.0, 0.0, 1.0]);
        assert_eq!(rolling_direction(Dir::West), [0.0, 0.0, 1.0]);
        assert_eq!(rolling_direction(Dir::North), [-1.0, 0.0, 0.0]);
        assert_eq!(rolling_direction(Dir::South), rolling_direction(Dir::North));
        let [f, u, r] = wheel_frame(Dir::East);
        assert_eq!(f, [0.0, 0.0, 1.0]);
        assert_eq!(u, [0.0, 1.0, 0.0]);
        assert_eq!(r, [-1.0, 0.0, 0.0]);
        assert_eq!(mount_facing(Some("up")), Dir::North);
        assert_eq!(mount_facing(Some("west")), Dir::West);
    }

    /// The ship-local velocity a tire on a mount facing `facing` and turning at `rpm` gives the ship.
    fn rolls(facing: Dir, rpm: f32) -> [f64; 3] {
        rolling_direction(facing).map(|v| v * rim_speed(f64::from(rpm), 1.0))
    }

    #[test]
    fn a_two_sided_axle_turning_one_way_drives_straight() {
        use crate::{Axis, Kind, Node, Pos, solve};
        use std::collections::BTreeMap;
        // A car's axle as the scene builds it: a mount facing west at x -1 and one facing east at x 4, each driven
        // through a shaft by its own Creative Motor in the middle (a mount's only shaft is its back), both motors
        // turning their shafts the same way about +x.
        let mount = |facing: Dir| Node { impact: MOUNT_IMPACT, ..Node::passive(Kind::shafts(&[facing.opposite()])) };
        let motor = |facing: Dir, rpm: f32| Node { kind: Kind::Motor(facing), generated: rpm, capacity: 16384.0, impact: 0.0 };
        let mut nodes: BTreeMap<Pos, Node> = BTreeMap::new();
        nodes.insert([-1, 0, 0], mount(Dir::West));
        nodes.insert([0, 0, 0], Node::passive(Kind::Shaft(Axis::X)));
        // The scene: a motor facing west at -64 shows -64 and turns its shaft at +64 (Create's
        // `convertToDirection`); one facing east at 64 turns its shaft at +64 too.
        nodes.insert([1, 0, 0], motor(Dir::West, crate::generators::motor_speed(-64, Dir::West)));
        nodes.insert([2, 0, 0], motor(Dir::East, crate::generators::motor_speed(64, Dir::East)));
        nodes.insert([3, 0, 0], Node::passive(Kind::Shaft(Axis::X)));
        nodes.insert([4, 0, 0], mount(Dir::East));
        let speeds = solve(&nodes).speeds;
        let (west, east) = (speeds[&[-1, 0, 0]], speeds[&[4, 0, 0]]);
        assert_eq!(west, 64.0);
        assert_eq!(west, east);
        // Both tires push the ship the same way: it goes straight, along +z.
        assert_eq!(rolls(Dir::West, west), rolls(Dir::East, east));
        assert!(rolls(Dir::West, west)[2] > 0.0);
        // Whatever the speed of one line, a mount at each end of it (west and east) rolls the same way: the roll
        // depends on the axle's axis and the line's speed, not on which way the mount faces.
        for rpm in [-128.0, -1.0, 16.0, 256.0] {
            assert_eq!(rolls(Dir::West, rpm), rolls(Dir::East, rpm));
            assert_eq!(rolls(Dir::North, rpm), rolls(Dir::South, rpm));
        }
    }

    #[test]
    fn a_mount_placed_on_a_side_faces_out_of_it() {
        assert_eq!(placement_facing(Dir::East, Dir::North), Dir::East);
        assert_eq!(placement_facing(Dir::Up, Dir::West), Dir::West);
        assert_eq!(placement_facing(Dir::Down, Dir::South), Dir::South);
    }

    #[test]
    fn the_ray_starts_in_front_of_the_mount() {
        assert_eq!(axle([0, 0, 0], Dir::West), [-0.5, 0.5, 0.5]);
        assert_eq!(axle([4, 0, 2], Dir::East), [5.5, 0.5, 2.5]);
    }

    #[test]
    fn a_signal_from_a_side_swings_the_tire_toward_it() {
        // Facing east, the tire is on the frame's left (right is -x): it rolls +z; steering right turns the heading
        // toward -x, so the axle (+x, toward the tire) turns toward +z, the side ahead.
        assert_eq!(steering_sides(Dir::East), [Dir::South, Dir::North]);
        assert_eq!(steer(Dir::East, 15, 0), 1.0);
        assert_eq!(steer(Dir::East, 0, 15), -1.0);
        // Facing west, the axle is -x, the frame's right: steering right swings it toward -z, the side behind.
        assert_eq!(steer(Dir::West, 15, 0), -1.0);
        assert_eq!(steer(Dir::West, 0, 15), 1.0);
        assert_eq!(steer(Dir::North, 15, 15), 0.0);
        assert!((steer(Dir::South, 5, 0) - 1.0 / 3.0).abs() < 1e-12);
        assert_eq!(steer(Dir::South, 40, -3), 1.0);
    }

    #[test]
    fn a_driven_tire_pulls_the_ship_to_its_rims_speed() {
        assert!((rim_speed(60.0, 1.0) - std::f64::consts::TAU).abs() < 1e-12);
        assert_eq!(rim_speed(f64::NAN, 1.0), 0.0);
        let (rolling, grip) = (0.880, DRIVE_GRIP_PER_S);
        // At the rim's speed, the push just covers the measured rolling drag.
        let rim = 5.0;
        assert!((drive_force(rim, rim, 6.5, rolling, grip, 1e9) - rolling * 6.5 * rim).abs() < 1e-9);
        // Standing, it pushes ahead; overtaking the rim, it holds back (with the rolling drag `offroad-core` adds).
        assert!(drive_force(rim, 0.0, 6.5, rolling, grip, 1e9) > 0.0);
        assert!(drive_force(rim, 8.0, 6.5, rolling, grip, 1e9) - rolling * 6.5 * 8.0 < 0.0);
        assert_eq!(drive_force(0.0, 3.0, 6.5, rolling, grip, 1e9), 0.0);
        assert_eq!(drive_force(-rim, 0.0, 6.5, rolling, grip, 1e9), -drive_force(rim, 0.0, 6.5, rolling, grip, 1e9));
        // A ship with only this force and the rolling drag settles at the rim's speed.
        let (mut v, dt, m) = (0.0, 0.05, 6.5);
        for _ in 0..200 {
            v += (drive_force(rim, v, m, rolling, grip, 1e9) - rolling * m * v) / m * dt;
        }
        assert!((v - rim).abs() < 1e-3, "{v}");
        // No harder than its load.
        assert!((drive_force(rim, -20.0, 6.5, rolling, grip, 71.0) - DRIVE_TRACTION * 71.0).abs() < 1e-9);
        assert!((drive_force(-rim, 20.0, 6.5, rolling, grip, 71.0) + DRIVE_TRACTION * 71.0).abs() < 1e-9);
        assert_eq!(drive_force(rim, 0.0, 6.5, rolling, grip, 0.0), 0.0);
    }

    #[test]
    fn drags_and_brakes_never_overshoot_in_one_step() {
        // Plenty of mass at the point: the measured drag stands.
        assert_eq!(stable_drag(7.624, 6.5, 10.0, 0.05), 7.624);
        // A light point: no more than its speed in a step.
        assert!((stable_drag(7.624, 6.5, 0.95, 0.05) - 0.95 / (6.5 * 0.05)).abs() < 1e-12);
        assert_eq!(stable_drag(0.88, 0.0, 1.0, 0.05), 0.88);
        // Fast, the brake pulls at 1 g on the share; slow, only what stops it.
        let g = 10.951;
        assert!((brake_force(5.0, 6.5, 6.5, 0.05, g) + DRIVE_TRACTION * 6.5 * g).abs() < 1e-9);
        assert!((brake_force(-0.01, 6.5, 6.5, 0.05, g) - 6.5 * 0.01 / 0.05).abs() < 1e-9);
        assert_eq!(brake_force(0.0, 6.5, 6.5, 0.05, g), 0.0);
        let (mut v, m) = (3.0, 6.5);
        for _ in 0..40 {
            v += brake_force(v, m, m, 0.05, g) / m * 0.05;
        }
        assert!(v.abs() < 1e-9, "{v}");
    }

    /// A flat raft on four struts at its corners, `half` blocks out from its centre, its weight on them, stepped as
    /// the ship is (forces for the step, then semi-implicit Euler), small turns about x and z only.
    fn raft(mass: f64, half: [f64; 2], height: f64, k: f64, c: f64, ticks: usize, kick: f64) -> (f64, f64, f64) {
        let (g, dt) = (10.951, 0.05);
        let (ix, iz) = (mass * half[1] * half[1], mass * half[0] * half[0]);
        // Sinking `y`, rolled `ax` about x and `az` about z; and their speeds.
        let (mut y, mut ax, mut az) = (0.0_f64, 0.0_f64, 0.0_f64);
        let (mut vy, mut wx, mut wz) = (-1.0_f64, kick, -kick);
        let corners = [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]];
        for _ in 0..ticks {
            let struts: Vec<Strut> = corners
                .iter()
                .map(|s| {
                    let (x, z) = (s[0] * half[0], s[1] * half[1]);
                    // A corner goes down with the sink, with a turn about z at +x, and about x at -z.
                    let down = y - az * x + ax * z;
                    Strut { normal: [0.0, 1.0, 0.0], arm: [x, -height, z], stiffness: k, damping: c, compression: down.max(0.0) }
                })
                .filter(|s| s.compression > 0.0)
                .collect();
            let inertia = [[ix, 0.0, 0.0], [0.0, ix + iz, 0.0], [0.0, 0.0, iz]];
            let f = suspension(mass, inertia, [0.0, -vy, 0.0], [wx, 0.0, wz], [0.0, -mass * g, 0.0], [0.0; 3], &struts, dt);
            let (mut fy, mut tx, mut tz) = (0.0, 0.0, 0.0);
            for (s, f) in struts.iter().zip(&f) {
                fy += f;
                // `arm × (0, f, 0)` is `(-z·f, 0, x·f)`.
                tx += s.arm[2] * f;
                tz += s.arm[0] * f;
            }
            vy += (mass * g - fy) / mass * dt;
            wx += -tx / ix * dt;
            wz += tz / iz * dt;
            y += vy * dt;
            ax += wx * dt;
            az += wz * dt;
        }
        (y, ax, az)
    }

    #[test]
    fn the_springs_are_steady_at_one_step_a_tick_and_rest_where_measured() {
        let (k, c, g) = (4000.0, 106.0, 10.951);
        // The lab's car (26 units, tires 3 blocks out each side and 1 fore and aft), a light raft with its tires set
        // wide, and a heavy one: each settles where its share of the weight compresses the measured spring.
        for (m, half) in [(26.0, [3.0, 1.0]), (6.0, [4.0, 2.0]), (300.0, [2.0, 2.0])] {
            let (y, ax, az) = raft(m, half, 1.47, k, c, 400, 0.3);
            let expected = m * g / 4.0 / k;
            assert!((y - expected).abs() < 1e-3, "m {m}: sinks {y}, not {expected}");
            assert!(ax.abs() < 1e-3 && az.abs() < 1e-3, "m {m}: still rolling {ax} {az}");
        }
        // One strut holds a body up on its own, never pulling it down.
        let one = Strut { normal: [0.0, 1.0, 0.0], arm: [0.0, -1.0, 0.0], stiffness: k, damping: c, compression: 0.01 };
        let i = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let f = suspension(6.5, i, [0.0; 3], [0.0; 3], [0.0, -6.5 * g, 0.0], [0.0; 3], &[one], 0.05);
        assert!(f[0] > 0.0 && f[0] < 6.5 * g * 1.5, "{f:?}");
        let rising = suspension(6.5, i, [0.0, 30.0, 0.0], [0.0; 3], [0.0, -6.5 * g, 0.0], [0.0; 3], &[one], 0.05);
        assert_eq!(rising, vec![0.0]);
        assert_eq!(suspension(0.0, i, [0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3], &[one], 0.05), vec![0.0]);
    }
}
