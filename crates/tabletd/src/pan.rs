//! Pan/Scroll motion in physical millimetres, independent of display mapping.
use std::{collections::VecDeque, time::{Duration, SystemTime}};
use tablet_config::PanScrollSettings;

#[derive(Default)]
pub struct Motion {
    samples: VecDeque<(SystemTime, f64, f64)>,
    glide: Option<Glide>,
    pending: (f64, f64),
    heading: (f64, f64),
}

struct Glide {
    velocity: (f64, f64),
    duration: f64,
    remaining: f64,
}

const WINDOW: Duration = Duration::from_millis(90);

impl Motion {
    pub fn start(&mut self, at: SystemTime, cfg: &PanScrollSettings) {
        self.cancel();
        self.pending = (0., 0.);
        self.heading = (0., 0.);
        if cfg.adaptive_acceleration || cfg.inertia {
            self.samples.push_back((at, 0., 0.));
        }
    }

    pub fn cancel(&mut self) {
        self.samples.clear();
        self.glide = None;
    }

    pub fn gliding(&self) -> bool { self.glide.is_some() }

    fn velocity(&self, now: SystemTime) -> (f64, f64) {
        let Some(&(last, x, y)) = self.samples.back() else { return (0., 0.) };
        if now.duration_since(last).unwrap_or(Duration::MAX) > Duration::from_millis(45) {
            return (0., 0.);
        }
        let Some(&(first, x0, y0)) = self.samples.front() else { return (0., 0.) };
        let seconds = now.duration_since(first).unwrap_or_default().as_secs_f64().max(0.008);
        ((x - x0) / seconds, (y - y0) / seconds)
    }

    fn gain(speed: f64, cfg: &PanScrollSettings) -> f64 {
        if !cfg.adaptive_acceleration { return 1.; }
        // Unity at 30 mm/s, with no flat band at normal reading speeds.
        (0.55 + speed * 0.015).min(2.)
    }

    pub fn drag(&mut self, at: SystemTime, delta: (f64, f64), cfg: &PanScrollSettings) -> (f64, f64) {
        let (x, y) = self.filter(delta, cfg);
        if (!cfg.adaptive_acceleration && !cfg.inertia) || (x == 0. && y == 0.) { return (x, y); }
        let (last, sx, sy) = self.samples.back().copied().unwrap_or((at, 0., 0.));
        if at.duration_since(last).unwrap_or(Duration::MAX) > WINDOW { self.samples.clear(); }
        while self.samples.front().is_some_and(|s| at.duration_since(s.0).unwrap_or_default() > WINDOW)
            || self.samples.len() >= 128 {
            self.samples.pop_front();
        }
        self.samples.push_back((at, sx + x, sy + y));
        let (vx, vy) = self.velocity(at);
        let factor = Self::gain(vx.hypot(vy), cfg);
        (x * factor, y * factor)
    }

    pub fn lift(&mut self, at: SystemTime, cfg: &PanScrollSettings) {
        let (x, y) = self.velocity(at);
        let speed = x.hypot(y);
        self.cancel();
        if !cfg.inertia || speed < 35. { return; }
        let duration = [0.16, 0.24, 0.36, 0.50, 0.70][usize::from(cfg.inertia_duration.clamp(1, 5) - 1)];
        let factor = Self::gain(speed, cfg).min(240. / speed);
        self.glide = Some(Glide { velocity: (x * factor, y * factor), duration, remaining: duration });
    }

    pub fn advance(&mut self, dt: f64) -> Option<(f64, f64)> {
        let g = self.glide.as_mut()?;
        // Integrate quadratic deceleration independently of tick frequency.
        let next = (g.remaining - dt).max(0.);
        let area = (g.remaining.powi(3) - next.powi(3)) / (3. * g.duration.powi(2));
        let delta = (g.velocity.0 * area, g.velocity.1 * area);
        g.remaining = next;
        if next == 0. { self.glide = None; }
        Some(delta)
    }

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

    #[test]
    fn moderate_speed_changes_with_acceleration() {
        let mut cfg = PanScrollSettings { stabilization: 3, ..Default::default() };
        let mut m = Motion::default();
        let start = SystemTime::UNIX_EPOCH;
        let end = start + Duration::from_millis(20);
        m.start(start, &cfg);
        let raw = m.drag(end, (0., 1.), &cfg);
        cfg.adaptive_acceleration = true;
        m.start(start, &cfg);
        assert!(m.drag(end, (0., 1.), &cfg).1 > raw.1);
    }

    #[test]
    fn acceleration_and_glide_use_recent_travel_and_stop() {
        let cfg = PanScrollSettings { inertia: true, adaptive_acceleration: true, ..Default::default() };
        let at = |ms| SystemTime::UNIX_EPOCH + Duration::from_millis(ms);
        let mut m = Motion::default();
        m.start(at(0), &cfg);
        assert!(m.drag(at(20), (0., 0.2), &cfg).1 < 0.2);
        m.start(at(0), &cfg);
        assert!(m.drag(at(20), (0., 3.), &cfg).1 > 3.);
        m.lift(at(21), &cfg);
        let first = m.advance(0.01).unwrap().1;
        let next = m.advance(0.01).unwrap().1;
        assert!(first > next && next > 0.);
        m.advance(1.);
        assert!(!m.gliding());
        m.start(at(100), &cfg);
        m.drag(at(120), (0., 3.), &cfg);
        m.lift(at(200), &cfg);
        assert!(!m.gliding());
    }

    #[test]
    fn inertia_is_opt_in_and_integrates_independently_of_tick_size() {
        let travel = |step, inertia, inertia_duration| {
            let cfg = PanScrollSettings { inertia, inertia_duration, ..Default::default() };
            let mut m = Motion::default();
            let start = SystemTime::UNIX_EPOCH;
            m.start(start, &cfg);
            let at = start + Duration::from_millis(20);
            m.drag(at, (2., 0.), &cfg);
            m.lift(at, &cfg);
            let mut sum = 0.;
            while let Some((x, _)) = m.advance(step) { sum += x; }
            sum
        };
        assert_eq!(travel(0.008, false, 3), 0.);
        assert!((travel(0.008, true, 3) - travel(0.017, true, 3)).abs() < 1e-8);
        assert!(travel(0.008, true, 5) > travel(0.008, true, 1));
    }
}
