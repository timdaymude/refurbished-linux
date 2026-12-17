# Round 19.7: Gaming through Flathub, per-app states and sign-in checks

r19.6 fixed Flatpak file dialogs through xdg-desktop-portal. This round fixes
the optional Gaming setup: Steam and Lutris now come from Flathub, every row
shows its real state, the compatibility wording is accurate, and the automatic
sign-in workflow is checked again end to end. It changes no boot menu, kernel,
kernel parameter, Safe Graphics entry, Calamares installer step, Debian 13 base,
taskbar, workspace layout, desktop appearance or the r19.6 portal fix. No
gaming application is installed by default.

Status: **test candidate** (`v0.3.0-r19.7`, prerelease). Verified in QEMU only.
Physical hardware testing and owner acceptance are still required before this
can be called stable; r19.6 stays published for rollback.

## Root cause

r19.5's `reawakening-gaming` helper installed Steam from Debian
(`steam-installer`, which enables the i386 architecture and pulls 32-bit apt
packages) and Lutris from Debian (`lutris`), and it sent every component through
`pkexec` and apt. That made installs slow and unreliable, asked for the
administrator password even for Flathub applications, and left the Gaming page
without a real per-application result: a failed install had no error state or
Retry, and an installed app could be installed again. The page also implied
that 32-bit support is required for every game.

## What changed

### Flathub applications, Debian system components

`/usr/lib/refurb/reawakening-gaming` now has two paths:

- `--app-install <id>` installs a Flathub application with
  `flatpak install -y --system --noninteractive flathub <id>` as the normal
  user. The applications are Steam (`com.valvesoftware.Steam`), Lutris
  (`net.lutris.Lutris`), Heroic Games Launcher
  (`com.heroicgameslauncher.hgl`) and ProtonUp-Qt
  (`net.davidotek.pupgui2`).
- `--install <component>...` still installs the Debian 13 system components
  through `pkexec` and apt: GameMode (`gamemode`), MangoHud (`mangohud`),
  Gamescope (`gamescope`, not in Debian 13, shown **Unavailable**) and Mesa
  Vulkan drivers (`mesa-vulkan-drivers`).

The helper never runs `dpkg --add-architecture i386` and no longer mentions
`steam-installer`. Flatpak Steam brings the 32-bit libraries it uses inside its
own sandbox, so the system stays 64-bit-only.

### Authorization

Flathub installs do not show a password prompt. The system helper runs as the
normal user and uses Flatpak's packaged polkit rule, which authorizes active
local users in the `sudo` group for application installs and removals. This is
the same authorization path the graphical App Store already uses. Debian
system components still show the confirmation card first and then the normal
polkit password dialog through `pkexec`. No polkit rule, sudoers file or
Flatpak sandbox permission was added or weakened.

### Per-app states and refresh

Each row shows one of five states, derived from the real system:

- **Not installed** — shown with an Install button.
- **Installing…** — shown with progress text from the helper.
- **Installed** — no Install button; the row is not offered again.
- **Failed** — the error is kept and a Retry button is shown.
- **Unavailable** — with the reason, for example Gamescope in Debian 13.

State is read with `flatpak list --app --columns=application` for Flathub
applications and `dpkg-query` for Debian packages, never from the fact that an
install was started. Settings rescans when the Gaming page is reopened and
after an install finishes, so an application installed or removed elsewhere
(for example in the App Store) is recognized on the next scan. A successful
install also asks the launcher to reload its application list.

### Compatibility wording

The page now says: *Reawakening OS is 64-bit, and most modern games are 64-bit.
Some gaming apps and older Windows games may need extra 32-bit compatibility.
Steam from Flathub brings the 32-bit libraries it uses, so the system itself
stays 64-bit.* It no longer says that Steam enables 32-bit support for every
game.

### Automatic sign-in

The r19.5 sign-in code was not changed. Its workflow was checked again on the
r19.7 installed system and live ISO; results are below.

## Files changed

Modified:

- `distro/config/includes.chroot/usr/lib/refurb/reawakening-gaming` — separate
  Flathub `--app-install` and Debian `--install` paths; no i386 enabling.
- `shell/refurb-shell/src/gaming.rs` — Source, InstallState, `state_of`,
  `percent_in`, Flathub app table, Debian component table, accurate 64-bit
  wording, and tests.
- `shell/refurb-shell/src/ui/mod.rs` — Gaming install/retry/confirm actions and
  GamingUi state.
- `shell/refurb-shell/src/ui/settings.rs` — Gaming page with per-row states,
  progress, Retry, confirmation card for Debian components and live note.
- `shell/refurb-shell/src/session/mod.rs` — Gaming scan and install worker;
  progress and failure messages; Settings reopen refresh; launcher reload.
- `scripts/check-config.sh` — r19.7 checks for Flathub apps, no i386, states,
  wording, refresh and launcher reload; r19.5 checks updated.
- `README.md`, `docs/releases.md` — r19.7 as candidate; r19.6 as rollback.

New:

- `docs/round-19-7.md`
- `releases/0.3.0-r19.7-gaming-flatpak.sha256`

The rebuilt `refurb-shell_0.3.0_amd64.deb` is a build artifact and stays
ignored by git, as before.

## Build notes

- The r19.7 shell package was built and applied to the r19.7 build tree; the
  ISO was built with the established `scripts/mkiso.sh` process and
  `verify_iso` passed.
- ISO: `reawakening-os-0.3.0-r19.7-amd64.iso`, 1,413,529,600 bytes.
- SHA256: `58b967cb8024f25b952b201a79e48f442ee8270fc132f36b3f4f6e038ef56a6c`.
- The final ISO was built before any test-only Flatpak repository files were
  added to the build tree. The test repository described below was used only
  inside the QEMU guest and is not in the ISO.

## Automated checks

- `cargo test` (refurb-shell): **102 passed, 0 failed**. New tests cover
  Flathub vs Debian sources, the fixed helper id table, no i386 enabling, no
  gaming package in the default lists, the compatibility wording, per-app
  states, and Flatpak progress percentages.
- `sh scripts/check-config.sh`: **all checks passed**, including the r19.7
  group.
- Helper checks inside the rootfs: invalid ids are rejected; `--components`
  lists all eight ids; the helper never enables i386; GameMode, MangoHud and
  Vulkan installed through the fixed package path.

## Test harness note

Flathub downloads inside the software-emulated (TCG) QEMU guest were too slow
for a full end-to-end wait. For the installed-system test, the guest's
`flathub` remote was temporarily pointed at a local signed Flatpak repository
served from the build host over HTTP, with a temporary test signing key
imported in the guest. That repository contained Steam, Lutris, Popsicle and
the freedesktop runtimes. The final ISO keeps the normal Flathub remote
(`https://dl.flathub.org/repo/`) and the normal Flathub key; this change was
made only in the disposable test VM and is not shipped.

The test repository was first built without `summary.idx`/`summary.idx.sig`.
The App Store then stayed on its loading spinner. Updating the test repository
summary to include those two files fixed the App Store in the test VM; this was
a test-repository artifact, not an ISO defect.

## QEMU tests — live session

r19.7 live ISO, UEFI, 2 GB RAM, 1280×800, booted from the ISO with fresh UEFI
variables.

- The live ISO booted straight to the desktop as `refurb`, with automatic
  sign-in on and the existing wallpaper, taskbar and workspace layout.
- Settings → Sign in showed account `refurb`, **On (default)**, the checked box
  *Sign in automatically when the computer starts (live USB: always on)*, and
  the note *This is the live USB. It always signs in automatically; this
  setting becomes available after Reawakening OS is installed.*
- Clicking the checkbox did nothing: no password dialog opened and the box
  stayed checked. The live USB cannot turn automatic sign-in off.

## QEMU tests — installed system

The r19.7 ISO was installed with Calamares (UEFI, 16 GiB virtual disk, 2 GB RAM,
1280×800, TCG) with account `testuser` / `refurb1234`; Calamares' own
"Log in automatically" box was left unticked. First boot went straight to the
desktop as `testuser`, confirming the default automatic sign-in.

### Gaming page and installs

- Baseline: no Flatpak apps installed, no i386 foreign architecture. The page
  showed the 64-bit wording, the Flathub group (no password), the Debian group
  (administrator password), Gamescope **Unavailable** and the Vulkan warning.
- **Steam** via the Gaming page: no password prompt. The row showed
  **Installing…** with progress, then **Installed**. Earlier attempts against
  the incomplete test repository failed and showed **Failed**, a **Retry**
  button and the helper's error in the footer; Retry worked after the test
  repository was fixed. The success footer said Steam is installed and is now
  in the application launcher.
- Steam's launcher entry was found in the launcher search and started from the
  launcher. The Flatpak wrapper showed its `no-i386-compat` and
  `no-input-dev-perms` dialogs (this VM has no active hardware GL driver and no
  input-device group), then Steam downloaded and updated its client and reached
  its sign-in screen under software rendering. Steam was closed cleanly; no
  Steam process remained.
- **Lutris** via the Gaming page: no password prompt; **Installing…** with
  progress, then **Installed** and the launcher footer. Its launcher entry was
  found and started; Lutris opened its first-run window normally (runtime
  download messages visible) and closed cleanly; no Lutris process remained.
- Reopening Settings showed Steam and Lutris **Installed**.
- **GameMode**: Install opened the confirmation card; Cancel returned with
  GameMode still Not installed. Install now opened the polkit password dialog.
  A wrong password showed *Your authentication attempt was unsuccessful. Please
  try again.* and kept the dialog; the correct password ran apt and finished
  with GameMode **Installed**.
- **MangoHud** and **Vulkan drivers (Mesa)** were installed through the same
  confirmation-card and password flow. Both showed **Installed**, and the
  Vulkan note changed from the warning to the installed driver list.
- `dpkg-query` in the guest confirmed `gamemode 1.8.2-2`, `mangohud 0.7.2-2`
  and `mesa-vulkan-drivers 25.0.7-2+deb13u1`; `dpkg --print-foreign-architectures`
  was empty (no i386).
- **Flatpak file chooser (r19.6 portal fix):** in Lutris, *Add locally installed
  game* → Linux runner → Executable **…** opened the xdg-desktop-portal GTK file
  chooser. Choosing `/usr/bin/true` returned a document-portal path
  (`/run/user/1001/doc/…/true`) into the Executable field. The dialog was
  cancelled without saving a game.

### Reboot persistence

After a full reboot, Settings → Gaming still showed Steam, Lutris, GameMode,
MangoHud and Vulkan drivers **Installed**, and Heroic and ProtonUp-Qt
**Not installed**; Gamescope stayed **Unavailable**.

### Automatic sign-in workflow

- Default: Settings → Sign in showed account `testuser`, **On (default)** and a
  checked box.
- Wrong password: the polkit dialog showed *Your authentication attempt was
  unsuccessful. Please try again.* Cancelling it left automatic sign-in on and
  showed *The password dialog was cancelled. Automatic sign-in was not
  changed.*
- Correct password: the page showed **Off — sign-in screen at start**, an
  unchecked box and the note to restart.
- **Full reboot:** the existing graphical sign-in screen appeared on tty1
  (greetd + cage + gtkgreet, dark Reawakening wallpaper, Username field, session
  `/usr/bin/refurb-session`). Entering `testuser` and its password reached the
  normal desktop; wallpaper, taskbar and workspace layout were unchanged.
- Settings → Sign in still showed **Off** after that login.
- Re-enabling with the password showed **On (default)**, a checked box and the
  note that automatic sign-in is on again.
- **Second full reboot:** the desktop appeared directly, with no sign-in
  screen. Automatic sign-in persisted.

### Removal through the App Store

- The App Store (GNOME Software) Installed tab listed Steam and Lutris.
- Steam was uninstalled with the App Store's **Uninstall** confirmation; Steam
  disappeared from the app list. Lutris was uninstalled the same way.
- The launcher then listed 23 installed apps and had no Steam or Lutris entries.
- Settings → Gaming, opened again, showed Steam and Lutris **Not installed**
  with **Install** buttons, while GameMode, MangoHud and Vulkan stayed
  **Installed** and Gamescope stayed **Unavailable**. This confirms that state
  comes from the real Flatpak and package state and that removals made
  elsewhere are recognized.

### Background activity

- After the apps and dialogs were closed, no `reawakening-gaming`, apt, dpkg,
  pkexec, Steam or Lutris process remained. The Gaming scan and install worker
  run only when the page opens, Refresh is pressed, or an install is running.
- Flatpak's standard `flatpak-system-helper.service` stayed active and idle
  after the Flatpak operations (0% CPU, about 37 MB RSS). The App Store's
  `gnome-software` process also stayed alive after its window was closed until
  it was terminated. Both are pre-existing App Store / Flatpak services, not
  new Gaming background processes. No new service, timer or login autostart was
  added by this round.

## Known limitations and what is not tested

- **No physical hardware testing.** No real GPU was available: the VM has no
  hardware GL acceleration, so Steam's Flatpak wrapper showed its
  `no-i386-compat` message (the 32-bit GL extension is not auto-installed
  without an active GL driver) and `no-input-dev-perms`. Steam reached its
  sign-in screen with software rendering, but hardware-accelerated Steam,
  Vulkan rendering and in-game GameMode/MangoHud effects were not exercised.
- **Test-only local Flathub repository.** Steam and Lutris were installed from
  the local signed test repository described above, not from
  `dl.flathub.org`, because of slow TCG downloads. The shipped ISO points at
  the normal Flathub remote. A real Flathub network install remains for a
  machine with normal network speed.
- **Heroic Games Launcher and ProtonUp-Qt** were not individually installed or
  started in this round. They use the same Flathub `--app-install` path and
  helper table as Steam and Lutris, verified by tests and the helper checks.
- **App Store install** was not re-driven; the App Store was used for
  removal. Steam and Lutris were installed through the Gaming page.
- **Minor wording:** after installing a Debian system component (GameMode,
  MangoHud, Vulkan drivers), the footer uses the same "... is installed. It is
  now in the application launcher." sentence as applications, although those
  system components do not have launcher entries. The per-row state and
  installed packages are correct.
- **Gamescope** is not available in Debian 13 and is shown as unavailable.
- **No in-place upgrade:** the installer erases the chosen disk. r19.6 remains
  the rollback release.

## Release

- Tag: `v0.3.0-r19.7` (prerelease, not latest).
- Asset: `reawakening-os-0.3.0-r19.7-amd64.iso` (1,413,529,600 bytes).
- SHA256:
  `58b967cb8024f25b952b201a79e48f442ee8270fc132f36b3f4f6e038ef56a6c`.
- Recorded in `releases/0.3.0-r19.7-gaming-flatpak.sha256`.
