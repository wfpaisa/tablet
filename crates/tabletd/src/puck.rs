//! The Intuos4 / Pro 2013 mouse (puck): turns its frames into frames for the
//! virtual pointer, with its own mode, speed, screen and button actions
//! (`PuckSettings`), so changing the pen never changes the puck.
//!
//! As a tablet tool mutter turned every puck button into a left click and
//! apps without tablet wheel support (Chrome) ignored its wheel, so the puck
//! is a mouse here. No I/O, so the behaviour is unit-testable.

use std::time::{Duration, SystemTime};

use evdev::{AbsoluteAxisCode as Abs, EventType, InputEvent, KeyCode, RelativeAxisCode as Rel};
use tablet_config::{Config, PuckMode, PUCK_BUTTON_COUNT};

use crate::pad::{self, Held, PadOutput};
use crate::pen::Geometry;

/// evdev codes of the puck's buttons, in `PuckSettings::buttons` order.
pub const BUTTONS: [KeyCode; PUCK_BUTTON_COUNT] =
    [KeyCode::BTN_LEFT, KeyCode::BTN_RIGHT, KeyCode::BTN_MIDDLE, KeyCode::BTN_SIDE, KeyCode::BTN_EXTRA];

/// A worn wheel encoder reports a step back a few milliseconds after a step
/// forward (4 ms apart in a PTK-640 recording); a hand takes longer to turn
/// the wheel the other way.
const WHEEL_BOUNCE: Duration = Duration::from_millis(40);

const WHEEL_NOTCH: i32 = 120;

#[derive(Debug, Default)]
pub struct Puck {
    /// The puck (or lens cursor) is on the tablet.
    pub in_proximity: bool,
    x: i32,
    y: i32,
    /// Relative mode: the last position, while tracking.
    last: Option<(i32, i32)>,
    /// Relative mode: fractional pixels not yet emitted.
    rest: (f64, f64),
    down: [bool; PUCK_BUTTON_COUNT],
    held: [Held; PUCK_BUTTON_COUNT],
    /// Click locks a button holds down until it is pressed again.
    locks: [Option<KeyCode>; PUCK_BUTTON_COUNT],
    /// Direction and time of the last wheel step let through.
    wheel: Option<(i32, SystemTime)>,
}

impl Puck {
    /// The pointer frames (in `PadOutput::pointer`) and other effects of one
    /// tablet frame, or None when the frame belongs to the pen.
    pub fn frame(&mut self, frame: &[InputEvent], config: &Config, geometry: Geometry) -> Option<PadOutput> {
        let tool = frame.iter().rev().find(|e| {
            e.event_type() == EventType::KEY && [KeyCode::BTN_TOOL_MOUSE, KeyCode::BTN_TOOL_LENS].contains(&KeyCode(e.code()))
        });
        // The Wacom driver reports x = y = 0 as the puck leaves; keep the
        // last real position.
        let leaving = tool.is_some_and(|e| e.value() == 0);
        if let Some(e) = tool {
            self.in_proximity = e.value() != 0;
        }
        if !self.in_proximity && !leaving {
            return None;
        }
        let relative = config.puck.mode == PuckMode::Relative;
        let at = frame.first().map_or_else(SystemTime::now, InputEvent::timestamp);
        let hi_res = frame.iter().any(|e| {
            e.event_type() == EventType::RELATIVE && matches!(Rel(e.code()), Rel::REL_WHEEL_HI_RES | Rel::REL_HWHEEL_HI_RES)
        });
        let mut moved = false;
        let mut wheel = Vec::new();
        let mut buttons = Vec::new();
        for ev in frame {
            match (ev.event_type(), ev.code()) {
                (EventType::ABSOLUTE, c) if !leaving && c == Abs::ABS_X.0 => (self.x, moved) = (ev.value(), true),
                (EventType::ABSOLUTE, c) if !leaving && c == Abs::ABS_Y.0 => (self.y, moved) = (ev.value(), true),
                (EventType::KEY, c) => {
                    if let Some(index) = BUTTONS.iter().position(|b| b.0 == c) {
                        buttons.push((index, ev.value() != 0));
                    }
                }
                (EventType::RELATIVE, c) => match Rel(c) {
                    Rel::REL_WHEEL => {
                        if self.wheel_step(ev.value(), at) {
                            wheel.push(*ev);
                            if !hi_res {
                                wheel.push(rel(Rel::REL_WHEEL_HI_RES, ev.value() * WHEEL_NOTCH));
                            }
                        }
                    }
                    Rel::REL_HWHEEL => {
                        wheel.push(*ev);
                        if !hi_res {
                            wheel.push(rel(Rel::REL_HWHEEL_HI_RES, ev.value() * WHEEL_NOTCH));
                        }
                    }
                    Rel::REL_WHEEL_HI_RES | Rel::REL_HWHEEL_HI_RES => wheel.push(*ev),
                    _ => {}
                },
                _ => {}
            }
        }
        let mut out = PadOutput::default();
        let mut first = if relative {
            self.relative_motion(!leaving, config, geometry)
        } else {
            self.last = None;
            if moved { vec![abs(Abs::ABS_X, self.x), abs(Abs::ABS_Y, self.y)] } else { Vec::new() }
        };
        first.extend(wheel);
        if !first.is_empty() {
            out.pointer.push(first);
        }
        for (index, down) in buttons {
            self.button(index, down, config, &mut out);
        }
        // Relative mode leaves the pointer where it is: no warping to the
        // puck before a click.
        if relative {
            for f in &mut out.pointer {
                f.retain(|e| e.event_type() != EventType::ABSOLUTE);
            }
            out.pointer.retain(|f| !f.is_empty());
        }
        Some(out)
    }

    /// Drops a wheel step that reverses the last one too soon to be a hand.
    fn wheel_step(&mut self, value: i32, at: SystemTime) -> bool {
        let sign = value.signum();
        if sign == 0 {
            return false;
        }
        if let Some((last, when)) = self.wheel {
            let soon = at.duration_since(when).is_ok_and(|d| d < WHEEL_BOUNCE);
            if last != sign && soon {
                return false;
            }
        }
        self.wheel = Some((sign, at));
        true
    }

    fn button(&mut self, index: usize, down: bool, config: &Config, out: &mut PadOutput) {
        if self.down[index] == down {
            return;
        }
        self.down[index] = down;
        if !down {
            pad::release(std::mem::take(&mut self.held[index]), out);
            return;
        }
        if let Some(code) = self.locks[index].take() {
            out.pointer.push(vec![key(code, false)]);
            return;
        }
        let action = config.puck.button(index);
        if let Some(code) = pad::lock_key(&action) {
            out.pointer.push(vec![abs(Abs::ABS_X, self.x), abs(Abs::ABS_Y, self.y), key(code, true)]);
            self.locks[index] = Some(code);
            return;
        }
        // Pen gestures, Pressure hold and Precision mode need the pen, so
        // they do nothing on the puck.
        self.held[index] = pad::press(&action, (self.x, self.y), out);
    }

    /// Mouse-like motion from the travel since the last frame, while
    /// `tracking`; otherwise forgets the last position.
    fn relative_motion(&mut self, tracking: bool, config: &Config, geometry: Geometry) -> Vec<InputEvent> {
        let mut frame = Vec::new();
        if !tracking {
            self.last = None;
            return frame;
        }
        let Some((lx, ly)) = self.last.replace((self.x, self.y)) else { return frame };
        let (dx, dy) = config.mapping.orientation.delta(
            f64::from(self.x - lx) / geometry.x_units_per_mm,
            f64::from(self.y - ly) / geometry.y_units_per_mm,
        );
        let gain = crate::pen::relative_gain(&config.puck.relative, dx.hypot(dy));
        self.rest.0 += dx * gain;
        self.rest.1 += dy * gain;
        for (axis, rest) in [(Rel::REL_X, &mut self.rest.0), (Rel::REL_Y, &mut self.rest.1)] {
            let whole = rest.trunc();
            *rest -= whole;
            if whole != 0.0 {
                frame.push(rel(axis, whole as i32));
            }
        }
        frame
    }
}

fn key(code: KeyCode, down: bool) -> InputEvent {
    InputEvent::new(EventType::KEY.0, code.0, i32::from(down))
}

fn abs(code: Abs, value: i32) -> InputEvent {
    InputEvent::new(EventType::ABSOLUTE.0, code.0, value)
}

fn rel(code: Rel, value: i32) -> InputEvent {
    InputEvent::new(EventType::RELATIVE.0, code.0, value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tablet_config::{KeyAction, PuckSettings};

    /// Intuos4 M: 200 counts per millimetre on both axes.
    const GEO: Geometry = Geometry { x_units_per_mm: 200.0, y_units_per_mm: 200.0, pressure_max: 2047 };

    /// The PTK-640 recording from wfpaisa/tablet#4, split into SYN_REPORT frames.
    fn recording() -> Vec<Vec<InputEvent>> {
        let mut frames = Vec::new();
        let mut frame = Vec::new();
        for line in include_str!("../testdata/ptk640-puck.events").lines().filter(|l| !l.starts_with('#')) {
            let n: Vec<i64> = line.split(' ').map(|v| v.parse().unwrap()).collect();
            let ev = InputEvent::from(libc::input_event {
                time: libc::timeval { tv_sec: n[0], tv_usec: n[1] },
                type_: n[2] as u16,
                code: n[3] as u16,
                value: n[4] as i32,
            });
            if ev.event_type() == EventType::SYNCHRONIZATION {
                frames.push(std::mem::take(&mut frame));
            } else {
                frame.push(ev);
            }
        }
        frames
    }

    fn replay(config: &Config) -> Vec<Vec<InputEvent>> {
        let mut puck = Puck::default();
        recording().iter().filter_map(|f| puck.frame(f, config, GEO)).flat_map(|o| o.pointer).collect()
    }

    fn keys(frames: &[Vec<InputEvent>]) -> Vec<(u16, i32)> {
        frames.iter().flatten().filter(|e| e.event_type() == EventType::KEY).map(|e| (e.code(), e.value())).collect()
    }

    fn sum(frames: &[Vec<InputEvent>], ty: EventType, code: u16) -> i32 {
        frames.iter().flatten().filter(|e| e.event_type() == ty && e.code() == code).map(|e| e.value()).sum()
    }

    fn ev(ty: EventType, code: u16, value: i32) -> InputEvent {
        InputEvent::new(ty.0, code, value)
    }

    #[test]
    fn recording_drives_an_absolute_pointer_with_each_button() {
        let frames = replay(&Config::default());
        assert_eq!(frames[0], vec![abs(Abs::ABS_X, 30411), abs(Abs::ABS_Y, 16554)]);
        assert!(frames.iter().flatten().all(|e| e.event_type() != EventType::RELATIVE || matches!(Rel(e.code()), Rel::REL_WHEEL | Rel::REL_WHEEL_HI_RES)));
        // The recording presses left, right, forward and back, in that order.
        let codes = [KeyCode::BTN_LEFT, KeyCode::BTN_RIGHT, KeyCode::BTN_EXTRA, KeyCode::BTN_SIDE];
        let expected: Vec<_> = codes.iter().flat_map(|c| [(c.0, 1), (c.0, 0)]).collect();
        assert_eq!(keys(&frames), expected);
    }

    #[test]
    fn wheel_bounce_from_the_recording_is_dropped() {
        let raw: Vec<_> = recording().into_iter().flatten().filter(|e| e.event_type() == EventType::RELATIVE).collect();
        assert_eq!(raw.len(), 25);
        let mut puck = Puck::default();
        let mut kept = Vec::new();
        for frame in recording() {
            for f in puck.frame(&frame, &Config::default(), GEO).map(|o| o.pointer).unwrap_or_default() {
                kept.extend(f.into_iter().filter(|e| e.event_type() == EventType::RELATIVE && e.code() == Rel::REL_WHEEL.0));
            }
        }
        assert!(kept.len() < raw.len() && kept.len() >= 10, "kept {} of {}", kept.len(), raw.len());
        // No step reverses the previous one within the bounce time.
        for pair in kept.windows(2) {
            let gap = pair[1].timestamp().duration_since(pair[0].timestamp()).unwrap();
            assert!(pair[0].value() == pair[1].value() || gap >= WHEEL_BOUNCE, "{pair:?}");
        }
        // Hi-res steps follow the notches that went through.
        let frames = replay(&Config::default());
        assert_eq!(sum(&frames, EventType::RELATIVE, Rel::REL_WHEEL_HI_RES.0), sum(&frames, EventType::RELATIVE, Rel::REL_WHEEL.0) * WHEEL_NOTCH);
    }

    #[test]
    fn relative_mode_moves_like_a_mouse_without_warping() {
        let mut config = Config::default();
        config.puck.mode = PuckMode::Relative;
        let frames = replay(&config);
        assert!(frames.iter().flatten().all(|e| e.event_type() != EventType::ABSOLUTE));
        // The puck ends 1151 counts left and 606 up of where it came in.
        let (dx, dy) = (sum(&frames, EventType::RELATIVE, Rel::REL_X.0), sum(&frames, EventType::RELATIVE, Rel::REL_Y.0));
        assert!(dx < -40 && dy < -20, "({dx}, {dy})");
        assert_eq!(keys(&frames).len(), 8);
        // More speed, more travel.
        config.puck.relative.speed = 7;
        let fast = replay(&config);
        assert!(sum(&fast, EventType::RELATIVE, Rel::REL_X.0) < dx);
    }

    #[test]
    fn buttons_run_their_own_actions() {
        let mut config = Config::default();
        config.puck.buttons = vec![
            KeyAction::ClickLock,
            KeyAction::Disabled,
            KeyAction::MiddleClick,
            KeyAction::Keystroke { keys: vec!["KEY_LEFTCTRL".into(), "KEY_Z".into()], label: "Undo".into() },
            KeyAction::DisplayToggle,
        ];
        let mut puck = Puck::default();
        let press = |puck: &mut Puck, code: KeyCode, down: bool| puck.frame(&[key(code, down)], &config, GEO);
        assert!(press(&mut puck, KeyCode::BTN_LEFT, true).is_none(), "not in proximity yet");
        puck.frame(&[key(KeyCode::BTN_TOOL_MOUSE, true), abs(Abs::ABS_X, 100), abs(Abs::ABS_Y, 200)], &config, GEO);
        // Click lock: the first press holds the left button down, the next releases it.
        let out = press(&mut puck, KeyCode::BTN_LEFT, true).unwrap();
        assert_eq!(out.pointer, vec![vec![abs(Abs::ABS_X, 100), abs(Abs::ABS_Y, 200), key(KeyCode::BTN_LEFT, true)]]);
        assert!(press(&mut puck, KeyCode::BTN_LEFT, false).unwrap().pointer.is_empty());
        press(&mut puck, KeyCode::BTN_LEFT, true);
        assert_eq!(keys(&press(&mut puck, KeyCode::BTN_LEFT, false).unwrap().pointer), vec![]);
        let out = press(&mut puck, KeyCode::BTN_RIGHT, true).unwrap();
        assert!(out.pointer.is_empty() && out.keyboard.is_empty());
        // BTN_SIDE (back) sends Ctrl+Z, released with the button.
        let out = press(&mut puck, KeyCode::BTN_SIDE, true).unwrap();
        assert_eq!(out.keyboard, vec![vec![key(KeyCode::KEY_LEFTCTRL, true), key(KeyCode::KEY_Z, true)]]);
        let out = press(&mut puck, KeyCode::BTN_SIDE, false).unwrap();
        assert_eq!(out.keyboard, vec![vec![key(KeyCode::KEY_Z, false), key(KeyCode::KEY_LEFTCTRL, false)]]);
        assert!(press(&mut puck, KeyCode::BTN_EXTRA, true).unwrap().toggle_display);
        assert_eq!(keys(&press(&mut puck, KeyCode::BTN_MIDDLE, true).unwrap().pointer), vec![(KeyCode::BTN_MIDDLE.0, 1)]);
        // Repeated reports of a held button do nothing.
        assert!(press(&mut puck, KeyCode::BTN_MIDDLE, true).unwrap().pointer.is_empty());
    }

    #[test]
    fn leaving_keeps_the_position_and_hands_frames_back_to_the_pen() {
        let config = Config { puck: PuckSettings { mode: PuckMode::Relative, ..PuckSettings::default() }, ..Config::default() };
        let mut puck = Puck::default();
        puck.frame(&[key(KeyCode::BTN_TOOL_MOUSE, true), abs(Abs::ABS_X, 1000), abs(Abs::ABS_Y, 1000)], &config, GEO);
        let out = puck.frame(&[key(KeyCode::BTN_TOOL_MOUSE, false), abs(Abs::ABS_X, 0), abs(Abs::ABS_Y, 0)], &config, GEO).unwrap();
        assert!(out.pointer.is_empty(), "no jump to 0, 0");
        assert!(puck.frame(&[ev(EventType::ABSOLUTE, Abs::ABS_X.0, 5)], &config, GEO).is_none());
        // Coming back far away does not move the pointer by the gap.
        let out = puck.frame(&[key(KeyCode::BTN_TOOL_MOUSE, true), abs(Abs::ABS_X, 9000), abs(Abs::ABS_Y, 9000)], &config, GEO).unwrap();
        assert!(out.pointer.is_empty());
        let out = puck.frame(&[abs(Abs::ABS_X, 9200)], &config, GEO).unwrap();
        assert_eq!(out.pointer.len(), 1);
        assert!(out.pointer[0].iter().all(|e| e.event_type() == EventType::RELATIVE));
    }
}
