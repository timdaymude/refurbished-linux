# Round 19.8: Debian-first Gaming, movable Settings, taskbar polish and power menu

r19.8 is the usability round on top of r19.7. It changes no boot menu, GRUB,
kernel parameter, Safe Graphics entry, Calamares installer step, Debian 13 base,
portal configuration, workspace layout, desktop appearance, or r19.7 rollback.
No gaming software is included in the default image.

Status: **development branch `refurb/19.8-usability`, no ISO built yet.**
The r19.7 ISO (`v0.3.0-r19.7`) stays the current candidate and fallback until
this work is packaged, built and tested on hardware.

## Handoff reviewed

The r19.8 handoff in the connected Reawakening OS status and Future Features
documents asks for:

1. **Debian-first Gaming installation.** Favor Debian 13 `.deb`/APT packages
   where available and verified (Steam `steam-installer`, Lutris, GameMode,
   MangoHud, Mesa Vulkan drivers), with Flatpak only as a fallback for apps
   without a suitable trustworthy Debian package (Heroic Games Launcher,
   ProtonUp-Qt). Keep the simple per-row states, keep all gaming optional, keep
   a narrowly scoped privilege path, and describe Steam's i386 requirement
   accurately.
2. **Movable Settings window.** The owner reported that dragging Settings does
   not move it. Inspect the window surface, decorations and Labwc interaction
   without redesigning the page.
3. **Taskbar polish and power button.** Make the bar a little taller and the
   icons larger; put a power menu button at the far left before the four
   workspace indicators; show the active workspace as a wider oval and the other
   three as small circles; animate the swap slightly while keeping the group
   width and the power button fixed.
4. **Regression testing** of the existing checks and unchanged boot/installer
   configuration.

## What changed

### Gaming: Debian 13 first, Flathub fallback

- The fixed component table in `shell/refurb-shell/src/gaming.rs` now has:
  - Debian 13: Steam (`steam-installer`), Lutris (`lutris`), GameMode,
    MangoHud, Gamescope (still not in Debian 13, shown **Unavailable**), Mesa
    Vulkan drivers.
  - Flathub fallback only: Heroic Games Launcher
    (`com.heroicgameslauncher.hgl`) and ProtonUp-Qt (`net.davidotek.pupgui2`).
- `/usr/lib/refurb/reawakening-gaming` keeps the fixed id table:
  - `--install <id>` installs the Debian 13 packages through apt. Only the
    `steam` id runs `dpkg --add-architecture i386` before the package update,
    because `steam-installer` depends on `steam-libs-i386`. Lutris, GameMode,
    MangoHud, Gamescope and Vulkan do not enable i386.
  - `--app-install <id>` installs only the Flathub fallback apps and rejects
    `steam`/`lutris` with a pointer to `--install`.
  - Every Debian row (including Steam and Lutris) opens the confirmation card
    and then the pkexec password dialog. The two Flathub fallbacks install
    without a password through the existing Flatpak store authorization path.
- The confirmation card explains per component whether 32-bit support is
  turned on. Steam says that installing it turns on the 32-bit (i386) package
  architecture and installs the libraries Steam needs; the other components say
  they do not turn it on. The compatibility note on the page matches.
- Installed state still comes from real `dpkg-query` / `flatpak list` state.
  Per-row states remain Not installed, Installing…, Installed, Failed with
  Retry, and Unavailable, and refresh on reopen and after each install. The
  success footer says "in the application launcher" only for applications, not
  for system components (the r19.7 wording limitation is fixed).
- Packages Verified against Debian 13 (`trixie`): `steam-installer`
  1:1.0.0.83~ds-3 (contrib, depends on `steam-libs-i386`), `lutris` 0.5.19-2
  (contrib), `gamemode`, `mangohud`, `mesa-vulkan-drivers`. Heroic and
  ProtonUp-Qt are not in Debian 13; they remain Flathub apps.

### Movable Settings window

The Settings window is a normal xdg-toplevel with `serverDecoration=no` in
`etc/xdg/labwc/rc.xml`; the shell draws its own titlebar. The titlebar hit area
previously dispatched `Action::Nothing`, so nothing asked the compositor to
move the window. The titlebar now registers `Action::WindowDrag`. On a left
press the session calls `xdg_toplevel.move` (generated binding `_move`) with the
seat and the button-press serial, so Labwc runs its interactive move until the
pointer is released. This works no matter whether Settings was opened from the
bar, quick settings, the launcher or `Super+,`. No page layout or decoration was
changed.

### Taskbar, power menu and workspace indicators

- `theme::BAR_H` increased from 34 to 40 px and `T_BAR` from 12 to 13 px.
  Taskbar tiles are 40 px wide with 20 px glyphs; tray buttons are 32 px with
  larger glyphs; the launcher chip is 24 px.
- A power glyph button now sits at the far-left edge of the bar, before the
  workspace indicators. It opens the small **Power** menu with Lock, Restart…
  and Shut down…. Restart and Shut down still go through the existing
  confirmation dialog; Escape or a click outside closes the menu.
- The four workspace indicators keep the same overall width at all times. The
  active indicator is a 20×10 oval, the others 8×8 circles, with 4 px gaps. On a
  switch the session animates the indicator position for 160 ms; each shape's
  width and height interpolates with its distance from that position. Because
  the widths sum to a constant, the group width and the power button position
  do not change. The accent follows the wider indicator.

## Files changed

- `distro/config/includes.chroot/usr/lib/refurb/reawakening-gaming` —
  Debian-first `--install`, Flathub fallback `--app-install`, i386 only for
  Steam.
- `shell/refurb-shell/src/gaming.rs` — component table, sources, wording,
  tests.
- `shell/refurb-shell/src/ui/settings.rs` — confirmation wording per component,
  titlebar `Action::WindowDrag`, section labels, comments.
- `shell/refurb-shell/src/ui/mod.rs` — `Surface::PowerMenu`, `Action::WindowDrag`,
  `Action::PowerMenuToggle`, `Action::PowerMenuClose`, `power_open`,
  `WorkspaceState::active_pos`, tests.
- `shell/refurb-shell/src/ui/bar.rs` — taller layout, power button, oval/circle
  indicators, animation maths and tests.
- `shell/refurb-shell/src/ui/quick.rs` — `draw_power_menu`.
- `shell/refurb-shell/src/ui/dialog.rs` — unchanged.
- `shell/refurb-shell/src/session/mod.rs` — Settings move request, power menu
  surface/actions, workspace animation, app/system footer wording.
- `shell/refurb-shell/src/theme.rs` — bar height and bar text size.
- `shell/refurb-shell/src/preview.rs` — representative workspace state in the
  preview generator.
- `scripts/check-config.sh` — r19.7 checks adjusted to r19.8 sources; new r19.8
  checks; clean-clone fix: generated `config/common` is no longer required by
  check-config (it is created by `lb config`).
- `.gitignore` — keeps Rust targets, local toolchain/caches, temp files and
  generated images out of Git.
- `README.md`, `docs/releases.md` — branch status note.
- New: `docs/round-19-8.md`.

## Checks run

- `cargo test` (`shell/refurb-shell`): **107 passed, 0 failed.** The new tests
  cover the Debian-first component table, Flathub fallback ids, the helper's
  i386 path, compatibility wording, bar power/workspace hit regions, stable
  workspace group width during animation, power menu actions, and the Settings
  titlebar drag action.
- `sh scripts/check-config.sh`: **all checks passed**, including the r19.7 and
  new r19.8 groups. Boot menus, GRUB, kernel command lines, Safe Graphics,
  Calamares and the r19.6 portal checks still pass unchanged.
- `sh -n` on the modified helper and check script: passed.

## Not done / limitations

- **No ISO was rebuilt** in this workspace. No `refurb-shell` `.deb` was built
  here either; the cloud workspace has no root live-build/debootstrap toolchain
  and should not accumulate large generated images. The r19.7 release remains
  unchanged as the fallback.
- **No hardware or QEMU test yet** for r19.8: the Settings drag, the power menu,
  the taskbar size on Craig/Larry, and real Flathub/Debian installs of Steam and
  Lutris (including the i386 architecture switch on a real machine) still need a
  built image and owner testing.
- `steam-installer` is a contrib package that installs the Steam client into
  each user's home at first launch. `apt` may also install package dependencies
  and recommends; the confirmation card says the named package and the packages
  it needs are installed.
- Heroic Games Launcher and ProtonUp-Qt were not individually installed in this
  round; they keep the same Flathub fallback path verified in r19.7.
- The Settings window still opens where Labwc's cursor placement policy puts
  it; it can now be moved by its titlebar, which is the handoff's requested fix.
