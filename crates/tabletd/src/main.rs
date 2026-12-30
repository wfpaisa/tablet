//! tabletd: grabs the Wacom pen, applies Tablet Center settings and re-emits
//! the result through uinput. See `pen.rs` for the behaviour.

mod devices;
mod displays;
mod mapping;
mod mice;
mod pad;
mod pan;
mod pen;
mod puck;
mod shell;

use evdev::{uinput::VirtualDevice, EventType, InputEvent, KeyCode, SynchronizationCode};
use signal_hook::{consts::{SIGHUP, SIGINT, SIGTERM}, iterator::Signals};
use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    os::unix::net::{UnixDatagram, UnixListener, UnixStream},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
        Arc, Mutex, RwLock,
    },
    thread,
    os::fd::AsRawFd,
    time::{Duration, Instant},
};
use tablet_config::{Config, DeviceInfo, Display, Gesture, KeyAction, PenMode, PenState, Request, Response, Shortcut};

#[derive(Default)]
struct Shared {
    wake: Option<(UnixDatagram, UnixDatagram)>,
    config: RwLock<Config>,
    mode_writer: Option<std::sync::mpsc::Sender<(Option<String>, PenMode)>>,
    focused_app: Mutex<Option<String>>,
    touch: AtomicBool,
    /// Bumped on every reload so the device loop picks up new settings.
    generation: AtomicU64,
    double_click_ms: AtomicU64,
    device: Mutex<Option<DeviceInfo>>,
    pen: Mutex<PenState>,
    displays: Mutex<Vec<Display>>,
    /// [`Gesture::id`] of a held ExpressKey assigned to a pen gesture, or 0.
    pad_gesture: AtomicU8,
    pad_presses: AtomicU64,
    pad_effects: AtomicU8,
    mode_toggles: AtomicU64,
    mouse_toggles: AtomicU64,
    relative_mode: AtomicBool,
    mouse_mode: AtomicBool,
    /// Last pen position sent to the pointer (after mapping), so ExpressKey
    /// clicks land under the pen.
    pen_pos: Mutex<(i32, i32)>,
    /// When the virtual mouse last emitted (pen buttons, gestures or
    /// ExpressKeys); see [`POINTER_HIDE_DELAY`].
    pointer_used: Mutex<Option<Instant>>,
    /// Target picked with Display toggle; `None` means the configured one.
    /// Cleared whenever the settings are reloaded.
    display_override: Mutex<Option<Option<String>>>,
    /// Virtual keyboard for ExpressKey shortcuts, while a pad is attached.
    keyboard: Mutex<Option<VirtualDevice>>,
    /// The uinput devices while a pen is attached. Shutdown takes them from
    /// here so it can retire them cleanly while the event loop is blocked.
    outputs: Mutex<Option<Outputs>>,
    /// The attached tablet, to place on-screen shortcuts under the pen.
    tablet: Mutex<Option<mapping::Tablet>>,
    /// ExpressKeys held right now, for the UI.
    pad_keys: Mutex<Vec<bool>>,
    /// The user went back to the mouse while the pen hovered, so the virtual
    /// pen was taken out of proximity; see [`mouse_moved`].
    mouse_owns_cursor: AtomicBool,
    /// Pen position when that happened.
    hidden_at: Mutex<(i32, i32)>,
    /// The pen gave way to the mouse pointer after a click or scroll; see
    /// [`pen_gives_way`].
    following: AtomicBool,
    /// An ExpressKey clicked through the mouse; the pen loop gives way next.
    pad_clicked: AtomicBool,
    /// Feedback drawn by the GNOME Shell extension.
    shell: Mutex<Option<std::sync::mpsc::Sender<shell::Feedback>>>,
    /// An ExpressKey holds a mouse button (e.g. a middle-button drag), so
    /// the pen keeps driving the pointer until it is let go.
    pad_button_held: AtomicBool,
    /// When the pen last moved or touched, so a nudged mouse does not take
    /// the cursor from a pen in use.
    pen_active: Mutex<Option<Instant>>,
    /// `tablet-center --shortcut-host`, which shows on-screen shortcuts.
    shortcut_host: Mutex<Option<(Child, ChildStdin)>>,
    /// The X11/XWayland mode notification window can bypass the window manager.
    mode_host: Mutex<Option<(Child, ChildStdin)>>,
}

fn wake_pair() -> io::Result<(UnixDatagram, UnixDatagram)> {
    let pair = UnixDatagram::pair()?;
    pair.0.set_nonblocking(true)?;
    pair.1.set_nonblocking(true)?;
    Ok(pair)
}

impl Shared {
    fn wake_pen(&self) {
        if let Some((tx, _)) = &self.wake {
            // A full socket already has a wakeup pending.
            let _ = tx.send(&[1]);
        }
    }
}

struct Outputs {
    pen: VirtualDevice,
    pointer: VirtualDevice,
    /// Relative mode's mouse; see [`devices::virtual_relative_mouse`].
    relative: VirtualDevice,
}

impl Outputs {
    /// Removes the devices without leaving the compositor mid-gesture.
    /// Destroying a uinput tablet while its tool is in proximity (or a
    /// button is held) has crashed gnome-shell (SIGSEGV in mutter's event
    /// filters), so release everything first and give it time to settle.
    fn retire(mut self) {
        let up = |code: KeyCode| InputEvent::new(EventType::KEY.0, code.0, 0);
        let pressure = InputEvent::new(EventType::ABSOLUTE.0, evdev::AbsoluteAxisCode::ABS_PRESSURE.0, 0);
        let _ = self.pen.emit(&[up(KeyCode::BTN_TOUCH), pressure, up(KeyCode::BTN_STYLUS), up(KeyCode::BTN_STYLUS2)]);
        let _ = self.pen.emit(&[up(KeyCode::BTN_TOOL_PEN), up(KeyCode::BTN_TOOL_RUBBER)]);
        let buttons = [KeyCode::BTN_LEFT, KeyCode::BTN_RIGHT, KeyCode::BTN_MIDDLE, KeyCode::BTN_SIDE, KeyCode::BTN_EXTRA];
        let _ = self.pointer.emit(&buttons.map(up));
        let _ = self.relative.emit(&[up(KeyCode::BTN_LEFT), up(KeyCode::BTN_RIGHT), up(KeyCode::BTN_MIDDLE)]);
        thread::sleep(Duration::from_millis(300));
        let start = Instant::now();
        drop(self);
        eprintln!("tabletd: removed the virtual pen devices in {} ms", start.elapsed().as_millis());
        thread::sleep(Duration::from_millis(300));
    }
}

fn effective_config(shared: &Shared) -> Config {
    shared.config.read().unwrap().effective(shared.focused_app.lock().unwrap().as_deref())
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--wait-pen-away") {
        wait_pen_away();
        return;
    }
    let (mode_writer, changes) = std::sync::mpsc::channel::<(Option<String>, PenMode)>();
    thread::spawn(move || {
        for (app, mode) in changes {
            if let Err(error) = tablet_config::update_at(&tablet_config::config_path(), |mut config| {
                config.set_mode(app.as_deref(), mode);
                config
            }) {
                eprintln!("tabletd: cannot save pen mode: {error}");
            }
        }
    });
    let shared = Arc::new(Shared {
        mode_writer: Some(mode_writer),
        wake: Some(wake_pair().expect("pen wake socket")),
        config: RwLock::new(tablet_config::load()),
        double_click_ms: AtomicU64::new(devices::double_click_time().as_millis() as u64),
        ..Default::default()
    });
    let osd = Arc::downgrade(&shared);
    let shell = shell::spawn(move |from, to| {
        if let Some(shared) = osd.upgrade() {
            let x11 = std::env::var_os("DISPLAY").is_some_and(|display| !display.is_empty());
            let host = if x11 { &shared.mode_host } else { &shared.shortcut_host };
            send_to_shortcut_host(host, serde_json::json!({
                "name": "mode_osd", "from": from, "to": to,
            }), x11);
        }
    });
    *shared.shell.lock().unwrap() = Some(shell);
    let focus = Arc::clone(&shared);
    shell::watch_focus(move |id| {
        let mut current = focus.focused_app.lock().unwrap();
        if *current != id {
            *current = id;
            focus.generation.fetch_add(1, Ordering::AcqRel);
            focus.wake_pen();
        }
    });
    let ipc = Arc::clone(&shared);
    thread::spawn(move || {
        if let Err(e) = serve(&ipc) {
            eprintln!("tabletd: socket disabled: {e}");
        }
    });
    let signals = Arc::clone(&shared);
    thread::spawn(move || shutdown_on_signal(&signals));
    let pads = Arc::clone(&shared);
    thread::spawn(move || pad_loop(&pads));
    let touch = Arc::clone(&shared);
    thread::spawn(move || touch_loop(&touch));
    let shortcuts = Arc::clone(&shared);
    thread::spawn(move || {
        // Give the session a moment to come up when started with it.
        thread::sleep(Duration::from_secs(3));
        prepare_shortcuts(&shortcuts);
    });
    let mice = Arc::clone(&shared);
    thread::spawn(move || mice::watch(move || mouse_moved(&mice)));
    let monitors = Arc::clone(&shared);
    thread::spawn(move || {
        if let Err(e) = track_displays(&monitors) {
            eprintln!("tabletd: monitor layout unavailable, mapping to the whole desktop: {e}");
        }
    });

    wait_for_shell();
    let mut waiting_logged = false;
    let mut last_error = String::new();
    loop {
        let nodes = devices::input_nodes();
        let wait = match devices::find_pen() {
            Some(pen) => {
                waiting_logged = false;
                if let Err(e) = run(pen, &shared) {
                    let message = if e.raw_os_error() == Some(libc_ebusy()) {
                        "the pen is grabbed by another program".to_string()
                    } else {
                        e.to_string()
                    };
                    if message != last_error {
                        eprintln!("tabletd: device stopped: {message}; retrying every second");
                        last_error = message;
                    }
                } else {
                    last_error.clear();
                }
                *shared.device.lock().unwrap() = None;
                RETRY
            }
            None => {
                if !waiting_logged {
                    eprintln!("tabletd: waiting for a Wacom pen…");
                    waiting_logged = true;
                }
                RESCAN
            }
        };
        wait_for_hotplug(&nodes, wait);
    }
}

/// Used by the install scripts before they stop the running daemon: removing
/// its virtual pen while the real one hovers can crash GNOME Shell. Returns
/// once the pen has stayed away for a moment, or at once if no daemon runs.
fn wait_pen_away() {
    let Ok(stream) = UnixStream::connect(tablet_config::socket_path()) else { return };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
    let mut conn = BufReader::new(stream);
    let near = |conn: &mut BufReader<UnixStream>| -> Option<bool> {
        let mut line = serde_json::to_vec(&Request::Status).ok()?;
        line.push(b'\n');
        conn.get_mut().write_all(&line).ok()?;
        let mut reply = String::new();
        if conn.read_line(&mut reply).ok()? == 0 {
            return None;
        }
        let response: Response = serde_json::from_str(&reply).ok()?;
        Some(response.pen.is_some_and(|pen| pen.in_proximity))
    };
    let mut told = false;
    let mut away_since = Instant::now();
    loop {
        match near(&mut conn) {
            None => return,
            Some(true) => {
                if !told {
                    eprintln!("Move the pen away from the tablet…");
                    told = true;
                }
                away_since = Instant::now();
            }
            Some(false) if away_since.elapsed() >= Duration::from_millis(800) => return,
            Some(false) => {}
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// After a device fails or goes away, look again this soon.
const RETRY: Duration = Duration::from_secs(1);
/// With nothing found, look again only on hotplug or this rarely.
const RESCAN: Duration = Duration::from_secs(30);

/// Returns when /dev/input differs from `before` (taken before the last
/// search, so a change during it is not missed) or after `timeout`. Taking
/// the tablet quickly after it is plugged in keeps the window in which
/// gnome-shell drives it on its own short.
fn wait_for_hotplug(before: &devices::Nodes, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(100));
        if devices::input_nodes() != *before {
            return;
        }
    }
}

/// Kernel calls that wait for an RCU grace period (grabbing or closing an
/// evdev node, destroying a uinput device) normally take milliseconds.
/// Slower ones are logged so a stalled desktop can be traced to them.
const SLOW: Duration = Duration::from_millis(200);

fn timed<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = f();
    let took = start.elapsed();
    if took >= SLOW {
        eprintln!("tabletd: {what} took {} ms", took.as_millis());
    }
    result
}

/// How long GNOME Shell must have been running before we take the pen.
/// A tablet appearing or changing proximity while the shell starts up has
/// crashed it at login (mutter dereferences a NULL tablet on proximity
/// out), so until then the pen stays with GNOME, unmapped but working.
const SHELL_SETTLE: Duration = Duration::from_secs(10);

/// Returns once GNOME Shell has been up for [`SHELL_SETTLE`], at once if it
/// already has (a restart mid-session), or after a minute without a shell.
fn wait_for_shell() {
    let Ok(conn) = zbus::blocking::Connection::session() else { return };
    let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(&conn) else { return };
    let Ok(name) = zbus::names::BusName::try_from("org.gnome.Shell") else { return };
    let deadline = Instant::now() + Duration::from_secs(60);
    let pid = loop {
        if let Ok(pid) = dbus.get_connection_unix_process_id(name.clone()) {
            break pid;
        }
        if Instant::now() > deadline {
            return;
        }
        thread::sleep(Duration::from_millis(250));
    };
    if let Some(left) = process_age(pid).and_then(|age| SHELL_SETTLE.checked_sub(age)) {
        eprintln!("tabletd: GNOME Shell is starting; taking the pen in {}s", left.as_secs().max(1));
        thread::sleep(left);
    }
}

/// Time since the process started, from /proc.
fn process_age(pid: u32) -> Option<Duration> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // Field 22 (starttime), counted after the parenthesised command name.
    let start: f64 = stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()?;
    let uptime: f64 = fs::read_to_string("/proc/uptime").ok()?.split_whitespace().next()?.parse().ok()?;
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
    Some(Duration::from_secs_f64((uptime - start / hz).max(0.0)))
}

/// EBUSY: another process holds an exclusive grab on the device.
const fn libc_ebusy() -> i32 {
    16
}

fn run(mut pen: evdev::Device, shared: &Shared) -> io::Result<()> {
    let geometry = devices::geometry(&pen)?;
    let tablet = devices::tablet(&pen)?;
    let sysfs_path = devices::sysfs_path(&pen);
    let info = DeviceInfo {
        battery: devices::battery(sysfs_path.as_deref(), pen.input_id().product()),
        firmware: sysfs_path.as_deref().and_then(devices::firmware),
        sysfs_path,
        name: pen.name().unwrap_or("Tablet").to_string(),
        vendor: pen.input_id().vendor(),
        product: pen.input_id().product(),
        width_mm: tablet.width_mm,
        height_mm: tablet.height_mm,
    };
    take_over(&mut pen)?;
    {
        let mut keyboard = shared.keyboard.lock().unwrap();
        if keyboard.is_none() { *keyboard = Some(timed("creating the virtual keyboard", devices::virtual_keyboard)?); }
    }
    let start = Instant::now();
    *shared.outputs.lock().unwrap() =
        Some(Outputs {
            pen: devices::virtual_pen(&pen)?,
            pointer: devices::virtual_pointer(&pen)?,
            relative: devices::virtual_relative_mouse()?,
        });
    eprintln!("tabletd: created the virtual pen devices in {} ms", start.elapsed().as_millis());
    let result = pump(&mut pen, &info, geometry, tablet, shared);
    precision_feedback(shared, false);
    // Release pen shortcuts as well as Zoom if the input device disappeared.
    if let Some(keyboard) = shared.keyboard.lock().unwrap().as_mut() {
        let releases: Vec<_> = (1..=248).map(|code| InputEvent::new(EventType::KEY.0, code, 0)).collect();
        let _ = keyboard.emit(&releases);
    }
    if let Some(outputs) = shared.outputs.lock().unwrap().take() {
        outputs.retire();
    }
    result
}

/// Grabs the pen while it is out of proximity. Grabbing mid-hover would
/// leave gnome-shell with a proximity in that never gets its proximity out,
/// so if the pen is near the tablet (e.g. lying on it when plugged in) let
/// the desktop see it leave first.
fn take_over(pen: &mut evdev::Device) -> io::Result<()> {
    loop {
        if devices::in_proximity(pen)? {
            eprintln!("tabletd: pen is over the tablet; taking over once it moves away");
            while devices::in_proximity(pen)? {
                pen.fetch_events()?.for_each(drop);
            }
        }
        timed("grabbing the pen", || pen.grab())?;
        if !devices::in_proximity(pen)? {
            return Ok(());
        }
        // It came back between the check and the grab.
        timed("releasing the pen", || pen.ungrab())?;
    }
}

fn pump(
    pen: &mut evdev::Device,
    info: &DeviceInfo,
    geometry: pen::Geometry,
    tablet: mapping::Tablet,
    shared: &Shared,
) -> io::Result<()> {
    let info = info.clone();
    *shared.tablet.lock().unwrap() = Some(tablet);
    eprintln!("tabletd: using {} ({:04x}:{:04x})", info.name, info.vendor, info.product);
    shared.config.write().unwrap().grow_express_keys(tablet_config::express_key_count(info.product));
    let pen_display = tablet_config::pen_display(info.product);
    *shared.device.lock().unwrap() = Some(info);

    let mut generation = shared.generation.load(Ordering::Acquire);
    let mut processor = pen::PenProcessor::new(effective_config(shared), geometry);
    processor.set_double_click_time(Duration::from_millis(shared.double_click_ms.load(Ordering::Acquire)));
    // The pen's mapping, then the puck's (the same unless it has its own screen).
    let new_mapping = || {
        let config = shared.config.read().unwrap();
        let mut settings = config.mapping.clone();
        let displays = shared.displays.lock().unwrap();
        if let Some(display) = shared.display_override.lock().unwrap().clone() {
            settings.display = display;
        } else if pen_display && settings.display.is_none() {
            // A pen display draws on its own screen unless told otherwise.
            settings.display = tablet_config::own_screen(&displays).map(|d| d.id.clone());
        }
        let pen = mapping::Mapping::new(&settings, &displays, tablet);
        let puck = config.puck.mapping(&config.mapping).map_or(pen, |s| mapping::Mapping::new(&s, &displays, tablet));
        (pen, puck)
    };
    let mut map = new_mapping();
    processor.set_mapping(map.0);
    // ExpressKeys can switch mode before the next physical pen report.
    let mut refresh = |processor: &mut pen::PenProcessor, map: &mut (mapping::Mapping, mapping::Mapping)| {
        let current = shared.generation.load(Ordering::Acquire);
        if current != generation {
            generation = current;
            processor.set_config(effective_config(shared));
            processor.set_double_click_time(Duration::from_millis(shared.double_click_ms.load(Ordering::Acquire)));
            *map = new_mapping();
            processor.set_mapping(map.0);
        }
    };
    let mut frame = Vec::new();
    let pad_gesture = || Gesture::from_id(shared.pad_gesture.load(Ordering::Acquire));
    let mut last_tick = Instant::now();
    let mut nudge = 1;
    let mut ring = false;
    let mut last_gesture = None;
    let mut pad_presses = shared.pad_presses.load(Ordering::Acquire);
    let mut mode_toggles = shared.mode_toggles.load(Ordering::Acquire);
    let mut mouse_toggles = shared.mouse_toggles.load(Ordering::Acquire);
    loop {
        refresh(&mut processor, &mut map);
        let effects = shared.pad_effects.load(Ordering::Acquire);
        let effects_changed = processor.set_pad_effects(effects);
        let previous_mode = processor.mode();
        let toggles = shared.mode_toggles.load(Ordering::Acquire);
        #[allow(clippy::manual_is_multiple_of)] // Keep compatibility with older Rust toolchains.
        let mode_changed = (toggles - mode_toggles) % 2 != 0;
        if mode_changed { processor.toggle_mode(); }
        mode_toggles = toggles;
        let toggles = shared.mouse_toggles.load(Ordering::Acquire);
        #[allow(clippy::manual_is_multiple_of)] // Keep compatibility with older Rust toolchains.
        let mouse_changed = (toggles - mouse_toggles) % 2 != 0;
        if mouse_changed { processor.toggle_mouse(); }
        mouse_toggles = toggles;
        show_mode_change(shared, previous_mode, &mut processor);
        shared.relative_mode.store(processor.relative_mode(), Ordering::Release);
        shared.mouse_mode.store(processor.mouse_mode(), Ordering::Release);
        // A held right-or-middle button shows a ring until it is decided.
        if processor.hold_pending() != ring {
            ring = !ring;
            hold_ring(shared, ring, processor.hold_time());
        }
        // Joystick gestures keep emitting while the pen rests, so wake up
        // regularly while one is active.
        let gesture = pad_gesture();
        let changed = effects_changed || mode_changed || mouse_changed || gesture != last_gesture;
        last_gesture = gesture;
        let ticking = processor.wants_ticks();
        let hide_in = shared.pointer_used.lock().unwrap().map(|t| POINTER_HIDE_DELAY.saturating_sub(t.elapsed()));
        let timeout = match (ticking.then_some(TICK), hide_in) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let cap = wait_cap(ticking);
        let delay = if changed { Duration::ZERO } else { timeout.unwrap_or(cap).min(cap) };
        let readable = poll_input(pen.as_raw_fd(), shared.wake.as_ref().map(|pair| &pair.1), delay)?;
        if hide_in.is_some() {
            // Mouse mode has no tablet cursor to give way to.
            let pen_cursor = !processor.mouse_mode() && !shared.mouse_owns_cursor.load(Ordering::Acquire);
            hide_pointer(shared, processor.state().in_proximity && pen_cursor, &mut nudge)?;
        }
        let presses = shared.pad_presses.load(Ordering::Acquire);
        if pad_presses != presses {
            processor.cancel_inertia();
            pad_presses = presses;
        }
        refresh(&mut processor, &mut map);
        if changed || (ticking && last_tick.elapsed() >= TICK) {
            let dt = last_tick.elapsed().as_secs_f64().min(0.1);
            let mut out = processor.process_frame(&[], pad_gesture());
            let tick = processor.tick(dt, pad_gesture());
            out.mouse.extend(tick.mouse);
            out.keyboard.extend(tick.keyboard);
            remap(&map.0, &mut out.pen);
            remember_position(shared, &out.pen);
            let mouse_map = if out.puck { &map.1 } else { &map.0 };
            out.mouse.iter_mut().for_each(|batch| remap(mouse_map, batch));
            // A held button may just have become a middle-button drag.
            let state = processor.state();
            let hovering = state.in_proximity && !processor.mouse_mode();
            pen_gives_way(shared, &mut out, hovering, state.tip_down && !state.panning);
            emit_pen(shared, &out)?;
            processor.recycle(&mut out);
            *shared.pen.lock().unwrap() = state;
            last_tick = Instant::now();
        } else if !ticking {
            last_tick = Instant::now();
        }
        if !readable {
            continue;
        }
        for ev in pen.fetch_events()? {
            let report = ev.event_type() == EventType::SYNCHRONIZATION
                && ev.code() == SynchronizationCode::SYN_REPORT.0;
            if !report {
                frame.push(ev);
                continue;
            }
            refresh(&mut processor, &mut map);
            let previous_mode = processor.mode();
            let mut out = processor.process_frame(&frame, pad_gesture());
            show_mode_change(shared, previous_mode, &mut processor);
            shared.relative_mode.store(processor.relative_mode(), Ordering::Release);
            shared.mouse_mode.store(processor.mouse_mode(), Ordering::Release);
            remap(&map.0, &mut out.pen);
            let was_near = shared.pen.lock().unwrap().in_proximity;
            remember_position(shared, &out.pen);
            if !out.pen.is_empty() {
                *shared.pen_active.lock().unwrap() = Some(Instant::now());
            }
            // While the mouse has the cursor, leaving must not pull it back.
            let mouse_has_it = shared.mouse_owns_cursor.load(Ordering::Acquire);
            pen_takes_cursor_back(shared, &mut out.pen, geometry);
            if was_near && !mouse_has_it && !processor.state().in_proximity && !processor.mouse_mode() {
                mouse_to_pen(shared);
            }
            if out.toggle_display {
                toggle_display(shared);
            }
            if let Some(shortcut) = out.shortcut {
                show_shortcut(shared, shortcut, false);
            }
            let mouse_map = if out.puck { &map.1 } else { &map.0 };
            out.mouse.iter_mut().for_each(|batch| remap(mouse_map, batch));
            let state = processor.state();
            let hovering = state.in_proximity && !processor.mouse_mode();
            pen_gives_way(shared, &mut out, hovering, state.tip_down && !state.panning);
            frame.clear();
            if !emit_pen(shared, &out)? {
                return Ok(()); // shutting down
            }
            processor.recycle(&mut out);
            *shared.pen.lock().unwrap() = state;
        }
    }
}

fn wait_cap(ticking: bool) -> Duration {
    if ticking { TICK } else { IDLE_TICK }
}

const TICK: Duration = Duration::from_millis(8);

/// Safety timeout for device changes without a signal.
const IDLE_TICK: Duration = Duration::from_millis(100);

/// Mutter hides the mouse pointer on tablet events, but only once 300 ms
/// have passed since the last pointer event (HIDDEN_POINTER_TIMEOUT in
/// meta-backend.c). Clicks and scrolling go through the virtual mouse, so
/// after it emits we nudge the pen this long after, in case it is resting.
const POINTER_HIDE_DELAY: Duration = Duration::from_millis(350);

/// Moves the pen by one tablet unit (well under a pixel) once the virtual
/// mouse has been idle for [`POINTER_HIDE_DELAY`], so mutter hides the
/// mouse pointer and only the pen's cursor stays on screen.
fn hide_pointer(shared: &Shared, in_proximity: bool, nudge: &mut i32) -> io::Result<()> {
    if !shared.pointer_used.lock().unwrap().is_some_and(|t| t.elapsed() >= POINTER_HIDE_DELAY) {
        return Ok(());
    }
    // Near an edge the pointer keeps the cursor until the pen moves well
    // away; otherwise any tremor after a rest hands it back and forth.
    let near_edge = shared.following.load(Ordering::Acquire) && pen_at_screen_edge(shared, EDGE_RELEASE_MARGIN);
    let mut used = shared.pointer_used.lock().unwrap();
    if !used.is_some_and(|t| t.elapsed() >= POINTER_HIDE_DELAY) {
        return Ok(());
    }
    if near_edge {
        *used = Some(Instant::now());
        return Ok(());
    }
    // Never while the tip, a side button or an ExpressKey holds a click on
    // the pointer: wait for the release.
    let holding = {
        let pen = shared.pen.lock().unwrap();
        pen.tip_down || pen.mouse_held || shared.pad_button_held.load(Ordering::Acquire)
    };
    if shared.following.load(Ordering::Acquire) && holding {
        *used = Some(Instant::now());
        return Ok(());
    }
    *used = None;
    drop(used);
    if shared.following.swap(false, Ordering::AcqRel) {
        // The pen rested long enough: bring its cursor back where the
        // mouse pointer is, and mutter hides the pointer.
        let (x, y) = *shared.pen_pos.lock().unwrap();
        let abs = |code: evdev::AbsoluteAxisCode, v| InputEvent::new(EventType::ABSOLUTE.0, code.0, v);
        if let Some(outputs) = shared.outputs.lock().unwrap().as_mut() {
            outputs.pen.emit(&[
                InputEvent::new(EventType::KEY.0, KeyCode::BTN_TOOL_PEN.0, 1),
                abs(evdev::AbsoluteAxisCode::ABS_X, x),
                abs(evdev::AbsoluteAxisCode::ABS_Y, y),
            ])?;
        }
        return Ok(());
    }
    if !in_proximity {
        return Ok(());
    }
    let x = {
        let mut pos = shared.pen_pos.lock().unwrap();
        pos.0 += *nudge;
        pos.0
    };
    *nudge = -*nudge;
    let mut outputs = shared.outputs.lock().unwrap();
    if let Some(outputs) = outputs.as_mut() {
        outputs.pen.emit(&[InputEvent::new(EventType::ABSOLUTE.0, evdev::AbsoluteAxisCode::ABS_X.0, x)])?;
    }
    Ok(())
}

/// Waits until the pen has events (true) or `timeout` passes (false).
fn wait_readable(pen: &evdev::Device, timeout: Option<Duration>) -> io::Result<bool> {
    poll_input(pen.as_raw_fd(), None, timeout.unwrap_or(IDLE_TICK))
}

fn poll_input(input: i32, wake: Option<&UnixDatagram>, timeout: Duration) -> io::Result<bool> {
    let fd = |fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
    let mut fds = [fd(input), fd(wake.map_or(-1, AsRawFd::as_raw_fd))];
    let ms = timeout.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
    loop {
        // SAFETY: both poll descriptors are initialized for this call.
        match unsafe { libc::poll(fds.as_mut_ptr(), 2, ms) } {
            -1 if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => continue,
            -1 => return Err(io::Error::last_os_error()),
            _ => {
                if fds[1].revents != 0 {
                    if let Some(rx) = wake {
                        while rx.recv(&mut [0]).is_ok() {}
                    }
                    // Re-read the pad before consuming any simultaneous pen input.
                    return Ok(false);
                }
                return Ok(fds[0].revents != 0);
            }
        }
    }
}

/// Route pointer buttons and wheel separately from relative motion.
fn route_mouse(batch: &[InputEvent], mut emit: impl FnMut(bool, &[InputEvent]) -> io::Result<()>) -> io::Result<()> {
    let motion = |e: &InputEvent| e.event_type() == EventType::RELATIVE
        && matches!(evdev::RelativeAxisCode(e.code()), evdev::RelativeAxisCode::REL_X | evdev::RelativeAxisCode::REL_Y);
    if batch.is_empty() { return Ok(()); }
    if !batch.iter().any(motion) { return emit(false, batch); }
    if batch.iter().all(motion) { return emit(true, batch); }
    let (moves, rest): (Vec<_>, Vec<_>) = batch.iter().copied().partition(motion);
    emit(true, &moves)?;
    emit(false, &rest)?;
    Ok(())
}

/// Sends a pen [`pen::Output`]; false once shutdown took the devices.
fn emit_pen(shared: &Shared, out: &pen::Output) -> io::Result<bool> {
    action_effects(out.run.as_deref(), out.on_screen_keyboard);
    if let Some(active) = out.precision {
        precision_feedback(shared, active);
    }
    if !out.keyboard.is_empty() {
        if let Some(keyboard) = shared.keyboard.lock().unwrap().as_mut() {
            for batch in &out.keyboard {
                keyboard.emit(batch)?;
            }
        }
    }
    let mut outputs = shared.outputs.lock().unwrap();
    let Some(outputs) = outputs.as_mut() else {
        return Ok(false);
    };
    if !out.pen.is_empty() {
        outputs.pen.emit(&out.pen)?;
    }
    // Relative motion goes to the relative mouse; buttons and wheels always
    // to the pointer, so a press sent with motion and its release sent
    // without reach the same device (otherwise the button stays down).
    for batch in &out.mouse {
        route_mouse(batch, |relative, events| {
            if relative { outputs.relative.emit(events) } else { outputs.pointer.emit(events) }
        })?;
    }
    if !out.mouse.is_empty() {
        *shared.pointer_used.lock().unwrap() = Some(Instant::now());
    }
    if !out.keyboard_after.is_empty() {
        if let Some(keyboard) = shared.keyboard.lock().unwrap().as_mut() {
            for batch in &out.keyboard_after { keyboard.emit(batch)?; }
        }
    }
    Ok(true)
}

/// Launching and desktop settings never wait on the input thread.
fn action_effects(command: Option<&str>, keyboard: bool) {
    if command.is_none() && !keyboard { return; }
    let command = command.map(str::to_owned);
    thread::spawn(move || {
        if keyboard {
            let enabled = Command::new("gsettings").args(["get", "org.gnome.desktop.a11y.applications", "screen-keyboard-enabled"])
                .output().ok().is_some_and(|o| o.stdout.starts_with(b"true"));
            let _ = Command::new("gsettings").args(["set", "org.gnome.desktop.a11y.applications", "screen-keyboard-enabled", if enabled { "false" } else { "true" }])
                .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
        if let Some(command) = command.filter(|s| !s.trim().is_empty()) {
            let mut child = Command::new("setsid");
            child.arg("--fork");
            if let Some(id) = command.strip_prefix("desktop:") { child.args(["gtk-launch", id]); }
            else if std::path::Path::new(&command).exists() || command.split_once(':').is_some_and(|(scheme, _)| !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))) {
                child.arg("xdg-open").arg(&command);
            } else { child.args(["sh", "-c", &command]); }
            let _ = child.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    });
}

fn precision_feedback(shared: &Shared, active: bool) {
    let config = shared.config.read().unwrap();
    let feedback = if active && config.precision.overlay {
        let pos = *shared.pen_pos.lock().unwrap();
        let Some(tablet) = *shared.tablet.lock().unwrap() else { return };
        let displays = shared.displays.lock().unwrap();
        let Some((x, y)) = mapping::desktop_point(&displays, tablet, pos) else { return };
        let Some(display) = displays.iter().find(|d| x >= d.x && x < d.x + d.width && y >= d.y && y < d.y + d.height) else { return };
        let scale = f64::from(config.precision.scale.max(2));
        let (w, h) = (display.width / scale, display.height / scale);
        shell::Feedback::Precision { x: (x - w / 2.0).round() as i32, y: (y - h / 2.0).round() as i32, w: w.round() as i32, h: h.round() as i32 }
    } else { shell::Feedback::HidePrecision };
    if let Some(tx) = shared.shell.lock().unwrap().as_ref() { let _ = tx.send(feedback); }
}

/// Moves the pen to the next target: all displays, then each monitor.
fn toggle_display(shared: &Shared) {
    let targets: Vec<Option<String>> =
        std::iter::once(None).chain(shared.displays.lock().unwrap().iter().map(|d| Some(d.id.clone()))).collect();
    let mut current = shared.display_override.lock().unwrap();
    let active = current.clone().unwrap_or_else(|| shared.config.read().unwrap().mapping.display.clone());
    let next = targets.iter().position(|t| *t == active).map_or(0, |i| (i + 1) % targets.len());
    *current = Some(targets[next].clone());
    drop(current);
    shared.generation.fetch_add(1, Ordering::AcqRel);
    let (summary, body) = match &targets[next] {
        None => ("All displays".to_string(), String::new()),
        Some(id) => shared
            .displays
            .lock()
            .unwrap()
            .iter()
            .find(|d| &d.id == id)
            .map_or_else(|| ("Display".to_string(), String::new()), |d| (d.name.clone(), d.connector.clone())),
    };
    if let Some(tx) = shared.shell.lock().unwrap().as_ref() {
        let _ = tx.send(shell::Feedback::Notify { summary, body });
    }
}

/// Opens an on-screen shortcut under the pen. The host window closes it
/// instead if it is already showing that menu, as on macOS. The menu runs
/// the chosen action through [`Request::Run`]. `centered` (ExpressKeys, and
/// menus opened from another menu) shows it in the middle of the monitor,
/// since the pen may be anywhere or away.
/// Shows the GNOME Shell extension's ring at the pen, or hides it.
fn hold_ring(shared: &Shared, show: bool, wait: Duration) {
    let feedback = if show {
        // The extension draws it at the real cursor; this point is a hint.
        let (x, y) = cursor_point(shared).unwrap_or_default();
        let ms = wait.as_millis() as u32;
        shell::Feedback::HoldRing { x, y, ms }
    } else {
        shell::Feedback::Hide
    };
    if let Some(tx) = shared.shell.lock().unwrap().as_ref() {
        let _ = tx.send(feedback);
    }
}

fn show_mode_change(shared: &Shared, from: PenMode, processor: &mut pen::PenProcessor) {
    let to = processor.mode();
    if from == to {
        return;
    }
    if to == PenMode::Mouse || (from == PenMode::Mouse && to == PenMode::Pen) {
        processor.remember_mode();
        let app = shared.focused_app.lock().ok().and_then(|id| id.clone());
        if let Ok(mut config) = shared.config.write() {
            config.set_mode(app.as_deref(), to);
        }
        if let Some(writer) = &shared.mode_writer {
            let _ = writer.send((app, to));
        }
    }
    if let Ok(shell) = shared.shell.lock() {
        if let Some(tx) = shell.as_ref() {
            let _ = tx.send(shell::Feedback::ModeChanged { from, to });
        }
    }
}

/// Asks the GNOME Shell extension to draw the menu; false if it did not.
fn shell_shortcut(shared: &Shared, shortcut: Shortcut, centered: bool) -> bool {
    let at = cursor_point(shared);
    let (tx, rx) = std::sync::mpsc::channel();
    let feedback = shell::Feedback::Menu { name: shortcut.name(), at, centered, shown: tx };
    let sent = shared.shell.lock().unwrap().as_ref().is_some_and(|shell| shell.send(feedback).is_ok());
    sent && rx.recv_timeout(shell::REPLY_TIMEOUT).unwrap_or(false)
}

fn show_shortcut(shared: &Shared, shortcut: Shortcut, centered: bool) {
    // The shell draws it where asked: no pointer to move, no window.
    if shared.config.read().unwrap().shortcuts.in_shell && shell_shortcut(shared, shortcut, centered) {
        return;
    }
    let pos = *shared.pen_pos.lock().unwrap();
    let pen = shared.pen.lock().unwrap().clone();
    let pen_mode = !shared.mouse_mode.load(Ordering::Acquire);
    // In mouse mode the cursor already is where the user looks: the window
    // opens on its monitor and finds it there.
    // Mutter maps the window on the mouse pointer's monitor, which may not
    // be the pen's. Moving the pointer shows it, so a hovering pen gives way
    // to it as for a context menu (see pen_gives_way): one cursor, which
    // the pen drives and clicks with until it rests.
    if let Some(outputs) = shared.outputs.lock().unwrap().as_mut().filter(|_| pen_mode) {
        let abs = |code: evdev::AbsoluteAxisCode, v| InputEvent::new(EventType::ABSOLUTE.0, code.0, v);
        let gives_way = pen_mode
            && pen.in_proximity
            && !pen.tip_down
            && !shared.mouse_owns_cursor.load(Ordering::Acquire)
            && !shared.following.load(Ordering::Acquire);
        if gives_way && outputs.pen.emit(&[InputEvent::new(EventType::KEY.0, KeyCode::BTN_TOOL_PEN.0, 0)]).is_ok() {
            shared.following.store(true, Ordering::Release);
        }
        let _ = outputs.pointer.emit(&[abs(evdev::AbsoluteAxisCode::ABS_X, pos.0), abs(evdev::AbsoluteAxisCode::ABS_Y, pos.1)]);
        *shared.pointer_used.lock().unwrap() = Some(Instant::now());
    }
    let request = serde_json::json!({
        "name": shortcut.name(),
        "at": cursor_point(shared),
        "centered": centered,
    });
    send_to_shortcut_host(&shared.shortcut_host, request, false);
}

fn send_to_shortcut_host(host: &Mutex<Option<(Child, ChildStdin)>>, request: serde_json::Value, mode_x11: bool) {
    let mut line = request.to_string();
    line.push('\n');
    let Ok(mut host) = host.lock() else { return };
    // A host that exited (or was never started) is started again.
    for _ in 0..2 {
        if host.is_none() {
            *host = spawn_shortcut_host(mode_x11);
        }
        let Some((_, stdin)) = host.as_mut() else { return };
        if stdin.write_all(line.as_bytes()).and_then(|()| stdin.flush()).is_ok() {
            return;
        }
        if let Some((mut child, _)) = host.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn spawn_shortcut_host(mode_x11: bool) -> Option<(Child, ChildStdin)> {
    let mut command = Command::new(tablet_center());
    command.arg("--shortcut-host").stdin(Stdio::piped());
    if mode_x11 {
        command.env("TABLET_CENTER_MODE_X11", "1");
    }
    match command.spawn() {
        Ok(mut child) => {
            let stdin = child.stdin.take()?;
            Some((child, stdin))
        }
        Err(e) => {
            eprintln!("tabletd: cannot start the on-screen shortcuts: {e}");
            None
        }
    }
}

/// Starts the shortcut host ahead of time when a button opens a shortcut,
/// so even the first one shows at once.
fn prepare_shortcuts(shared: &Shared) {
    let config = shared.config.read().unwrap();
    let used = [&config.pen.upper_button, &config.pen.lower_button, &config.pen.tip].iter().any(|a| a.shortcut().is_some())
        || config.express_keys.iter().any(|a| a.shortcut().is_some())
        || config.apps.iter().any(|app| {
            [&app.pen.upper_button, &app.pen.lower_button, &app.pen.tip].iter().any(|a| a.shortcut().is_some())
                || app.express_keys.iter().any(|a| a.shortcut().is_some())
        });
    // The shell extension draws them; the window only starts if it fails.
    let used = used && !config.shortcuts.in_shell;
    drop(config);
    let mut host = shared.shortcut_host.lock().unwrap();
    if used && host.is_none() {
        *host = spawn_shortcut_host(false);
    }
}

/// The installed app, unless `TABLET_CENTER` points at another build.
fn tablet_center() -> PathBuf {
    if let Some(path) = std::env::var_os("TABLET_CENTER") {
        return path.into();
    }
    let installed = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".local/bin/tablet-center");
    if installed.exists() { installed } else { "tablet-center".into() }
}

/// Runs an action picked from an on-screen shortcut.
fn run_action(shared: &Shared, action: &KeyAction) -> io::Result<()> {
    let out = pad::tap(action, *shared.pen_pos.lock().unwrap());
    emit_pad(shared, &out)?;
    if out.toggle_display {
        toggle_display(shared);
    }
    if let Some(shortcut) = out.shortcut {
        show_shortcut(shared, shortcut, true);
    }
    Ok(())
}

/// GNOME shows the mouse pointer and the pen cursor side by side when both
/// are in use. When the real mouse moves while the pen merely hovers, take
/// the virtual pen out of proximity so only the mouse pointer remains.
fn mouse_moved(shared: &Shared) {
    if shared.mouse_owns_cursor.load(Ordering::Acquire) {
        return;
    }
    // The pen already gave way to the pointer; the mouse just takes it.
    if shared.following.swap(false, Ordering::AcqRel) {
        *shared.hidden_at.lock().unwrap() = *shared.pen_pos.lock().unwrap();
        shared.mouse_owns_cursor.store(true, Ordering::Release);
        return;
    }
    if shared.pen_active.lock().unwrap().is_some_and(|t| t.elapsed() < PEN_IN_USE) {
        return;
    }
    let pen = shared.pen.lock().unwrap().clone();
    let pen_mode = !shared.mouse_mode.load(Ordering::Acquire);
    if !pen_mode || !pen.in_proximity || pen.tip_down || pen.panning {
        return;
    }
    let mut outputs = shared.outputs.lock().unwrap();
    let Some(outputs) = outputs.as_mut() else { return };
    let key = |code: KeyCode| InputEvent::new(EventType::KEY.0, code.0, 0);
    if outputs.pen.emit(&[key(KeyCode::BTN_TOUCH), key(KeyCode::BTN_TOOL_PEN)]).is_ok() {
        *shared.hidden_at.lock().unwrap() = *shared.pen_pos.lock().unwrap();
        shared.mouse_owns_cursor.store(true, Ordering::Release);
    }
}

/// Mutter shows the mouse pointer for at least 300 ms after any event of the
/// virtual mouse (clicks, scrolling), and the pen's own cursor stays next to
/// it. So when the mouse is used while the pen hovers, the pen leaves
/// proximity and drives the mouse pointer instead: one cursor, which even
/// takes the shape apps ask for. Once the mouse has been idle for
/// [`POINTER_HIDE_DELAY`] (and the tip is up), [`hide_pointer`] brings the
/// pen back. Meanwhile the tip clicks through the pointer, so picking from a
/// context menu shows one cursor too.
fn pen_gives_way(shared: &Shared, out: &mut pen::Output, hovering: bool, touching: bool) {
    let following = shared.following.load(Ordering::Acquire);
    let pad_clicked = shared.pad_clicked.swap(false, Ordering::AcqRel);
    if !hovering || shared.mouse_owns_cursor.load(Ordering::Acquire) {
        if following {
            // Let go of a click the tip may still hold on the pointer.
            out.mouse.push(vec![InputEvent::new(EventType::KEY.0, KeyCode::BTN_LEFT.0, 0)]);
        }
        shared.following.store(false, Ordering::Release);
        return;
    }
    let key = |code: KeyCode, v| InputEvent::new(EventType::KEY.0, code.0, v);
    if !following {
        let at_edge = hovering && !touching && moves(&out.pen) && pen_at_screen_edge(shared, EDGE_MARGIN);
        if touching || (out.mouse.is_empty() && !pad_clicked && !at_edge) {
            return;
        }
        out.pen = vec![key(KeyCode::BTN_TOOL_PEN, 0)];
        if at_edge {
            // The pointer appears where the pen is and carries on from there.
            let (x, y) = *shared.pen_pos.lock().unwrap();
            let abs = |code: evdev::AbsoluteAxisCode, v| InputEvent::new(EventType::ABSOLUTE.0, code.0, v);
            out.mouse.push(vec![abs(evdev::AbsoluteAxisCode::ABS_X, x), abs(evdev::AbsoluteAxisCode::ABS_Y, y)]);
        }
        shared.following.store(true, Ordering::Release);
        return;
    }
    // Motion moves the pointer and the tip clicks with it, as in a context
    // menu that just opened; the rest (pressure, tilt) has no pointer use.
    let frame: Vec<InputEvent> = out
        .pen
        .drain(..)
        .filter_map(|e| match (e.event_type(), e.code()) {
            (EventType::ABSOLUTE, c) if c == evdev::AbsoluteAxisCode::ABS_X.0 || c == evdev::AbsoluteAxisCode::ABS_Y.0 => {
                Some(e)
            }
            (EventType::KEY, c) if c == KeyCode::BTN_TOUCH.0 => Some(key(KeyCode::BTN_LEFT, e.value())),
            _ => None,
        })
        .collect();
    if !frame.is_empty() {
        out.mouse.insert(0, frame);
    }
}

/// Distance (logical px) from a screen edge at which the pen hands over to
/// the pointer.
const EDGE_MARGIN: f64 = 24.0;

/// How far from the edge the pen must move to get its cursor back.
const EDGE_RELEASE_MARGIN: f64 = 48.0;

/// Dash to Dock's reveal, hot corners and other edge triggers only follow
/// the mouse pointer, never a tablet tool, so near a screen edge the pen
/// gives way to the pointer as for a click (see [`pen_gives_way`]).
/// Where a tablet position lands on the desktop. Takes the tablet and
/// displays locks one after the other, never both: holding them in opposite
/// orders on two threads deadlocks the daemon.
/// Where the cursor is, as far as tabletd knows: the pen's point in pen
/// mode. Mouse mode moves the cursor relatively, so only the shell knows.
fn cursor_point(shared: &Shared) -> Option<(i32, i32)> {
    if shared.mouse_mode.load(Ordering::Acquire) {
        return None;
    }
    let pos = *shared.pen_pos.lock().unwrap();
    pen_desktop_point(shared, pos).map(|(x, y)| (x.round() as i32, y.round() as i32))
}

fn pen_desktop_point(shared: &Shared, pos: (i32, i32)) -> Option<(f64, f64)> {
    let tablet = (*shared.tablet.lock().unwrap())?;
    mapping::desktop_point(&shared.displays.lock().unwrap(), tablet, pos)
}

fn pen_at_screen_edge(shared: &Shared, margin: f64) -> bool {
    let pos = *shared.pen_pos.lock().unwrap();
    let Some(tablet) = *shared.tablet.lock().unwrap() else { return false };
    let displays = shared.displays.lock().unwrap();
    mapping::desktop_point(&displays, tablet, pos).is_some_and(|p| mapping::near_screen_edge(&displays, p, margin))
}

fn moves(events: &[InputEvent]) -> bool {
    events.iter().any(|e| {
        e.event_type() == EventType::ABSOLUTE
            && (e.code() == evdev::AbsoluteAxisCode::ABS_X.0 || e.code() == evdev::AbsoluteAxisCode::ABS_Y.0)
    })
}

/// The pen counts as in use this long after it last moved.
const PEN_IN_USE: Duration = Duration::from_millis(200);

/// When the pen leaves, put the mouse pointer where the pen was, so picking
/// up the mouse carries on from there instead of jumping back. One event,
/// and the pen's cursor is gone by then, so nothing shows twice.
fn mouse_to_pen(shared: &Shared) {
    if shared.mouse_owns_cursor.load(Ordering::Acquire) {
        return;
    }
    let pos = *shared.pen_pos.lock().unwrap();
    if let Some(outputs) = shared.outputs.lock().unwrap().as_mut() {
        let abs = |code: evdev::AbsoluteAxisCode, v| InputEvent::new(EventType::ABSOLUTE.0, code.0, v);
        let _ = outputs.pointer.emit(&[abs(evdev::AbsoluteAxisCode::ABS_X, pos.0), abs(evdev::AbsoluteAxisCode::ABS_Y, pos.1)]);
    }
}

/// Pen travel (mm) that brings the pen cursor back after [`mouse_moved`];
/// less would let hover jitter steal it from the mouse.
const TAKE_BACK_MM: f64 = 3.0;

/// While the mouse owns the cursor, hold back the pen's events; bring the
/// pen back into proximity once it touches or clearly moves.
fn pen_takes_cursor_back(shared: &Shared, events: &mut Vec<InputEvent>, geometry: pen::Geometry) {
    if !shared.mouse_owns_cursor.load(Ordering::Acquire) {
        return;
    }
    let key_value = |code: KeyCode| {
        events.iter().rev().find(|e| e.event_type() == EventType::KEY && e.code() == code.0).map(|e| e.value())
    };
    if key_value(KeyCode::BTN_TOOL_PEN) == Some(0) {
        // The pen left on its own; the next approach starts afresh.
        events.clear();
        shared.mouse_owns_cursor.store(false, Ordering::Release);
        return;
    }
    let pos = *shared.pen_pos.lock().unwrap();
    let from = *shared.hidden_at.lock().unwrap();
    let travel = f64::from(pos.0 - from.0).hypot(f64::from(pos.1 - from.1));
    if key_value(KeyCode::BTN_TOUCH) != Some(1) && travel < TAKE_BACK_MM * geometry.x_units_per_mm {
        events.clear();
        return;
    }
    let abs = |code: evdev::AbsoluteAxisCode, v| InputEvent::new(EventType::ABSOLUTE.0, code.0, v);
    let back = [
        InputEvent::new(EventType::KEY.0, KeyCode::BTN_TOOL_PEN.0, 1),
        abs(evdev::AbsoluteAxisCode::ABS_X, pos.0),
        abs(evdev::AbsoluteAxisCode::ABS_Y, pos.1),
    ];
    events.splice(0..0, back);
    shared.mouse_owns_cursor.store(false, Ordering::Release);
}

fn remember_position(shared: &Shared, events: &[InputEvent]) {
    let mut pos = shared.pen_pos.lock().unwrap();
    for ev in events.iter().filter(|e| e.event_type() == EventType::ABSOLUTE) {
        match evdev::AbsoluteAxisCode(ev.code()) {
            evdev::AbsoluteAxisCode::ABS_X => pos.0 = ev.value(),
            evdev::AbsoluteAxisCode::ABS_Y => pos.1 = ev.value(),
            _ => {}
        }
    }
}

fn pad_loop(shared: &Shared) {
    let mut last_error = String::new();
    loop {
        let nodes = devices::input_nodes();
        let mut wait = RESCAN;
        if let Some((path, pad)) = devices::find_pad() {
            match run_pad(pad, &path, shared) {
                Err(e) if e.to_string() != last_error => {
                    eprintln!("tabletd: ExpressKeys stopped: {e}; retrying every second");
                    last_error = e.to_string();
                }
                _ => {}
            }
            wait = RETRY;
        }
        wait_for_hotplug(&nodes, wait);
    }
}

fn touch_loop(shared: &Shared) {
    let mut last_error = String::new();
    loop {
        // Most tablets have no touch interface; this then sleeps until the
        // next hotplug instead of searching every second.
        let nodes = devices::input_nodes();
        let mut wait = RESCAN;
        if let Some(touch) = devices::find_touch() {
            match run_touch(touch, shared) {
                Err(e) if e.to_string() != last_error => {
                    eprintln!("tabletd: touch stopped: {e}; retrying every second");
                    last_error = e.to_string();
                }
                _ => {}
            }
            shared.touch.store(false, Ordering::Release);
            wait = RETRY;
        }
        wait_for_hotplug(&nodes, wait);
    }
}

/// Finger input stays with libinput, which already does GNOME's gestures
/// and rejects the palm while the pen is near. Turning touch off grabs the
/// device and drops its events.
fn run_touch(mut touch: evdev::Device, shared: &Shared) -> io::Result<()> {
    eprintln!("tabletd: found touch {}", touch.name().unwrap_or("interface"));
    shared.touch.store(true, Ordering::Release);
    let direct = touch.properties().contains(evdev::PropType::DIRECT);
    let mut grabbed = false;
    let mut generation = None;
    loop {
        // Reloads and monitor changes both bump the generation.
        let current = shared.generation.load(Ordering::Acquire);
        if generation != Some(current) {
            generation = Some(current);
            let enabled = shared.config.read().unwrap().touch.enabled;
            if enabled == grabbed {
                if enabled {
                    timed("releasing touch", || touch.ungrab())?
                } else {
                    timed("grabbing touch", || touch.grab())?
                }
                grabbed = !enabled;
            }
            if direct { map_touchscreen(&touch, shared); }
        }
        if wait_readable(&touch, Some(Duration::from_millis(250)))? {
            touch.fetch_events()?.for_each(drop);
        }
    }
}

/// Points GNOME's mapping for this touchscreen (mutter's per-device
/// `output` key) at the pen display's own screen, so fingers land under
/// them on a multi-monitor desktop.
fn map_touchscreen(touch: &evdev::Device, shared: &Shared) {
    let Some(screen) = tablet_config::own_screen(&shared.displays.lock().unwrap()).map(|d| d.id.clone()) else { return };
    let quote = |s: &str| format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"));
    let value = format!("[{}]", screen.splitn(3, '|').map(quote).collect::<Vec<_>>().join(", "));
    let id = touch.input_id();
    let schema = format!("org.gnome.desktop.peripherals.touchscreen:/org/gnome/desktop/peripherals/touchscreens/{:04x}:{:04x}/",
        id.vendor(), id.product());
    let current = Command::new("gsettings").args(["get", &schema, "output"]).output();
    if current.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == value) { return; }
    if let Err(e) = Command::new("gsettings").args(["set", &schema, "output", &value]).status() {
        eprintln!("tabletd: could not map the touchscreen: {e}");
    }
}

/// Lights the LED of touch ring `mode`; warns once if sysfs refuses.
fn ring_led(path: &std::path::Path, mode: usize, warned: &mut bool) {
    if *warned { return; }
    if let Err(e) = fs::write(path, mode.to_string()) {
        eprintln!("tabletd: cannot set touch ring LED: {e}");
        *warned = true;
    }
}

fn run_pad(mut pad: evdev::Device, path: &std::path::Path, shared: &Shared) -> io::Result<()> {
    timed("grabbing the pad", || pad.grab())?;
    {
        let mut keyboard = shared.keyboard.lock().unwrap();
        if keyboard.is_none() { *keyboard = Some(timed("creating the virtual keyboard", devices::virtual_keyboard)?); }
    }
    eprintln!("tabletd: using {}", pad.name().unwrap_or("tablet pad"));
    let first = tablet_config::first_express_key(pad.input_id().product());
    let bamboo = tablet_config::bamboo_pad(pad.input_id().product());
    let mut generation = shared.generation.load(Ordering::Acquire);
    let config = effective_config(shared);
    let mut ring_actions = config.touch_ring;
    let mut processor = pad::PadProcessor::new(config.express_keys);
    let has_ring = tablet_config::has_touch_ring(pad.input_id().product());
    let mut mode = 0;
    let mut tracker = pad::RingTracker::default();
    let mut warned = false;
    let led = std::path::Path::new("/sys/class/input").join(path.file_name().unwrap_or_default())
        .join("device/device/wacom_led/status_led0_select");
    if has_ring { ring_led(&led, mode, &mut warned); }
    let mut frame = Vec::new();
    let result = (|| loop {
        for ev in pad.fetch_events()? {
            if ev.event_type() != EventType::SYNCHRONIZATION {
                frame.push(ev);
                continue;
            }
            let current = shared.generation.load(Ordering::Acquire);
            if current != generation {
                generation = current;
                let config = effective_config(shared);
                processor.set_actions(config.express_keys);
                ring_actions = config.touch_ring;
            }
            if has_ring {
                if pad::centre_pressed(&frame) {
                    mode = (mode + 1) % 4;
                    ring_led(&led, mode, &mut warned);
                }
                let steps = tracker.update(&frame);
                let action = ring_actions.get(mode).copied().unwrap_or_default();
                emit_pad(shared, &pad::ring_output(action, steps))?;
            }
            let pos = *shared.pen_pos.lock().unwrap();
            if bamboo { pad::renumber_bamboo(&mut frame) } else { pad::renumber(&mut frame, first) }
            remember_keys(shared, &frame);
            if frame.iter().any(|ev| ev.event_type() == EventType::KEY && ev.value() == 1) {
                shared.pad_presses.fetch_add(1, Ordering::AcqRel);
            }
            let out = processor.process_frame(&frame, pos);
            frame.clear();
            shared.pad_gesture.store(processor.gesture().map_or(0, Gesture::id), Ordering::Release);
            shared.pad_effects.store(processor.effects(), Ordering::Release);
            emit_pad(shared, &out)?;
            shared.wake_pen();
            if out.toggle_display {
                toggle_display(shared);
            }
            if let Some(shortcut) = out.shortcut {
                show_shortcut(shared, shortcut, true);
            }
        }
    })();
    shared.pad_gesture.store(0, Ordering::Release);
    shared.pad_effects.store(0, Ordering::Release);
    shared.pad_keys.lock().unwrap().clear();
    let _ = emit_pad(shared, &processor.release_all());
    shared.wake_pen();
    result
}

fn remember_keys(shared: &Shared, frame: &[InputEvent]) {
    let mut keys = shared.pad_keys.lock().unwrap();
    for ev in frame.iter().filter(|e| e.event_type() == EventType::KEY) {
        let Some(i) = ev.code().checked_sub(KeyCode::BTN_0.0).map(usize::from).filter(|&i| i < 10) else { continue };
        if keys.len() <= i {
            keys.resize(i + 1, false);
        }
        keys[i] = ev.value() != 0;
    }
}

fn emit_pad(shared: &Shared, out: &pad::PadOutput) -> io::Result<()> {
    action_effects(out.run.as_deref(), out.on_screen_keyboard);
    if out.toggle_mode { shared.mode_toggles.fetch_add(1, Ordering::AcqRel); }
    if out.toggle_mouse { shared.mouse_toggles.fetch_add(1, Ordering::AcqRel); }
    if let Some(keyboard) = shared.keyboard.lock().unwrap().as_mut() {
        for batch in &out.keyboard {
            keyboard.emit(batch)?;
        }
    }
    if let Some(outputs) = shared.outputs.lock().unwrap().as_mut() {
        for batch in &out.pointer {
            if shared.relative_mode.load(Ordering::Acquire) {
                let events: Vec<_> = batch.iter().copied().filter(|e| e.event_type() != EventType::ABSOLUTE).collect();
                outputs.pointer.emit(&events)?;
            } else { outputs.pointer.emit(batch)?; }
        }
        if !out.pointer.is_empty() {
            *shared.pointer_used.lock().unwrap() = Some(Instant::now());
            shared.pad_clicked.store(true, Ordering::Release);
            let buttons = [KeyCode::BTN_LEFT, KeyCode::BTN_RIGHT, KeyCode::BTN_MIDDLE, KeyCode::BTN_SIDE, KeyCode::BTN_EXTRA];
            let last = out.pointer.iter().flatten().rev().find(|e| {
                e.event_type() == EventType::KEY && buttons.iter().any(|b| b.0 == e.code())
            });
            if let Some(ev) = last {
                shared.pad_button_held.store(ev.value() != 0, Ordering::Release);
            }
        }
    }
    if !out.keyboard_after.is_empty() {
        if let Some(keyboard) = shared.keyboard.lock().unwrap().as_mut() {
            for batch in &out.keyboard_after { keyboard.emit(batch)?; }
        }
    }
    Ok(())
}

/// Moves absolute positions into the configured screen area.
fn remap(map: &mapping::Mapping, events: &mut [InputEvent]) {
    let position = |axis: evdev::AbsoluteAxisCode| {
        events.iter().find(|e| e.event_type() == EventType::ABSOLUTE && e.code() == axis.0).map(|e| e.value())
    };
    let (Some(x), Some(y)) = (position(evdev::AbsoluteAxisCode::ABS_X), position(evdev::AbsoluteAxisCode::ABS_Y)) else {
        return;
    };
    let (x, y) = map.map(x, y);
    for ev in events.iter_mut().filter(|e| e.event_type() == EventType::ABSOLUTE) {
        let value = match evdev::AbsoluteAxisCode(ev.code()) {
            evdev::AbsoluteAxisCode::ABS_X => x,
            evdev::AbsoluteAxisCode::ABS_Y => y,
            _ => continue,
        };
        *ev = InputEvent::new(EventType::ABSOLUTE.0, ev.code(), value);
    }
}

/// Keeps `shared.displays` in sync with GNOME and re-applies the mapping
/// whenever monitors are added, removed or rearranged.
fn track_displays(shared: &Shared) -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::session()?;
    let update = |displays: Vec<Display>| {
        *shared.displays.lock().unwrap() = displays;
        shared.generation.fetch_add(1, Ordering::AcqRel);
    };
    update(displays::current(&conn)?);
    displays::watch(&conn, update)
}

fn shutdown_on_signal(shared: &Shared) {
    let Ok(mut signals) = Signals::new([SIGINT, SIGTERM, SIGHUP]) else {
        eprintln!("tabletd: cannot install signal handlers");
        return;
    };
    if signals.forever().next().is_some() {
        eprintln!("tabletd: shutting down");
        if let Some(mut keyboard) = shared.keyboard.lock().unwrap().take() {
            // Let go of any shortcut whose ExpressKey is still held.
            let modifiers = [
                KeyCode::KEY_LEFTCTRL, KeyCode::KEY_RIGHTCTRL, KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_RIGHTSHIFT,
                KeyCode::KEY_LEFTALT, KeyCode::KEY_RIGHTALT, KeyCode::KEY_LEFTMETA, KeyCode::KEY_RIGHTMETA,
            ];
            let _ = keyboard.emit(&modifiers.map(|k| InputEvent::new(EventType::KEY.0, k.0, 0)));
        }
        if let Some(outputs) = shared.outputs.lock().unwrap().take() {
            outputs.retire();
        }
        let _ = fs::remove_file(tablet_config::socket_path());
        // Exiting closes the physical pen and releases its grab.
        std::process::exit(0);
    }
}

fn serve(shared: &Arc<Shared>) -> io::Result<()> {
    let path = tablet_config::socket_path();
    let _ = fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    for stream in listener.incoming().flatten() {
        let shared = Arc::clone(shared);
        thread::spawn(move || {
            let _ = client(stream, &shared);
        });
    }
    Ok(())
}

fn client(stream: UnixStream, shared: &Shared) -> io::Result<()> {
    let mut writer = stream.try_clone()?;
    for line in BufReader::new(stream).lines() {
        let response = match serde_json::from_str::<Request>(&line?) {
            Ok(Request::Reload) => {
                let mut config = tablet_config::load();
                if let Some(device) = shared.device.lock().unwrap().as_ref() {
                    config.grow_express_keys(tablet_config::express_key_count(device.product));
                }
                *shared.config.write().unwrap() = config;
                shared.double_click_ms.store(devices::double_click_time().as_millis() as u64, Ordering::Release);
                *shared.display_override.lock().unwrap() = None;
                shared.generation.fetch_add(1, Ordering::AcqRel);
                prepare_shortcuts(shared);
                Response { ok: true, ..Default::default() }
            }
            Ok(Request::RunningApps) => match shell::running_apps() {
                Ok(apps) => Response { ok: true, apps, ..Default::default() },
                Err(e) => Response { error: Some(e.to_string()), ..Default::default() },
            },
            Ok(Request::Status) => Response {
                focused_app: shared.focused_app.lock().unwrap().clone(),
                touch: shared.touch.load(Ordering::Acquire),
                ok: true,
                device: { let device = shared.device.lock().unwrap().clone(); device }.map(|mut device| {
                    device.battery = devices::battery(device.sysfs_path.as_deref(), device.product);
                    device
                }),
                pen: Some(shared.pen.lock().unwrap().clone()),
                displays: shared.displays.lock().unwrap().clone(),
                toggled_display: shared.display_override.lock().unwrap().clone(),
                express_keys: shared.pad_keys.lock().unwrap().clone(),
                ..Default::default()
            },
            Ok(Request::Run { action }) => match run_action(shared, &action) {
                Ok(()) => Response { ok: true, ..Default::default() },
                Err(e) => Response { error: Some(e.to_string()), ..Default::default() },
            },
            Err(e) => Response { error: Some(e.to_string()), ..Default::default() },
        };
        serde_json::to_writer(&mut writer, &response)?;
        writer.write_all(b"\n")?;
    }
    Ok(())
}

#[cfg(test)]
mod mode_tests {
    use super::*;

    #[test]
    fn wake_drains_signals_and_routes_mixed_batches() {
        let (tx, rx) = wake_pair().unwrap();
        tx.send(&[1]).unwrap();
        assert!(!poll_input(-1, Some(&rx), Duration::ZERO).unwrap());
        assert_eq!(rx.recv(&mut [0]).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        let rel = InputEvent::new(EventType::RELATIVE.0, evdev::RelativeAxisCode::REL_X.0, 5);
        let key = InputEvent::new(EventType::KEY.0, KeyCode::BTN_LEFT.0, 1);
        let mut sent = Vec::new();
        route_mouse(&[key, rel], |motion, events| { sent.push((motion, events.to_vec())); Ok(()) }).unwrap();
        assert_eq!(sent, vec![(true, vec![rel]), (false, vec![key])]);
    }

    #[test]
    fn shortcut_updates_profile_and_queues_both_directions() {
        let (tx, rx) = std::sync::mpsc::channel();
        let shared = Shared { mode_writer: Some(tx), focused_app: Mutex::new(Some("krita".into())), ..Default::default() };
        shared.config.write().unwrap().apps.push(tablet_config::AppProfile { id: "org.kde.krita.desktop".into(), ..Default::default() });
        let geometry = pen::Geometry { x_units_per_mm: 100., y_units_per_mm: 100., pressure_max: 4095 };
        let mut processor = pen::PenProcessor::new(effective_config(&shared), geometry);
        for expected in [PenMode::Mouse, PenMode::Pen] {
            let from = processor.mode();
            processor.toggle_mouse();
            show_mode_change(&shared, from, &mut processor);
            assert_eq!(rx.try_recv().unwrap(), (Some("krita".into()), expected));
            assert_eq!(effective_config(&shared).pen.mode, expected);
            assert_eq!(shared.config.read().unwrap().pen.mode, PenMode::Pen);
            processor.set_config(Config::default());
            assert_eq!(processor.mode(), PenMode::Pen);
            processor.set_config(effective_config(&shared));
        }
    }
}
