# Round 18.4 — every application, without knowing its name

Round 18.4 is a focused usability change to the existing Rust launcher. Nothing
else in the desktop was redesigned: the bar, the quick settings, the settings
window, the taskbar's positioning, the icons, the wallpapers, the installer and
the boot menu are the r18.3 files.

## What was wrong

The launcher's empty state was the five shortcut tiles and nothing else. A
program that was installed but not pinned could only be started by typing part
of its name — the one thing someone who has never used it does not know. The
catalogue behind the search was already complete (it reads freedesktop desktop
entries, including Flatpak's exports), but it was only visible after a keystroke.

## What changed

### The launcher (`shell/refurb-shell/src/ui/launcher.rs`)

The card keeps everything it had: the search field at the top, the five
shortcuts (Brave, Files, Settings, Cockpit, Terminal), the dark palette, the
rounded corners, the footer hints and the count. Below the shortcuts there is
now an **All Applications** heading and a grid of every installed graphical
application:

- three whole rows of five tiles at 1280×800, scrolling a row per wheel notch;
- alphabetical by the name a person reads (`apps::alphabetical`, case-insensitive,
  desktop id breaking ties), computed once per catalogue change rather than per
  frame;
- each tile draws the application's **own** icon when the machine has one, and
  the Reawakening glyph otherwise;
- only the rows on screen are drawn, with a slim scrollbar when there are more.

The five shortcuts are unchanged and stay in their own row; a pinned application
appearing a second time in the grid is the point (it is a shortcut, not a
duplicate entry).

Scrolling is a new event path: the session's `wl_pointer.Axis` handler used to
ignore the wheel entirely ("scrolling is not used by the remaining windows").
It now steps the grid by one row when the launcher is open with an empty query,
clamped with the launcher's own layout so it cannot scroll past the last row.
The arrow keys move a highlight through the grid (and through the search
results), the selected tile is outlined, and Enter launches it — with the old
behaviour kept when nothing has been selected: Enter opens the best match.

### Application discovery (`shell/refurb-shell/src/apps.rs`)

No new indexer, no hardcoded list. The catalogue is the same desktop-entry scan
that already fed the search, now shared with the grid:

- `XDG_DATA_HOME`/`~/.local/share/applications`, every `XDG_DATA_DIRS` entry,
  Flatpak's per-user and system exports (`~/.local/share/flatpak/exports/share`
  and `/var/lib/flatpak/exports/share`);
- `NoDisplay=true` and `Hidden=true` entries are dropped, `Type` must be
  `Application`, and the first definition of an id wins, so an application is
  listed once;
- a desktop entry Brave installs for a web app is an ordinary entry in
  `~/.local/share/applications` with an `Icon=`, so it appears (and launches
  through Brave) with no Brave-specific code.

The existing inotify watcher already rescans on `CREATE`, `DELETE`, `MOVED_*`
and `CLOSE_WRITE` in those directories; a Flatpak installed from the store, a
package removed with APT, or a web app created by Brave therefore changes the
grid while the launcher is open — no restart, no logout, and no polling.

### Icons (`shell/refurb-shell/src/icons.rs`)

The shell still ships its own drawn icon set and falls back to it. What is new
is that an application's `Icon=` value is resolved when the machine actually has
a picture: an absolute path (how Brave and some hand-made entries write it), a
`.png` name, or a name in `hicolor` under the user's icons, Flatpak's exports,
`/usr/share/icons` or `/usr/share/pixmaps`. The PNG is decoded once, scaled to
the tile's size, cached (`IconCache`, at most 128 entries) and blitted 1:1.
Nothing is loaded for an application that is not drawn, there is no icon-theme
package and no cache daemon. SVG-only icons fall back to the drawn glyph.

A scaling mistake found while testing this in the guest is worth recording:
`tiny-skia`'s `draw_pixmap` applies the transform about the pixmap's own origin,
so blitting a scaled icon put real icons hundreds of pixels away from their
tiles (the Brave lion appeared in the middle of the welcome page). Icons are now
scaled at load time and blitted unscaled; `an_installed_icon_is_painted_inside_
its_own_tile` renders the launcher and checks the pixel at the tile's icon box.

### Pin to Taskbar (`shell/refurb-shell/src/prefs.rs`, `apps.rs`)

This is the taskbar's existing list, not a second pinning system. The bar draws
`State::taskbar`, which is `apps::taskbar_with(apps, pinned, unpinned)`:

- the pins the image ships (`X-Refurb-Taskbar` in Brave's and Files' entries),
- plus ids the user pinned from the launcher,
- minus ids the user unpinned, which also removes a shipped pin.

The choices are two plain lists of desktop-entry ids in
`~/.config/reawakening/taskbar-pins` and `taskbar-unpinned`, because a desktop
entry in `/usr/share` or a Flatpak export is not writable by the session. The
launcher's right-click menu now offers **Open**, **Pin to Taskbar** (or **Unpin
from Taskbar**, when the application is already on the bar) and **Add to
Desktop**; the pin writes the lists, rescans the catalogue and repaints, so the
icon is on the bar in the same frame. Pinned entries keep their own icon and
launch through their own desktop entry.

## Tests

`cargo test` in `shell/refurb-shell`: **83 passed**, including new tests for

- alphabetical order whatever order the catalogue arrived in,
- the grid being unique, visible-only and sorted from a real directory tree,
  with a user override winning over a system entry,
- pin/unpin moving one id between the two lists and the taskbar list following,
- the right-click menu offering the pin for an application already on the bar,
- a typed query filtering the catalogue instead of drawing the grid,
- scrolling never passing the last row,
- an installed icon being painted inside its own tile.

`scripts/check-config.sh` is unchanged and still passes (no shipped
configuration changed this round).

## Verified in the guest

The shipped image (`reawakening-os-0.3.0-r18.4-amd64.iso`, SHA256
`85079586d503401445e2d83bff0e8e351bd76b95cf76755a0c0d6f2b55ea5032`,
1,349,664,768 bytes) was booted from the optical drive with QEMU/BIOS at
**2048 MB of RAM** and 1280×800, driven over the serial console (a synthetic
QEMU pointer and keyboard are unreliable under TCG, so the `refurb` live
account ran the checks that do not need a pointer).

| Check | Result |
| --- | --- |
| Desktop boots, installer offers itself, bar is the r18.3 bar | yes — [screenshot](screenshots/r18-4-launcher.png) |
| Launcher opens from the bar / `refurb-shell --send launcher` | yes, and the same call closes it |
| Five shortcuts present and in order | Brave, Files, Settings, Cockpit, Terminal |
| **All Applications** heading, grid, **24 installed** | yes, three rows of five visible, scrollbar for the rest |
| Alphabetical order | Advanced Network C…, App Store, Bluetooth Adapters, Bluetooth Manager, Brave, btop++, Cockpit, Files, Foot, Foot Client, Foot Server, Install Reawakening OS, Install System, Jellyfin Media Player, PCManFM File Manager, … |
| Real icons | Brave lion, Files folder, Bluetooth adapters/managers, btop++ `B`, the shell's `foot` glyph for Foot — all inside their own tiles |
| Wheel scrolls a row; only on-screen rows drawn | yes, `.build/r184b-scrolled.png` in the build workspace |
| Search + Enter | typing `term` filtered to Terminal/Foot entries and Enter opened `foot` |
| Arrow keys + Enter | Down outlined btop++ and Enter launched it (`foot` and `btop` processes confirmed) |
| Click launches | clicking the Files tile opened `pcmanfm` |
| Right-click menu | Open / **Pin to Taskbar** / Add to Desktop — [screenshot](screenshots/r18-4-pin-menu.png) |
| Pin | click wrote `refurb-cockpit` to `~/.config/reawakening/taskbar-pins` and the bar grew a Cockpit icon — [screenshot](screenshots/r18-4-taskbar-pinned.png) |
| Unpin | the menu offers **Unpin from Taskbar** once pinned; the id in `taskbar-unpinned` removes it from `State::taskbar` and the bar loses the icon |
| A new desktop entry while the launcher is **open** | a web-app entry and its hicolor PNG created from the serial console appeared in the grid with its own icon and `25 installed` within a second — [screenshot](screenshots/r18-4-brave-web-app.png) |
| Removing it while the launcher is open | the entry disappeared from the grid and the count went back to 24 |
| 2 GB machine | `free -m`: 1,973 MB total, 428 MB used, 1,544 MB available at idle; `refurb-shell` RSS 60,944 KB (60 MB) with the launcher open; scrolling and launching stayed responsive |

The first guest run of this round exposed a real bug that the tests could not:
the inotify watcher only watched directories that already existed, so the very
first `~/.local/share/applications` — the one Brave creates when someone clicks
"Install App" for the first time — was never watched. The watcher now watches
each catalogue directory *and its parent* and re-adds watches after every
event, which is what the live create/remove test above exercises. The launcher
also rescans when it is opened, as a second line of defence.

## What was not verified, and why

- **Brave's own "Install app" menu item.** Brave cannot be driven through its
  tab/window UI in this build environment (no compositor-side automation and a
  synthetic pointer that drops most clicks), so the entry Brave writes was
  produced by hand over the serial console — same shape: a desktop entry in
  `~/.local/share/applications` with `Exec=brave-browser --app=…` and an
  `Icon=` name, plus a hicolor PNG. What the test proves is that the shell
  treats such an entry like any other application, live; it does not prove
  Brave's menu item works.
- **SVG-only icons** fall back to the drawn glyph; no SVG renderer was added.
- **Real 2 GB hardware.** The memory figures above are a 2048 MB QEMU guest
  running the live image; the machine was not a physical 2 GB laptop.
- **Flatpak install during the session** was not repeated this round (r18.1
  verified the store installing `galculator` live); the code path is the same
  watcher and catalogue scan that the web-app test above exercises.
