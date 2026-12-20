//! The Hand Crank's handle (`HandCrankBlockEntity.tick`, `getIndependentAngle`, `HandCrankRenderer`).
//!
//! The shaft under the handle turns at the block's speed, but the handle itself is drawn at an angle
//! of its own that chases that speed: each tick `chasingAngularVelocity += (target - v) / 4` and
//! `independentAngle += chasingAngularVelocity`, so a crank that is clicked starts slowly and winds
//! up, and one that is let go runs down. A client here has no block entity tick, so the two sums are
//! written in closed form from where they stood when the target last changed (a [`Handle`]), and the
//! clock is the client's animation clock (what `BlockEntityDraw::spin` turns by), in ticks with the
//! partial tick.
//!
//! Known differences from Create: Create's handle starts from a stand still when a client first sees
//! it; here it starts at the block's speed. A frame's angle is the closed form at the fractional tick,
//! where Create adds `partial * velocity` to the last whole tick: the same to the eye.

/// `chasingAngularVelocity += (actual - chasing) / 4f`.
pub const CHASE: f64 = 1.0 / 4.0;
/// `KineticBlockEntity.convertToAngular`: `rpm * 3 / 10` degrees a tick.
pub const DEGREES_PER_RPM_TICK: f64 = 3.0 / 10.0;
/// Below this gap to the target, in RPM, the handle counts as turning steadily (0.003 degrees a tick).
pub const SETTLED: f64 = 0.01;

/// The handle's state at one moment, and the speed it chases.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    /// The chasing speed at `since`, in RPM.
    pub speed: f32,
    /// The handle's angle at `since`, in degrees.
    pub angle: f32,
    /// The animation-clock time the two above were true at, in ticks.
    pub since: f64,
    /// The block's speed, in RPM (`getSpeed()`).
    pub target: f32,
}

impl Handle {
    /// A handle first seen turning at `target`: already at speed.
    pub fn steady_at(target: f32, now: f64) -> Handle {
        Handle { speed: target, angle: 0.0, since: now, target }
    }

    fn q() -> f64 {
        1.0 - CHASE
    }

    /// The chasing speed `ticks` after `since`, in RPM.
    pub fn speed_after(self, ticks: f64) -> f64 {
        let target = f64::from(self.target);
        target + (f64::from(self.speed) - target) * Self::q().powf(ticks.max(0.0))
    }

    /// The angle `ticks` after `since`, in degrees from 0 to 360: the sum of each tick's speed (the speed is
    /// stepped before the angle in `tick`).
    pub fn angle_after(self, ticks: f64) -> f64 {
        let ticks = ticks.max(0.0);
        let target = f64::from(self.target);
        let gap = f64::from(self.speed) - target;
        let q = Self::q();
        // sum_{k=1..n} (target + gap * q^k)
        let sum = target * ticks + gap * q * (1.0 - q.powf(ticks)) / (1.0 - q);
        (f64::from(self.angle) + sum * DEGREES_PER_RPM_TICK).rem_euclid(360.0)
    }

    /// The angle to draw at `now`.
    pub fn angle_at(self, now: f64) -> f32 {
        self.angle_after(now - self.since) as f32
    }

    /// The same handle chasing `target` from `now`, from where it stood then. Unchanged when the target is.
    pub fn retarget(self, now: f64, target: f32) -> Handle {
        if target == self.target {
            return self;
        }
        let ticks = (now - self.since).max(0.0);
        Handle {
            speed: self.speed_after(ticks) as f32,
            angle: self.angle_after(ticks) as f32,
            since: now,
            target,
        }
    }

    /// Ticks after `since` when the speed is within [`SETTLED`] of the target.
    pub fn settles_after(self) -> f64 {
        let gap = (f64::from(self.speed) - f64::from(self.target)).abs();
        if gap <= SETTLED {
            return 0.0;
        }
        ((SETTLED / gap).ln() / Self::q().ln()).ceil()
    }

    /// Whether the handle turns steadily at its target at `now`.
    pub fn is_settled(self, now: f64) -> bool {
        now - self.since >= self.settles_after()
    }

    /// For a steady turn once settled: degrees a tick and the phase `BlockEntityDraw::spin` needs
    /// (`angle = time * degrees + phase`).
    pub fn steady(self) -> (f32, f32) {
        let n = self.settles_after();
        let angle = self.angle_after(n);
        let degrees = f64::from(self.target) * DEGREES_PER_RPM_TICK;
        let phase = (angle - degrees * (self.since + n)).rem_euclid(360.0);
        (degrees as f32, phase as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Create's own loop, tick by tick.
    fn stepped(mut speed: f64, mut angle: f64, target: f64, ticks: usize) -> (f64, f64) {
        for _ in 0..ticks {
            speed += (target - speed) / 4.0;
            angle += speed * DEGREES_PER_RPM_TICK;
        }
        (speed, angle.rem_euclid(360.0))
    }

    #[test]
    fn a_clicked_crank_winds_up_as_creates_does() {
        let handle = Handle { speed: 0.0, angle: 0.0, since: 100.0, target: 32.0 };
        for ticks in [1, 2, 5, 10, 30] {
            let (speed, angle) = stepped(0.0, 0.0, 32.0, ticks);
            assert!((handle.speed_after(ticks as f64) - speed).abs() < 1e-6, "speed after {ticks}");
            assert!((handle.angle_after(ticks as f64) - angle).abs() < 1e-4, "angle after {ticks}");
        }
        // The first tick turns a quarter of full speed, not all of it.
        assert!((handle.speed_after(1.0) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn a_let_go_crank_runs_down_from_where_it_was() {
        let handle = Handle::steady_at(32.0, 0.0);
        let at = 40.0;
        let slowing = handle.retarget(at, 0.0);
        assert_eq!(slowing.since, at);
        assert!((f64::from(slowing.speed) - 32.0).abs() < 1e-6);
        assert!((f64::from(slowing.angle) - handle.angle_after(at)).abs() < 1e-3);
        assert!(slowing.speed_after(3.0) < 32.0 && slowing.speed_after(3.0) > 0.0);
        assert!(slowing.speed_after(100.0).abs() < 1e-6);
    }

    #[test]
    fn the_same_target_keeps_the_handle() {
        let handle = Handle { speed: 3.0, angle: 10.0, since: 5.0, target: 32.0 };
        assert_eq!(handle.retarget(50.0, 32.0), handle);
    }

    #[test]
    fn a_settled_handle_spins_on_without_a_jump() {
        let handle = Handle { speed: 0.0, angle: 0.0, since: 1000.0, target: 32.0 };
        let n = handle.settles_after();
        assert!(n > 0.0 && n < 60.0);
        assert!(!handle.is_settled(1000.0 + n - 1.0));
        assert!(handle.is_settled(1000.0 + n));
        let (degrees, phase) = handle.steady();
        assert!((f64::from(degrees) - 32.0 * DEGREES_PER_RPM_TICK).abs() < 1e-6);
        // Where the spin takes over, it draws the angle the chase reached.
        let at = handle.since + n;
        let spun = (f64::from(degrees) * at + f64::from(phase)).rem_euclid(360.0);
        let chased = handle.angle_after(n);
        let gap = (spun - chased).rem_euclid(360.0);
        assert!(gap < 0.05 || gap > 359.95, "spun {spun} chased {chased}");
    }

    #[test]
    fn a_standing_crank_is_settled_at_once() {
        let handle = Handle::steady_at(0.0, 7.0);
        assert!(handle.is_settled(7.0));
        assert_eq!(handle.angle_at(50.0), 0.0);
    }
}
