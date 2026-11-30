# Round 18.3 — the password that was never asked

Round 18.3 is the corrective round after the owner used r18.2 on Craig, the Acer
Chromebook with 2 GB of RAM. Three things were reported: the administrator
password dialog in Settings → Remote closing before it could be used, the App
Store not installing VLC, and Bluetooth earbuds that were still far too loud at
5 %.

Two of the three turned out to be **one broken file**. The third is a
configuration decision that was missing from the Bluetooth path, and it cannot
be confirmed without the earbuds themselves.

Nothing was redesigned. The bootloader, the installer, the wallpapers, the
12-hour clock, automatic security updates, the five-second notifications,
archive handling, Mousepad, the taskbar, the keyboard-focus fix, desktop file
management, multi-monitor support, Jellyfin Media Player, Brave and the rest of
the Rust shell are r18.2's, with only the changes described below.

| | |
|---|---|
| Image | `reawakening-os-0.3.0-r18.3-amd64.iso` |
| Size | 1,339,555,840 bytes |
| SHA256 | `b17e4e06348e9c288467009d5515720d6b44253d32d18a0a3b09829d82a2790f` |
| Rollback | r18.2, r18.1 and every earlier release stay published |
| Branch | `refurb/0.3` |
| Release | <https://github.com/timdaymude/refurbished-linux/releases/tag/v0.3.0-r18.3> |

## 1 and 2. One file explains both the dialog and the App Store

### What the owner saw

Clicking **Allow access from this network** opened an administrator
authentication dialog that vanished almost immediately, and Cockpit network
access stayed off. In the App Store, VLC stopped at *Preparing…* and never
progressed. Neither the settings panel nor the store said why.

### What the running r18.2 image said

The published r18.2 ISO was booted in QEMU (SeaBIOS, 2 GB, 1280×800) and the
workflow was driven directly. From a terminal in that session:

```
refurb@reawakening-pc:~$ pkexec /usr/lib/refurb/refurb-cockpit on
Error executing command as another user: Not authorized
This incident has been reported.
```

The dialog had appeared, and it was already over: it showed *"Your
authentication attempt was unsuccessful. Please try again."* while `pkexec` had
exited. The system journal named the same moment:

```
polkitd[969]: Operator of unix-session:1 FAILED to authenticate to gain
              authorization for action org.reawakening.cockpit.remote for
              unix-process:1573:50170 [/bin/bash] (owned by unix-user:refurb)
pkexec[1823]: refurb: Error executing command as another user: Not authorized
              [USER=root] [TTY=/dev/pts/0] [COMMAND=/usr/lib/refurb/refurb-cockpit on]
```

No password was ever requested, because authentication was refused before the
agent could ask for one. The mode of the helper that performs it explains why:

```
-rwsr-xr-x root root /usr/bin/pkexec
-rwsr-xr-x root root /usr/bin/sudo
-rwxr-xr-x root root /usr/lib/polkit-1/polkit-agent-helper-1   <- no setuid
```

`polkit-agent-helper-1` runs PAM on behalf of polkitd. Without the setuid bit it
runs as the desktop user, cannot read `/etc/shadow`, and fails immediately for
any account with a password. Cockpit's dialog, `pkexec`, and every Flatpak
install that needs `org.freedesktop.Flatpak.app-install` all go through that
one helper — which is why one missing mode produced two unrelated-looking
reports.

### Why the bit was missing

It was not a package problem. Debian sets the mode itself, in the package's own
maintainer script:

```
polkitd.postinst:  set_perms root root 4755 /usr/lib/polkit-1/polkit-agent-helper-1
fuse3.postinst:    chmod 4755 /usr/bin/fusermount3
```

This image is built without root (`unshare -r`, `--force-not-root`, a chown
shim), and in that environment a postinst's `chmod 4755` does not survive. The
build already knew this and restored the bits by hand — from a list written for
sudo and su, which never gained the two helpers added in later rounds.

### The fix

One shared, self-verifying list, `scripts/setuid-restore.sh`, is now the only
place that knows these modes. `mkiso.sh` applies it in the chroot stage and
again immediately before the squashfs is created, then runs it with `--verify`,
so a wrong mode **fails the build** instead of shipping a desktop whose
password dialogs cannot work. The list names:

| Mode | Files |
|---|---|
| 4755 | `sudo`, `su`, `passwd`, `chsh`, `chfn`, `newgrp`, `gpasswd`, `mount`, `umount`, `pkexec`, `fusermount3`, `dbus-daemon-launch-helper`, `polkit-1/polkit-agent-helper-1` |
| 2755 | `unix_chkpwd`, `openssh/ssh-keysign` |

`scripts/check-config.sh` gained an r18.3 group that fails if the list stops
naming the polkit helper or `fusermount3`, if the build stops calling it, or if
the Cockpit action stops being an `auth_admin` action run through `pkexec`.

### Flatpak needed a second bit

`fusermount3` was missing for exactly the same reason, and it is not cosmetic:
Flatpak mounts the runtime through a FUSE filesystem called revokefs. With the
bit missing, an install on r18.2 reports

```
Warning: Could not unmount revokefs-fuse filesystem at
         /var/tmp/flatpak-cache-…: Child process exited with code 1
```

which is the same failure that stops an installed application from running. Both
helpers are restored together now.

### What the store does after the fix

With polkit working, the install is no longer refused. Pressing **Install** on
VLC's page now starts a real transaction, and `flatpak-system-helper` pulls and
installs the runtimes VLC needs — the step that never began on r18.2. The
*Preparing…* state was the refused request (the store had nothing to report
because authentication had already failed), not a catalogue or download
problem, and it is gone.

What remains is space. The live overlay is a fraction of RAM — 987 MB at 2 GB,
2.0 GB at 4 GB — and VLC plus `org.kde.Platform` is about 1.5 GB. At 4 GB the
store stopped with *Not enough disk space for operation* and 503 MB still free.
That is the live-medium limit already in `docs/limitations.md`, and it is now
the only thing between the Install button and VLC on a live boot; an installed
system has the disk space.

## 3. Bluetooth earbuds that stayed loud at 5 %

### What the report itself proves

The owner's description is precise: the **system** volume at about 5 % was still
extremely loud, the volume keys therefore had almost no useful range, but
**reducing the player's own volume worked**. Application volume is applied by
PipeWire in software; the sink volume was not reaching the output at all.

That is the signature of AVRCP *absolute* volume. With
`bluez5.enable-hw-volume` at its default, PipeWire sends the sink volume to the
earbuds as a device volume step and keeps its own gain at 1.0. What that step
means is up to the device: many earbuds quantise it coarsely or ignore it, so
5 % sounds like full scale while an application's own volume still works.

### The change

`/etc/wireplumber/wireplumber.conf.d/52-refurb-bluetooth.conf` turns the
property off for Bluetooth monitors:

```
monitor.bluez.properties = {
  bluez5.enable-hw-volume = false
}
```

The sink volume is then applied by PipeWire, in software, exactly as
`51-refurb-audio.conf` already does for the built-in codec with
`api.alsa.soft-mixer = true`. Nothing is capped, nothing is amplified, and mute
keeps working; the earbuds keep whatever level their own buttons set.
Reconnection, the codec choice and every ALSA rule are untouched.

The property name is not a guess: `libspa-bluez5.so` in this image exports
`bluez5.enable-hw-volume`, and WirePlumber 0.5 reads the `monitor.bluez.properties`
section.

**This one is not proved.** No Bluetooth radio exists in the build environment,
so the change is configuration-verified only: WirePlumber starts with the rule
loaded and the built-in output behaves exactly as before. Whether Craig's
earbuds now track the bar has to be answered on Craig.

## Tests

### Automated

- `cargo test` in `shell/refurb-shell`: **not re-run**. No Rust changed in this
  round — the shell binary is r18.2's, repackaged — and cargo is not installed in
  this build session. The last recorded run is r18.2's **73 passed, 0 failed**
  (`docs/releases.md`).
- `./scripts/check-config.sh`: **all checks passed**, including the new r18.3
  group.
- `scripts/setuid-restore.sh <rootfs> --verify` is part of the build and passes
  on the finished tree.

### Image

Built with `RELEASE=r18.3 ./scripts/mkiso.sh configure squashfs iso`.

### QEMU acceptance, from the shipped ISO

Booted `reawakening-os-0.3.0-r18.3-amd64.iso` from a virtual optical drive
(SeaBIOS, 1280×800) and drove it directly.

- **The modes are in the image.** `ls -l /usr/bin/fusermount3
  /usr/lib/polkit-1/polkit-agent-helper-1 /usr/bin/sudo` prints `-rwsr-xr-x` for
  all three, and `scripts/setuid-restore.sh --verify` passes against the built
  rootfs as part of the build.
- **The dialog stays.** Settings → Remote opened the administrator dialog with
  the password field focused; it stayed open while the password was typed, the
  password was accepted, and the panel switched to
  `Remote access: ENABLED … password: set`. `pkexec /usr/lib/refurb/refurb-cockpit
  status` answers without `Not authorized`.
- **The store's install runs.** With the store open, searching `vlc` returns
  Flathub's VLC and its page offers Install. Pressing Install no longer fails:
  the system journal shows `flatpak-system-helper` pulling and installing the
  four refs VLC needs (`org.freedesktop.Platform.GL.default` in both
  `25.08` and `25.08-extra`, `org.freedesktop.Platform.codecs-extra`,
  `org.kde.KStyle.Adwaita`, `org.kde.Platform.Locale`), which is the transaction
  that never started on r18.2.
- **The live overlay is the limit, and it says so.** At 2 GB the overlay is
  987 MB; at 4 GB it is 2.0 GB and 503 MB were still free when the store
  stopped with *Not enough disk space for operation*. VLC plus
  `org.kde.Platform` is about 1.5 GB, so the live medium cannot hold it. That is
  the live-medium limit in `docs/limitations.md`, not an authorization
  failure — and it is now the only thing in the way.
- **WirePlumber loads the new rule.** `spa-json-dump` on
  `/etc/wireplumber/wireplumber.conf.d/52-refurb-bluetooth.conf` prints exactly
  `{"monitor.bluez.properties": {"bluez5.enable-hw-volume": false}}`, and the
  session journal shows WirePlumber starting with no configuration error.

## Not verified

- **Bluetooth volume on real earbuds.** No radio in the build environment. The
  rule is in the image and loads; the audible result is Craig's to confirm.
- **Built-in speakers on Craig.** QEMU's `Dummy Output` exercises the software
  volume path, not the codec.
- **Cockpit's web login from another computer.** The live account has no
  password until one is set (`refurb-cockpit password`), and the test session
  ran on the live medium.
- **A complete install from the App Store's Install button.** The transaction
  starts, authenticates and installs the runtimes; the live overlay (987 MB at
  2 GB, 2.0 GB at 4 GB) cannot hold VLC plus its 367 MB platform, so the store
  stops with *Not enough disk space for operation*. The application's own
  deploy through that button needs an installed system, or an application whose
  runtime fits in the free space.
- **One more harness note.** In two test sessions the store was started from the
  serial console rather than from the desktop; there it printed *No App Data
  Found* and its window took about a minute to appear. Started the way the
desktop starts it, it listed the catalogue normally. Nothing in the image
  changed between those runs, so this is the harness, not a defect — but it is
  why the store's install could only be driven for minutes at a time.

## Files changed

- `scripts/setuid-restore.sh` (new) — the one list of setuid/setgid modes, with
  `--verify`.
- `scripts/mkiso.sh` — applies and verifies that list in both stages, replacing
  the partial inline list.
- `scripts/check-config.sh` — r18.3 group: setuid list, Cockpit action, Bluetooth
  volume rule.
- `distro/config/includes.chroot/etc/wireplumber/wireplumber.conf.d/52-refurb-bluetooth.conf`
  (new) — Bluetooth volume in software.
- Documentation: this file, `README.md`, `docs/releases.md`, `docs/limitations.md`,
  `releases/0.3.0-r18.3-…sha256`.
