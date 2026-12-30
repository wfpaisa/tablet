//! Turns one evdev frame from the physical pen into frames for the virtual pen
//! and the virtual mouse. No I/O here, so the behaviour is unit-testable.
//!
//! Pan/Scroll (observed on macOS Tablet Center): while the button is held the
//! cursor stays put; touching the tip and dragging scrolls in any direction,
//! proportional to pen travel; optional inertia continues after a flick.
//!
//! Pan/Scroll (Legacy), Wheel and Zoom follow the macOS driver's
//! `CPenButton*GestureFromXY` classes: a joystick whose speed grows with the
//! distance from where the tip touched down, so they need [`PenProcessor::tick`].
//!
//! Pan/Zoom pans like Pan/Scroll while the tip drags, and zooms while the pen
//! moves up or down in the air with the button held.

use std::time::{Duration, Instant, SystemTime};

use evdev::{AbsoluteAxisCode as Abs, EventType, InputEvent, KeyCode, RelativeAxisCode as Rel};
use tablet_config::{hold_middle_time, joystick_mm, v120_per_mm, ButtonAction, Config, Gesture, PenMode, PenState, Shortcut};

/// Tablet properties needed to convert counts to millimetres.
#[derive(Debug, Clone, Copy)]
pub struct Geometry {
    pub x_units_per_mm: f64,
    pub y_units_per_mm: f64,
    pub pressure_max: i32,
}

#[derive(Debug, Default)]
pub struct Output {
    pub run: Option<String>,
    pub on_screen_keyboard: bool,
    pub precision: Option<bool>,
    pub pen: Vec<InputEvent>,
    /// Each inner Vec is emitted as its own frame (a double click needs four).
    pub mouse: Vec<Vec<InputEvent>>,
    /// Frames for the virtual keyboard (Ctrl while zooming).
    pub keyboard: Vec<Vec<InputEvent>>,
    pub keyboard_after: Vec<Vec<InputEvent>>,
    /// A button assigned to Display toggle was pressed.
    pub toggle_display: bool,
    /// A button assigned to an on-screen shortcut was pressed.
    pub shortcut: Option<Shortcut>,
}

/// What a held side button is currently doing, so its release undoes exactly
/// that even if the settings changed in between.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Nothing,
    /// Right-or-middle, still undecided: pressed at `at`, at `since`.
    Pending { since: Instant, at: (i32, i32) },
    Gesture,
    Native(KeyCode),
    Mouse(KeyCode),
}

pub struct PenProcessor {
    double_click_time: Duration,
    first_touch: Option<(Instant, (i32, i32))>,
    mapping: Option<crate::mapping::Mapping>,
    click_origin: Option<(i32, i32)>,
    relative_pending: Option<(f64, f64)>,
    assisted_touch: Option<(i32, i32)>,
    physical_tip: bool,
    tilt_x: i32,
    tilt_y: i32,
    serial: Option<u32>,
    tool_id: Option<u32>,
    extra: [crate::pad::Held; 3],
    locks: [Option<KeyCode>; 3],
    tip_held: Held,
    pad_effects: u8,
    frozen_pressure: Option<i32>,
    pressure_active: bool,
    precision_anchor: Option<(i32, i32)>,
    relative_last: Option<(i32, i32)>,
    relative_rest: (f64, f64),
    previous_mode: PenMode,
    configured_mode: PenMode,
    config: Config,
    geometry: Geometry,
    x: i32,
    y: i32,
    pressure: i32,
    tip: bool,
    in_proximity: bool,
    /// Side buttons physically held.
    buttons_down: (bool, bool),
    upper: Held,
    lower: Held,
    /// Added to the pen's position while a right-or-middle drag lasts, so
    /// the cursor carries on from where the button was pressed instead of
    /// jumping to the pen; see [`Self::cursor`].
    drag_offset: (i32, i32),
    /// A gesture is active while a side button or an ExpressKey holds it;
    /// the side button wins if both do.
    side_gesture: Option<Gesture>,
    pad_gesture: Option<Gesture>,
    /// Joystick gestures: set while the tip is down.
    stick: Option<Stick>,
    /// Ctrl is held on the virtual keyboard for Zoom.
    ctrl_down: bool,
    /// Where the cursor was frozen when the pan started.
    pan_anchor: (i32, i32),
    wheel_buffer: Vec<InputEvent>,
    mouse_buffer: Vec<Vec<InputEvent>>,
    pan: crate::pan::Motion,
    pan_last: Option<(i32, i32)>,
    /// Pan/Zoom: last hover position while zooming in the air.
    zoom_last: Option<(i32, i32)>,
    /// Fractional hi-res wheel units not yet emitted (horizontal, vertical).
    wheel_rest: (f64, f64),
    /// Hi-res units since the last legacy notch, per axis.
    notch_acc: (i32, i32),
    /// After a pan ends with the tip still down, keep the tip up until lifted
    /// so releasing the button does not start a click-drag.
    hold_tip_until_lift: bool,
    sent_touch: bool,
    sent_pressure: i32,
    /// Whether the virtual pen is in proximity, as far as the desktop knows.
    /// Mouse mode keeps it out.
    virtual_proximity: bool,
    /// An Intuos4 / Pro 2013 puck is in proximity (see [`PenProcessor::puck_frame`]).
    puck: bool,
}

const WHEEL_NOTCH: i32 = 120;

/// The puck's buttons, all of which the virtual pointer has.
const PUCK_BUTTONS: [KeyCode; 5] =
    [KeyCode::BTN_LEFT, KeyCode::BTN_RIGHT, KeyCode::BTN_MIDDLE, KeyCode::BTN_SIDE, KeyCode::BTN_EXTRA];

/// Joystick state, in tablet counts since the tip touched down (or since the
/// last reversal).
#[derive(Debug, Clone, Copy, Default)]
struct Stick {
    last: (i32, i32),
    acc: (f64, f64),
    /// Fractional output not yet emitted (hi-res units or notches).
    rest: (f64, f64),
}

/// The macOS driver emits `accumulator / speed` steps per tablet packet; the
/// CTL-4100 reports at about this rate.
const PACKETS_PER_SEC: f64 = 133.0;
/// Reversals smaller than this fraction of the speed setting are tremor.
const DEADZONE: f64 = 0.05;
/// An axis dominates when the other moved less than this fraction of it.
const AXIS_DOMINANCE: f64 = 0.33;
/// Legacy: macOS scrolls 1 pixel per step; ~2.4 hi-res units per pixel.
const LEGACY_V120_PER_STEP: f64 = 2.4;
/// Wheel and Zoom notches per second per unit of joystick speed.
const WHEEL_NOTCHES_PER_SEC: f64 = 3.0;
const ZOOM_NOTCHES_PER_SEC: f64 = 1.0;
/// Zoom halves the travel per speed unit (`DAT_1009c4d10` = 0.5).
const ZOOM_TRAVEL: f64 = 0.5;
/// Right-or-middle: holding the button for `pen.hold_time`, or moving the
/// pen this far while it is held, makes it a middle button.
const HOLD_MIDDLE_MM: f64 = 3.0;
/// Pan/Zoom in the air: fraction of the pan gain, so one wheel notch takes a
/// few millimetres of travel instead of one.
const HOVER_ZOOM_GAIN: f64 = 0.25;

impl PenProcessor {
    pub fn new(config: Config, geometry: Geometry) -> Self {
        Self {
            double_click_time: Duration::from_millis(400),
            first_touch: None,
            mapping: None,
            click_origin: None,
            relative_pending: None,
            assisted_touch: None,
            physical_tip: false,
            tilt_x: 0,
            tilt_y: 0,
            serial: None,
            tool_id: None,
            extra: std::array::from_fn(|_| crate::pad::Held::Nothing),
            locks: [None; 3],
            tip_held: Held::Nothing,
            pad_effects: 0,
            frozen_pressure: None,
            pressure_active: false,
            precision_anchor: None,
            relative_last: None,
            relative_rest: (0.0, 0.0),
            previous_mode: config.pen.mode,
            configured_mode: config.pen.mode,
            config,
            geometry,
            x: 0,
            y: 0,
            pressure: 0,
            tip: false,
            in_proximity: false,
            buttons_down: (false, false),
            upper: Held::Nothing,
            lower: Held::Nothing,
            drag_offset: (0, 0),
            side_gesture: None,
            pad_gesture: None,
            stick: None,
            ctrl_down: false,
            pan_anchor: (0, 0),
            wheel_buffer: Vec::with_capacity(6),
            mouse_buffer: Vec::new(),
            pan: crate::pan::Motion::default(),
            pan_last: None,
            zoom_last: None,
            wheel_rest: (0.0, 0.0),
            notch_acc: (0, 0),
            hold_tip_until_lift: false,
            sent_touch: false,
            sent_pressure: 0,
            virtual_proximity: false,
            puck: false,
        }
    }

    pub fn set_double_click_time(&mut self, time: Duration) {
        self.double_click_time = time;
    }

    pub fn set_mapping(&mut self, map: crate::mapping::Mapping) {
        if self.mapping != Some(map) {
            self.click_origin = None;
            self.mapping = Some(map);
        }
    }

    fn assist_touch(&mut self, now: Instant) {
        self.assisted_touch = None;
        let mm = f64::from(self.config.pen.double_click_mm);
        if mm > 0.0 {
            if let Some((at, position)) = self.first_touch.take() {
                let (dx, dy) = self.delta_mm(position.0, position.1);
                if now.duration_since(at) <= self.double_click_time && dx.hypot(dy) <= mm {
                    self.assisted_touch = Some(position);
                    return;
                }
            }
            self.first_touch = Some((now, (self.x, self.y)));
        } else { self.first_touch = None; }
    }

    pub fn set_pad_effects(&mut self, effects: u8) -> bool {
        let changed = self.pad_effects != effects;
        self.pad_effects = effects;
        changed
    }

    pub fn remember_mode(&mut self) { self.configured_mode = self.config.pen.mode; }

    pub fn mode(&self) -> PenMode { self.config.pen.mode }

    pub fn relative_mode(&self) -> bool { self.config.pen.mode == PenMode::Relative }

    /// Mode toggle: Pen and Relative.
    pub fn toggle_mode(&mut self) {
        self.switch_mode(if self.config.pen.mode == PenMode::Relative { PenMode::Pen } else { PenMode::Relative });
    }

    /// Pen/Mouse toggle: Mouse goes back to Pen, any other mode to Mouse.
    pub fn toggle_mouse(&mut self) {
        self.switch_mode(if self.config.pen.mode == PenMode::Mouse { PenMode::Pen } else { PenMode::Mouse });
    }

    fn switch_mode(&mut self, mode: PenMode) {
        self.cancel_inertia();
        self.first_touch = None;
        self.assisted_touch = None;
        self.hold_tip_until_lift = self.tip;
        self.click_origin = None;
        self.relative_pending = None;
        self.config.pen.mode = mode;
        self.relative_last = None;
        self.relative_rest = (0.0, 0.0);
    }

    fn extra_output(&mut self, extra: crate::pad::PadOutput, out: &mut Output) {
        out.mouse.extend(extra.pointer);
        out.keyboard.extend(extra.keyboard);
        out.keyboard_after.extend(extra.keyboard_after);
        out.run = extra.run.or(out.run.take());
        out.on_screen_keyboard |= extra.on_screen_keyboard;
        if extra.toggle_mode { self.toggle_mode(); }
        if extra.toggle_mouse { self.toggle_mouse(); }
    }

    fn effects(&mut self, out: &mut Output) {
        let pressure = self.pad_effects & 1 != 0 || self.extra.iter().any(|h| matches!(h, crate::pad::Held::Pressure));
        if !pressure || !self.tip { self.frozen_pressure = None; }
        else if !self.pressure_active { self.frozen_pressure = Some(self.curved_pressure()); }
        self.pressure_active = pressure;
        let precision = self.pad_effects & 2 != 0 || self.extra.iter().any(|h| matches!(h, crate::pad::Held::Precision));
        if precision != self.precision_anchor.is_some() {
            self.precision_anchor = precision.then_some(self.cursor());
            out.precision = Some(precision);
        }
    }

    pub fn cancel_inertia(&mut self) { self.pan.cancel(); }

    pub fn set_config(&mut self, mut config: Config) {
        self.cancel_inertia();
        let mode = config.pen.mode;
        if mode == self.configured_mode { config.pen.mode = self.config.pen.mode; }
        else { self.relative_last = None; self.relative_rest = (0.0, 0.0); }
        self.configured_mode = mode;
        if self.config.mapping.orientation != config.mapping.orientation || self.config.pan_scroll != config.pan_scroll {
            self.pan = Default::default();
            self.pan_last = None;
            self.zoom_last = None;
            self.stick = None;
            self.wheel_rest = (0.0, 0.0);
            self.notch_acc = (0, 0);
        }
        if self.config.pen != config.pen { self.click_origin = None; self.relative_pending = None; self.first_touch = None; self.assisted_touch = None; }
        self.config = config;
    }

    pub fn state(&self) -> PenState {
        PenState {
            tilt_x: self.tilt_x,
            tilt_y: self.tilt_y,
            serial: self.serial,
            tool_id: self.tool_id,
            in_proximity: self.in_proximity,
            tip_down: self.tip,
            pressure: f64::from(if self.tip { self.curved_pressure() } else { 0 }) / f64::from(self.geometry.pressure_max.max(1)),
            panning: self.panning(),
            upper_button: self.buttons_down.0,
            lower_button: self.buttons_down.1,
            mouse_held: [self.upper, self.lower, self.tip_held].iter().any(|h| matches!(h, Held::Mouse(_)))
                || self.locks.iter().any(Option::is_some)
                || self.extra.iter().any(|h| matches!(h, crate::pad::Held::Modifier(_, Some(_)))),
        }
    }

    fn gesture(&self) -> Option<Gesture> {
        self.side_gesture.or(self.pad_gesture)
    }

    fn panning(&self) -> bool {
        self.gesture().is_some()
    }

    /// Applies a change to a gesture source, starting or ending the gesture
    /// when the combined state changes.
    fn set_pan(&mut self, change: impl FnOnce(&mut Self)) {
        let before = self.gesture();
        change(self);
        let after = self.gesture();
        if before == after {
            return;
        }
        if before.is_none() {
            self.pan_anchor = (self.x, self.y);
        }
        // Tip and side button releases can arrive in either order.
        let finish_flick = before == Some(Gesture::PanScroll) && after.is_none()
            && self.config.pan_scroll.inertia && (self.tip || self.pan.gliding());
        if !finish_flick { self.pan = Default::default(); }
        self.pan_last = None;
        self.zoom_last = None;
        self.wheel_rest = (0.0, 0.0);
        self.stick = None;
        if after.is_none() {
            self.hold_tip_until_lift = self.tip;
        }
    }

    /// `pad_gesture` is the gesture of a held ExpressKey, if any.
    pub fn process_frame(&mut self, frame: &[InputEvent], pad_gesture: Option<Gesture>) -> Output {
        let mut out = Output::default();
        if frame.iter().any(|ev| ev.event_type() == EventType::KEY && ev.value() == 1) {
            self.cancel_inertia();
        }
        if self.puck_frame(frame, &mut out) {
            return out;
        }
        if self.previous_mode != self.config.pen.mode {
            if self.previous_mode != PenMode::Pen && self.sent_touch {
                out.mouse.push(vec![key(KeyCode::BTN_LEFT, false)]);
            }
            self.hold_tip_until_lift = self.tip;
            self.relative_last = None;
            self.previous_mode = self.config.pen.mode;
        }
        let was_tip = self.tip;
        let finishing_pan = self.hold_tip_until_lift || self.gesture() == Some(Gesture::PanScroll);
        let was_panning = self.panning();
        if pad_gesture != self.pad_gesture {
            self.set_pan(|s| s.pad_gesture = pad_gesture);
        }
        let mut moved = false;
        // The Wacom driver reports x = y = 0 as the pen (or an Intuos4
        // puck) leaves; keep the last real position (it is where the mouse
        // pointer goes next).
        let leaving = frame.iter().any(|e| {
            e.event_type() == EventType::KEY
                && e.value() == 0
                && [KeyCode::BTN_TOOL_PEN, KeyCode::BTN_TOOL_MOUSE, KeyCode::BTN_TOOL_LENS].contains(&KeyCode(e.code()))
        });

        for ev in frame {
            match ev.event_type() {
                EventType::KEY => self.key(*ev, &mut out),
                EventType::ABSOLUTE => match Abs(ev.code()) {
                    Abs::ABS_X | Abs::ABS_Y if leaving => {}
                    Abs::ABS_X => (self.x, moved) = (ev.value(), true),
                    Abs::ABS_Y => (self.y, moved) = (ev.value(), true),
                    Abs::ABS_PRESSURE => self.pressure = ev.value(),
                    Abs::ABS_TILT_X => { self.tilt_x = ev.value(); out.pen.push(*ev); }
                    Abs::ABS_TILT_Y => { self.tilt_y = ev.value(); out.pen.push(*ev); }
                    Abs::ABS_MISC => {
                        if ev.value() != 0 { self.tool_id = Some(ev.value() as u32); }
                        out.pen.push(*ev);
                    }
                    _ => out.pen.push(*ev),
                },
                // The virtual pen has no MSC_SERIAL (see devices::virtual_pen).
                EventType::MISC if ev.code() == evdev::MiscCode::MSC_SERIAL.0 => self.serial = Some(ev.value() as u32),
                EventType::SYNCHRONIZATION | EventType::MISC => {}
                _ => out.pen.push(*ev),
            }
        }

        if frame.iter().any(|e| e.event_type() == EventType::ABSOLUTE && e.code() == Abs::ABS_PRESSURE.0)
            && !frame.iter().any(|e| e.event_type() == EventType::KEY && e.code() == KeyCode::BTN_TOUCH.0) {
            self.physical_tip = self.pressure > 0;
        }
        if leaving { self.physical_tip = false; self.pressure = 0; }
        self.tip = self.physical_tip && i64::from(self.pressure) * 100
            >= i64::from(self.geometry.pressure_max.max(1)) * i64::from(self.config.pen.click_pressure_percent());
        if self.tip && !was_tip { self.assist_touch(Instant::now()); }
        if !self.tip { self.assisted_touch = None; }
        #[allow(clippy::collapsible_if)] // Preserve the copied daemon on newer toolchains.
        if was_tip != self.tip {
            if !self.tip || !matches!(self.config.pen.tip, ButtonAction::LeftClick | ButtonAction::Default) {
                self.tip_held = self.side_button(self.tip_held, self.config.pen.tip.clone(), KeyCode::BTN_TOUCH, self.tip, &mut out);
            }
        }
        self.effects(&mut out);
        if !self.tip {
            self.hold_tip_until_lift = false;
        }
        self.promote_holds(&mut out);
        let at = || frame.first().map_or_else(SystemTime::now, InputEvent::timestamp);
        if leaving {
            self.cancel_inertia();
        } else if was_tip && !self.tip && finishing_pan {
            self.pan.lift(at(), &self.config.pan_scroll);
        }
        match self.gesture() {
            Some(g @ (Gesture::PanScroll | Gesture::Scroll | Gesture::PanZoom)) if self.tip => {
                self.zoom_last = None;
                if !frame.is_empty() || self.pan_last.is_none() {
                    self.scroll(g, at(), &mut out);
                }
            }
            Some(Gesture::PanZoom) => {
                self.pan_last = None;
                if self.in_proximity {
                    self.hover_zoom(&mut out);
                } else {
                    self.zoom_last = None;
                }
            }
            Some(g) if self.tip => self.stick_move(g),
            _ => {
                self.pan_last = None;
                self.stick = None;
            }
        }
        self.release_ctrl_unless_zooming(&mut out);
        if !self.panning() && (moved || was_panning || self.assisted_touch.is_some() || out.precision == Some(false)) {
            // Keep raw samples intact and filter through the release frame.
            let mut point = self.cursor();
            if let (Some(origin), Some(map)) = (self.click_origin, self.mapping) {
                let radius = f64::from(self.config.pen.click_stabilization_px.min(20));
                let scaled = |(x, y): (i32, i32)| {
                    if let Some((ax, ay)) = self.precision_anchor {
                        let scale = f64::from(self.config.precision.scale.max(2));
                        (ax + (f64::from(x - ax) / scale).round() as i32,
                         ay + (f64::from(y - ay) / scale).round() as i32)
                    } else { (x, y) }
                };
                match map.distance_px(scaled(origin), scaled(point)) {
                    Some(d) if d <= radius => point = origin,
                    Some(_) => {
                        self.click_origin = None;
                        self.first_touch = None;
                    }
                    None => self.click_origin = None,
                }
            }
            out.pen.push(abs(Abs::ABS_X, point.0));
            out.pen.push(abs(Abs::ABS_Y, point.1));
        }

        // libinput decides tip contact from pressure on Wacom pens, so a
        // suppressed tip must also report zero pressure.
        let touch = self.tip && !self.panning() && !self.hold_tip_until_lift
            && matches!(self.config.pen.tip, ButtonAction::LeftClick | ButtonAction::Default);
        let pressure = if touch { self.frozen_pressure.unwrap_or_else(|| self.curved_pressure()) } else { 0 };
        if pressure != self.sent_pressure {
            out.pen.push(abs(Abs::ABS_PRESSURE, pressure));
            self.sent_pressure = pressure;
        }
        let radius = self.config.pen.click_stabilization_px.min(20);
        if touch && !self.sent_touch && radius > 0 && (self.relative_mode() || self.assisted_touch.is_none()) {
            if self.relative_mode() {
                self.relative_pending = Some((0.0, 0.0));
            } else if self.mapping.is_some() {
                self.click_origin = Some(self.cursor());
            }
        }
        if self.panning() {
            self.click_origin = None;
            self.relative_pending = None;
        }
        if touch != self.sent_touch {
            out.pen.push(key(KeyCode::BTN_TOUCH, touch));
            self.sent_touch = touch;
        }
        if let Some((x, y)) = self.assisted_touch {
            for ev in out.pen.iter_mut().chain(out.mouse.iter_mut().flatten()) {
                if ev.event_type() == EventType::ABSOLUTE {
                    match Abs(ev.code()) {
                        Abs::ABS_X => *ev = abs(Abs::ABS_X, x),
                        Abs::ABS_Y => *ev = abs(Abs::ABS_Y, y),
                        _ => {}
                    }
                }
            }
            // Allow intentional dragging once the tip moves out of the assist radius.
            let (dx, dy) = self.delta_mm(x, y);
            if dx.hypot(dy) > f64::from(self.config.pen.double_click_mm) { self.assisted_touch = None; }
        }
        if let Some((x, y)) = self.precision_anchor {
            let scale = f64::from(self.config.precision.scale.max(2));
            for ev in out.pen.iter_mut().chain(out.mouse.iter_mut().flatten()) {
                if ev.event_type() == EventType::ABSOLUTE {
                    let anchor = match Abs(ev.code()) { Abs::ABS_X => x, Abs::ABS_Y => y, _ => continue };
                    *ev = abs(Abs(ev.code()), anchor + (f64::from(ev.value() - anchor) / scale).round() as i32);
                }
            }
        }
        if self.relative_mode() {
            for frame in &mut out.mouse { frame.retain(|e| e.event_type() != EventType::ABSOLUTE); }
        }
        if self.mouse_mode() {
            self.to_mouse(&mut out);
        } else {
            self.sync_proximity(&mut out);
        }
        if !touch {
            self.click_origin = None;
            self.relative_pending = None;
        }
        self.end_drag_offset();
        out
    }

    pub fn mouse_mode(&self) -> bool {
        self.config.pen.mode != PenMode::Pen
    }

    /// Mouse mode: the pen's position, tip and raw buttons go to the virtual
    /// mouse instead, and the virtual pen leaves proximity so its cursor
    /// does not show next to the mouse pointer.
    #[allow(clippy::wrong_self_convention)] // Existing state transition, not a conversion.
    fn to_mouse(&mut self, out: &mut Output) {
        let relative = self.config.pen.mode == PenMode::Relative;
        // Like a mouse: the hovering pen moves the cursor; leaving proximity
        // and coming back elsewhere does not.
        let tracking = relative && self.in_proximity && !self.panning() && !self.hold_pending();
        let mut frame = self.relative_motion(tracking);
        for ev in std::mem::take(&mut out.pen) {
            match (ev.event_type(), ev.code()) {
                (EventType::ABSOLUTE, c) if c == Abs::ABS_X.0 || c == Abs::ABS_Y.0 => { if !relative { frame.push(ev); } },
                (EventType::KEY, c) if c == KeyCode::BTN_TOUCH.0 => frame.push(key(KeyCode::BTN_LEFT, ev.value() != 0)),
                (EventType::KEY, c) if c == KeyCode::BTN_STYLUS.0 => frame.push(key(KeyCode::BTN_RIGHT, ev.value() != 0)),
                (EventType::KEY, c) if c == KeyCode::BTN_STYLUS2.0 => frame.push(key(KeyCode::BTN_MIDDLE, ev.value() != 0)),
                _ => {}
            }
        }
        if self.virtual_proximity {
            out.pen = vec![key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0), key(KeyCode::BTN_TOOL_PEN, false)];
            self.virtual_proximity = false;
        }
        if !frame.is_empty() {
            out.mouse.insert(0, frame);
        }
    }

    /// Relative mode: counts for the relative mouse from the motion since the
    /// last call, while `tracking`; otherwise forgets the last position.
    fn relative_motion(&mut self, tracking: bool) -> Vec<InputEvent> {
        let delta = if tracking {
            self.relative_last.replace((self.x, self.y)).map(|(x, y)| self.delta_mm(x, y))
        } else { self.relative_last = None; None };
        let mut frame = Vec::new();
        if let Some((dx, dy)) = delta {
            let settings = &self.config.pen.relative;
            let speed = f64::from(settings.speed.clamp(1, 7)) * 2.0;
            let acceleration = f64::from(settings.acceleration.clamp(1, 7) - 1);
            let gain = speed * (1.0 + acceleration * dx.hypot(dy) * 0.15);
            let scale = if self.precision_anchor.is_some() { f64::from(self.config.precision.scale.max(2)) } else { 1.0 };
            let (mut x, mut y) = (dx * gain / scale, dy * gain / scale);
            if let Some((px, py)) = self.relative_pending {
                x += px;
                y += py;
                if x.hypot(y) <= f64::from(self.config.pen.click_stabilization_px.min(20)) {
                    self.relative_pending = Some((x, y));
                    return frame;
                }
                self.relative_pending = None;
                self.first_touch = None;
            }
            self.relative_rest.0 += x;
            self.relative_rest.1 += y;
            for (axis, value) in [(Rel::REL_X, take_whole(&mut self.relative_rest.0)), (Rel::REL_Y, take_whole(&mut self.relative_rest.1))] {
                if value != 0 { frame.push(rel(axis, value)); }
            }
        }
        frame
    }

    /// The Intuos4 / Pro 2013 puck is a mouse: its position, its five
    /// buttons and its wheel go to the virtual pointer, never to the virtual
    /// pen. As a tablet tool mutter turned every button into a left click
    /// and apps without tablet wheel support (Chrome) ignored the wheel.
    /// Returns false when the frame belongs to the pen.
    fn puck_frame(&mut self, frame: &[InputEvent], out: &mut Output) -> bool {
        let tool = frame.iter().rev().find(|e| {
            e.event_type() == EventType::KEY
                && [KeyCode::BTN_TOOL_MOUSE, KeyCode::BTN_TOOL_LENS].contains(&KeyCode(e.code()))
        });
        let leaving = tool.is_some_and(|e| e.value() == 0);
        if let Some(e) = tool {
            self.puck = e.value() != 0;
        }
        if !self.puck && !leaving {
            return false;
        }
        let relative = self.relative_mode();
        let hi_res = frame.iter().any(|e| {
            e.event_type() == EventType::RELATIVE && matches!(Rel(e.code()), Rel::REL_WHEEL_HI_RES | Rel::REL_HWHEEL_HI_RES)
        });
        let mut moved = false;
        let mut rest = Vec::new();
        for ev in frame {
            match (ev.event_type(), ev.code()) {
                (EventType::ABSOLUTE, c) if !leaving && c == Abs::ABS_X.0 => (self.x, moved) = (ev.value(), true),
                (EventType::ABSOLUTE, c) if !leaving && c == Abs::ABS_Y.0 => (self.y, moved) = (ev.value(), true),
                (EventType::KEY, c) if PUCK_BUTTONS.iter().any(|b| b.0 == c) => rest.push(key(KeyCode(c), ev.value() != 0)),
                (EventType::RELATIVE, c) => match Rel(c) {
                    Rel::REL_WHEEL | Rel::REL_HWHEEL | Rel::REL_WHEEL_HI_RES | Rel::REL_HWHEEL_HI_RES => {
                        rest.push(*ev);
                        // libinput reads only hi-res wheels from a device
                        // that has them, as the virtual pointer does.
                        let fine = match Rel(c) { Rel::REL_WHEEL => Some(Rel::REL_WHEEL_HI_RES), Rel::REL_HWHEEL => Some(Rel::REL_HWHEEL_HI_RES), _ => None };
                        if let (Some(fine), false) = (fine, hi_res) {
                            rest.push(rel(fine, ev.value() * WHEEL_NOTCH));
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        let mut events = if relative {
            self.relative_motion(self.puck)
        } else if moved {
            vec![abs(Abs::ABS_X, self.x), abs(Abs::ABS_Y, self.y)]
        } else {
            Vec::new()
        };
        events.extend(rest);
        if !events.is_empty() {
            out.mouse.push(events);
        }
        true
    }

    /// Pen mode: forward proximity, and bring the virtual pen back in if
    /// the mode changed while the pen hovers.
    fn sync_proximity(&mut self, out: &mut Output) {
        let forwarded = out
            .pen
            .iter()
            .rev()
            .find(|e| e.event_type() == EventType::KEY && e.code() == KeyCode::BTN_TOOL_PEN.0)
            .map(|e| e.value() != 0);
        match forwarded {
            Some(state) => self.virtual_proximity = state,
            None if self.in_proximity && !self.virtual_proximity => {
                out.pen.insert(0, key(KeyCode::BTN_TOOL_PEN, true));
                let (x, y) = self.cursor();
                out.pen.push(abs(Abs::ABS_X, x));
                out.pen.push(abs(Abs::ABS_Y, y));
                self.virtual_proximity = true;
            }
            None => {}
        }
    }

    fn key(&mut self, ev: InputEvent, out: &mut Output) {
        let code = KeyCode(ev.code());
        let down = ev.value() != 0;
        match code {
            KeyCode::BTN_TOUCH => self.physical_tip = down,
            KeyCode::BTN_STYLUS2 => {
                if self.buttons_down.0 == down { return; }
                self.buttons_down.0 = down;
                let action = self.config.pen.upper_button.clone();
                self.upper = self.side_button(self.upper, action, code, down, out);
            }
            KeyCode::BTN_STYLUS => {
                if self.buttons_down.1 == down { return; }
                self.buttons_down.1 = down;
                let action = self.config.pen.lower_button.clone();
                self.lower = self.side_button(self.lower, action, code, down, out);
            }
            _ => {
                if code == KeyCode::BTN_TOOL_PEN {
                    self.in_proximity = down;
                }
                out.pen.push(ev);
            }
        }
    }

    fn side_button(
        &mut self,
        held: Held,
        action: ButtonAction,
        code: KeyCode,
        down: bool,
        out: &mut Output,
    ) -> Held {
        let index = match code { KeyCode::BTN_STYLUS2 => 0, KeyCode::BTN_STYLUS => 1, _ => 2 };
        if !down {
            let mut extra = crate::pad::PadOutput::default();
            crate::pad::release(std::mem::take(&mut self.extra[index]), &mut extra);
            self.extra_output(extra, out);
            match held {
                Held::Gesture => self.set_pan(|s| s.side_gesture = None),
                Held::Native(k) => out.pen.push(key(k, false)),
                Held::Mouse(k) => out.mouse.push(vec![key(k, false)]),
                Held::Pending { at, .. } => {
                    self.drag_offset = (at.0 - self.x, at.1 - self.y);
                    out.mouse.push(vec![abs(Abs::ABS_X, at.0), abs(Abs::ABS_Y, at.1), key(KeyCode::BTN_RIGHT, true)]);
                    out.mouse.push(vec![key(KeyCode::BTN_RIGHT, false)]);
                }
                Held::Nothing => {}
            }
            return Held::Nothing;
        }
        if let Some(gesture) = action.gesture() {
            self.set_pan(|s| s.side_gesture = Some(gesture));
            return Held::Gesture;
        }
        if let Some(shortcut) = action.shortcut() {
            out.shortcut = Some(shortcut);
            return Held::Nothing;
        }
        if let Some(key_code) = self.locks[index].take() {
            out.mouse.push(vec![key(key_code, false)]);
            return Held::Nothing;
        }
        if let Some(action) = action.key_action() {
            if let Some(key_code) = crate::pad::lock_key(&action) {
                let down = self.locks[index].is_none();
                out.mouse.push(vec![key(key_code, down)]);
                self.locks[index] = down.then_some(key_code);
                return Held::Nothing;
            }
        }
        let mouse_key = match action {
            ButtonAction::Default => {
                out.pen.push(key(code, true));
                return Held::Native(code);
            }
            ButtonAction::Disabled => return Held::Nothing,
            ButtonAction::DisplayToggle => {
                out.toggle_display = true;
                return Held::Nothing;
            }
            ButtonAction::DoubleClick => {
                out.mouse.push(self.at_pen(key(KeyCode::BTN_LEFT, true)));
                for pressed in [false, true, false] {
                    out.mouse.push(vec![key(KeyCode::BTN_LEFT, pressed)]);
                }
                return Held::Nothing;
            }
            // With the tip down there is nothing to drag with the middle
            // button, so it is a plain right click.
            ButtonAction::RightOrHoldMiddle if self.tip => KeyCode::BTN_RIGHT,
            ButtonAction::RightOrHoldMiddle => return Held::Pending { since: Instant::now(), at: self.cursor() },
            ButtonAction::LeftClick => KeyCode::BTN_LEFT,
            ButtonAction::RightClick => KeyCode::BTN_RIGHT,
            ButtonAction::MiddleClick => KeyCode::BTN_MIDDLE,
            ButtonAction::Back => KeyCode::BTN_SIDE,
            ButtonAction::Forward => KeyCode::BTN_EXTRA,
            ButtonAction::PanScroll
            | ButtonAction::PanScrollLegacy
            | ButtonAction::Scroll
            | ButtonAction::Wheel
            | ButtonAction::Zoom
            | ButtonAction::PanZoom
            | ButtonAction::ExpressMenu
            | ButtonAction::RadialMenu
            | ButtonAction::AppShortcuts
            | ButtonAction::Keypad => unreachable!("handled above"),
            action => {
                if let Some(action) = action.key_action() {
                    let mut extra = crate::pad::PadOutput::default();
                    self.extra[index] = crate::pad::press(&action, self.cursor(), &mut extra);
                    self.extra_output(extra, out);
                }
                return Held::Nothing;
            }
        };
        out.mouse.push(self.at_pen(key(mouse_key, true)));
        Held::Mouse(mouse_key)
    }

    /// The pointer device keeps its own position in the compositor, so it
    /// must be moved under the pen before it clicks.
    fn at_pen(&self, ev: InputEvent) -> Vec<InputEvent> {
        if self.config.pen.mode == PenMode::Relative { vec![ev] }
        else {
            let (x, y) = self.cursor();
            vec![abs(Abs::ABS_X, x), abs(Abs::ABS_Y, y), ev]
        }
    }

    /// Where the cursor goes for the pen's position: it waits at the press
    /// while a right-or-middle button is undecided, and a drag starts there.
    fn cursor(&self) -> (i32, i32) {
        for held in [self.upper, self.lower] {
            if let Held::Pending { at, .. } = held { return at; }
        }
        (self.x + self.drag_offset.0, self.y + self.drag_offset.1)
    }

    /// Lets the cursor go back to the pen once the drag is over. Called after
    /// a frame is built, so the release still happens where the drag ended.
    fn end_drag_offset(&mut self) {
        let dragging = [self.upper, self.lower].iter().any(|h| matches!(h, Held::Pending { .. } | Held::Mouse(KeyCode::BTN_MIDDLE)));
        if !dragging && !self.tip { self.drag_offset = (0, 0); }
    }

    fn delta_mm(&self, lx: i32, ly: i32) -> (f64, f64) {
        self.config.mapping.orientation.delta(
            f64::from(self.x - lx) / self.geometry.x_units_per_mm,
            f64::from(self.y - ly) / self.geometry.y_units_per_mm,
        )
    }

    /// Pan/Scroll and Scroll: the content moves with the pen.
    fn scroll(&mut self, gesture: Gesture, at: SystemTime, out: &mut Output) {
        let Some((lx, ly)) = self.pan_last.replace((self.x, self.y)) else {
            if gesture == Gesture::PanScroll {
                self.pan.start(at, &self.config.pan_scroll);
                self.wheel_rest = (0., 0.);
            }
            return;
        };
        let vertical_only = gesture == Gesture::Scroll;
        let speed = match gesture {
            Gesture::Scroll => self.config.gestures.scroll_speed,
            Gesture::PanZoom => self.config.gestures.pan_zoom_speed,
            _ => self.config.pan_scroll.speed,
        };
        let gain = v120_per_mm(speed);
        let sign = if self.config.pan_scroll.content_follows_pen { 1.0 } else { -1.0 };
        let delta = self.delta_mm(lx, ly);
        let (dx_mm, dy_mm) = if gesture == Gesture::PanScroll {
            self.pan.drag(at, delta, &self.config.pan_scroll)
        } else { delta };
        let dx_mm = if vertical_only { 0.0 } else { dx_mm };
        self.scroll_delta(dx_mm, dy_mm, gain * sign, out);
    }

    fn scroll_delta(&mut self, dx_mm: f64, dy_mm: f64, gain: f64, out: &mut Output) {
        // Wheel up (+) moves the view up, so content follows a pen moving
        // down; horizontal wheel right (+) needs the pen moving left.
        self.wheel_rest.0 -= dx_mm * gain;
        self.wheel_rest.1 += dy_mm * gain;

        let h = take_whole(&mut self.wheel_rest.0);
        let v = take_whole(&mut self.wheel_rest.1);
        self.push_wheel(h, v, out);
    }

    /// Pan/Zoom in the air: Ctrl+wheel proportional to vertical travel, pen
    /// up zooms in. Ctrl goes down with the first step, so merely holding the
    /// button does not leave a modifier pressed for long.
    fn hover_zoom(&mut self, out: &mut Output) {
        let Some((lx, ly)) = self.zoom_last.replace((self.x, self.y)) else {
            return;
        };
        let gain = v120_per_mm(self.config.gestures.pan_zoom_speed) * HOVER_ZOOM_GAIN;
        self.wheel_rest.1 -= self.delta_mm(lx, ly).1 * gain;
        let v = take_whole(&mut self.wheel_rest.1);
        if v == 0 {
            return;
        }
        if !self.ctrl_down {
            out.keyboard.push(vec![key(KeyCode::KEY_LEFTCTRL, true)]);
            self.ctrl_down = true;
        }
        self.push_wheel(0, v, out);
    }

    /// Reclaim storage only after all output devices consumed the frame.
    pub fn recycle(&mut self, out: &mut Output) {
        if let Some(mut batch) = out.mouse.pop() {
            batch.clear();
            if batch.capacity() >= self.wheel_buffer.capacity() { self.wheel_buffer = batch; }
            out.mouse.clear();
            self.mouse_buffer = std::mem::take(&mut out.mouse);
        }
    }

    /// Emits hi-res wheel units (plus legacy notches) at the frozen cursor.
    fn push_wheel(&mut self, h: i32, v: i32, out: &mut Output) {
        // Scroll goes to the window under the pointer device, so park it where
        // the cursor froze (repeated values are dropped by the kernel).
        if h == 0 && v == 0 { return; }
        let mut frame = std::mem::take(&mut self.wheel_buffer);
        // Once the gesture ends, do not warp a moving pointer back on every tick.
        if self.panning() && !self.relative_mode() {
            frame.extend([abs(Abs::ABS_X, self.pan_anchor.0), abs(Abs::ABS_Y, self.pan_anchor.1)]);
        }
        if h != 0 {
            frame.push(rel(Rel::REL_HWHEEL_HI_RES, h));
            if let Some(n) = notches(&mut self.notch_acc.0, h) {
                frame.push(rel(Rel::REL_HWHEEL, n));
            }
        }
        if v != 0 {
            frame.push(rel(Rel::REL_WHEEL_HI_RES, v));
            if let Some(n) = notches(&mut self.notch_acc.1, v) {
                frame.push(rel(Rel::REL_WHEEL, n));
            }
        }
        if out.mouse.capacity() == 0 { out.mouse = std::mem::take(&mut self.mouse_buffer); }
        out.mouse.push(frame);
    }

    /// Pen travel, in counts per axis, for one unit of joystick speed.
    fn stick_counts(&self, gesture: Gesture) -> (f64, f64) {
        let g = &self.config.gestures;
        let (speed, travel) = match gesture {
            Gesture::Wheel => (g.wheel_speed, 1.0),
            Gesture::Zoom => (g.zoom_speed, ZOOM_TRAVEL),
            _ => (g.legacy_speed, 1.0),
        };
        let mm = joystick_mm(speed) * travel;
        if self.config.mapping.orientation.is_portrait() {
            (mm * self.geometry.y_units_per_mm, mm * self.geometry.x_units_per_mm)
        } else {
            (mm * self.geometry.x_units_per_mm, mm * self.geometry.y_units_per_mm)
        }
    }

    /// Joystick gestures: accumulate travel since touch-down, one axis at a
    /// time, ignoring small reversals (as `SetSpeedEvent` does on macOS).
    fn stick_move(&mut self, gesture: Gesture) {
        let counts = self.stick_counts(gesture);
        let pos = (self.x, self.y);
        let st = self.stick.get_or_insert(Stick { last: pos, ..Stick::default() });
        let d = self.config.mapping.orientation.delta(f64::from(pos.0 - st.last.0), f64::from(pos.1 - st.last.1));
        st.last = pos;
        if d == (0.0, 0.0) {
            return;
        }
        let mut acc = st.acc;
        for (a, d, c) in [(&mut acc.0, d.0, counts.0), (&mut acc.1, d.1, counts.1)] {
            if d != 0.0 && *a != 0.0 && a.signum() != d.signum() {
                if d.abs() <= DEADZONE * c {
                    return; // tremor: drop the whole packet
                }
                *a = d;
            } else {
                *a += d;
            }
        }
        if gesture == Gesture::Zoom || d.0.abs() * AXIS_DOMINANCE <= d.1.abs() {
            acc.0 = 0.0;
        } else {
            acc.1 = 0.0;
        }
        st.acc = acc;
    }

    /// True while inertia or a joystick gesture needs [`Self::tick`] to keep going,
    /// or a held button waits to turn into a middle click.
    pub fn wants_ticks(&self) -> bool {
        self.pan.gliding() || self.stick.is_some() || [self.upper, self.lower].iter().any(|h| matches!(h, Held::Pending { .. }))
    }

    /// How long a right-or-middle button waits to become a middle click.
    pub fn hold_time(&self) -> Duration {
        hold_middle_time(self.config.pen.hold_time)
    }

    /// Whether a right-or-middle button is held and still undecided.
    pub fn hold_pending(&self) -> bool {
        [self.upper, self.lower].iter().any(|h| matches!(h, Held::Pending { .. }))
    }

    /// Turns a right-or-middle button held long enough, or moved with,
    /// into a middle button press where it was pressed.
    fn promote_holds(&mut self, out: &mut Output) {
        let travel = HOLD_MIDDLE_MM * self.geometry.x_units_per_mm;
        let wait = self.hold_time();
        let (x, y) = (self.x, self.y);
        for held in [&mut self.upper, &mut self.lower] {
            let Held::Pending { since, at } = *held else { continue };
            let moved = f64::from(x - at.0).hypot(f64::from(y - at.1)) >= travel;
            if moved || since.elapsed() >= wait {
                out.mouse.push(vec![abs(Abs::ABS_X, at.0), abs(Abs::ABS_Y, at.1), key(KeyCode::BTN_MIDDLE, true)]);
                *held = Held::Mouse(KeyCode::BTN_MIDDLE);
                self.drag_offset = (at.0 - x, at.1 - y);
            }
        }
    }

    /// Emits joystick output for `dt` seconds, even if the pen is still.
    /// `pad_gesture` as in [`Self::process_frame`], so releasing an
    /// ExpressKey stops the gesture without waiting for a pen packet.
    pub fn tick(&mut self, dt: f64, pad_gesture: Option<Gesture>) -> Output {
        let mut out = Output::default();
        self.promote_holds(&mut out);
        if pad_gesture != self.pad_gesture {
            self.set_pan(|s| s.pad_gesture = pad_gesture);
            self.release_ctrl_unless_zooming(&mut out);
        }
        if let Some((x, y)) = self.pan.advance(dt) {
            let cfg = &self.config.pan_scroll;
            let sign = if cfg.content_follows_pen { 1. } else { -1. };
            self.scroll_delta(x, y, cfg.v120_per_mm() * sign, &mut out);
            return out;
        }
        let (Some(gesture), Some(mut st)) = (self.gesture(), self.stick) else {
            return out;
        };
        let counts = self.stick_counts(gesture);
        // Speed units: how many speed settings away from touch-down.
        let units = (st.acc.0 / counts.0, st.acc.1 / counts.1);
        // Pen right/down scrolls right/down (hwheel +, wheel -); for Zoom,
        // pen up zooms in (Ctrl + wheel up).
        let (rate, scale) = match gesture {
            Gesture::Wheel => (WHEEL_NOTCHES_PER_SEC, WHEEL_NOTCH),
            Gesture::Zoom => (ZOOM_NOTCHES_PER_SEC, WHEEL_NOTCH),
            _ => (PACKETS_PER_SEC * LEGACY_V120_PER_STEP, 1),
        };
        st.rest.0 += units.0 * rate * dt;
        st.rest.1 -= units.1 * rate * dt;
        let h = take_whole(&mut st.rest.0) * scale;
        let v = take_whole(&mut st.rest.1) * scale;
        self.stick = Some(st);
        if (h, v) == (0, 0) {
            return out;
        }
        if gesture == Gesture::Zoom && !self.ctrl_down {
            out.keyboard.push(vec![key(KeyCode::KEY_LEFTCTRL, true)]);
            self.ctrl_down = true;
        }
        self.push_wheel(h, v, &mut out);
        out
    }

    fn release_ctrl_unless_zooming(&mut self, out: &mut Output) {
        let zooming = match self.gesture() {
            Some(Gesture::Zoom) => self.tip,
            Some(Gesture::PanZoom) => !self.tip && self.in_proximity,
            _ => false,
        };
        if self.ctrl_down && !zooming {
            out.keyboard.push(vec![key(KeyCode::KEY_LEFTCTRL, false)]);
            self.ctrl_down = false;
        }
    }

    fn curved_pressure(&self) -> i32 {
        let max = f64::from(self.geometry.pressure_max.max(1));
        let p = (f64::from(self.pressure) / max).clamp(0.0, 1.0);
        (self.config.pen.curve_pressure(p) * max).round() as i32
    }
}

fn take_whole(rest: &mut f64) -> i32 {
    let whole = rest.trunc();
    *rest -= whole;
    whole as i32
}

/// Legacy REL_WHEEL clicks for clients that ignore hi-res scrolling.
fn notches(acc: &mut i32, delta: i32) -> Option<i32> {
    if acc.signum() * delta.signum() < 0 {
        *acc = 0;
    }
    *acc += delta;
    let n = *acc / WHEEL_NOTCH;
    *acc %= WHEEL_NOTCH;
    (n != 0).then_some(n)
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

    const GEO: Geometry = Geometry { x_units_per_mm: 100.0, y_units_per_mm: 100.0, pressure_max: 4095 };

    fn proc() -> PenProcessor {
        PenProcessor::new(Config::default(), GEO)
    }

    fn has(events: &[InputEvent], ty: EventType, code: u16) -> Option<i32> {
        events.iter().find(|e| e.event_type() == ty && e.code() == code).map(|e| e.value())
    }

    fn pos(x: i32, y: i32) -> Vec<InputEvent> {
        vec![abs(Abs::ABS_X, x), abs(Abs::ABS_Y, y)]
    }

    fn right_or_middle() -> PenProcessor {
        let mut config = Config::default();
        config.pen.lower_button = ButtonAction::RightOrHoldMiddle;
        let mut p = PenProcessor::new(config, GEO);
        p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_X, 500), abs(Abs::ABS_Y, 500)], None);
        p
    }

    fn mouse_keys(out: &Output) -> Vec<(u16, i32)> {
        out.mouse.iter().flatten().filter(|e| e.event_type() == EventType::KEY).map(|e| (e.code(), e.value())).collect()
    }

    #[test]
    fn double_click_assist_uses_physical_distance_and_deadline() {
        let mut p = proc();
        p.geometry.y_units_per_mm = 200.0;
        let now = Instant::now();
        (p.x, p.y) = (1000, 2000);
        p.assist_touch(now);
        assert_eq!(p.assisted_touch, None);
        (p.x, p.y) = (1100, 2200);
        p.assist_touch(now + Duration::from_millis(400));
        assert_eq!(p.assisted_touch, Some((1000, 2000)));
        assert!(p.first_touch.is_none(), "a third click starts a new pair");
        p.assist_touch(now + Duration::from_millis(500));
        p.assist_touch(now + Duration::from_millis(901));
        assert_eq!(p.assisted_touch, None);
        p.x += 201;
        p.assist_touch(now + Duration::from_millis(902));
        assert_eq!(p.assisted_touch, None);
        p.config.pen.double_click_mm = 0;
        p.assist_touch(now + Duration::from_millis(903));
        assert_eq!(p.assisted_touch, None);
        assert!(p.first_touch.is_none());
        p.config.pen.double_click_mm = 2;
        p.set_double_click_time(Duration::from_millis(700));
        p.assist_touch(now + Duration::from_millis(1000));
        p.assist_touch(now + Duration::from_millis(1700));
        assert!(p.assisted_touch.is_some());
    }

    #[test]
    fn tip_stays_fixed_until_drag_and_does_not_relock() {
        use crate::mapping::{Mapping, Tablet};
        let tablet = Tablet { x_range: (0, 2000), y_range: (0, 2000), width_mm: 100., height_mm: 100. };
        let display = tablet_config::Display { width: 1000., height: 1000., ..Default::default() };
        for mode in [PenMode::Pen, PenMode::Mouse] {
            let mut p = proc();
            p.config.pen.mode = mode;
            p.config.pen.double_click_mm = 0;
            p.set_mapping(Mapping::new(&p.config.mapping, std::slice::from_ref(&display), tablet));
            let mut send = |frame: &[InputEvent]| {
                let out = p.process_frame(frame, None);
                if mode == PenMode::Pen { out.pen } else { out.mouse.into_iter().flatten().collect() }
            };
            let down = [abs(Abs::ABS_X, 500), abs(Abs::ABS_Y, 500), abs(Abs::ABS_PRESSURE, 900), key(KeyCode::BTN_TOUCH, true)];
            let button = if mode == PenMode::Pen { KeyCode::BTN_TOUCH } else { KeyCode::BTN_LEFT };
            let x = |events: &[InputEvent]| has(events, EventType::ABSOLUTE, Abs::ABS_X.0);
            assert_eq!(has(&send(&down), EventType::KEY, button.0), Some(1));
            assert_eq!(x(&send(&pos(506, 508))), Some(500));
            let up = send(&[abs(Abs::ABS_X, 508), abs(Abs::ABS_Y, 500), abs(Abs::ABS_PRESSURE, 0), key(KeyCode::BTN_TOUCH, false)]);
            assert_eq!(x(&up), Some(500));
            assert_eq!(has(&up, EventType::KEY, button.0), Some(0));
            assert_eq!(x(&send(&pos(502, 500))), Some(502));
            send(&down);
            assert_eq!(x(&send(&pos(511, 500))), Some(511));
            assert_eq!(x(&send(&pos(504, 500))), Some(504));
            p.config.pen.click_stabilization_px = 0;
            p.process_frame(&[abs(Abs::ABS_PRESSURE, 0)], None);
            p.process_frame(&down, None);
            let out = p.process_frame(&pos(502, 500), None);
            let events = if mode == PenMode::Pen { out.pen } else { out.mouse.into_iter().flatten().collect() };
            assert_eq!(x(&events), Some(502));
        }
    }

    #[test]
    fn relative_drag_accumulates_small_steps() {
        let mut p = proc();
        p.config.pen.mode = PenMode::Relative;
        p.config.pen.relative.speed = 5;
        p.config.pen.relative.acceleration = 1;
        p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_PRESSURE, 900), key(KeyCode::BTN_TOUCH, true)], None);
        assert!(p.process_frame(&pos(40, 0), None).mouse.is_empty());
        let out = p.process_frame(&pos(60, 0), None);
        assert_eq!(has(&out.mouse[0], EventType::RELATIVE, Rel::REL_X.0), Some(6));
    }

    #[test]
    fn second_tip_press_and_mouse_click_use_first_position() {
        for mode in [PenMode::Pen, PenMode::Mouse] {
            let mut p = proc();
            p.config.pen.mode = mode;
            let down = |x, y| vec![abs(Abs::ABS_X, x), abs(Abs::ABS_Y, y),
                abs(Abs::ABS_PRESSURE, 900), key(KeyCode::BTN_TOUCH, true)];
            p.process_frame(&down(1000, 2000), None);
            p.process_frame(&[key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0)], None);
            let out = p.process_frame(&down(1100, 2100), None);
            let events = if mode == PenMode::Pen { out.pen } else { out.mouse.into_iter().flatten().collect() };
            assert_eq!(has(&events, EventType::ABSOLUTE, Abs::ABS_X.0), Some(1000));
            assert_eq!(has(&events, EventType::ABSOLUTE, Abs::ABS_Y.0), Some(2000));
        }
    }

    #[test]
    fn threshold_reports_hover_below_raw_pressure_and_releases_when_crossed() {
        for (level, percent) in [(2, 8), (4, 19), (7, 42)] {
            let mut p = proc();
            p.geometry.pressure_max = 1000;
            p.config.pen.click_threshold = level;
            p.config.pen.tip_sensitivity = 1;
            let out = p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), key(KeyCode::BTN_TOUCH, true),
                abs(Abs::ABS_PRESSURE, percent * 10 - 1)], None);
            assert!(!p.state().tip_down);
            assert_eq!(p.state().pressure, 0.0);
            assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), None);
            assert!(p.state().in_proximity);
            let out = p.process_frame(&[abs(Abs::ABS_PRESSURE, percent * 10)], None);
            assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), Some(1));
            let out = p.process_frame(&[abs(Abs::ABS_PRESSURE, percent * 10 - 1)], None);
            assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), Some(0));
            assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_PRESSURE.0), Some(0));
        }
    }

    #[test]
    fn diagnostics_keep_last_tool_identity_and_live_tilt() {
        let mut p = proc();
        p.process_frame(&[abs(Abs::ABS_TILT_X, -35), abs(Abs::ABS_TILT_Y, 42),
            abs(Abs::ABS_MISC, 0x822), InputEvent::new(EventType::MISC.0, evdev::MiscCode::MSC_SERIAL.0, 1234)], None);
        p.process_frame(&[abs(Abs::ABS_MISC, 0)], None);
        let state = p.state();
        assert_eq!((state.tilt_x, state.tilt_y), (-35, 42));
        assert_eq!(state.serial, Some(1234));
        assert_eq!(state.tool_id, Some(0x822));
    }

    #[test]
    fn mode_toggle_alternates_pen_and_relative_and_survives_unrelated_reload() {
        let mut p = proc();
        p.config.pen.lower_button = ButtonAction::ModeToggle;
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert!(p.relative_mode());
        let mut config = Config::default();
        config.pen.lower_button = ButtonAction::ModeToggle;
        config.pen.relative.speed = 7;
        p.set_config(config);
        assert!(p.relative_mode());
        p.process_frame(&[key(KeyCode::BTN_STYLUS, false)], None);
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert!(!p.mouse_mode());
    }

    #[test]
    fn pen_mouse_toggle_alternates_pen_and_mouse_and_survives_unrelated_reload() {
        let mut p = proc();
        p.config.pen.lower_button = ButtonAction::PenMouseToggle;
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert_eq!(p.config.pen.mode, PenMode::Mouse);
        let mut config = Config::default();
        config.pen.lower_button = ButtonAction::PenMouseToggle;
        config.pen.tip_sensitivity = 5;
        p.set_config(config);
        assert_eq!(p.config.pen.mode, PenMode::Mouse);
        p.process_frame(&[key(KeyCode::BTN_STYLUS, false)], None);
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert_eq!(p.config.pen.mode, PenMode::Pen);
        p.toggle_mode();
        p.toggle_mouse();
        assert_eq!(p.config.pen.mode, PenMode::Mouse, "relative goes to mouse");
    }

    #[test]
    fn tip_default_keeps_pressure_and_modifier_tip_holds_only_its_action() {
        let mut p = proc();
        p.config.pen.tip = ButtonAction::Default;
        let out = p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], None);
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), Some(1));
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_PRESSURE.0), Some(900));
        p.process_frame(&[key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0)], None);
        p.config.pen.tip = ButtonAction::Modifier { shift: true, ctrl: false, alt: true, super_key: false, click: Some(tablet_config::Click::Middle) };
        let out = p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], None);
        assert_eq!(out.keyboard, vec![vec![key(KeyCode::KEY_LEFTSHIFT, true), key(KeyCode::KEY_LEFTALT, true)]]);
        assert_eq!(mouse_keys(&out), vec![(KeyCode::BTN_MIDDLE.0, 1)]);
        assert_eq!(p.sent_pressure, 0);
        p.config.pen.tip = ButtonAction::Default;
        let out = p.process_frame(&[key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0)], None);
        assert_eq!(mouse_keys(&out), vec![(KeyCode::BTN_MIDDLE.0, 0)]);
        assert_eq!(out.keyboard_after, vec![vec![key(KeyCode::KEY_LEFTALT, false), key(KeyCode::KEY_LEFTSHIFT, false)]]);
    }

    #[test]
    fn click_lock_toggles_only_on_presses_of_the_same_control() {
        let mut p = proc();
        p.config.pen.lower_button = ButtonAction::ClickLock;
        p.config.pen.upper_button = ButtonAction::RightClickLock;
        assert_eq!(mouse_keys(&p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None)), vec![(KeyCode::BTN_LEFT.0, 1)]);
        assert!(mouse_keys(&p.process_frame(&[key(KeyCode::BTN_STYLUS, false)], None)).is_empty());
        assert_eq!(mouse_keys(&p.process_frame(&[key(KeyCode::BTN_STYLUS2, true)], None)), vec![(KeyCode::BTN_RIGHT.0, 1)]);
        assert_eq!(mouse_keys(&p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None)), vec![(KeyCode::BTN_LEFT.0, 0)]);
    }

    #[test]
    fn pressure_hold_freezes_then_restores_pressure() {
        let mut p = proc();
        p.config.pen.lower_button = ButtonAction::PressureHold;
        p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 1000)], None);
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        let out = p.process_frame(&[abs(Abs::ABS_PRESSURE, 3000)], None);
        assert_eq!(p.sent_pressure, 1000);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_PRESSURE.0), None);
        let out = p.process_frame(&[key(KeyCode::BTN_STYLUS, false)], None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_PRESSURE.0), Some(3000));
    }

    #[test]
    fn pressure_hold_in_hover_does_not_freeze_a_later_contact() {
        let mut p = proc();
        p.config.pen.lower_button = ButtonAction::PressureHold;
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 1000)], None);
        p.process_frame(&[abs(Abs::ABS_PRESSURE, 2000)], None);
        assert_eq!(p.sent_pressure, 2000);
    }

    #[test]
    fn precision_has_no_press_jump_scales_motion_and_restores_mapping() {
        let mut p = proc();
        p.config.pen.lower_button = ButtonAction::PrecisionMode;
        p.process_frame(&pos(1000, 2000), None);
        let out = p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert_eq!(out.precision, Some(true));
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), None);
        let out = p.process_frame(&pos(1600, 2400), None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), Some(1300));
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_Y.0), Some(2200));
        assert_eq!(p.process_frame(&[key(KeyCode::BTN_STYLUS, false)], None).precision, Some(false));
        let out = p.process_frame(&pos(1700, 2500), None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), Some(1700));
    }

    #[test]
    fn relative_motion_follows_hover_and_resets_out_of_proximity() {
        let mut p = proc();
        p.config.pen.mode = PenMode::Relative;
        p.config.pen.relative.acceleration = 1;
        p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_X, 1000), abs(Abs::ABS_Y, 1000)], None);
        let out = p.process_frame(&pos(1100, 1000), None);
        assert_eq!(out.mouse, vec![vec![rel(Rel::REL_X, 8)]], "hovering moves the cursor");
        p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, false)], None);
        let out = p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_X, 9000), abs(Abs::ABS_Y, 9000)], None);
        assert!(out.mouse.iter().flatten().all(|e| e.event_type() != EventType::RELATIVE && e.event_type() != EventType::ABSOLUTE));
        let out = p.process_frame(&pos(9100, 9000), None);
        assert_eq!(out.mouse, vec![vec![rel(Rel::REL_X, 8)]]);
    }

    #[test]
    fn tip_action_replaces_touch_and_pressure_including_threshold_contact() {
        let mut p = proc();
        p.config.pen.tip = ButtonAction::RightClick;
        let out = p.process_frame(&[abs(Abs::ABS_PRESSURE, 1000)], None);
        assert_eq!(mouse_keys(&out), vec![(KeyCode::BTN_RIGHT.0, 1)]);
        assert!(!out.pen.iter().any(|e| (e.event_type() == EventType::ABSOLUTE && e.code() == Abs::ABS_PRESSURE.0)
            || (e.event_type() == EventType::KEY && e.code() == KeyCode::BTN_TOUCH.0)));
        let out = p.process_frame(&[abs(Abs::ABS_PRESSURE, 0)], None);
        assert_eq!(mouse_keys(&out), vec![(KeyCode::BTN_RIGHT.0, 0)]);
    }

    #[test]
    fn expresskey_effects_freeze_pressure_and_restore_precision_without_motion() {
        let mut p = proc();
        p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 700)], None);
        p.set_pad_effects(3);
        assert_eq!(p.process_frame(&[], None).precision, Some(true));
        p.process_frame(&[abs(Abs::ABS_PRESSURE, 2200)], None);
        assert_eq!(p.sent_pressure, 700);
        p.set_pad_effects(0);
        let out = p.process_frame(&[], None);
        assert_eq!(out.precision, Some(false));
        assert_eq!(p.sent_pressure, 2200);
    }

    #[test]
    fn tap_is_a_right_click_on_release() {
        let mut p = right_or_middle();
        let down = p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert!(down.mouse.is_empty(), "undecided until release");
        assert!(p.wants_ticks());
        let up = p.process_frame(&[key(KeyCode::BTN_STYLUS, false)], None);
        assert_eq!(mouse_keys(&up), vec![(KeyCode::BTN_RIGHT.0, 1), (KeyCode::BTN_RIGHT.0, 0)]);
        assert!(!p.wants_ticks());
    }

    #[test]
    fn moving_while_held_drags_with_the_middle_button() {
        let mut p = right_or_middle();
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert!(p.process_frame(&pos(550, 500), None).mouse.is_empty(), "0.5 mm is hand jitter");
        let moved = p.process_frame(&pos(900, 500), None);
        assert_eq!(moved.mouse, vec![vec![abs(Abs::ABS_X, 500), abs(Abs::ABS_Y, 500), key(KeyCode::BTN_MIDDLE, true)]]);
        assert!(p.state().mouse_held);
        let up = p.process_frame(&[key(KeyCode::BTN_STYLUS, false)], None);
        assert_eq!(mouse_keys(&up), vec![(KeyCode::BTN_MIDDLE.0, 0)]);
        assert!(!p.state().mouse_held);
    }

    #[test]
    fn a_middle_drag_carries_on_from_the_press_without_a_jump() {
        let x = |out: &Output| has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0);
        let mut p = right_or_middle();
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert_eq!(x(&p.process_frame(&pos(700, 500), None)), Some(500), "waits at the press");
        assert_eq!(x(&p.process_frame(&pos(1500, 500), None)), Some(500), "the drag starts at the press");
        assert_eq!(x(&p.process_frame(&pos(1510, 500), None)), Some(510), "and follows the pen from there");
        let mut last = pos(1520, 500);
        last.push(key(KeyCode::BTN_STYLUS, false));
        assert_eq!(x(&p.process_frame(&last, None)), Some(520), "released where the drag ended");
        assert_eq!(x(&p.process_frame(&pos(1521, 500), None)), Some(1521), "then back under the pen");
    }

    #[test]
    fn a_tap_that_drifts_clicks_and_stays_at_the_press() {
        let mut p = right_or_middle();
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        let mut up = pos(600, 500);
        up.push(key(KeyCode::BTN_STYLUS, false));
        let out = p.process_frame(&up, None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), Some(500));
        assert_eq!(out.mouse[0], vec![abs(Abs::ABS_X, 500), abs(Abs::ABS_Y, 500), key(KeyCode::BTN_RIGHT, true)]);
        assert_eq!(has(&p.process_frame(&pos(601, 500), None).pen, EventType::ABSOLUTE, Abs::ABS_X.0), Some(601));
    }

    #[test]
    fn mouse_and_relative_modes_start_the_middle_drag_at_the_press() {
        let mut p = right_or_middle();
        p.config.pen.mode = PenMode::Mouse;
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        let start = p.process_frame(&pos(1500, 500), None);
        assert_eq!(has(&start.mouse[0], EventType::ABSOLUTE, Abs::ABS_X.0), Some(500));
        assert_eq!(mouse_keys(&start), vec![(KeyCode::BTN_MIDDLE.0, 1)]);
        assert_eq!(has(&p.process_frame(&pos(1510, 500), None).mouse[0], EventType::ABSOLUTE, Abs::ABS_X.0), Some(510));

        let mut p = right_or_middle();
        p.config.pen.mode = PenMode::Relative;
        p.process_frame(&pos(500, 500), None);
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        let moved = |out: &Output| out.mouse.iter().flatten().any(|e| e.event_type() == EventType::RELATIVE);
        assert!(!moved(&p.process_frame(&pos(700, 500), None)), "waits at the press");
        let start = p.process_frame(&pos(1500, 500), None);
        assert_eq!(mouse_keys(&start), vec![(KeyCode::BTN_MIDDLE.0, 1)]);
        assert!(!moved(&start));
        assert!(moved(&p.process_frame(&pos(1600, 500), None)));
    }

    #[test]
    fn holding_still_turns_into_a_middle_press() {
        let mut p = right_or_middle();
        p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        std::thread::sleep(p.hold_time());
        assert_eq!(mouse_keys(&p.tick(0.008, None)), vec![(KeyCode::BTN_MIDDLE.0, 1)]);
    }

    #[test]
    fn with_the_tip_down_it_is_a_plain_right_click() {
        let mut p = right_or_middle();
        p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], None);
        let down = p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert_eq!(mouse_keys(&down), vec![(KeyCode::BTN_RIGHT.0, 1)]);
    }

    fn wheel(out: &Output) -> (i32, i32) {
        let all: Vec<_> = out.mouse.iter().flatten().copied().collect();
        (
            has(&all, EventType::RELATIVE, Rel::REL_HWHEEL_HI_RES.0).unwrap_or(0),
            has(&all, EventType::RELATIVE, Rel::REL_WHEEL_HI_RES.0).unwrap_or(0),
        )
    }

    #[test]
    fn movement_passes_through_when_idle() {
        let mut p = proc();
        let out = p.process_frame(&pos(500, 600), None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), Some(500));
        assert!(out.mouse.is_empty());
    }

    #[test]
    fn pan_freezes_cursor_and_scrolls_both_axes() {
        let mut p = proc();
        p.process_frame(&pos(1000, 1000), None);
        p.process_frame(&[key(KeyCode::BTN_STYLUS2, true)], None);

        // Hovering with the button held: cursor frozen, nothing scrolls.
        let out = p.process_frame(&pos(1500, 1500), None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), None);
        assert!(out.mouse.is_empty());

        // Tip down, then drag 10 mm right and 10 mm down.
        let mut down = pos(1500, 1500);
        down.extend([key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 2000)]);
        let out = p.process_frame(&down, None);
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), None, "tip must not click");
        let out = p.process_frame(&pos(2500, 2500), None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), None);
        assert_eq!(wheel(&out), (-1100, 1100), "content follows pen at speed 3");
    }

    #[test]
    fn releasing_pan_keeps_tip_up_until_lift() {
        let mut p = proc();
        p.process_frame(&[key(KeyCode::BTN_STYLUS2, true)], None);
        let mut down = pos(0, 0);
        down.extend([key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 2000)]);
        p.process_frame(&down, None);

        let out = p.process_frame(&[key(KeyCode::BTN_STYLUS2, false)], None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), Some(0), "cursor resyncs");
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), None);

        let out = p.process_frame(&pos(300, 300), None);
        assert!(out.mouse.is_empty(), "no momentum after release");
        p.process_frame(&[key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0)], None);
        let out = p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 2000)], None);
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), Some(1));
    }

    #[test]
    fn lower_button_right_clicks_on_mouse() {
        let mut p = proc();
        p.process_frame(&pos(700, 800), None);
        let out = p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None);
        assert_eq!(
            out.mouse,
            vec![vec![abs(Abs::ABS_X, 700), abs(Abs::ABS_Y, 800), key(KeyCode::BTN_RIGHT, true)]],
            "pointer moves under the pen before clicking"
        );
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_STYLUS.0), None);
        let out = p.process_frame(&[key(KeyCode::BTN_STYLUS, false)], None);
        assert_eq!(out.mouse, vec![vec![key(KeyCode::BTN_RIGHT, false)]]);
    }

    #[test]
    fn soft_sensitivity_raises_pressure() {
        let mut config = Config::default();
        config.pen.tip_sensitivity = 1;
        let mut p = PenProcessor::new(config, GEO);
        let out = p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 1000)], None);
        let sent = has(&out.pen, EventType::ABSOLUTE, Abs::ABS_PRESSURE.0).unwrap();
        assert!(sent > 1000, "soft curve should increase pressure, got {sent}");
    }

    #[test]
    fn soft_reaches_full_pressure_early_and_firm_holds_back() {
        let sent = |level| {
            let mut config = Config::default();
            config.pen.tip_sensitivity = level;
            let mut p = PenProcessor::new(config, GEO);
            let out = p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 2048)], None);
            has(&out.pen, EventType::ABSOLUTE, Abs::ABS_PRESSURE.0).unwrap()
        };
        // Half pressure on the 4095 scale.
        assert_eq!(sent(1), 4095);
        assert_eq!(sent(4), 2048);
        assert!(sent(7) < 700, "firm should stay low at half pressure, got {}", sent(7));
        let levels: Vec<i32> = (1..=7).map(sent).collect();
        assert!(levels.windows(2).all(|w| w[0] >= w[1]), "{levels:?}");
    }

    #[test]
    fn expresskey_pan_scrolls_like_the_side_button() {
        let mut p = proc();
        p.process_frame(&pos(1000, 1000), None);
        let mut down = pos(1000, 1000);
        down.extend([key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 2000)]);
        p.process_frame(&down, Some(Gesture::PanScroll));
        let out = p.process_frame(&pos(1000, 2000), Some(Gesture::PanScroll));
        assert_eq!(wheel(&out).1, 1100);
        let out = p.process_frame(&[], None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), Some(1000), "cursor resyncs");
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), None, "tip stays up until lifted");
    }

    #[test]
    fn flick_survives_releasing_the_gesture_with_the_tip() {
        for order in 0..3 {
            let mut p = proc();
            p.config.pan_scroll = tablet_config::PanScrollSettings {
                speed: 3, content_follows_pen: false, axis_lock: true, stabilization: 3,
                adaptive_acceleration: true, inertia: true, inertia_duration: 5,
            };
            touch_with_button(&mut p);
            p.process_frame(&pos(1000, 1100), None);
            let lift = [key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0)];
            let release = key(KeyCode::BTN_STYLUS2, false);
            match order {
                0 => { p.process_frame(&lift, None); p.process_frame(&[release], None); }
                1 => { p.process_frame(&[release, lift[0], lift[1]], None); }
                _ => { p.process_frame(&[release], None); p.process_frame(&lift, None); }
            }
            let out = p.tick(0.008, None);
            assert!(wheel_v(&out) < 0, "release order {order}");
            assert!(out.mouse.iter().flatten().all(|e| e.event_type() != EventType::ABSOLUTE));
            p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], None);
            assert_eq!(wheel_v(&p.tick(0.008, None)), 0);
        }
    }

    #[test]
    fn inertia_stops_on_touch_new_button_or_profile_change() {
        for action in 0..3 {
            let mut p = proc();
            p.config.pen.upper_button = ButtonAction::PanScroll;
            p.config.pan_scroll.inertia = true;
            touch_with_button(&mut p);
            p.process_frame(&pos(1000, 1100), None);
            p.process_frame(&[key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0)], None);
            assert!(p.wants_ticks());
            assert!(wheel_v(&p.tick(0.008, None)) > 0);
            match action {
                0 => { p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], None); }
                1 => { p.process_frame(&[key(KeyCode::BTN_STYLUS, true)], None); }
                _ => p.set_config(p.config.clone()),
            }
            assert_eq!(wheel_v(&p.tick(0.008, None)), 0);
        }
    }

    #[test]
    fn legacy_notch_every_120_units() {
        let mut acc = 0;
        assert_eq!(notches(&mut acc, 100), None);
        assert_eq!(notches(&mut acc, 30), Some(1));
        assert_eq!(notches(&mut acc, -50), None, "direction change resets");
    }

    fn legacy() -> PenProcessor {
        let mut config = Config::default();
        config.pen.upper_button = ButtonAction::PanScrollLegacy;
        PenProcessor::new(config, GEO)
    }

    fn wheel_v(out: &Output) -> i32 {
        out.mouse.iter().flatten()
            .filter(|e| e.event_type() == EventType::RELATIVE && e.code() == Rel::REL_WHEEL_HI_RES.0)
            .map(|e| e.value()).sum()
    }

    fn touch_with_button(p: &mut PenProcessor) {
        p.process_frame(&pos(1000, 1000), None);
        p.process_frame(&[key(KeyCode::BTN_STYLUS2, true)], None);
        p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], None);
    }

    #[test]
    fn user_up_scrolls_the_same_when_flipped() {
        let mut values = Vec::new();
        for (orientation, y) in [
            (tablet_config::Orientation::Landscape, 500),
            (tablet_config::Orientation::LandscapeFlipped, 1500),
        ] {
            let mut p = proc();
            p.config.mapping.orientation = orientation;
            p.config.pen.upper_button = ButtonAction::PanScroll;
            touch_with_button(&mut p);
            values.push(wheel_v(&p.process_frame(&pos(1000, y), None)));
        }
        assert_ne!(values[0], 0);
        assert_eq!(values[0], values[1]);
    }

    #[test]
    fn gestures_follow_user_up_in_every_orientation() {
        use tablet_config::Orientation;
        for gesture in [
            Gesture::PanScroll, Gesture::Scroll, Gesture::PanZoom,
            Gesture::PanScrollLegacy, Gesture::Wheel, Gesture::Zoom,
        ] {
            let mut expected = None;
            for (orientation, end) in [
                (Orientation::Landscape, (1000, 0)),
                (Orientation::Portrait, (500, 1000)),
                (Orientation::LandscapeFlipped, (1000, 2000)),
                (Orientation::PortraitFlipped, (1500, 1000)),
            ] {
                let mut config = Config::default();
                config.mapping.orientation = orientation;
                let geometry = Geometry { y_units_per_mm: 200.0, ..GEO };
                let mut p = PenProcessor::new(config, geometry);
                p.process_frame(&pos(1000, 1000), Some(gesture));
                p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], Some(gesture));
                let moved = p.process_frame(&pos(end.0, end.1), Some(gesture));
                let output = match gesture {
                    Gesture::PanScroll | Gesture::Scroll | Gesture::PanZoom => moved,
                    _ => p.tick(1.0, Some(gesture)),
                };
                let actual = wheel(&output);
                assert_eq!(actual.0, 0, "{gesture:?} {orientation:?}");
                assert_ne!(actual.1, 0, "{gesture:?} {orientation:?}");
                assert_eq!(actual, *expected.get_or_insert(actual), "{gesture:?} {orientation:?}");
            }
        }
    }

    #[test]
    fn hover_zoom_follows_user_up_in_every_orientation() {
        use tablet_config::Orientation;
        for (orientation, end) in [
            (Orientation::Landscape, (1000, 500)),
            (Orientation::Portrait, (500, 1000)),
            (Orientation::LandscapeFlipped, (1000, 1500)),
            (Orientation::PortraitFlipped, (1500, 1000)),
        ] {
            let mut p = pan_zoom();
            p.config.mapping.orientation = orientation;
            let out = p.process_frame(&pos(end.0, end.1), None);
            assert_eq!(wheel(&out), (0, 137), "{orientation:?}");
        }
    }

    #[test]
    fn legacy_keeps_scrolling_while_the_pen_rests() {
        let mut p = legacy();
        touch_with_button(&mut p);
        p.process_frame(&pos(1000, 1600), None); // 6 mm down = 2 speed units
        let first = wheel_v(&p.tick(0.1, None));
        let second = wheel_v(&p.tick(0.1, None));
        assert!(first < 0, "pen down scrolls down");
        assert!((first - second).abs() <= 1, "constant rate with the pen still");
    }

    #[test]
    fn legacy_ignores_tremor_reversals() {
        let mut p = legacy();
        touch_with_button(&mut p);
        p.process_frame(&pos(1000, 1600), None);
        p.process_frame(&pos(1000, 1590), None); // 0.1 mm back, inside the deadzone
        assert!(wheel_v(&p.tick(0.1, None)) < 0);
    }

    #[test]
    fn legacy_stops_when_the_tip_lifts() {
        let mut p = legacy();
        touch_with_button(&mut p);
        p.process_frame(&pos(1000, 1600), None);
        p.process_frame(&[key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0)], None);
        assert!(!p.wants_ticks());
        assert!(p.tick(0.1, None).mouse.is_empty());
    }

    #[test]
    fn scroll_is_vertical_only() {
        let mut config = Config::default();
        config.pen.upper_button = ButtonAction::Scroll;
        let mut p = PenProcessor::new(config, GEO);
        touch_with_button(&mut p);
        let out = p.process_frame(&pos(3000, 1000), None);
        assert!(out.mouse.iter().flatten().all(|e| e.code() != Rel::REL_HWHEEL_HI_RES.0));
    }

    #[test]
    fn zoom_holds_ctrl_until_the_tip_lifts() {
        let mut config = Config::default();
        config.pen.upper_button = ButtonAction::Zoom;
        let mut p = PenProcessor::new(config, GEO);
        touch_with_button(&mut p);
        p.process_frame(&pos(1000, 400), None); // pen up = zoom in
        let out = p.tick(1.0, None);
        assert_eq!(out.keyboard, vec![vec![key(KeyCode::KEY_LEFTCTRL, true)]]);
        assert!(wheel_v(&out) > 0);
        let out = p.process_frame(&[key(KeyCode::BTN_TOUCH, false), abs(Abs::ABS_PRESSURE, 0)], None);
        assert_eq!(out.keyboard, vec![vec![key(KeyCode::KEY_LEFTCTRL, false)]]);
    }

    fn pan_zoom() -> PenProcessor {
        let mut config = Config::default();
        config.pen.upper_button = ButtonAction::PanZoom;
        let mut p = PenProcessor::new(config, GEO);
        p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_X, 1000), abs(Abs::ABS_Y, 1000)], None);
        p.process_frame(&[key(KeyCode::BTN_STYLUS2, true)], None);
        p
    }

    #[test]
    fn pan_zoom_zooms_in_the_air() {
        let mut p = pan_zoom();
        p.process_frame(&pos(1000, 1000), None);
        let out = p.process_frame(&pos(1000, 600), None); // pen up = zoom in
        assert_eq!(out.keyboard, vec![vec![key(KeyCode::KEY_LEFTCTRL, true)]]);
        assert!(wheel_v(&out) > 0);
        let out = p.process_frame(&[key(KeyCode::BTN_STYLUS2, false)], None);
        assert_eq!(out.keyboard, vec![vec![key(KeyCode::KEY_LEFTCTRL, false)]]);
    }

    #[test]
    fn pan_zoom_pans_while_touching() {
        let mut p = pan_zoom();
        p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], None);
        let out = p.process_frame(&pos(1600, 1600), None);
        assert!(out.keyboard.is_empty());
        let (h, v) = wheel(&out);
        assert!(h != 0 && v != 0);
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOUCH.0), None);
    }

    fn mouse_mode() -> PenProcessor {
        let mut config = Config::default();
        config.pen.mode = PenMode::Mouse;
        PenProcessor::new(config, GEO)
    }

    #[test]
    fn mouse_mode_moves_the_pointer_and_clicks_with_the_tip() {
        let mut p = mouse_mode();
        let out = p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_X, 100), abs(Abs::ABS_Y, 200)], None);
        assert!(out.pen.is_empty(), "the tablet cursor stays away");
        assert_eq!(out.mouse, vec![vec![abs(Abs::ABS_X, 100), abs(Abs::ABS_Y, 200)]]);
        let out = p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], None);
        assert_eq!(out.mouse, vec![vec![key(KeyCode::BTN_LEFT, true)]]);
    }

    #[test]
    fn switching_modes_moves_proximity_between_devices() {
        let mut p = proc();
        p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_X, 100), abs(Abs::ABS_Y, 200)], None);
        let mut config = Config::default();
        config.pen.mode = PenMode::Mouse;
        p.set_config(config);
        let out = p.process_frame(&pos(110, 200), None);
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOOL_PEN.0), Some(0));
        p.set_config(Config::default());
        let out = p.process_frame(&pos(120, 200), None);
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOOL_PEN.0), Some(1));
    }

    #[test]
    fn leaving_keeps_the_last_position() {
        let mut p = proc();
        p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_X, 500), abs(Abs::ABS_Y, 600)], None);
        let out = p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, false), abs(Abs::ABS_X, 0), abs(Abs::ABS_Y, 0)], None);
        assert_eq!(has(&out.pen, EventType::ABSOLUTE, Abs::ABS_X.0), None);
        assert_eq!((p.x, p.y), (500, 600));
    }

    #[test]
    fn puck_drives_the_pointer_with_its_five_buttons_and_wheel() {
        let mut p = proc();
        let out = p.process_frame(&[key(KeyCode::BTN_TOOL_MOUSE, true), abs(Abs::ABS_X, 700), abs(Abs::ABS_Y, 800)], None);
        assert!(out.pen.is_empty());
        assert_eq!(out.mouse, vec![vec![abs(Abs::ABS_X, 700), abs(Abs::ABS_Y, 800)]]);
        let out = p.process_frame(&[key(KeyCode::BTN_RIGHT, true), rel(Rel::REL_WHEEL, -1)], None);
        assert!(out.pen.is_empty());
        assert_eq!(out.mouse, vec![vec![key(KeyCode::BTN_RIGHT, true), rel(Rel::REL_WHEEL, -1), rel(Rel::REL_WHEEL_HI_RES, -120)]]);
        for button in PUCK_BUTTONS {
            assert_eq!(mouse_keys(&p.process_frame(&[key(button, true)], None)), vec![(button.0, 1)]);
        }
        let out = p.process_frame(&[key(KeyCode::BTN_TOOL_MOUSE, false), abs(Abs::ABS_X, 0), abs(Abs::ABS_Y, 0)], None);
        assert!(out.pen.is_empty() && out.mouse.is_empty());
        assert_eq!((p.x, p.y), (700, 800));
        // The pen afterwards goes back to the virtual pen.
        let out = p.process_frame(&[key(KeyCode::BTN_TOOL_PEN, true), abs(Abs::ABS_X, 10), abs(Abs::ABS_Y, 20)], None);
        assert_eq!(has(&out.pen, EventType::KEY, KeyCode::BTN_TOOL_PEN.0), Some(1));
    }

    #[test]
    fn releasing_the_expresskey_stops_a_resting_joystick() {
        let mut p = proc();
        p.process_frame(&pos(1000, 1000), Some(Gesture::Wheel));
        p.process_frame(&[key(KeyCode::BTN_TOUCH, true), abs(Abs::ABS_PRESSURE, 900)], Some(Gesture::Wheel));
        p.process_frame(&pos(1000, 2000), Some(Gesture::Wheel));
        assert!(p.wants_ticks());
        p.tick(0.1, None);
        assert!(!p.wants_ticks());
    }

    /// Synthetic processing benchmark. No device access or uinput writes.
    #[test]
    #[ignore = "run with just bench-pan"]
    fn bench_pan() {
        use std::hint::black_box;
        fn cpu() -> f64 {
            let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
            // SAFETY: the result points to one initialized timespec.
            assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) }, 0);
            t.tv_sec as f64 * 1000. + t.tv_nsec as f64 / 1e6
        }
        let mut p = proc();
        p.config.pen.upper_button = ButtonAction::PanScroll;
        touch_with_button(&mut p);
        let mut times = Vec::new();
        let mut packets = 0;
        for i in 0..100_000 {
            let sample = [abs(Abs::ABS_Y, 1000 + 10 * ((i % 200) - 100_i32).abs())];
            let start = Instant::now();
            let mut out = p.process_frame(black_box(&sample), None);
            for frame in &out.mouse {
                crate::route_mouse(frame, |relative, events| {
                    black_box((relative, events));
                    packets += 1;
                    Ok(())
                }).unwrap();
            }
            p.recycle(&mut out);
            drop(out);
            times.push(start.elapsed().as_nanos());
        }
        times.sort_unstable();
        println!("100000 samples: p50={} ns p95={} ns p99={} ns; {} packets ({:.1}/s at simulated 200 Hz)",
            times[50000], times[95000], times[99000], packets, packets as f64 / 500.);
        let wait = crate::wait_cap(false);
        let started = Instant::now();
        let start_cpu = cpu();
        let mut wakes = 0;
        while started.elapsed() < Duration::from_secs(2) {
            crate::poll_input(-1, None, wait).unwrap();
            wakes += 1;
        }
        println!("idle pen in range: {:.2} ms thread CPU, {} timeouts in {:.2} s", cpu() - start_cpu, wakes, started.elapsed().as_secs_f64());
    }
}
