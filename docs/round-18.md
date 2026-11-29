# Round 18 — security updates, a centred taskbar, snapping, Right Alt

Round 18 is five changes asked for after living with r17.2, and nothing else. It
was built fresh from r17.2's source; no earlier r18 work was reused.

| | |
|---|---|
| Image | `reawakening-os-0.3.0-r18-amd64.iso` |
| Size | 1,293,287,424 bytes |
| SHA256 | `7139cec308dc7a9f2294fed932cc55bf11917573efcb102e019423bb41954bd0` |
| Rollback | r17.2 and every earlier release stay published |
| Branch | `refurb/0.3` |
| Release | <https://github.com/timdaymude/refurbished-linux/releases/tag/v0.3.0-r18> |

The wallpapers, the graphical GRUB menu, the Calamares installer and the live
installer shortcut, the desktop shortcuts, the 12/24-hour clock, the
multi-monitor bar, the app store, Brave, Jellyfin, Cockpit, Wi-Fi, Bluetooth and
audio are untouched: no code behind them changed in this round.

## 1. Debian security patches install on their own

Until r17.2 the image deliberately masked `apt-daily-upgrade.timer`,
`apt-daily-upgrade.service` and `unattended-upgrades.service`; every update,
security included, waited for Settings → Updates. That is now reversed for
**security patches only**:

- `unattended-upgrades` is in the base package list.
- `51-refurb-security` sets the policy: `Unattended-Upgrade::Origins-Pattern`
  contains nothing but Debian's security archive (`label=Debian-Security`), so a
  feature upgrade still waits for the user. `Automatic-Reboot` and
  `Automatic-Reboot-WithUsers` are `false`, `Install-OnShutdown` is `false`, and
  dependency pruning is off: the patches themselves are the only thing added.
- `99-refurb` turns the daily run on (`APT::Periodic::Unattended-Upgrade "1"`)
  and sets `DPkg::Lock::Timeout "600"`, so a security install that lands while
  the user is in the store queues behind it instead of failing.
- The three masks are gone from `0200-no-background-work`. Because a leftover
  `/dev/null` mask in an upgraded rootfs beats `systemctl enable`, both `0200`
  and the final `0900-keyboard` hook now delete exactly those three links, and
  `apt-daily-upgrade.timer` is enabled with `WakeSystem=false` and
  `Persistent=true` — a missed run happens at the next boot, never by waking the
  machine.
- The cost on a 2 GB machine is a short-lived process once a day: Debian's own
  timer, no resident daemon.
- Settings → Updates gained an **Automatic security updates** button that reads
  "On · security patches install" or "Off · security patches wait". It calls
  `sudo -n /usr/lib/refurb/refurb-update --security-auto-on|--security-auto-off`,
  which writes `/etc/apt/apt.conf.d/99-refurb-security-auto`. apt reads that
  directory in file-name order, so this file is the last word on the periodic
  setting while the security-only policy stays in place either way.
- `Unattended-Upgrade::Automatic-Reboot` being off does not mean nothing ever
  needs a restart: Debian writes `/var/run/reboot-required`. Settings → Updates
  shows one quiet line, "Restart recommended: an installed update needs a fresh
  boot to finish", and never acts on it.
- A machine that predates the switch is told once, in plain words, by a
  notification from `refurb-session` ("Security updates now install
  automatically … you can turn this off in Settings → Updates"), instead of
  changing behaviour silently.
- The manual updater — Check for updates, Install updates — is unchanged and is
  still how everything that is not a security patch is installed.

## 2. A centred taskbar

The bar draws its application group — the launcher, the pinned applications and
the window chips — in the middle of the screen by default, as Windows 11 does;
the clock, tray and gear stay at the right edge. Settings → Appearance has
**Center** and **Left**, applied the moment they are pressed and remembered in
`~/.config/reawakening/taskbar`.

Centring needs the width of the whole group, so the bar measures it before
drawing any of it; window chips that would not fit are dropped, exactly as
before. Every monitor's bar reads the same setting, and window chips stay
per-monitor.

## 3. Snapping you can actually hit

labwc already snapped to the left and right halves and maximised at the top —
but only when the pointer ended within **one pixel** of the edge, so in practice
it almost never triggered. `rc.xml` now carries labwc's own snapping settings:

- `range` 24 px, a target the pointer can reach;
- the preview overlay appears after 100 ms instead of 500 ms;
- `topMaximize` stays on, so the top edge still maximises.

The left/right halves, the maximise behaviour and every keyboard shortcut are
labwc's existing ones, unchanged.

## 4. Right Alt as the Super key

Keyboards without a Windows key can now use Right Alt for the launcher and every
window shortcut. Settings → Keyboard offers **Windows key** (the default) and
**Right Alt**.

The remap is an XKB option, not a second set of shortcuts:

- `usr/share/X11/xkb/symbols/refurb` declares `ralt_super`, mapping `<RALT>` to
  `Super_L` and `modifier_map Mod4`, which is what labwc's `W-` keybinds match;
- `0900-keyboard.hook.chroot` registers `option:refurb:ralt_super` in the evdev
  rules, which is how xkbcommon resolves `XKB_DEFAULT_OPTIONS`;
- `refurb-session` reads the saved preference and exports
  `XKB_DEFAULT_OPTIONS=refurb:ralt_super` before labwc starts.

Only Right Alt changes. Left Alt keeps Mod1, so Alt+Tab, Alt+F4 and Alt+Z
dictation are untouched. Because Right Alt is AltGr on many layouts, choosing it
shows a warning that characters such as `@` or `€` may stop working, and the
page says plainly that the keyboard map is built at session start, so a sign-out
and back in is needed; the preference itself is remembered.

## 5. "Desktop Preferences" no longer lies

`pcmanfm --desktop-pref` expects PCManFM itself to be drawing the desktop, which
Reawakening never does — the shell draws the wallpaper, icons and right-click
menu — so the entry could only ever answer "Desktop manager is not active". A
local override, `/usr/local/share/applications/pcmanfm-desktop-pref.desktop`
with `NoDisplay=true`, shadows the packaged entry (local share comes first in
`XDG_DATA_DIRS`). PCManFM is not removed: the file manager, desktop folders,
files, "Set as Desktop Wallpaper" and the settings panel all keep working.

## 6. The build no longer ships a stale shell

The first r18 image carried r17.2's `refurb-shell` binary because a `.deb` from
the previous build satisfied `configure`, which looks exactly like "the new
settings do not work". `scripts/mkiso.sh` now rebuilds the package whenever
anything under `shell/refurb-shell/src` (or `Cargo.toml`) is newer than the
`.deb`.

## Verified

- The **shipped ISO**, not just the build tree, was opened: `filesystem.squashfs`
  was extracted from it and the corrected Welcome text, the security policy and
  a `refurb-shell` binary containing the new Settings strings were read back.
- **UEFI USB boot of this image** (emulated EHCI stick under OVMF): branded menu,
  Linux started, live desktop with the wallpaper, the Welcome window and the
  one-time security notification (`screenshots/r18-usb-desktop.png`). This is
  the r17.2 path, still working.
- **UEFI optical boot** and **BIOS boot** of this image both reached the
  Reawakening login prompt on `ttyS0`, with Cockpit listening.
- **Settings → Updates** on this image: the new text, the manual buttons and the
  "On · security patches install" state; pressing it switched to "Off · security
  patches wait" and logged "Automatic security updates are off", so the sudo
  helper and the written policy file work end to end
  (`screenshots/r18-settings-updates.png`,
  `screenshots/r18-security-toggle-off.png`).
- **Settings → Appearance**: Center/Left; pressing Left moved the whole
  application group to the left edge immediately, and the wallpapers and clock
  settings are unchanged (`screenshots/r18-settings-appearance.png`,
  `screenshots/r18-taskbar-left.png`).
- **Settings → Keyboard**: Windows key / Right Alt; choosing Right Alt shows the
  AltGr warning and the sign-out explanation
  (`screenshots/r18-keyboard-right-alt.png`).
- `cargo test`: **60 passed, 0 failed**.
- `scripts/check-config.sh`: **all checks passed**, including the new r18 group
  (security-only origins with no reboot, the timer enabled and unmasked, the
  setting wired to the helper, `unattended-upgrades` installed, centred/left
  taskbar, snapping range, the XKB option reaching the session, and Desktop
  Preferences hidden while PCManFM still ships). One assertion in that group was
  wrong on the way in — it treated the hook's stale-mask cleanup loop, which
  names `unattended-upgrades.service` on purpose, as a mask — and was rewritten
  to read only the units passed to `mask()`.

## What this does not prove

- **The security timer never ran.** The test guest has no network and no day has
  passed; the policy, the timer unit and the switch were verified as
  configuration and by pressing the button, not by watching a patch install.
- **Snapping and the Super-key remap were not driven.** No
  pointer-drag-to-edge test and no sign-out/back-in cycle were performed in
  QEMU. The snapping values and the XKB option are checked statically by
  `check-config.sh`, the Keyboard and Appearance pages render and respond, but
  the felt behaviour is the owner's test.
- **The one-time notice appears on every live boot**, because a live session
  starts with a fresh home; on an installed system it appears once.
- **No clean install was done this round**, so installed disk usage is not
  measured, and the Calamares path was not re-run. The installer itself is
  unchanged from r17.2, whose install was verified.
- **Craig's Chromebook and a second physical monitor** remain untested. The USB
  fixes are r17.2's, unchanged.
