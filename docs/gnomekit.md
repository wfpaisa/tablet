# GnomeKit integration

[GnomeKit](https://github.com/wfpaisa/GnomeKit) is a GNOME Shell extension shared by several apps. Tablet Center uses it when its own extension (`gnome-extension/`, `tablet-center@tabletcenter.dev`) is not installed, so a GNOME user does not need a Tablet-only extension for the basics. Without either extension, Tablet works as before.

## Order of preference

| Feedback | 1. Tablet's extension | 2. GnomeKit (capability) | 3. Without both |
| --- | --- | --- | --- |
| Mode change (pen, mouse, relative) | Animated card | Notice with the new mode's icon and name (`shell.osd`) | Card drawn by the shortcut host |
| Hold ring | Ring at the pen | Ring at the pointer that fills over the hold time (`shell.osd`) | None |
| Precision area | Rectangle of the precision area | Not offered: GnomeKit has no area marker, and its crosshair is not the same thing | None |
| On-screen shortcuts (express, radial, app shortcuts, keypad) | Drawn by GNOME Shell (no window) | The shortcut host's window, placed by GnomeKit over the work area of the pen's monitor, above other windows, without taking focus and without animations (`windows.overlay`) | The shortcut host's window, maximized on the pointer's monitor |
| Focused app for per-app profiles | Yes | Not offered (privacy; see GnomeKit's `docs/clients/TABLET.md`) | Not available |

Tablet's extension stays first because it still does more (precision area, focused app, menus without a window). Pressure, buttons, rings, strips, gestures, mapping and profiles are device input and stay in `tabletd`.

## How it works

- `tabletd` keeps calling Tablet's extension. When a mode change or a hold ring is refused, it sends it to the shortcut host (`tablet-center --shortcut-host`) on stdin, as it already did for menus. Without GNOME, no host is started for a ring.
- The host connects to GnomeKit with the Rust SDK. For a menu at a known point it reserves the next window with `PrepareOverlay` (`monitor` of that point, `top-left`, `above`, `focus: false` and no open or close effect when the provider supports them), then opens its window with the work area's logical size. Coordinates are GnomeKit's global logical pixels, so fractional scaling and rotated monitors are handled by GNOME. When the menu window is already open, the reservation is cancelled.
- Because the menu window does not take focus, keys sent by the keypad reach the app under the pen, and Escape does not close the menu (a tap outside does).

## Permissions

The host asks once per GnomeKit start, after the user pressed a tablet button or key that opens a menu, changes mode or shows the ring, for `windows.overlay` and `shell.osd` when they are still undecided. That first request falls back while the dialog is open. A denial or a revocation of one group changes only the features of that group. If GNOME Shell or GnomeKit restarts, the host reads the permissions again on the next request.

GnomeKit remembers decisions for apps it can verify (Flatpak, or installed by the system package manager). An install in `~/.local` is "not verified", so its decisions last until GNOME Shell or the host restarts, unless the user marks it as trusted in GNOME Settings.

## Manual test

1. Disable Tablet's extension and enable GnomeKit. Restart `tabletd` from your own build (see "Temporarily stop Tablet Center for testing" in the README); do not touch the system service.
2. Press a button mapped to a menu: GnomeKit's consent dialog appears once (the menu shows as before meanwhile). Allow it.
3. Open the menu again on each monitor, including a scaled or rotated one: it opens under the pen, without animation, and the app behind keeps its focus (its title bar stays active).
4. Change the pen mode: a notice shows the new mode.
5. Hold a button with a hold action: a ring fills at the pointer and disappears on release.
6. Revoke only the `screen` group: the mode change falls back to the host's card, the ring is not shown, menus are still placed.
7. Restart GNOME Shell (log out and in): the next request reconnects.
8. Enable Tablet's extension again: it takes over every feedback as before.
