# Round 19.1 — the Larry boot report: what the two images actually contain

**This round does not claim a fix.** The owner reports that r19 does not reach
the desktop on Larry (Lenovo IdeaPad Slim 3, Core i3-N305, Intel graphics) while
r18.7 does, with repeated `ACPI Error: AE_ALREADY_EXISTS` lines under
`\_SB.PC00.XHCI.RHUB` on screen. Before changing anything, both published images
were pulled apart and compared component by component. The result is below, and
it is the reason this round ships a *diagnostic* image instead of a guessed fix.

Larry's rollback is unchanged: release
[v0.3.0-r18.7](https://github.com/timdaymude/refurbished-linux/releases/tag/v0.3.0-r18.7),
ISO `1,388,429,312` bytes, sha256
`c1ff0f3198ac4110d2fe709b2059dfae9171d477e7563200c90cfcb15675b646`.
That release and r18.8 were not modified.

## How this was compared

Not from the source tree: from the two published ISO files.

| step | command |
| --- | --- |
| the published images | `curl -L` of the r18.7 and r19 release assets; the r19 download's own sha256 matched GitHub's digest |
| the file tree | `xorriso -indev … -find / -type f -exec lsdl` on both |
| the menus | the `/boot/grub/grub.cfg` and `/isolinux/isolinux.cfg` extracted from each ISO, `diff`ed |
| the kernel and initrd | `/live/vmlinuz` and `/live/initrd.img` extracted from each ISO |
| the installed system | `/live/filesystem.squashfs` extracted from each ISO and listed with `unsquashfs -ll`; the dpkg database read out of each with `unsquashfs -cat var/lib/dpkg/status` |
| the initramfs | both initrds parsed as cpio (they are stored uncompressed) and compared entry by entry |

## What is identical

| component | r18.7 | r19 | verdict |
| --- | --- | --- | --- |
| kernel binary | `6.12.118+deb13-amd64`, md5 `906ffe4b281088335e83dedb4f3cbcde` | the same bytes | **identical** |
| BIOS menu (`isolinux.cfg`) | 1,238 bytes | 1,787 bytes | every existing entry byte-identical; two entries added (safe graphics, recovery) |
| UEFI menu (`grub.cfg`) | 18,379 bytes | 19,580 bytes | every existing line identical except the ISO file name; two entries added |
| kernel command line, normal entry | `boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash` | the same string | **identical** |
| UEFI boot image (`EFI/BOOT/BOOTX64.EFI`) | 4,034,560 bytes | 4,034,560 bytes | same size, same embedded modules; the embedded menu differs only by the new entries |
| initrd | 48,197,610 bytes | 48,195,750 bytes | 863 cpio headers each; both carry `i915.ko`, `xhci-pci.ko`, `usb-storage.ko`, `overlay.ko` and the same 862 `/lib/modules/6.12.118+deb13-amd64` references |
| installed packages | 904 packages | 904 packages | **zero added, zero removed, zero version changes** |
| live-boot config (`/etc/live`, `/etc/initramfs-tools`, `/etc/modprobe.d`, `/etc/default/grub`) | — | — | same files, same sizes; only modification times differ |
| systemd units | 283 in `/usr/lib/systemd/system` | 283 | no differences |
| firmware packages | `firmware-intel-graphics`, `firmware-iwlwifi`, `firmware-brcm80211`, `firmware-linux*` … | the same versions | no firmware changed |
| ISO layout | 27 files | 28 files | the extra file is `/live/unpacked-size`, which only the installer reads |

Because the kernel binary, the command line and the initramfs are the same, the
ACPI lines on Larry **cannot be new in r19**: r18.7 boots the same kernel with
the same parameters on the same firmware, so any message r19 prints there was
printed by r18.7 too. They were scrolled past by a boot that continued.

## What differs in the image

Everything that differs between the two *published* images, with build noise
(sorted under the table) removed:

| file | r18.7 | r19 | what it is |
| --- | --- | --- | --- |
| `/boot/initrd.img-6.12.118+deb13-amd64` | 48,197,610 | 48,195,750 | regenerated at build time; same modules, see above |
| `/etc/calamares/settings.conf` | 1,599 | 1,785 | the new verify job |
| `/etc/calamares/modules/partition.conf` | 949 | 1,270 | `requiredStorage: 8` |
| `/etc/calamares/modules/shellprocess@refurb-verify.conf` | — | 350 | new |
| `/usr/lib/refurb/calamares-verify` | — | 2,367 | new |
| `/usr/lib/refurb/calamares-finalize` | 3,221 | 5,755 | fatal initramfs/update-grub, safe-graphics patch |
| `/usr/lib/refurb/refurb-install` | 21,111 | 24,307 | disk-size check, safe graphics, fatal `userdel` |
| `/usr/lib/refurb/refurb-cockpit` | 7,614 | 8,820 | password guard |
| `/etc/cockpit/disallowed-users` | 63 | 896 | `root` and `refurb`, with comments |
| `/etc/xdg/labwc/rc.xml` | 9,251 | 10,429 | four desktops and their keybinds |
| `/usr/bin/refurb-shell` | 4,521,960 | 4,555,008 | workspace boxes, wider scrollbar |

Build noise, listed so it is not mistaken for a change: a fontconfig cache and a
flatpak appstream metadata directory differ (both are regenerated on the build
host), and r19's image carries `/tmp/.X*-lock` sockets and a
`/root/.local/state/refurb/session.log` from the build-time session test.

None of these files is read by the kernel, by the initramfs, by live-boot, by
systemd, or by the compositor **before** the compositor's own autostart runs.
The installer files run only inside Calamares; the Cockpit file only when
Cockpit starts; `rc.xml` and the shell only once labwc is up.

## What that leaves

There is no boot-path difference left to bisect: between the GRUB menu and
`labwc`'s first frame the two images are the same program and the same data.
That produces three candidate explanations, in the order the evidence supports:

1. **The medium or the port.** The ACPI objects in the report are the USB host
   controller's root hub — the controller a boot stick is attached to. If the
   stick (or that port, or the copy made onto it) drops off the bus, the
   squashfs read stops and the machine sits there, printing USB and ACPI
   messages, exactly as described. Nothing in r19 can cause that by itself, but
   a *different* 1.4 GB file written to the same stick is a different read.
2. **The display or the session.** If the kernel and live-boot are fine, the
   last thing drawn before the desktop is the console with those ACPI lines. A
   compositor that fails to start (DRM/KMS, seat, logind) leaves that text on
   screen unchanged. That would also have to explain why r18.7 did not do it,
   and the driver, the firmware and the packages are identical — but it is the
   only image-side stage where r19 differs at all.
3. **A change outside the image**: a firmware setting changed since the r18.7
   test, a different USB port, or the stick itself.

The report cannot distinguish these, because it has no log: what is on the
screen is the tail of the kernel log, and it says nothing about where the boot
stopped. That is the gap this round closes.

## r19.1: one controlled change

The image is the r19 image: the same squashfs, byte for byte
(`md5 50ac7340a1eb894779157b22c4da8f17`, checked inside both ISOs), the same
kernel, the same initrd, the same packages. The only change is one more entry in
each menu:

```
Start Reawakening OS (trace boot)
  boot=live components live-config.nottyautologin \
  loglevel=7 plymouth.enable=0 systemd.show_status=1 debug
```

Three things make it diagnostic rather than decorative:

- `loglevel=7` prints everything the kernel considers informational, not only
  warnings, and `systemd.show_status=1` makes systemd print each unit as it
  starts, so the last line on screen names the stage.
- `plymouth.enable=0` removes the splash, which otherwise covers the screen
  during exactly the part of the boot that is failing.
- live-boot's `debug` prints each device it looks at while searching for
  `filesystem.squashfs`, which is what turns "it stopped" into "it stopped
  looking for the medium".
- it deliberately **omits `console=ttyS0`**. Every other entry sets it, as every
  entry has since r6. A serial port that the firmware describes but whose UART
  does not drain can stall a console write, and this is the entry that would
  still boot if that is what is happening. If the trace entry boots and the
  normal entry does not, that is the answer, and the fix is to drop `ttyS0`
  from the default entries and keep it only where a cable is expected.

Because the rootfs is unchanged, a boot that behaves differently on this entry
than on the normal one is a difference of these kernel parameters alone.

## What to test on Larry

1. Write **r19.1** with `dd` (or Rufus in DD mode), not by copying the file onto
   a Ventoy stick, and to a stick and port that are known to work. 1,399,652,352
   bytes, sha256 `fccb5d775fa7eaaac0ae3bc10930efe18780cffc91e910bf61a8db8bcc3ab697`.
2. Choose **Start Reawakening OS (trace boot)**.
3. Wait two minutes. Photograph the screen — the last 15 lines are the useful
   part — and note whether the Caps Lock light still changes.
4. Then reboot and choose the ordinary **Start Reawakening OS** entry, and note
   whether it behaves the same or differently.
5. Only if both fail: boot the unchanged r18.7 ISO from the same stick and port,
   to confirm the stick itself still boots this machine.

What the answer will mean:

| observation | conclusion | next step |
| --- | --- | --- |
| trace boots, normal does not | `console=ttyS0` on Larry | drop `ttyS0` from the default entries; one-line change |
| trace stops while live-boot searches devices, or with USB reset messages | the stick/port/controller, not r19's code | rewrite the medium; no code change |
| trace reaches systemd, then stops at the graphical target | compositor/display stage | the log names the unit and the driver message; fix from that |
| trace boots and normal also boots this time | the r19 stick/copy was bad | rewrite the r19 medium, no code change |

## What was tested here, and what was not

Tested: `scripts/check-config.sh` (all groups, including a new check that both
menus carry the trace entry and that it has no `ttyS0`); the ISO's own read-back
(`verify_iso`: both menus, both El Torito images, isohybrid MBR, kernel, initrd
and squashfs compared against the build tree); the r19.1 squashfs compared byte
for byte with the r19 one; a QEMU/OVMF boot of the trace entry to the desktop.

Not tested, and not claimable from here: Larry itself, any physical machine,
USB hardware, i915, Wi-Fi/Bluetooth, or whether any of the three explanations is
the true one. QEMU has no Intel graphics and no real USB stick, so it cannot
reproduce the failure — which is exactly why the failure was not caught before
r19 was published, and why this round ships a way to see the stage rather than a
change to a boot path that is provably unchanged.

## Follow-up (same round): live USB versus the installed system

A later brief added the fact that changes the comparison: the r18.7 that works on Larry
is the **installed** system on its internal drive, and the r19 that fails is the **live
USB**. Those are not a controlled pair. This is what actually differs, read out of the
images rather than assumed.

| | installed r18.7 | live r19 |
| --- | --- | --- |
| kernel | `6.12.118+deb13-amd64` | the same bytes |
| command line | `quiet splash` (+ the safe-graphics parameters if that entry was chosen) | `boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash` |
| root filesystem | ext4 on the internal NVMe | overlayfs over the squashfs on the stick |
| services | base system | base system + live-boot and live-config |
| desktop | r18.7 shell and `rc.xml` | r19 shell and `rc.xml` |
| firmware | read from disk | read from the squashfs, after the stick has been read |

Two of those differences cannot explain the failure on their own:

- **The live command line is not new.** The BIOS and UEFI entries are byte-identical
  between r18.7 and r19, so `console=ttyS0`, `boot=live` and the overlay were all present
  the last time a live session is known to have worked on Larry - the r18.7 medium that
  installed the machine.
- **The kernel is the same binary**, so the ACPI messages are the same ones.

What remains is content that runs after the kernel: the desktop files (the only such
difference between the two images) and the installer (not used at boot). The desktop
delta was therefore examined line by line.

### The desktop delta

- `Workspaces::bind` (`shell/refurb-shell/src/session/ext_workspace.rs`) binds the global
  when the compositor advertises it and stores `None` when it does not. It does not
  round-trip, does not read and does not wait; all state arrives through `Dispatch`
  handlers called from the event loop that already existed.
- `Session::run` (`shell/refurb-shell/src/session/mod.rs:337`) is unchanged up to and
  including the new `Workspaces::bind` call: connect, `registry_queue_init`, then the same
  global binds r18.7 had.
- The shell rasterises with `tiny-skia`/`fontdue` into `wl_shm` buffers. A search for
  `egl`, `dmabuf`, `gbm` or `drm` in its sources finds nothing: it never touches the GPU,
  so it cannot make i915 fail or hang.
- The shell is started by labwc's autostart, i.e. **after** the compositor owns the
  display. A shell that crashed or restarted would leave a bar-less desktop; it cannot
  leave console text on screen, because the compositor has already painted over it.
- `rc.xml` is parsed by the same labwc 0.8.3 binary in both images and in both QEMU boots.

A screen frozen on console text therefore means **labwc never started** - or the kernel
never got that far - not that the workspace code failed. That stage is what the next
observation has to establish.

### Experiments A and B (QEMU only)

- **A: r18.7 plus the r19 desktop changes.** In the desktop area those two files are the
  whole delta, so A *is* r19, which has already been booted to the desktop in QEMU. A
  separate build would carry the same bytes.
- **B: r19 plus r18.7's shell and `rc.xml`.** Built locally as
  `reawakening-os-0.3.0-r19.1b-amd64.iso`, 1,399,652,352 bytes, sha256
  `1f6cbdcaf6f8146259ed9abb2c06ecb577a8175bbcb5e2fb070c1991aa008be8`. Booted under OVMF:
  the desktop appears and the bar has no workspace boxes, which is how the swap was
  confirmed to have taken effect. It is not published and not a release; it exists only as
  a hardware control if the trace shows the stop at the session.
- **Both boot in QEMU.** That is the limitation, stated plainly: QEMU has no i915 and no
  real USB controller, so it cannot reproduce the failure or tell A from B.

### What is missing, and the cheapest way to get it

The single missing fact is *where Larry stops*. It can be obtained without preparing any
new medium, from the r19 stick that is already written:

1. Boot it and let it stop.
2. Press **Ctrl+Alt+F2**. The image runs a getty on tty1-tty6 (`getty@tty1..6.service`),
   so a login prompt proves the kernel and systemd are alive and the stop is at the
   desktop. No change at all means the kernel is wedged and the desktop is not involved.
3. If a prompt appears, log in as `refurb` (the live account has no password and `sudo`
   asks for none) and run `journalctl -b -p 3 | tail -60` and
   `ls -l ~/.local/state/refurb/`. The shell's panic hook
   (`shell/refurb-shell/src/session/mod.rs:3388`) writes its backtrace there through the
   supervisor's log.
4. If there is no prompt, the published r19.1 trace boot shows the same information on
   screen: live-boot's own steps print as `+ …` shell lines, then `squashfs: version 4.0`
   and the DRM line (`bochs-drm` in QEMU, `i915` on Larry) mark the handover to the
   compositor.

A photo of that screen, or the journal text, is what turns the list below into one cause.

### Bounded list of unresolved possibilities

1. **Medium or controller.** A stick or port that drops off the bus while the 1.3 GB
   squashfs is being read; the ACPI objects in the report are that controller's root hub.
   Test: the same image written again, or the r18.7 ISO written today on the same port. No
   code change either way.
2. **`console=ttyS0,115200` on the live entries.** Identical to r18.7, but the only
   parameter on a live entry that the installed system does not have, and a
   firmware-described UART that never drains can stall console writes - which would look
   exactly like a boot that stops while printing. Test: the r19.1 trace entry omits it. If
   that boots, the correction is to drop `ttyS0` from the default entries and keep it on a
   serial entry for support.
3. **Display or seat stage.** labwc cannot acquire the DRM device or the seat on this
   machine. The journal in step 3 names it exactly; no code change is justified before
   that text exists.

No correction is applied here, because none of the three is demonstrated yet.
