# Round 19.5: the everyday desktop round

r19.4 proved the foundation: r19.3 with the picture viewer and the draggable
launcher scrollbar, tested in QEMU. r19.5 adds the five usability pieces the
owner asked for in one integrated test candidate. It changes no boot menu,
kernel parameter, Safe Graphics entry, installer step, Debian base, taskbar
position or workspace layout.

Status: **test candidate** (`v0.3.0-r19.5`, prerelease). Verified in QEMU only.
Physical hardware testing and owner acceptance are still required before this
can be called stable; r19.4 stays published for rollback.

## The five features

### 1. Driver Manager (Settings → Drivers)

A new Settings page, scanned **only** when it opens or when **Scan again** is
pressed. Nothing runs at login and nothing scans in the background.

- Graphics: every PCI display device with its vendor, PCI id, bound kernel
  driver, whether a render node (`/dev/dri/renderD*`) exists, a plain-language
  acceleration line and the installed Vulkan drivers (from
  `/usr/share/vulkan/icd.d`). Intel, AMD, NVIDIA and virtual adapters are told
  apart by their PCI vendor id; a virtual adapter is reported as **Working**
  with software rendering, never as a fault; a real GPU with no driver loaded
  is **Needs attention**.
- Wi-Fi, Bluetooth and audio: driver bound and interface/adapter/card ready is
  **Working**; hardware present with no driver, no interface, no adapter or no
  sound card is **Needs attention**; no hardware is **Not found**.
- Missing firmware or drivers: only when a device needs attention. A matching
  Debian 13 firmware package (Wi-Fi vendor, Intel/AMD graphics, Intel audio) is
  offered with its package name and availability checked against the configured
  Debian archive (`apt-cache policy`) and installed state (`dpkg-query`).
- A package is installed only after a confirmation card that names the package,
  explains why and says what will happen. The install runs
  `/usr/lib/refurb/refurb-drivers --install <pkg>` through `pkexec`, so the
  account password is asked for in the separate polkit dialog; the helper
  accepts only its fixed list of firmware packages. Success shows the log and
  asks for a restart; a cancelled password dialog or a failure leaves the
  system unchanged and says so.

### 2. Optional gaming setup (Settings → Gaming)

"Prepare My Computer for Gaming" is a Settings page, not a second application,
and the helper `/usr/lib/refurb/reawakening-gaming` is the separately packaged
gaming component. Nothing on the page is installed by default: no Steam,
Lutris, Wine, Proton, GameMode, MangoHud, Gamescope or ProtonUp-Qt is in the
ISO.

- It reuses the Driver Manager's graphics facts (acceleration, Vulkan ICDs).
- It reports 32-bit compatibility (`dpkg --print-foreign-architectures`: i386).
- Unsupported hardware or missing capabilities are explained in plain language
  rather than hidden.
- The components are ticked individually: Steam (`steam-installer`, from Debian
  13 contrib; the helper enables i386 and fetches the 32-bit libraries), Lutris
  (`lutris`), Heroic Games Launcher (Flathub
  `com.heroicgameslauncher.hgl`), GameMode (`gamemode`), MangoHud (`mangohud`),
  Gamescope (`gamescope`), ProtonUp-Qt (Flathub `net.davidotek.pupgui2`) and
  Mesa's Vulkan drivers (`mesa-vulkan-drivers`). Availability is checked on
  each scan; a component Debian 13 does not carry is marked **Not available**
  with the reason.
- The install button opens a confirmation card listing the ticked components
  and the sources; only then does the helper run through `pkexec`, streaming
  the log to the page. Failures show the log and the reason.

### 3. Automatic sign-in control (Settings → Sign in)

One checkbox, **Sign in automatically when the computer starts**, with the
account name shown above it. Automatic sign-in stays on by default and is
displayed as on.

- Turning it off runs `/usr/lib/refurb/refurb-autologin disable` through
  `pkexec`. Polkit asks for the account password; a wrong password, a cancelled
  dialog or a refusal leaves automatic sign-in on and says so.
- While on, the boot path is unchanged: `getty@tty1` runs
  `/usr/lib/refurb/tty1-autologin` and the desktop starts directly.
- When off, the helper removes tty1 from `getty.target.wants` and enables
  `display-manager.service` (greetd). On the next boot greetd runs
  `cage -s -- gtkgreet` on tty1 with the dark Reawakening wallpaper and a
  sign-in card; gtkgreet checks the password through the shipped PAM stack and
  starts `/usr/bin/refurb-session`, the same desktop session. tty2–tty6 remain
  recovery consoles.
- Re-enabling removes the greeter links, restores the getty@tty1 autologin and
  deletes the marker. The helper is idempotent and the state is read from the
  filesystem, so it persists across reboots.
- On the live USB the helper refuses to change anything and the page says the
  live USB always signs in automatically.
- Personal preferences (wallpaper, appearance, display, keyboard, sound, store)
  are unchanged and do not ask for a password.

### 4. Desktop right-click file operations

Already present since r18.2 and kept, not rewritten: the desktop's right-click
menu has **Rename…** (a field opens on the icon, replaces the base name, keeps
the extension, works with spaces), **Move to Trash** (moves the item to the
freedesktop trash, recoverable from the file manager), **Delete Permanently**
(with a confirmation card), Cut, Copy, Paste and Properties. Removing an
application shortcut moves only the copied `.desktop` file in `~/Desktop` to
the trash; the application stays installed. This round verifies these paths in
QEMU and adds no second implementation.

### 5. Welcome page

The existing welcome page (`/usr/share/refurb/welcome/index.html`) keeps its
mark, colours, typography and footer. Its cards now explain: opening the
launcher (sun mark or `Super + Space`), the four workspaces and their keys,
the shortcut list checked against `rc.xml`, installing applications from the
App Store, changing wallpapers and personal settings, automatic security
updates (on by default, security only, no restart, switchable in Settings →
Updates) versus user-initiated ordinary updates, and help (Super + D
diagnostics, Cockpit, drivers). No new application and no background process.

## Files changed

Modified:

- `distro/config/package-lists/refurb-desktop.list.chroot` — adds `greetd`,
  `gtkgreet`, `cage` (main, installed but disabled by default).
- `distro/config/includes.chroot/usr/share/refurb/welcome/index.html` — the
  existing welcome page with the new beginner cards, same CSS and mark.
- `shell/refurb-shell/src/main.rs` — `mod drivers; mod gaming;`.
- `shell/refurb-shell/src/system.rs` — `AutoLoginState`, `autologin_state()`,
  `set_autologin()` through `pkexec`.
- `shell/refurb-shell/src/ui/widgets.rs` — a checkbox widget with disabled
  state.
- `shell/refurb-shell/src/ui/mod.rs` — new sections and actions, `DriversUi`,
  `GamingUi`, `AutoLoginUi`, and a rendering test that checks nothing installs
  before a confirmation card and that the live USB checkbox is locked.
- `shell/refurb-shell/src/ui/settings.rs` — the Drivers, Gaming and Sign in
  pages.
- `shell/refurb-shell/src/session/mod.rs` — section-open workers, pkexec
  install workers with streaming logs, toggle handling.
- `scripts/check-config.sh` — an r19.5 group (helpers executable, greeter
  packages present, no gaming component in default lists, greetd config and
  hook, pkexec paths, welcome topics, and every shortcut named on the welcome
  page bound in `rc.xml`).
- `README.md`, `docs/releases.md` — r19.5 as candidate, r19.4 as rollback.

New:

- `distro/config/includes.chroot/usr/lib/refurb/refurb-drivers`
- `distro/config/includes.chroot/usr/lib/refurb/reawakening-gaming`
- `distro/config/includes.chroot/usr/lib/refurb/refurb-autologin`
- `distro/config/includes.chroot/etc/greetd/config.toml`,
  `etc/greetd/gtkgreet.css`
- `distro/config/hooks/normal/0970-drivers-gaming-signin.hook.chroot`
- `shell/refurb-shell/src/drivers.rs`, `shell/refurb-shell/src/gaming.rs`
- `docs/round-19-5.md`, `releases/0.3.0-r19.5-everyday.sha256`

## Build notes

- The root filesystem was built from the r19.4 squashfs (md5
  `902befcecdbec6d2eafdd2751304c5b5`) with only `greetd`, `gtkgreet`, `cage`
  and `libgtk-layer-shell0` added through apt with `--no-upgrade`, so every
  other package — including the kernel `6.12.118-1` — stayed at its r19.4
  version. (The stock `mkiso.sh packages` stage now tries to upgrade the whole
  base, kernel included, because Debian's archive moved on; that upgrade was
  not shipped.) The apt lists and .deb caches left by adding the three packages
  were removed to match the slim image.
- The manifest checks pass; the ISO reports its own squashfs md5
  `3b007be74e6cf255cba638648a6c076f`, md5 from r19.4 was
  `902befcecdbec6d2eafdd2751304c5b5`.
- **Bridge found during live QEMU testing:** a fresh image has no
  `/var/lib/apt/lists`, so `apt-cache policy` reported a candidate of `(none)`
  and the Gaming page marked every Debian 13 component *Not available*. Fixed
  before the final ISO: availability falls back to the Debian 13 answer checked
  for this release when apt has no lists yet (`drivers::apt_lists_ready`,
  `apt_package_state_for`), gamescope remains *Not available* because Debian 13
  does not carry it, and Flatpak installed state is read with one `flatpak
  list` call instead of one call per component. The final ISO was rebuilt and
  re-tested.

## Automated checks

- `cargo test` (refurb-shell): **97 passed, 0 failed** (was 88 in r19.4; the
  r19.5 tests cover driver device/state/offer parsing, graphics summary,
  Vulkan labels, component ids against the helper, gaming packages absent from
  the default lists, and the new Settings pages' confirmation and live-USB
  rules).
- `scripts/check-config.sh`: **all checks passed**, including the r19.5 group.
- Helper scripts exercised inside the rootfs: invalid ids rejected with exit 2
  (`refurb-drivers --install firmware-evil`, `reawakening-gaming --install
  steam-evil`); `refurb-autologin state|disable|enable` switched the links and
  restored them; with `/run/live` present, `disable` refused with exit 1 and
  left automatic sign-in on.

## QEMU tests — live session

r19.5 live ISO, UEFI, 2 GB RAM, 1280×800.

- Boot reaches the desktop directly, signed in automatically as `refurb`.
- Settings → Drivers: the virtual graphics adapter is **Working** with
  software rendering; Vulkan drivers are reported not installed; Wi-Fi,
  Bluetooth and audio are **Not found**; *No missing drivers or firmware were
  detected.* Scan again is present. (First r19.5 build; the final build has
  the same driver code.)
- Settings → Gaming (final ISO, checked on the installed system too): notes
  that there is no hardware GPU acceleration, that Vulkan is not installed and
  that 32-bit libraries are not enabled; Steam, Lutris, Heroic, GameMode,
  MangoHud, ProtonUp-Qt and Vulkan drivers are available with their Debian
  13/Flathub source badges; Gamescope is **Not available**; nothing is ticked
  and the button reads *Select components above*.
- Settings → Sign in (live): account `refurb`, **On (default)**, the checkbox
  reads *live USB: always on* and cannot be toggled; the note explains that the
  live USB always signs in automatically.
- Disposable gaming install: `sudo /usr/lib/refurb/reawakening-gaming --install
  gamemode` ran `apt-get update`, downloaded `gamemode` and its libraries from
  Debian trixie and reported success; `--components` lists all eight ids.
- Desktop right-click: Rename… opened the inline field on `plain.txt`;
  selecting all and typing `My Holiday Photos.txt` renamed it, spaces and
  capitals preserved. Move to Trash moved it to
  `~/.local/share/Trash/files/My Holiday Photos.txt` with its `.trashinfo`
  file. A copied `foot.desktop` shortcut moved to Trash the same way while
  `/usr/share/applications/foot.desktop` stayed in place. Delete Permanently
  remains behind its confirmation (existing test and UI).
- Welcome page opened in Brave from
  `/usr/share/refurb/welcome/index.html`: mark, heading, all seven cards and
  the footer rendered. Wording was then corrected against the real system
  (App Store name, wallpaper command, Automatic security updates control) and
  the final ISO carries the corrected page (seen at installed first boot).
- Memory: with the desktop, Settings and a terminal open, `free -m` showed
  total 1967 MB, used 633 MB, available 1333 MB.

## QEMU tests — installed system (final ISO)

- Full Calamares install (UEFI) to a blank 12 GiB virtual disk reached **All
  done — Reawakening OS 0.3.0 has been installed on your computer.** The user
  `testuser` (password `refurb1234`) was created, with Calamares' own "Log in
  automatically" box left unticked so the default comes from the image.
- First boot of the installed disk alone: straight to the desktop as
  `testuser`, no sign-in screen; the welcome page opened in Brave.
- Settings → Drivers and Settings → Gaming as in the live list above.
- Settings → Sign in: account `testuser`, **On (default)**.
- Turning it off: the separate polkit dialog named
  `/usr/lib/refurb/refurb-autologin disable`. A wrong password produced *Your
  authentication attempt was unsuccessful* and left automatic sign-in on.
  Cancelling the dialog showed *The password dialog was cancelled. Automatic
  sign-in was not changed.* The checkbox stayed on. With the correct password
  the page showed **Off — sign-in screen at start**, the note to restart, and
  an unchecked box.
- **Full reboot:** the graphical sign-in screen appeared on tty1 (greetd +
  cage + gtkgreet on the dark Reawakening wallpaper, clock, Username field,
  session `/usr/bin/refurb-session`). Entering `testuser` and its password
  started the normal desktop session; `whoami` in the session printed
  `testuser`. Settings → Sign in showed **Off** persisted, with the restart
  note gone.
- Re-enabling with the password: **On (default)**, checked, note *Automatic
  sign-in is on again. Restart the computer to start straight at the desktop.*
- **Second full reboot:** the desktop appeared directly, with no sign-in
  screen.
- Existing features smoke-tested after the install: launcher opens Terminal
  and Settings; Updates, Appearance and the other Settings pages render; App
  Store (`gnome-software`) opened and loaded its Explore categories; Ristretto
  launched with a wallpaper picture (its taskbar entry appeared; the viewer
  itself is unchanged from r19.4, where it was driven end to end). No boot
  menu, kernel parameter, Safe Graphics, Calamares step, taskbar alignment or
  workspace layout was changed.
- Running services after the installed boot: 19 units, all pre-existing
  (accounts-daemon, bluetooth, dbus, getty@tty1–6, NetworkManager, polkit,
  rtkit, seatd, systemd-journald, systemd-logind, systemd-udevd, udisks2,
  user@1001, wpa_supplicant). greetd is not running while automatic sign-in is
  on, and the Driver Manager and Gaming scans run on a worker thread only when
  the page opens or Refresh is pressed.

## Known limitations and what is not tested

- **No physical hardware testing.** Larry, Craig's 2 GB Chromebook and the
  Core 2 Duo Dell have not run r19.5. Owner testing is required before stable.
- **The Driver Manager's firmware offer and install card were not reached on
  real hardware.** In QEMU no device needed attention, so no offer appeared
  and the graphical `Install…` card and its package install were not clicked.
  The card, the confirm-first rule and the pkexec paths are covered by the
  rendering test, `check-config.sh`, the rootfs helper checks, and the shell's
  helper whitelist; an actual firmware install through the GUI remains for
  physical hardware with a device needing firmware.
- **Installed-system testing was QEMU only**, including the graphical sign-in
  screen and password flows. The greeter was not driven on physical keyboards
  or real GPUs; `WLR_RENDERER_ALLOW_SOFTWARE=1` is set for machines without
  hardware GL, as used here.
- **Gamescope is not available** in Debian 13; the page says so. ProtonUp-Qt
  and Heroic come from Flathub and need the internet.
- **Steam was not installed in QEMU** (large download, 32-bit libraries); the
  helper's Steam path and i386 enabling are covered by code and tests, not by
  a full Steam download here. GameMode was installed end to end.
- **Automatic updates/background work:** unchanged, no new background service,
  startup program or periodic driver check was added. Automatic sign-in asks
  for the password for both turning off and turning back on (both change how
  the computer starts); other preferences and browsing the store remain
  password-free.
- **No in-place upgrade:** the installer erases the chosen disk. r19.4 remains
  the rollback release.

## Release

- Tag: `v0.3.0-r19.5` (prerelease, not latest).
- Asset: `reawakening-os-0.3.0-r19.5-amd64.iso` (1,413,529,600 bytes).
- SHA256: `fcf58991283030732eb078f5be551c18d130d699d37b9babb0f032d9e8ab6611`.
- Recorded in `releases/0.3.0-r19.5-everyday.sha256`.

## New dependencies

- `greetd`, `gtkgreet`, `cage`, `libgtk-layer-shell0` from Debian 13 main
  (+38 MB installed in the image, disabled by default). No other new package:
  the gaming and firmware components are not in the ISO; they are installed on
  demand from Debian 13's configured repositories (main/contrib/non-free/
  non-free-firmware) or Flathub from the existing Flatpak setup.
