# Round 19 — safety, stability, and the four workspaces

r18.8 answered the HP Pavilion question; this round acts on the answer and on
the r18.7 audit. It is the first round of the owner's update plan, and its phases
were kept independently testable: safety first (Cockpit, live account, disk
size, failure reporting), then stability (the launcher's memory, the ISO build,
Safe Graphics persistence), then the two approved desktop changes (the four
workspace boxes and a grabbable launcher scrollbar).

The image is `reawakening-os-0.3.0-r19-amd64.iso`, **1,399,652,352 bytes**,
SHA256 `e14284c8474563af45fd3bafd088486e397f05a2e76fda72a851366baca6e8fa`.

## What the owner's test of r18.8 changed

The laptop now boots. The Safe Graphics entry reaches the Reawakening desktop,
Intel graphics drives the display, and the session sits at about 687 MiB. That
turns r18.8's *probable* cause into a *confirmed* one: nouveau's early-userspace
initialisation on the 940MX was what stopped the boot, and blocking it is what
fixes it.

Two consequences for this round:

- **The installed system now follows the choice, not the hardware.** r18.8 wrote
  the blacklist into the installed GRUB whenever it detected a hybrid NVIDIA
  machine. That would disable the NVIDIA driver on hybrid laptops that work with
  it. Both installers now read the kernel command line instead: if the live
  session was started from "safe graphics" or the "recovery text console"
  (`module_blacklist=nouveau` present in `/proc/cmdline`), the installed menu
  keeps both parameters; a normal boot installs nothing. `nomodeset` is never
  carried over, because the desktop needs KMS and only the recovery entry sets
  it. Craig and Larry are untouched by a rule that no longer looks at hardware.
- **Craig, Larry and the HP still need physical acceptance.** Every boot in this
  document is QEMU. The installation path on the HP has not been run.

## Phase 1 — safety

### Cockpit can no longer be a passwordless door

The audit's combination was real: the live account has no password
(`passwd -d refurb`), it has passwordless sudo, Debian's PAM accepts an empty
password (`nullok`), and `refurb-cockpit on` puts a login page on the network.
Enabling remote access on the live medium therefore produced an unauthenticated
administrator login for the whole LAN.

Cockpit itself is unchanged, and so is its use on an installed system. Three
things are different:

- `/etc/cockpit/disallowed-users` ships `root` **and** `refurb`. Cockpit refuses
  the live account outright, even if a listener exists.
- `refurb-cockpit on` refuses when the account has no usable password, and says
  what to do instead (`refurb-cockpit password`, then `on`). The check is on
  `passwd -S`, so a locked account is refused too.
- Both installers rewrite that file to contain only `root`. The installed
  account has a real password and must be able to use Cockpit; root stays
  disallowed, which is Cockpit's own default.

Measured on the live medium (BIOS, serial console):

```
refurb has no password (status: NP), and Cockpit
logs in with the account's own password. ...
Set a password first, then enable remote access:
```

and `cat /etc/cockpit/disallowed-users` answers `root` and `refurb`.

### The live account cannot survive an install quietly

The terminal installer used to run `userdel -r refurb >/dev/null 2>&1 || true`.
A failure there left a passwordless administrator with passwordless sudo on the
installed system, and the installation carried on. It is now fatal, followed by
a lookup that proves the account is gone.

Calamares had the wider problem: `calamares-finalize` ended in `exit 0`
regardless of what happened. It now exits non-zero on anything that makes the
system unusable, and a new job runs after `removeuser`:

- `/usr/lib/refurb/calamares-verify` checks that the live account is gone, that
  no live-only sudoers file, installer or binary is installed, that an ordinary
  account exists, is in `sudo` and has a password, and that `/etc/fstab` has a
  root entry and `/boot` has an initramfs.
- `shellprocess@refurb-verify` runs it **after** `removeuser` and before
  `umount`. A non-zero exit fails the Calamares job, so the "finished" page is
  never shown for an installation that cannot be logged into.

Negative test (chrooted into the live tree, where all of those conditions are
wrong on purpose):

```
calamares-verify: the live account refurb still exists on the installed system
calamares-verify: /etc/sudoers.d/50-refurb-live is a live-only file ...
calamares-verify: no ordinary user account exists
calamares-verify: /etc/fstab has no root filesystem entry
calamares-verify: 6 problem(s); this installation is not usable as it stands.
exit 1
```

The positive path needs a real installation, which was not run this round.

### An undersized disk is refused before it is erased

The installer accepted 4 GiB, wiped the disk, and only then ran out of room. The
threshold is no longer a guess:

- The build records the real uncompressed size of the root filesystem in
  `/live/unpacked-size` (this image: **3,834,214,369 bytes**), written by
  `mksquashfs` from the tree it squashed.
- The installer requires that size plus 10 %, the 512 MiB ESP in UEFI mode, 2 GiB
  of space the user can actually use, and never less than 8 GiB.
- The check runs at target validation, before `wipefs`, `sfdisk` or any
  formatter.
- Calamares' partition module gets the same floor as `requiredStorage: 8`.

Measured on a 4 GiB virtio disk, BIOS, serial console:

```
refurb-install: /dev/vda (4G) is too small to hold Reawakening OS.
The installed system needs about 8 GB: ...
nothing was changed.
```

The first 512 bytes of that disk were still zero afterwards: no partition table,
no signature.

## Phase 2 — stability

### The launcher memory leak could not be reproduced

The audit reported about 8 MB lost per launcher cycle. It was measured against
the real rootfs with real labwc 0.8.3 (headless), toggling the launcher through
`refurb-shell --send launcher` and sampling the session process:

| | start | while open | after close | cycles 5→20 |
|---|---|---|---|---|
| 20 cycles | 53,284 kB | 63,792 kB | 56,928 kB | no change |
| 200 cycles | — | — | 56,744 kB | flat from ~cycle 10 |
| 60 launcher + quick-settings cycles | — | — | 56,840 kB | flat |

File descriptors and memfd counts stayed at 12/4. The +10.5 MB *while open* is
the two full-screen ARGB buffers, and it is returned on every close; the
+3.6 MB that stays after the first open is the one-time icon catalogue cache,
bounded by the number of installed apps.

So `create_buffer` → `ShmBuffer::drop` and `close_surface` are not leaking, and
**no code was changed for this item**. If the 8 MB figure came from watching RSS
during opens, that is the buffer pair, not a leak. Re-measuring on the HP or on
Craig, with the audit's own method, is the way to settle it.

### The ISO that is tested is the ISO that is built

`scripts/mkiso.sh`:

- `stage_iso` deletes `isolinux/`, `boot/`, `EFI/`, `boot-theme/` and the
  generated EFI images before it writes anything, so an earlier round's
  bootloader can no longer be shipped in a new image.
- Every required boot artifact is fatal: `grub-mkstandalone`, the x86_64-efi
  modules, the El Torito EFI image, the syslinux modules, `xorriso`.
  (`ALLOW_BIOS_ONLY=1` remains as an explicit escape hatch.)
- `stage_squashfs` clears `$ISODIR/live`, asserts exactly one kernel and one
  initrd, fails on `mksquashfs` error, and writes `/live/unpacked-size`.
- A new `verify_iso` reads the **produced** ISO before the checksum is written:
  both menus (including the embedded `BOOTX64.EFI`), all three syslinux LABELs,
  `/live` sizes against the staged files, kernel/initrd against the build tree,
  the unpacked size, both El Torito images and the isohybrid MBR. This round's
  build printed `verified: menus, boot images, kernel/initrd/squashfs and
  unpacked-size`.
- The bootstrap verifies the Debian archive when the toolbox has its keyring, and
  says so when it cannot.

This also caught a real trap while building this round: the `squashfs` stage
re-squashes `.build/rootfs`, and only `configure` installs the new shell and
copies `includes.chroot`. The first r19 image therefore shipped the previous
wheel's Cockpit and shell. The console test caught it (`refurb-cockpit on`
succeeded), the image was rebuilt through `configure`, and the test passes now.

### Safe Graphics carries into the installed system

See the top section. Both installers read `module_blacklist=nouveau` from
`/proc/cmdline` (in Calamares' chroot that is the live kernel's `/proc`) and, if
present, put `module_blacklist=nouveau modprobe.blacklist=nouveau` into the
installed `/etc/default/grub` before `update-grub`.

## Phase 3 — desktop

### Four workspace boxes

labwc 0.8.3 implements `ext-workspace-unstable-v1`, and the shell now binds it
(`session/ext_workspace.rs`, generated from the compositor's own protocol XML
with the pure-Rust `wayland-scanner` proc macro; no new build tool). `rc.xml`
declares four desktops, so all four exist at login, and `Super+1..4` plus
`Ctrl+Alt+Left/Right` switch between them.

The bar draws four unnumbered rectangles at the far-left end: 22×13, rounded,
active filled with the accent colour, a workspace holding windows filled with
the well colour and a small inner line, empty ones an outline, hover brightens
the border. They are always visible, including when all four are empty. The
centred taskbar keeps its centre; when the left side runs out of room, icons are
dropped rather than the group being pushed right. Tests assert the centre never
moves and the boxes never overlap the group.

Clicking a box calls the protocol's `activate()` for that workspace. Windows stay
on their workspace and switching does not restart anything; the bar repaints
once per protocol `done` event, with no polling and no helper daemon.

**Occupancy is derived, and the manual says so.** ext-workspace reports which
workspace is active but not which ones hold windows. The shell files each window
under the workspace that was showing when it appeared or when it was last
focused, so opening and closing are exact. A window moved with `SendToDesktop`
keeps its old box occupied until it is next focused on its new workspace. That
is the one case the indicator can be wrong, and it is stated in the limitations
rather than hidden.

Evidence in this round: the UEFI screenshot shows the four boxes at the far-left
with the first active and the others empty. The occupied state was driven in the
agent's headless labwc harness (a `foot` window opened on workspace 2 while
workspace 1 was showing marked box 2, and killing it returned the bar to a
byte-identical empty state). The literal mouse click, the keybinds, multiple
monitors and suspend/resume were not exercised here.

### Launcher scrollbar

The track and thumb went from 3 px to **11 px** (14 px strip reserved in the
layout, 28 px minimum thumb), which is a target a mouse or touchpad can grab.
Nothing else in the launcher changed: same grid, alphabetical order, Quick
Access, search, keyboard navigation, wheel/touchpad scrolling, Brave web apps and
pinning.

## Verified in this round

| What | How | Result |
|---|---|---|
| UEFI default boot | QEMU/OVMF, screenshot | desktop, four workspace boxes at the far-left |
| UEFI Safe Graphics boot | QEMU/OVMF, second entry | desktop, same bar (r18.8 path intact) |
| BIOS boot | QEMU/SeaBIOS, serial console | login prompt, live session reachable |
| Cockpit refuses the live account | live session | refusal text, status `NP` |
| Cockpit deny list | live session | `root`, `refurb` |
| 4 GiB disk refused | live session, virtio disk | "too small ... nothing was changed" |
| Disk untouched after refusal | host, first 512 bytes | all zero |
| Calamares verification fails loudly | chroot on the live tree | exit 1, six named problems |
| Shell builds and tests | `cargo build --release`, `cargo test` | 85 passed, 0 failed |
| ISO read-back | `verify_iso` in the build | menus, boot images, sizes, unpacked size |
| Config policy | `scripts/check-config.sh` | all groups, including the new r19 one |

## Not verified

- **The HP Pavilion install.** Safe Graphics reaches the desktop, but carrying
  the parameters into an installed GRUB is untested on the machine. Boot the
  installer from Safe Graphics, install, then check
  `grep module_blacklist /etc/default/grub` and reboot.
- **A clean Calamares install.** The new `calamares-verify` job, the rewritten
  deny list and the installed-menu patch need a real installation; the terminal
  installer's three changes were tested on the live medium.
- **Craig and Larry.** Nothing here targets them, but only they can confirm it.
- **The workspace click, keybinds, multi-monitor and suspend/resume.**
- **Ventoy and direct USB boot.** The ISO's menus are verified; the boot paths
  themselves are r18.7's and were not re-run.
- **The launcher leak** could not be reproduced, so it is not fixed; see above.

## Files changed

`distro/config/includes.chroot/usr/lib/refurb/{refurb-install,calamares-finalize,calamares-verify,refurb-cockpit}`,
`distro/config/includes.chroot/etc/{cockpit/disallowed-users,calamares/settings.conf,calamares/modules/partition.conf,calamares/modules/shellprocess@refurb-verify.conf,xdg/labwc/rc.xml}`,
`distro/config/hooks/normal/0500-session.hook.chroot`,
`shell/refurb-shell/{Cargo.toml,Cargo.lock,protocols/ext-workspace-v1.xml,src/session/ext_workspace.rs,src/session/mod.rs,src/ui/mod.rs,src/ui/bar.rs,src/ui/launcher.rs}`,
`scripts/{mkiso.sh,check-config.sh}`.
