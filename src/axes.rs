//! Pure axis math: turns mouse deltas and wheel notches into control positions.

/// Full deflection of a SimConnect `AXIS_*_SET` event.
pub const SIM_AXIS_MAX: f64 = 16383.0;
/// Wheel units reported by Windows for one notch.
pub const WHEEL_NOTCH: f64 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// Mouse travel, in pixels, from centre to full deflection.
    pub range_px: f64,
    pub roll_sensitivity: f64,
    pub pitch_sensitivity: f64,
    /// Fraction of full rudder travel added per wheel notch.
    pub rudder_step: f64,
    pub invert_roll: bool,
    pub invert_pitch: bool,
    pub invert_rudder: bool,
}

/// Control positions, each in `-1.0..=1.0`.
///
/// `roll` is positive to the right, `pitch` is positive when the yoke is
/// pulled (nose up), `rudder` is positive to the right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Axes {
    pub roll: f64,
    pub pitch: f64,
    pub rudder: f64,
}

fn clamp(v: f64) -> f64 {
    // Snap to the exact centre so repeated steps out and back do not leave a
    // tiny residual deflection.
    if v.abs() < 1e-9 {
        0.0
    } else {
        v.clamp(-1.0, 1.0)
    }
}

fn sign(invert: bool) -> f64 {
    if invert {
        -1.0
    } else {
        1.0
    }
}

impl Axes {
    /// Mouse right rolls right; mouse back (towards the user) pulls the yoke.
    pub fn apply_mouse(&mut self, dx: i32, dy: i32, t: &Tuning) {
        let range = t.range_px.max(1.0);
        self.roll = clamp(self.roll + sign(t.invert_roll) * dx as f64 * t.roll_sensitivity / range);
        self.pitch =
            clamp(self.pitch + sign(t.invert_pitch) * dy as f64 * t.pitch_sensitivity / range);
    }

    /// Wheel rolled back (towards the user, negative units) is right rudder.
    /// A tilt wheel pushed right (positive units) is always right rudder.
    pub fn apply_wheel(&mut self, wheel: i32, hwheel: i32, t: &Tuning) {
        let vertical = sign(t.invert_rudder) * -(wheel as f64);
        let notches = (vertical + hwheel as f64) / WHEEL_NOTCH;
        self.rudder = clamp(self.rudder + notches * t.rudder_step);
    }

    /// Values for `AXIS_AILERONS_SET`, `AXIS_ELEVATOR_SET`, `AXIS_RUDDER_SET`.
    ///
    /// The simulator's axis events are positive for roll left, nose down and
    /// yaw left, the opposite of this struct on all three.
    pub fn to_sim(self) -> [i32; 3] {
        let v = |x: f64| (-x * SIM_AXIS_MAX).round() as i32;
        [v(self.roll), v(self.pitch), v(self.rudder)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuning() -> Tuning {
        Tuning {
            range_px: 500.0,
            roll_sensitivity: 1.0,
            pitch_sensitivity: 1.0,
            rudder_step: 0.04,
            invert_roll: false,
            invert_pitch: false,
            invert_rudder: false,
        }
    }

    #[test]
    fn mouse_right_rolls_right_and_mouse_back_pulls() {
        let mut a = Axes::default();
        a.apply_mouse(250, 125, &tuning());
        assert_eq!(a.roll, 0.5);
        assert_eq!(a.pitch, 0.25);
        assert_eq!(a.rudder, 0.0);
    }

    #[test]
    fn mouse_and_wheel_apply_together() {
        let mut a = Axes::default();
        let t = tuning();
        a.apply_mouse(0, 500, &t);
        a.apply_wheel(-120 * 5, 0, &t);
        assert_eq!(a.pitch, 1.0);
        assert!((a.rudder - 0.2).abs() < 1e-12);
    }

    #[test]
    fn positions_stop_at_full_deflection() {
        let mut a = Axes::default();
        let t = tuning();
        a.apply_mouse(-9000, 9000, &t);
        a.apply_wheel(120 * 100, 0, &t);
        assert_eq!((a.roll, a.pitch, a.rudder), (-1.0, 1.0, -1.0));
    }

    #[test]
    fn sensitivity_scales_travel() {
        let mut a = Axes::default();
        let t = Tuning { roll_sensitivity: 2.0, pitch_sensitivity: 0.5, ..tuning() };
        a.apply_mouse(100, 100, &t);
        assert_eq!(a.roll, 0.4);
        assert_eq!(a.pitch, 0.1);
    }

    #[test]
    fn invert_flags_flip_each_axis() {
        let mut a = Axes::default();
        let t = Tuning { invert_roll: true, invert_pitch: true, invert_rudder: true, ..tuning() };
        a.apply_mouse(250, 250, &t);
        a.apply_wheel(-120, 0, &t);
        assert_eq!(a.roll, -0.5);
        assert_eq!(a.pitch, -0.5);
        assert!((a.rudder + 0.04).abs() < 1e-12);
    }

    #[test]
    fn tilt_wheel_right_is_right_rudder_even_when_inverted() {
        let mut a = Axes::default();
        let t = Tuning { invert_rudder: true, ..tuning() };
        a.apply_wheel(0, 120, &t);
        assert!((a.rudder - 0.04).abs() < 1e-12);
    }

    #[test]
    fn rudder_returns_to_exact_centre() {
        let mut a = Axes::default();
        let t = tuning();
        for _ in 0..7 {
            a.apply_wheel(-120, 0, &t);
        }
        for _ in 0..7 {
            a.apply_wheel(120, 0, &t);
        }
        assert_eq!(a.rudder, 0.0);
    }

    #[test]
    fn high_resolution_wheel_moves_a_fraction_of_a_step() {
        let mut a = Axes::default();
        a.apply_wheel(-30, 0, &tuning());
        assert!((a.rudder - 0.01).abs() < 1e-12);
    }

    #[test]
    fn sim_values_are_negated_and_scaled() {
        let a = Axes { roll: 1.0, pitch: 0.5, rudder: -1.0 };
        assert_eq!(a.to_sim(), [-16383, -8192, 16383]);
        assert_eq!(Axes::default().to_sim(), [0, 0, 0]);
    }
}
