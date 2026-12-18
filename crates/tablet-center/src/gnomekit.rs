//! GnomeKit, the GNOME Shell extension shared by several apps, for the
//! shortcut host: it places the menu window on the pen's monitor above other
//! windows, without taking focus and without animations, and shows the mode
//! notice and the hold ring. Everything is optional: when GnomeKit is missing,
//! not allowed, or a call fails, the host does what it did before.
//!
//! The host runs these calls on its stdin thread, one request at a time, so a
//! slow bus never blocks drawing. Permissions are asked only after the user
//! pressed a tablet button or key (a request on stdin), once per provider
//! start; a denial is final for that start.

use egui::{pos2, vec2, Pos2, Rect};
use futures_util::{FutureExt, StreamExt};
use gnomekit::{
    Capability, Client, Event, Events, Marker, MarkerKind, MarkerOptions, Notice, OverlayOptions,
    Placement, Status, StatusMap, WindowEffects,
};
use std::time::Duration;

/// What the host uses. `windows.pointer-anchor` is not needed: the menu window
/// covers the monitor's work area and Tablet places the menu inside it.
const WANTED: [Capability; 2] = [Capability::WindowsOverlay, Capability::ShellOsd];
/// How long a menu reservation waits for its window.
const MENU_TIMEOUT: Duration = Duration::from_millis(2000);
/// Calls that do not get a reply by then count as failed.
const CALL_TIMEOUT: Duration = Duration::from_millis(500);

/// A menu window reserved by GnomeKit: open it with this size, not maximized.
pub struct MenuPlacement {
    pub placement: Placement,
    /// The monitor's work area in global logical pixels.
    pub area: Rect,
}

#[derive(Default)]
pub struct Kit {
    client: Option<Client>,
    events: Option<Events>,
    status: StatusMap,
    features: Vec<String>,
    /// Asked once per provider start.
    asked: bool,
    ring: Option<Marker>,
}

impl Kit {
    pub fn new() -> Self {
        Self::default()
    }

    /// Connects if needed and applies what changed since the last request.
    fn sync(&mut self) {
        if self.client.is_none() {
            let Some(client) = block_on(Client::connect()) else {
                return;
            };
            self.events = block_on(client.events());
            self.client = Some(client);
            self.reload();
        }
        let mut reload = false;
        while let Some(Some(event)) = self.events.as_mut().and_then(|e| e.next().now_or_never()) {
            match event {
                Event::PermissionsChanged(changes) => apply(&mut self.status, changes),
                Event::ProviderChanged { available } => {
                    // Every handle of the old provider is gone.
                    self.ring = None;
                    self.asked = false;
                    self.status.clear();
                    reload = available;
                }
                _ => {}
            }
        }
        if reload || self.status.is_empty() {
            self.reload();
        }
    }

    fn reload(&mut self) {
        let Some(client) = &self.client else { return };
        let Some(info) = block_on(client.provider_info()) else {
            self.status.clear();
            return;
        };
        let offered: Vec<Capability> = WANTED.into_iter().filter(|c| info.offers(c)).collect();
        self.status = block_on(client.status(&offered)).unwrap_or_default();
        self.features = info.features;
    }

    fn allowed(&self, capability: &Capability) -> bool {
        self.status.get(capability) == Some(&Status::Allowed)
    }

    fn has(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }

    /// The user pressed something that opens a menu or changes mode: ask for
    /// the capabilities that are still undecided. The answer arrives as a
    /// permission change; this request falls back meanwhile.
    pub fn user_action(&mut self) {
        self.sync();
        let undecided = undecided(&self.status);
        let Some(client) = self
            .client
            .clone()
            .filter(|_| !self.asked && !undecided.is_empty())
        else {
            return;
        };
        self.asked = true;
        std::thread::spawn(move || {
            let answer =
                async_io::block_on(async { client.request(&undecided).await?.finished().await });
            if let Err(error) = answer {
                eprintln!("tablet-center: GnomeKit permission request failed: {error}");
            }
        });
    }

    /// Shows a notice in GNOME's on-screen style; false when it was not shown.
    pub fn notice(&mut self, icon: &str, label: &str) -> bool {
        self.sync();
        let Some(client) = self
            .client
            .as_ref()
            .filter(|_| self.allowed(&Capability::ShellOsd))
        else {
            return false;
        };
        let mut notice = Notice::new(icon);
        notice.label = Some(label.chars().take(64).collect());
        block_on(client.show_notice(&notice)).is_some()
    }

    /// A ring at the pointer that fills over `fill`; false when not shown.
    pub fn ring(&mut self, fill: Duration) -> bool {
        self.sync();
        self.hide_ring();
        let Some(client) = self
            .client
            .as_ref()
            .filter(|_| self.allowed(&Capability::ShellOsd))
        else {
            return false;
        };
        let options = MarkerOptions {
            kind: Some(MarkerKind::Ring),
            fill: Some(fill.clamp(Duration::from_millis(100), Duration::from_secs(10))),
            // Ends on its own if the release never arrives.
            timeout: Some(fill + Duration::from_secs(2)),
            ..Default::default()
        };
        self.ring = block_on(client.show_marker(&options));
        self.ring.is_some()
    }

    pub fn hide_ring(&mut self) {
        if let Some(ring) = self.ring.take() {
            let _ = block_on(ring.hide());
        }
    }

    /// Reserves the place of the next menu window on the monitor that holds
    /// `at` (global logical pixels): its whole work area, above other windows,
    /// without taking focus (the app under the pen keeps it, so keys from the
    /// menu reach it) and without open or close animations.
    pub fn reserve_menu(&mut self, at: Pos2) -> Option<MenuPlacement> {
        self.sync();
        let client = self
            .client
            .as_ref()
            .filter(|_| self.allowed(&Capability::WindowsOverlay))?;
        let monitors = block_on(client.list_monitors())?;
        let monitor = monitors.iter().find(|m| work_area(m).contains(at))?;
        let options = menu_options(&self.features, monitor.index);
        let placement = block_on(client.prepare_overlay(&options))?;
        Some(MenuPlacement {
            placement,
            area: work_area(monitor),
        })
    }

    /// Whether menus can be placed without focus (otherwise they take it).
    pub fn menus_skip_focus(&self) -> bool {
        self.has("overlay-no-focus")
    }
}

fn menu_options(features: &[String], monitor: u32) -> OverlayOptions {
    let has = |feature: &str| features.iter().any(|f| f == feature);
    OverlayOptions {
        anchor: Some("top-left".into()),
        monitor: Some(monitor),
        margin: 0,
        above: true,
        timeout: Some(MENU_TIMEOUT),
        effects: if has("window-effects") {
            WindowEffects::NONE
        } else {
            WindowEffects::default()
        },
        focus: has("overlay-no-focus").then_some(false),
        ..Default::default()
    }
}

fn work_area(m: &gnomekit::WorkArea) -> Rect {
    Rect::from_min_size(
        pos2(m.x as f32, m.y as f32),
        vec2(m.width as f32, m.height as f32),
    )
}

/// A partial revocation changes only the capabilities it names.
fn apply(status: &mut StatusMap, changes: StatusMap) {
    status.extend(changes);
}

fn undecided(status: &StatusMap) -> Vec<Capability> {
    status
        .iter()
        .filter(|(_, s)| **s == Status::Undecided)
        .map(|(c, _)| c.clone())
        .collect()
}

/// Runs one call with a timeout; `None` on error or timeout.
fn block_on<T, E>(call: impl std::future::Future<Output = Result<T, E>>) -> Option<T> {
    async_io::block_on(async {
        let call = std::pin::pin!(call);
        let timer = async_io::Timer::after(CALL_TIMEOUT);
        match futures_util::future::select(call, timer).await {
            futures_util::future::Either::Left((Ok(value), _)) => Some(value),
            _ => None,
        }
    })
}

/// Cancels a reservation that no window will take.
pub fn cancel(placement: Placement) {
    let canceller = placement.canceller();
    std::thread::spawn(move || {
        let _ = async_io::block_on(canceller.cancel());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_revocation_keeps_the_other_group() {
        let mut status: StatusMap = WANTED.into_iter().map(|c| (c, Status::Allowed)).collect();
        apply(
            &mut status,
            [(Capability::ShellOsd, Status::Denied)]
                .into_iter()
                .collect(),
        );
        assert_eq!(
            status.get(&Capability::WindowsOverlay),
            Some(&Status::Allowed)
        );
        assert_eq!(status.get(&Capability::ShellOsd), Some(&Status::Denied));
        assert!(undecided(&status).is_empty());
    }

    #[test]
    fn menu_options_follow_the_provider() {
        let old = menu_options(&[], 1);
        assert_eq!(old.monitor, Some(1));
        assert_eq!(old.anchor.as_deref(), Some("top-left"));
        assert!(old.above);
        assert_eq!(old.focus, None);
        assert_eq!(old.effects.open, None);
        let new = menu_options(&["overlay-no-focus".into(), "window-effects".into()], 0);
        assert_eq!(new.focus, Some(false));
        assert_eq!(new.effects.open, Some(false));
        assert_eq!(new.effects.close, Some(false));
    }

    #[test]
    fn work_areas_are_logical_rectangles() {
        let m = gnomekit::WorkArea {
            index: 1,
            x: 2560,
            y: 32,
            width: 1920,
            height: 1168,
            primary: false,
        };
        let area = work_area(&m);
        assert!(area.contains(pos2(3000., 500.)));
        assert!(!area.contains(pos2(100., 500.)));
    }
}
