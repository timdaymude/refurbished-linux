# Round 18.1 — the regressions found on Craig

Round 18.1 is the corrective round after the owner used r18 on Craig, the Acer
Chromebook with 2 GB of RAM. It fixes the five confirmed regressions, removes the
first-login announcement, and adds the four desktop conveniences that were asked
for. Nothing else was redesigned: the wallpapers, the graphical GRUB menu, the
Calamares installer, Brave, the Flatpak store, APT and manual updates, Cockpit,
the desktop shortcuts, Bluetooth pairing, the clock choice, labwc snapping, the
Rust shell, multi-monitor support and the audio/USB/Wi-Fi stack are r18's, with
only the changes described here.

| | |
|---|---|
| Image | `reawakening-os-0.3.0-r18.1-amd64.iso` |
| Size | 1,317,634,048 bytes |
| SHA256 | `8c982096f7e146857dfa6d7d17bb270bec93977bb3c15f8358e32bfd18f7a32a` |
| Rollback | r18, r17.2 and every earlier release stay published |
| Branch | `refurb/0.3` |
| Release | <https://github.com/timdaymude/refurbished-linux/releases/tag/v0.3.0-r18.1> |

## 1. The taskbar stays centred and uses compact icons

r18 centred the group once, but every open window added a wide, titled chip and
pushed the group left. Now:

- one **icon per application**, grouped by `app_id`, not one chip per window;
- the launcher, the pinned applications and the running applications are a
  single group, drawn in the middle of the screen;
- a small **pip** sits under each running application, and the active
  application gets the accent block and a wider underline;
- centring is computed from the full screen width and clamped so the group can
  never reach the clock and status cluster — the old code centred inside the
  remaining space, which put the group half a tray-width to the left;
- Settings → Appearance still offers **Center** and **Left**, applied at once
  and remembered in `~/.config/reawakening/taskbar`;
- each monitor keeps its own bar and its own window list; only the alignment is
  shared.

Code: `shell/refurb-shell/src/ui/bar.rs` (`running_pip`, `glyph_for_app_id`,
the clamped offset).

## 2. The first-login security announcement is gone

`refurb-session` no longer posts the "security updates are new" notice. Nothing
announces ordinary built-in behaviour. The controls stay in Settings → Updates,
and the documentation still explains the feature.

What remains is the message that earns its place: when Debian writes
`/var/run/reboot-required` after a real install, the shell shows once — keyed to
the file's modification time, so it does not return on every poll —

> **Security updates installed**
> A restart is recommended to finish applying updates. Restart whenever you're
> ready.

for about five seconds. Settings → Updates keeps a quiet "restart recommended"
line as well, so the recommendation is not lost.

## 3. Completely unattended security updates

The policy from r18 is kept: Debian's own `unattended-upgrades`, security archive
only, no feature upgrades, no dependency pruning, no automatic reboot, no
progress window, no password and no confirmation; a package-manager lock queues
instead of failing. The daily timer (`apt-daily-upgrade.timer`) is enabled with
`Persistent=true` and `WakeSystem=false`, so a missed run happens at the next
boot and the machine is never woken for it. Settings → Updates still has the
on/off switch and the manual updater for everything else.

New in r18.1: the service was **actually run on the live image** (see *Verified*
below), not just inspected.

## 4. Notifications expire after five seconds

The Bluetooth "A68Pro Connected" bubble stayed until it was clicked because
**mako never read this image's configuration at all**, and because that
configuration could not have loaded even if it had:

1. mako 1.10 reads only `$HOME/.config/mako/config` (or `~/.mako/config`).
   There is no `/etc/xdg` path, so the file shipped in r18 was dead. The
   notification in r18 was drawn in mako's **default blue**, which is how the
   mistake was found.
2. The shipped file also contained `max-icon-size=0`, below mako's minimum of 1.
   mako rejects the **whole file** on one invalid value: `makoctl reload`
   answered `Unable to parse configuration file`. One bad key disabled the
   five-second policy as thoroughly as a missing file.

Now `/etc/xdg/mako/config` is the template, `0500-session` copies it to every
home and to `/etc/skel`, and `max-icon-size` is `1`. `ignore-timeout=1` with
`default-timeout=5000` makes five seconds a **ceiling**, so a client that asks
for "never expire" — which is exactly what blueman sends — still disappears.
Clicking a notification dismisses it sooner; the timeout is presentation only
and has no effect on the Bluetooth connection.

## 5. Bluetooth reconnection

BlueZ was refusing the earbuds' stale pairing and never retrying:

- `JustWorksRepairing=always` lets a re-pair replace a stale key instead of
  failing;
- `AutoEnable=true` brings the adapter up without the manager;
- `ReconnectAttempts=7` and `ReconnectIntervals=1,2,4,8,16,32,64` retry a
  device that comes back into range;
- the shell's pair/trust/connect sequence is now strictly sequential, with one
  disconnect and a retry, and **no code deletes a pairing** — the workaround the
  owner was forced to use is no longer needed by the system itself.

`0950-bluetooth.hook.chroot` edits the packaged `main.conf` idempotently, in the
correct sections.

Honest status: **not verified on Bluetooth hardware.** No adapter or earbuds were
available here; this is configuration inspection plus a check that the hook
produces one `[General]` and one `[Policy]` section against the real Debian
`main.conf`.

## 6. Jellyfin audio delay in Brave

Root cause found in the session manager, not in Brave or Jellyfin: WirePlumber
0.5 no longer honours `node.suspend-on-idle=false`, so the analog/HiFi speaker
sink suspended when idle and Brave's first audio frame waited for the resume.
The fix adds the property 0.5 does honour:

```
session.suspend-timeout-seconds = 0
```

for the built-in outputs, keeping the older properties for other versions. This
explains why YouTube (which starts audio with the page) was fine, why Jellyfin
Media Player (which holds the device open) was fine, and why only a browser
playing a Jellyfin stream — picture first, audio after a pause — went silent.

**Jellyfin Media Player stays installed.** There is no Jellyfin server here to
retest Brave playback against, and removing the working fallback before the
browser path is confirmed would repeat the mistake this round is correcting.

## 7. 12-hour time by default

A new account starts at 12-hour time ("9:30 PM"). Settings → Appearance still
offers 24-hour, the change applies immediately, the choice is saved in
`~/.config/reawakening/clock-format`, and an existing saved value always wins.

## 8. Archives from the file manager

The intent was four menu entries: Extract Here, Extract to Folder, Open Archive,
Compress to ZIP. The first implementation shipped four DES-EMA action files and
they never appeared. The reason is structural, and worth recording:

- **PCManFM 1.4 no longer loads custom context-menu actions.** Neither
  `pcmanfm` nor `libfm-gtk3` references libfm's `fm_action` API; the four files
  were inert. The "Set as Desktop Wallpaper" item seen on a picture is PCManFM's
  own, not ours.
- PCManFM still has libfm's built-in archive menu. libfm reads the commands for
  **Compress…**, **Extract Here** and **Extract To…** from
  `/usr/share/libfm/archivers.list`.

So the fix routes those native entries through this image's tested helper,
`/usr/lib/refurb/refurb-archive`, by prepending a `[refurb-archive]` group to
that list (`0955-libfm-archiver.hook.chroot`, plus a `/usr/local/bin` link). The
menu stays PCManFM's; nothing is patched.

- **Compress…** creates a ZIP beside each selected item, in one click. This is
  the requested "Compress to ZIP"; the label is libfm's.
- **Extract Here** unpacks beside the archive.
- **Extract To…** asks for a folder and unpacks into it.
- **Open Archive** is the default handler: `xarchiver` opens archives on
  double-click and is listed as "Xarchiver" in Open With. Only xarchiver's own
  create dialog is bypassed, because its format list is empty in this build.

Safety, unchanged from the tested helper: every archive is unpacked into a
private temporary directory first, bsdtar rejects absolute paths and `..`
components, and an existing file is never overwritten — the incoming item gets
` (2)`, ` (3)`. ZIP, TAR, TAR.GZ/BZ2/XZ, 7z and the formats libarchive reads are
supported; creation writes ZIP. No background service.

The four dead action files were removed, and `0955` deletes them from a reused
build root as well, so a rebuilt image cannot carry them forward.

## 9. A Notepad-style text editor

Mousepad ships as **Text Editor** (the packaged desktop entry is edited in place,
so there is exactly one menu entry), `.txt` opens in it through
`/etc/xdg/mimeapps.list`, and Right-click → New → Text Document on the desktop
creates a uniquely named file and immediately enters rename mode; double-click
opens it in Text Editor. The same template appears in PCManFM's Create New menu
through `~/Templates`. Ordinary files need no privileges; protected files keep
normal Linux permissions.

## Verified on this image

Automated:

- `cargo test` — **60 passed, 0 failed**.
- `scripts/check-config.sh` — **all checks passed**, including the rewritten
  r18.1 group: compact icons and the pip, the mako timeout plus the per-home
  copy and the valid `max-icon-size`, no announcement, BlueZ policy, WirePlumber
  0.5, 12-hour default, the file manager's archive entries wired to the helper,
  and Text Editor/New Text Document.

Virtual machine, from the shipped ISO (BIOS optical boot, QEMU, 1280×800):

- desktop reached; taskbar group centred on the full screen width with the
  launcher, Brave and Files (screenshot `screenshots/r18-1-desktop.png`);
- Right-click → **New → Text Document** created a file on the desktop in inline
  rename mode (`screenshots/r18-1-new-text-document.png`); after Enter, the icon
  kept `New Text Document.txt`, and double-clicking it opened **Text Editor**
  with that file (`screenshots/r18-1-text-editor.png`);
- launcher opens and lists 24 applications
  (`screenshots/r18-1-launcher.png`);
- `sudo systemctl start apt-daily-upgrade.service` — the unattended path — ran to
  `status=0/SUCCESS` with no prompt, no password beyond the test command and no
  window; `/var/log/unattended-upgrades/unattended-upgrades.log` shows the
  policy loaded (`Allowed origins are: … label=Debian-Security …`) and
  `No packages found that can be upgraded unattended and no pending
  auto-removals`. So the mechanism works, but **no patch was installed because
  none was offered that day**, and that is the honest limit of the result
  (`screenshots/r18-1-unattended-upgrades.png`);
- `notify-send -a Blueman -t 0` — the exact "never expire" case — appeared in
  the dark/teal style at 2 s, was gone at 8 s, and `makoctl list` was empty
  (`screenshots/r18-1-notification.png`);
- Right-click a folder → **Compress…** produced `Documents.zip` and the
  "ZIP created" notification (`screenshots/r18-1-archive-compress.png`);
- Right-click that ZIP → **Extract Here** produced `Documents (2)` instead of
  overwriting `Documents`, with the "Archive extracted" notification
  (`screenshots/r18-1-archive-extract.png`);
- the shipped squashfs was opened and read back: mako config in every home and
  in skel with `max-icon-size=1`, `archivers.list` starting with
  `[refurb-archive]`, the `/usr/local/bin` link, no archive action files left,
  `application/zip=xarchiver.desktop` in the system mimeapps.

## Not verified, and why

- **Bluetooth reconnection** — no Bluetooth hardware. The BlueZ policy and the
  sequential pair/trust/connect code are inspected, not exercised. This is the
  one fix that most needs a real test on Craig.
- **Jellyfin through Brave** — no Jellyfin server and no network account for
  one. The WirePlumber property is the identified cause and is checked
  statically; the audible result needs the owner.
- **An actual security patch install** — the service ran unattended and found
  nothing to install on this date; no package was upgraded, so "a patch
  installs" still rests on Debian's own machinery plus this run of it, not on a
  watched upgrade.
- **The first launch of Mousepad is slow on 2 GB.** Double-clicking the new text
  file appeared to do nothing for several seconds; the editor then opened with
  the file (`screenshots/r18-1-text-editor.png`). Worth watching on Craig.
- **Open Archive by double-click** — xarchiver is installed, opens a ZIP
  correctly when invoked directly, and is set as the archive default; the
  double-click itself was not re-checked after the default was written.
- **Multi-monitor taskbar** — the bar is per-monitor in code and r18's
  multi-monitor behaviour is untouched, but no second display was attached here.
  The owner's r18 result (extended desktop, HDMI disconnect) stands.

## Files changed

Shell: `ui/bar.rs`, `prefs.rs`, `system.rs`, `session/mod.rs`, `desktop.rs`,
`ui/mod.rs`, `ui/deskicons.rs`.

Image: `etc/xdg/mako/config`, `usr/bin/refurb-session` (announcement removed),
`etc/wireplumber/.../51-refurb-audio.conf`, new
`hooks/normal/0950-bluetooth.hook.chroot`, `0955-libfm-archiver.hook.chroot`,
`0960-desktop-apps.hook.chroot`, `usr/lib/refurb/refurb-archive`,
`0500-session.hook.chroot`, the desktop package list (xarchiver,
libarchive-tools, zip, unzip, mousepad), and `scripts/check-config.sh`.
