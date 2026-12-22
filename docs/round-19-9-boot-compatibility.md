# Round 19.9 — boot reliability and hardware compatibility (investigation)

**Status: investigation report. No boot-critical file is changed.**

This report is the first step of the compatibility work. It records what the
current source does, what can and cannot be reproduced without physical
hardware, the differences from working Debian-based systems, and the minimum
corrections proposed before any boot-critical change.

## 1. Development state preserved

| Item | State |
| --- | --- |
| r19.7 rollback | `v0.3.0-r19.7` release is unchanged. ISO `reawakening-os-0.3.0-r19.7-amd64.iso`, 1,413,529,600 bytes, sha256 `58b967cb8024f25b952b201a79e48f442ee8270fc132f36b3f4f6e038ef56a6c`. |
| r19.8 work | Branch `refurb/19.8-usability` at `05543a4`. It is `16409c4` (r19.7) plus one commit with the r19.8 source changes. The working tree is clean. |
| r19.8 checks | Before the push: `cargo test` in `shell/refurb-shell` → 107 passed, 0 failed; `sh scripts/check-config.sh` → all checks passed. |
| r19.8 build | No ISO or `.deb` was built in this cloud workspace. |
| Compatibility branch | `refurb/19.9-boot-compat`, created at `05543a4`. |
| Unchanged | GRUB, boot menus, kernel parameters, Safe Graphics, Calamares, Debian 13 base, portal config, base package lists. |

## 2. What the current startup sequence does

Read from the source, not from memory:

1. **Firmware and boot loader.** BIOS uses `isolinux`; UEFI uses the standalone
   GRUB image. Both menus are generated in `scripts/mkiso.sh`. GRUB finds the
   medium, reads `/live/vmlinuz` and `/live/initrd.img`, and passes
   `findiso=/<iso-name>` when it booted from an ISO file (Ventoy, copied ISO).
2. **Kernel and initramfs.** `linux-image-amd64` from Debian 13
   (`6.12.118+deb13-amd64` in the published images). `scripts/mkiso.sh` writes
   `MODULES=most` and runs `update-initramfs`. The r18.8 inspection found 862
   modules in the 48 MB initrd, including `nouveau.ko`, `i915.ko`, `xhci-pci.ko`
   and `usb-storage.ko`, and 44 `i915/` firmware blobs. Debian 13's
   `initramfs-tools-core 0.148.4` package also defaults to `MODULES=most`.
3. **Live medium.** `live-boot` mounts the squashfs. The normal command line is
   `boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash`.
   `splash` is inert because the image has no Plymouth.
4. **System and login.** systemd starts `getty@tty1` with
   `/usr/lib/refurb/tty1-autologin`. `agetty --autologin` logs in the desktop
   account. `zz-refurb-desktop.sh` runs `/usr/bin/refurb-session` only on tty1.
5. **Session and compositor.** `refurb-session` exports the environment and
   runs `session-launch`, which starts audio and then `exec labwc`. There is
   **no display manager, no X11 server, no second compositor and no fallback
   session**.
6. **Desktop shell.** labwc's autostart starts `shell-supervisor`, which
   restarts `/usr/bin/refurb-shell` if it dies. The shell draws with
   `tiny-skia` into `wl_shm` buffers and does not use the GPU. `rc.xml` and the
   shell start only after labwc owns the display.
7. **Graphics settings.** labwc is Wayland/wlroots on DRM/KMS. The environment
   sets `WLR_RENDERER_ALLOW_SOFTWARE=1`, so wlroots may use llvmpipe when GL
   setup fails. `WLR_RENDERER` is not set, so GL is tried first. `WLR_DRM_DEVICES`
   is not set.
8. **Boot entries.** Normal; safe graphics (`module_blacklist=nouveau
   modprobe.blacklist=nouveau`); recovery (same plus `nomodeset`); verbose;
   trace; memory report; diagnostics. The menus and their appearance are
   unchanged from r19.7.

## 3. Failure classes and what the evidence supports

This workspace has no physical hardware and no built ISO. **No hardware failure
was reproduced here.** The table separates proven configuration facts from
unverified causes.

| Reported failure | Failing stage supported by evidence | Root cause state |
| --- | --- | --- |
| Ventoy could not find or mount the squashfs (earlier rounds) | Boot loader/medium read, not graphics. r18.5 fixed missing `/EFI/BOOT/BOOTX64.EFI` and `/boot/grub/grub.cfg` in the ISO tree. r18.6/r18.7 fixed the doubled device name, added the ISO-file loopback with `findiso=`, and moved the kernel/initrd to the front of the ISO to avoid a GRUB exFAT read fault. | Defects identified and fixed in source by r18.7. **Not re-tested on physical USB or real exFAT here.** r18.7 QEMU tests: hand-built Ventoy stick (FAT32 and exFAT with three runs), normal and GRUB2 modes reached login. |
| HP Pavilion 15-cc (i7-7500U, HD 620 + 940MX): black screen on normal live boot; Safe Graphics reaches desktop | After GRUB, before desktop. r18.7/r19 images had the same kernel, initrd, packages and normal command line. r18.8 reported nouveau FIFO/DMA/memory errors and found `nouveau` in the initramfs with no blacklist. Boot with `module_blacklist=nouveau` works (r19 owner test). | Strong evidence for a nouveau/early-GPU problem on this hybrid machine. Manual menu entry is the only workaround today; it is not automatic. Candidate B/C (wrong DRM device, external monitor routing) were not excluded by logs. |
| Older gaming desktop: red flashes and screen tearing, also with Safe Graphics | Unknown. Flashes and tearing mean the machine is not failing at the boot loader or squashfs. It likely reaches kernel/display but draws wrongly. | Not identified. Safe Graphics only blacklists nouveau, so it does nothing when the GPU is Intel or AMD. Possible causes: kernel/GPU driver KMS fault, or wlroots GL rendering on an old GPU. **No model, GPU ID, dmesg or photo is available in the project docs.** |
| Larry (IdeaPad Slim 3, i3-N305): earlier stops on normal entry, ACPI `AE_ALREADY_EXISTS` lines | After GRUB while printing ACPI lines; no tty2 prompt. Later r19.1 trace and r19.2 normal entry booted twice. | Unexplained and intermittent. Not reproduced. Use the trace entry if it returns. |
| Desktop/session startup in general | labwc exits → `session-launch` ends → login shell ends → console text remains. Shell crash alone is restarted by `shell-supervisor`. No X11/fbdev/vesa fallback path exists. | A structural property of the image: the desktop needs a working KMS/DRM + wlroots start. |

`refurb-diag` already collects PCI IDs, `lsmod`, DRM status, `dmesg` graphics
lines, renderer variables, `wayland-info` and session logs. The trace boot entry
prints kernel, systemd and live-boot device search at `loglevel=7`.

## 4. Comparison with working Debian-based systems

**SMD Linux** was inspected from its real public source, not invented:
`https://github.com/psychicmdhunter80/hunter-linux`, branch `main`, commit
`c29fd20` (README reports version 1.5.0). **Linux Mint 22** facts below come
from Mint's public release notes and installation guide; its exact initramfs
contents and default command line were not verified.

| Point | Reawakening OS | SMD Linux (source `c29fd20`) | Linux Mint 22 (public docs) |
| --- | --- | --- | --- |
| Base | Debian 13 trixie, custom `scripts/mkiso.sh` rootless build | Debian 13 trixie, standard Debian `live-build` | Ubuntu 24.04 base |
| Kernel | `6.12.118+deb13-amd64` | `6.12.117+deb13-amd64` | 6.8 on 22.0; later 22.x use HWE kernels |
| Live system | `live-boot`, `live-config`, custom GRUB loopback/`findiso` | `live-boot`, `live-config`, `live-config-systemd`, `live-tools`, `user-setup` | casper |
| Live command line | `boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash` | `boot=live components quiet splash console=ttyS0,115200 hostname=smd username=user autologin` | Mint docs: Compatibility Mode / `nomodeset` are manual recovery options |
| Initramfs modules | explicitly `MODULES=most`; `nouveau` present | no override; Debian default is also `MODULES=most`; `nouveau` from the installed kernel package | not verified |
| Display server | labwc (wlroots) on DRM/KMS only | Xorg + i3, LightDM autologin | X11 Cinnamon + LightDM |
| Graphics drivers | Mesa (GL/Vulkan); firmware-intel-graphics and firmware-amd-graphics; **no Xorg DDX drivers** | Xorg DDX: intel, amdgpu, radeon, nouveau, vesa, fbdev; Bay Trail Intel TearFree option; no `firmware-intel-graphics` in its 1.5.0 manifest | Mesa + Xorg; proprietary NVIDIA installed later with Driver Manager |
| Automatic fallback | none if labwc/KMS fails; software GL allowed (`WLR_RENDERER_ALLOW_SOFTWARE=1`) | Xorg can fall back to vesa/fbdev; LightDM restarts X on failure | compatibility mode entries; X11 console survives |

Consequences that the evidence supports:

- The serial console, `quiet splash`, Debian 13 base and `MODULES=most` are
  **not** differences from SMD. The main differences are the display stack
  (`labwc` only, no X11/display manager) and the one-patch kernel version.
- On the HP hybrid laptop, nouveau may load early on SMD too. No SMD log was
  available. It is possible that Xorg survives the same GPU problem through its
  fallback drivers while labwc cannot. This is a hypothesis until an HP log from
  SMD and Reawakening exists.
- On the older gaming desktop, SMD and Mint use X11 (and SMD uses Intel TearFree
  on Bay Trail only). Reawakening uses wlroots GL and has no alternative renderer
  selected. This makes a rendering-path problem plausible, but it is not proven.
- Firmware package sets differ: Reawakening ships `firmware-intel-graphics` and
  `firmware-amd-graphics`; SMD 1.5.0 ships `firmware-linux-nonfree` and
  `firmware-amd-graphics` but not `firmware-intel-graphics`. Reawakening is
  stronger here for newer Intel GPUs. Missing firmware is therefore not the
  first explanation for the gaming desktop.

## 5. Proposed minimum corrections (ranked, not yet implemented)

Each item needs the stated test before release. Items 2 and 3 touch the boot
path and need explicit approval plus evidence.

### A. Session-level software-renderer fallback (highest confidence / lowest risk)

**File area:** `distro/config/includes.chroot/usr/bin/refurb-session` and
`usr/lib/refurb/session-launch` (not GRUB, kernel or menu).

**Change:** start labwc normally with hardware GL. If labwc exits within about
15 seconds, write the reason and GPU facts to the session log, then retry once
with `WLR_RENDERER=pixman` (wlroots software renderer). Stop after the retry.
Show a clear message on the console if both fail. Keep all existing boot entries
and kernel parameters unchanged.

**Why:** it targets tearing, flashes and GL startup failures on old GPUs without
touching early boot, and it changes nothing on machines where GL works. It keeps
memory low on 2 GB systems because software rendering is used only after a
failed start. **Limit:** it cannot help if the kernel/DRM device is wedged or if
no connected display is found; that still needs item B or recovery.

**Tests:** QEMU normal boot still uses GL and desktop looks unchanged; a forced
labwc failure (`WLR_RENDERER=invalid` or headless test) reaches the pixman retry
and logs it; loop is bounded; 2 GB memory check; old gaming desktop owner test.

### B. Automatic hybrid-NVIDIA guard in the initramfs (boot-critical, needs approval)

**Evidence needed first:** trace/dmesg from the HP Pavilion on Reawakening and GPU
details from the older gaming desktop.

**Minimum idea:** in an initramfs-tools pre-load hook, read the PCI display
devices. If an NVIDIA display/3D device is present **and** another non-NVIDIA
display controller is present (the HP Optimus case), write a temporary modprobe
blacklist for `nouveau` in that initramfs. Keep nouveau for machines whose only
display controller is NVIDIA. Do not change the normal menu entry text.

**Why:** this makes the already-proven Safe Graphics behavior automatic on that
hardware class while leaving single-GPU NVIDIA desktops alone.

**Risk:** boot-path change; wrong detection could remove the only display driver.
Test the hook against fixture PCI lists, in QEMU normally and with Safe Graphics,
then on the HP, an Intel-only machine (Craig, Larry), an AMD machine, and a
single-NVIDIA machine. Rollback is removing the hook and the initramfs rebuild.

### C. One-shot boot failure guard (boot-critical, needs approval)

**Idea:** write a "desktop reached" marker only after labwc and the shell are up.
If the next boot finds the marker missing, select Safe Graphics once (for
example with a GRUB `grubenv` flag, as Ubuntu's recordfail mechanism does) or
show a plain recovery message. Clear the flag after a successful desktop start.

**Why:** it gives ordinary users a recovery path when the screen is unusable and
no automatic driver fix applies. **Risk:** GRUB behavior changes; must never
loop, hide errors or alter the menu's look when not triggered. Verify in QEMU
with a simulated failed boot, then reset.

### D. Diagnostics and hardware test matrix (no boot change; do now)

Use the existing trace entry and `refurb-diag`. Add capture of failed-session
data to the log if useful. Build the repeatable test matrix below and keep the
successful Craig, Larry and Dell Inspiron results.

**Information needed for the three reported cases:**

- **Older gaming desktop:** model, `lspci -nnk` graphics lines, photo or video of
  the flashes, whether they start at GRUB, during boot, or on the desktop,
  whether Ctrl+Alt+F2 gives a prompt, and whether direct USB and Ventoy behave
  the same.
- **HP Pavilion:** photo/log of the trace boot on normal and Safe Graphics;
  `refurb-diag` from Safe Graphics; dmesg `nouveau`/`drm` lines; which port the
  external monitor uses; and whether the same stick boots SMD with a visible
  desktop (then run `refurb-diag`-equivalent or `dmesg` there).
- **Ventoy:** current image written to the same Ventoy stick, normal mode and
  GRUB2 mode, plus the "Boot diagnostics" screen if it fails.

**Test matrix (QEMU where possible, owner hardware where needed):**

| Row | Test | QEMU? | Physical? |
| --- | --- | --- | --- |
| 1 | UEFI boot (OVMF), normal + safe graphics + trace | yes | yes |
| 2 | Legacy BIOS boot (SeaBIOS) | yes | yes |
| 3 | Direct-flashed USB, BIOS + UEFI | dd image in QEMU | yes |
| 4 | Ventoy normal mode (FAT32, exFAT), GRUB2 mode | hand-built stick | yes |
| 5 | Intel graphics (Craig, Larry) | no real i915 | yes |
| 6 | AMD graphics | no real amdgpu | yes |
| 7 | NVIDIA single GPU / hybrid | no real GPU | yes |
| 8 | Software rendering fallback | yes (`WLR_RENDERER=pixman`) | yes |
| 9 | 2 GB RAM live desktop and idle memory | yes | Craig |
| 10 | Calamares install, then installed-system boot alone | yes | yes |

QEMU cannot establish Intel, AMD or NVIDIA compatibility. Do not close the
compatibility item on QEMU alone. Do not rebuild ISOs for speculative changes.

## 6. Rollback

- Keep `v0.3.0-r19.7` as the known-good rollback.
- r19.8 stays on `refurb/19.8-usability` (`05543a4`).
- Each proposed correction goes on `refurb/19.9-boot-compat` in its own commit.
  To roll back one, revert that commit; for an image, boot r19.7.
- Boot-critical changes (items B and C) are not made until the failure evidence
  and the approval exist.
