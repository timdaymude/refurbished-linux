# Round 19.6: Flatpak file dialogs through the desktop portal

r19.5 shipped the everyday desktop round. Testing it showed one shared defect:
Flatpak applications could not open local files. Popsicle's **Choose Image**
did nothing and GNOME Boxes' **Install from File** had no working chooser.
r19.6 fixes the cause for every Flatpak application at system level. It changes
no boot menu, kernel, kernel parameter, Safe Graphics entry, installer step,
Debian base, Driver Manager, Gaming, automatic sign-in, appearance, taskbar or
store policy.

Status: **test candidate** (`v0.3.0-r19.6`, prerelease). Verified in QEMU only.
Physical hardware testing and owner acceptance are still required before this
can be called stable; r19.5 stays published for rollback.

## Root cause

Since r8, `distro/config/hooks/normal/0500-session.hook.chroot` masked three
user units by linking them to `/dev/null`:

- `xdg-desktop-portal.service`
- `xdg-document-portal.service`
- `xdg-permission-store.service`

The r8 comment said the document portal was unused and needed FUSE, which the
live system did not have. The masks were never removed, although `fusermount3`
became setuid again in r18.3 and `/dev/fuse` is present in both live and
installed systems.

Flatpak applications reach file dialogs and document access through
`org.freedesktop.portal.Desktop` and the document portal. With the units masked,
D-Bus activation failed. Reproduced on an installed r19.5 VM: Popsicle's
Choose Image did nothing, and the journal showed

- `Gdk-WARNING **: Settings portal not found: Error calling StartServiceByName for org.freedesktop.portal.Desktop: Unit xdg-desktop-portal.service is masked.`
- `GLib-CRITICAL: g_variant_new_string: assertion 'string != NULL' failed`
- `Can't get document portal: GDBUS.Error:org.freedesktop.systemd1.UnitMasked: Unit xdg-document-portal.service is masked.`

`systemctl --user status xdg-desktop-portal` showed the unit masked. Removing
the three mask links by hand on that VM made Popsicle's chooser open and accept
a real ISO, and made Boxes select an ISO and reach **New Virtual Machine**.

## Fix

- `0500-session.hook.chroot`: the masking loop now removes any old mask links
  (`rm -f "/etc/systemd/user/$unit"`). The portal units stay available for D-Bus
  activation. Nothing starts at login: they run only when a Flatpak asks for a
  portal, and they stop with the session.
- New `distro/config/includes.chroot/usr/share/xdg-desktop-portal/refurb-portals.conf`:
  `default=gtk`, `org.freedesktop.impl.portal.FileChooser=gtk`,
  `org.freedesktop.impl.portal.Screenshot=wlr` and
  `org.freedesktop.impl.portal.ScreenCast=wlr`. The session has
  `XDG_CURRENT_DESKTOP=refurb`; without this file the GTK backend's
  `UseIn=gnome` does not match and backend selection depends on fallback order.

No Flatpak sandbox permission, override or broad filesystem access was added.
The Flatpak apps keep their normal portals-only access. Native applications
keep using GTK/file manager dialogs directly.

## Files changed

Modified:

- `distro/config/hooks/normal/0500-session.hook.chroot` — remove the portal
  masks instead of creating them; comment records why.
- `scripts/check-config.sh` — an r19.6 group checking that the hook removes old
  masks and no longer writes the `/dev/null` links, that the GTK and wlroots
  backends are in the package lists, and that `refurb-portals.conf` selects
  `default=gtk`, FileChooser, ScreenCast and Screenshot as intended.
- `README.md`, `docs/releases.md` — r19.6 as candidate, r19.5 as rollback.

New:

- `distro/config/includes.chroot/usr/share/xdg-desktop-portal/refurb-portals.conf`
- `docs/round-19-6.md`
- `releases/0.3.0-r19.6-flatpak-files.sha256`

No package list changed.

## Build notes

- The r19.6 rootfs was made from the r19.5 build tree with the changed hook and
  the new configuration file only; `RELEASE=r19.6 scripts/mkiso.sh squashfs` then
  `iso` produced `reawakening-os-0.3.0-r19.6-amd64.iso`, and `verify_iso`
  passed.
- ISO size: 1,413,529,600 bytes. SHA256:
  `eb9b50328a7b30171f044cae68143e5edf31caa935a486da2292c6b514052ba0`.
- Kernel stays `6.12.118-1`; no package was added or removed. The squashfs
  contains `refurb-portals.conf` and no portal mask links (only the existing
  `xdg-desktop-portal-rewrite-launchers.service` want link).
- Packages were already present: `flatpak`, `xdg-desktop-portal`,
  `xdg-desktop-portal-gtk` (store list), `xdg-desktop-portal-wlr` (desktop
  list), `fuse3` and setuid `fusermount3`.

## Automated checks

- `sh scripts/check-config.sh`: **all checks passed**, including the r19.6
  group.
- The shell sources were not changed, so `cargo test` was not re-run; r19.5's
  last run was **97 passed, 0 failed**.

## QEMU tests — live session

r19.6 live ISO, UEFI, 2 GB RAM, 1280×800:

- Boots to the desktop.
- `xdg-desktop-portal.service` is loaded, static and inactive — **not masked**;
  `/dev/fuse` is present.
- Starting `xdg-desktop-portal` and `xdg-document-portal` on the live system
  succeeded; the document portal mounted (RSS 1.9 MB, peak 2.8 MB). This
  confirms the r8 reason ("live has no FUSE") no longer applies.
- No Flatpak application was installed in the live session; the Flatpak file
  tests below were run on the installed system.

## QEMU tests — installed system

Full Calamares install (UEFI) from the r19.6 ISO onto a blank 16 GiB virtual
disk reached **All done**, with account `testuser` (password `refurb1234`) and
Calamares' automatic-login box left unticked.

First boot of the installed disk:

- Straight to the desktop as `testuser`. `xdg-desktop-portal` is loaded, static,
  inactive and not masked; `/etc/systemd/user` has no portal mask links.
- A 64 MiB USB stick labelled `REFURBUSB` is visible as a block device and is
  not mounted until opened. `/media/testuser` does not exist yet.
- Before any Flatpak was launched: all three portal units inactive, no portal
  process running, 7 user services running, `free -m` used 460 MB, available
  1507 MB of 1967 MB.

Flatpak applications tested (system-wide Flathub refs):

- `com.system76.Popsicle` 1.3.0 (stable), `org.gnome.Boxes` 50.2 (stable),
  `org.gnome.TextEditor` 51.0 (stable), with their freedesktop 24.08 and GNOME
  50/51 platforms and extensions. Because direct Flathub downloads inside QEMU
  ran at 0.2–1.3 MB/s (about an hour for the set), these same refs were fetched
  on the build host with Flatpak and placed in the guest's system Flatpak
  installation; `flatpak list` in the guest listed them and they were run and
  verified in the guest. The App Store's own Install button was not re-driven
  in this round (see limitations).

**Popsicle** (launched with `flatpak run`, then again from the launcher UI):

- **Choose Image** opened the xdg-desktop-portal GTK file chooser.
- Downloads → `tinycore.iso` → **Open**: Popsicle showed `tinycore.iso`,
  `18.5 MiB`, and enabled **Next**. Cancelled before writing anything.
- **Choose Image** again → `REFURBUSB` in the chooser sidebar (auto-mounted at
  `/media/testuser/REFURBUSB`) → `tinycore.iso` → **Open**: accepted, the ISO
  was shown and Next was enabled. Cancelled; nothing was written to the stick.
- Popsicle prints a non-fatal `GLib-CRITICAL: g_variant_new_string: assertion
  'string != NULL' failed` warning during startup/selection; it does not stop
  the chooser or the file selection.

**GNOME Boxes**:

- Closed the welcome tutorial, opened the `+` menu → **Install from File**.
  The portal chooser opened and listed Recent with `tinycore.iso`.
- Selected `tinycore.iso` from Downloads → **Open**. Boxes reached the
  **New Virtual Machine** dialog with the name `tinycore` filled in and
  **Create** enabled.
- **Create** was not clicked: this QEMU guest has no KVM/nested
  virtualisation, so VM creation and boot inside Boxes remain untested.

**Text Editor**:

- **Open** → portal **Pick Files** dialog → Downloads → `phones.txt` →
  **Open**: the document displayed `Alice 555-0101` and `Bob 555-0102`.
- Added ` Carol 555-0103` to the second line and pressed Ctrl+S. On the
  terminal, `cat Downloads/phones.txt` then showed the saved
  `Bob 555-0102 Carol 555-0103` line. Opening and saving local files through
  the portal both work.

**Removable USB stick**:

- The stick mounts on demand at `/media/testuser/REFURBUSB` and appears in the
  portal file chooser, Popsicle's chooser and Boxes' chooser.
- PCManFM showed `REFURBUSB` under Places and its single `tinycore.iso`
  (45.3 MiB free of 63.9 MiB). The existing udisks2/gvfs mounting path is
  unchanged.

**Native applications**:

- Mousepad opened `~/Downloads/notes.txt` and displayed `r19.6 native notes`.
- PCManFM opened `~/Downloads` and listed `notes.txt`, `phones.txt` and
  `tinycore.iso`; it opened `REFURBUSB` as above. It prints pre-existing
  GIO/GTK warnings to the terminal, as before, but works.
- The launcher opened from its taskbar mark and listed 26 installed
  applications, including Boxes. Searching `popsicle` found **USB Flasher**
  (Popsicle's launcher entry); selecting it launched Popsicle's **Choose an
  Image** window without a terminal. So the Flatpak entries are integrated in
  the desktop launcher and start without the command line.

**Memory and startup impact**:

- No portal unit or process is active before a Flatpak uses a portal; the idle
  service count stays at 7 and the boot path is unchanged.
- After a Flatpak file dialog has been used, the portal services stay in the
  session: measured RSS was 7.8 MB (document portal), 7.3 MB
  (permission store), 19.3 MB (xdg-desktop-portal), 52.1 MB (GTK backend) and
  6.4 MB (wlroots backend), about 93 MB together.
- With Text Editor open after the portal had run, `free -m` showed used 723 MB,
  available 1244 MB of 1967 MB (baseline before Flatpak: 460 MB used, 1507 MB
  available); 17 user services were running (7 baseline plus Flatpak portal/
  session helper, gvfs units and the five portal processes). 2 GB remains
  suitable; the portal stack costs only memory while used and starts on demand.

## Known limitations and what is not tested

- **No physical hardware testing.** The owner still needs to confirm on real
  machines before this is stable.
- **The App Store Install button was not exercised again in this round.**
  Flathub downloads inside the QEMU guest were too slow to wait for, so the
  Flatpak refs were fetched on the build host and placed in the installed
  system's Flatpak installation. The store, its Flatpak plugin and the
  password-free polkit rules are unchanged from r19.5; r15 and r18.3 verified
  store installs, and this round changes none of those paths. A fresh install
  through the store on real hardware remains to be confirmed by the owner.
- **Boxes VM creation and start were not tested** beyond the enabled Create
  button: QEMU here has no KVM.
- **ScreenCast/Screenshot backends** were configured (`wlr`) and the wlr
  backend started, but screen sharing/screenshot capture was not driven in
  this round.
- **The live ISO** was checked for portal availability and document-portal
  start, not with a Flatpak application installed in the live session.
- **Popsicle's GLib-CRITICAL log warning** is present but non-blocking, as
  noted above.
- **No in-place upgrade:** the installer erases the chosen disk. r19.5 remains
  the rollback release.

## Release

- Tag: `v0.3.0-r19.6` (prerelease, not latest).
- Asset: `reawakening-os-0.3.0-r19.6-amd64.iso` (1,413,529,600 bytes).
- SHA256: `eb9b50328a7b30171f044cae68143e5edf31caa935a486da2292c6b514052ba0`.
- Recorded in `releases/0.3.0-r19.6-flatpak-files.sha256`.

## New dependencies

None. `xdg-desktop-portal`, `xdg-desktop-portal-gtk`,
`xdg-desktop-portal-wlr`, `flatpak`, `fuse3` and setuid `fusermount3` were
already in r19.5.
