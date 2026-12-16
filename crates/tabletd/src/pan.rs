//! Pan/Scroll motion in physical millimetres, independent of display mapping.
use tablet_config::PanScrollSettings;

#[derive(Default)]
pub struct Motion {
    pending: (f64, f64),
    heading: (f64, f64),
}

impl Motion {
    pub fn filter(&mut self, (x, y): (f64, f64), settings: &PanScrollSettings) -> (f64, f64) {
        // Accumulate net travel so slow intentional moves are not discarded.
        self.pending.0 += x;
        self.pending.1 += y;
        let (x, y) = self.pending;
        let distance = x.hypot(y);
        if distance == 0. || distance < f64::from(settings.stabilization.min(5)) * 0.04 {
            return (0., 0.);
        }
        self.pending = (0., 0.);
        if !settings.axis_lock { return (x, y); }

        // A short spatial history steadies the axis without a time-based delay.
        let keep = (1. - distance / 0.6).max(0.);
        self.heading = (self.heading.0 * keep + x.abs(), self.heading.1 * keep + y.abs());
        let (hx, hy) = self.heading;
        // Ease out of the lock between roughly 12 and 26 degrees.
        let weight = |minor: f64, major: f64| {
            if minor >= major { return 1.; }
            let t = ((minor / major - 0.21) / 0.28).clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        (x * weight(hx, hy), y * weight(hy, hx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_drags_ignore_drift_and_turn_freely() {
        let cfg = PanScrollSettings::default();
        let mut m = Motion::default();
        assert_eq!(m.filter((0.05, 1.), &cfg), (0., 1.));
        assert_eq!(m.filter((-1., 0.07), &cfg), (-1., 0.));
        assert_eq!(m.filter((1., -1.), &cfg), (1., -1.));
        let (x, y) = m.filter((0.35, 1.), &cfg);
        assert!(x > 0. && x < 0.35 && y == 1.);
    }

    #[test]
    fn jitter_cancels_while_slow_motion_accumulates() {
        let mut m = Motion::default();
        let cfg = PanScrollSettings::default();
        for _ in 0..100 {
            assert_eq!(m.filter((0.01, 0.), &cfg), (0., 0.));
            assert_eq!(m.filter((-0.01, 0.), &cfg), (0., 0.));
        }
        assert_eq!(m.filter((0., 0.02), &cfg), (0., 0.));
        assert_eq!(m.filter((0., 0.02), &cfg), (0., 0.04));
        let raw = PanScrollSettings { axis_lock: false, stabilization: 0, ..cfg };
        assert_eq!(m.filter((0.001, 0.01), &raw), (0.001, 0.01));
    }
}
