# Tablet Center: Wacom settings for Linux

Configure your Wacom tablet on GNOME Wayland. Adjust the pen, buttons and
screens, scroll with pen gestures, and open shortcut menus while you work.
Changes apply immediately.

Tested with the Intuos S (CTL-4100). Other Wacom tablets may work.
Built in Rust with egui.

> Unofficial project, not affiliated with or endorsed by Wacom. Wacom,
> Intuos and ExpressKeys are trademarks of Wacom Co., Ltd.

![Pen settings](docs/screenshots/pen-settings.png)

## Install

Requires GNOME 48 or later on Wayland and an x86_64 PC.
Keep the pen away from the tablet, then run:

```sh
curl -fsSL https://github.com/wfpaisa/tablet/releases/latest/download/tablet-center-x86_64-linux.tar.gz | tar xz && ./tablet-center/install.sh
```

Enter your password if asked. When installation finishes, log out and back
in, then open **Tablet Center** from the app grid. If the tablet still does
not respond, restart the computer.

For a manual download, get `tablet-center-x86_64-linux.tar.gz` from the
[latest release](https://github.com/wfpaisa/tablet/releases/latest), extract
it, and run `./install.sh` inside the `tablet-center` folder.

To uninstall, run `./tablet-center/uninstall.sh`. Add `--purge` to remove
your settings too.

## Features

- **Pen settings:** adjust pressure, click sensitivity and double-click
  distance. Choose pen or mouse mode.
- **Button actions:** assign keyboard shortcuts, clicks, gestures or menus
  to pen buttons and ExpressKeys.
- **Scrolling and zoom:** hold a pen button and move the pen to scroll,
  pan or zoom. Adjust the speed and direction.
- **Shortcut menus:** open a radial menu, a grid of app shortcuts or a
  numeric keypad from a tablet button.
- **Screen mapping:** use one screen or all screens, limit the active area,
  and keep the pen movement proportional to the screen.
- **App profiles:** use different settings for each application.
- **Right click, hold for middle:** tap for a right click; hold or move the
  pen for a middle click.
- **Settings:** choose from 14 languages, start the app at login, and back
  up or restore your configuration. English is the default language.

The included GNOME Shell extension can show shortcut menus over your current
application without switching focus. Enable this in **Settings**. Without
it, menus open in a separate window.

## Screenshots

| | |
|---|---|
| ![ExpressKeys](docs/screenshots/expresskeys-settings.png) | ![Express menu](docs/screenshots/express-menu-settings.png) |
| Tablet button actions | On-screen shortcut menu |
| ![Pan/Scroll](docs/screenshots/pan-scroll-settings.png) | ![Mapping](docs/screenshots/mapping-settings.png) |
| Scroll with the pen | Choose the screens your tablet controls |

## Installation details

The installer adds the app, a background service (`tabletd`) and a GNOME
Shell extension to your home folder. The service starts with your session.
Your password is needed to set up tablet access: a udev rule for
`/dev/uinput` and membership in the `input` group.

GNOME is required because the service reads screen information from Mutter.
Other desktops are not supported.

### Temporarily stop Tablet Center for testing

To stop the daemon and check that its status is `inactive (dead)`, run

```sh
systemctl --user stop tabletd
systemctl --user status tabletd
```

The app runs separately. To close all running instances of the interface, run

```sh
pkill -x tablet-center
```

Stopping the service preserves your settings and leaves automatic startup
enabled for your next graphical session. To start it again in this session, run

```sh
systemctl --user start tabletd
```

### Build from source

Install stable [Rust](https://rustup.rs), clone this repository, then run:

```sh
./install.sh
```

This builds and installs the app, service and extension. No WebKitGTK is
required. Keep the pen away from the tablet during installation.

## How it works

`tabletd` reads the tablet input, applies your settings, and sends pen,
mouse and keyboard events to GNOME through virtual input devices.
Tablet Center is the settings app.

| Component | Purpose |
|---|---|
| `crates/tablet-center` | Settings window, built with egui and wgpu |
| `crates/tabletd` | Background service that handles tablet input |
| `crates/tablet-config` | Shared settings and communication format |

Settings are stored in `~/.config/tablet-center/config.json`. The app and
service communicate through `$XDG_RUNTIME_DIR/tabletd.sock`.

On GNOME, on-screen feedback comes from Tablet's own Shell extension, or
from [GnomeKit](https://github.com/wfpaisa/GnomeKit), an extension shared by
several apps, when Tablet's is not installed. See
[docs/gnomekit.md](docs/gnomekit.md).

## Development

Install [`just`](https://github.com/casey/just) to run the project tasks.
Run `just` to list them, or see [docs/development.md](docs/development.md)
for the full workflow.

```sh
just dev          # open the app with the installed service
just dev-sim      # try simulated data without changing your settings
just dev-sim 0314 # simulate a specific model (see the table below)
just check        # check formatting, code quality and tests
just screens      # generate screenshots (requires a GPU)
just compare      # compare screenshots with the visual references
just package      # create a portable release archive in dist/ (builds in Docker)
just release      # bump the version, build and publish a GitHub release
```

### Simulating a model

`just dev-sim <id>` opens the app as if that tablet were connected, using
its USB product ID in hex (for example `just dev-sim 0314`). Without an ID
it simulates an Intuos S (`0374`). The app shows tablet artwork and the
corresponding Intuos Pen, Wacom One Pen, Pro Pen 2 or Grip Pen. One by Wacom
models share the Wacom One tablet artwork and use the Intuos Pen illustration.
Intuos Pro 2013 uses its ExpressKeys panel on the key configuration page.
Intuos4 tablets have the same touch ring and ExpressKeys layout, so they
share the Intuos Pro 2013 artwork and Grip Pen. The Intuos4 / Intuos Pro
2013 mouse (puck) and its wheel work as a regular tablet mouse; its buttons
are not configurable yet.
The 2015 Intuos (Draw, Art, Photo and Comic) has its own tablet and pen
artwork; on the CTH models the finger touch can be turned off.

| Model | Product IDs |
|---|---|
| Intuos S CTL-4100 | `0374` |
| Intuos M CTL-6100 | `0375` |
| Intuos S CTL-4100WL | `0376`, `0377`, `03c6` |
| Intuos M CTL-6100WL | `0378`, `0379`, `03c8` |
| One by Wacom S CTL-472 | `037a` |
| One by Wacom S CTL-471 | `0300` |
| One by Wacom M CTL-672 | `037b` |
| One by Wacom M CTL-671 | `0301` |
| Wacom One S CTC4110WL | `0100`, `0101`, `0104` |
| Wacom One M CTC6110WL | `0102`, `0103`, `0105` |
| Wacom One 12 DTC121 | `03ce` |
| Wacom One 13 touch DTH134 | `03cb` |
| Intuos Pro S PTH-460 | `0392`, `0393`, `03dd` |
| Intuos Pro M PTH-660 | `0357`, `0360` |
| Intuos Pro L PTH-860 | `0358`, `0361` |
| Intuos Pro S PTH-451 (2013) | `0314` |
| Intuos Pro M PTH-651 (2013) | `0315` |
| Intuos Pro L PTH-851 (2013) | `0317` |
| Intuos4 S PTK-440 | `00b8` |
| Intuos4 M PTK-640 | `00b9` |
| Intuos4 WL PTK-540WL | `00bc`, `00bd` |
| Intuos4 L PTK-840 | `00ba` |
| Intuos4 XL PTK-1240 | `00bb` |
| Intuos S CTL-490 (2015) | `033b` |
| Intuos S CTH-490 (2015) | `033c` |
| Intuos M CTL-690 (2015) | `033d` |
| Intuos M CTH-690 (2015) | `033e` |

Review screenshots at 1100×720 and 1100×1600 against `docs/reference/`.
Check text, layout, colors and icons visually as well as the reported image
differences.

**When changing `tabletd`:** Mutter can crash and end the session if a
virtual tablet is removed or changes owner while the pen is near the tablet.
Preserve the daemon's safeguards: release inputs before removing devices,
wait until the pen is away before taking control, and never reuse the real
pen's serial number. Stop the daemon with SIGTERM, not SIGKILL.

## Credits

- Fonts: [Roboto](https://github.com/googlefonts/roboto-classic), SIL Open
  Font License.
- App icon: created for this project.
- UI icons: [Hugeicons](https://hugeicons.com) Stroke Rounded, see
  `assets/icons/app/README.md`.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
