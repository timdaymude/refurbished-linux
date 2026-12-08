# Round 18.8 — the black screen after the menu (HP Pavilion 15-cc593ca)

r18.5, r18.6 and r18.7 were all about reaching the kernel on this laptop. r18.7
does that: the menu, the kernel and the initrd are read, and the machine
starts. What happens next is a **different failure**, and this round is the
first one that looks at it.

The machine: HP Pavilion 15-cc593ca, Core i7-7500U (Intel HD Graphics 620),
GeForce 940MX 2 GB, 12 GB RAM, replacement drive, **broken internal panel** —
so the screen in use is an external monitor. Linux Mint and SMD Linux boot on
it. Reawakening reaches the GRUB menu, starts the kernel, and the display goes
black; an earlier attempt also printed an initrd-related error; the diagnostics
that were captured showed **nouveau memory/FIFO/DMA errors**; switching to
another text console gave nothing usable. Disabling Nouveau, as it was tried,
did not change it.

That last sentence is important, and it is where this round starts: what was
probably tried (`nouveau.modeset=0`) does not disable the driver. It disables
the driver's *display* mode and leaves the initialisation that was failing.

## What the r18.7 image actually does between GRUB and the desktop

Read out of the published image, not from the build tree:

| Fact | Value | Where it comes from |
| --- | --- | --- |
| Kernel | `6.12.118+deb13-amd64` (Debian 13, built 2026-11-20) | `file` on `/live/vmlinuz` |
| Initramfs policy | **`MODULES=most`** | `scripts/mkiso.sh`, `stage_configure`: `echo 'MODULES=most' > /etc/initramfs-tools/conf.d/refurb.conf` |
| Modules inside the initramfs | **862**, including `.../gpu/drm/nouveau/nouveau.ko.xz` and `.../gpu/drm/i915/i915.ko.xz` | cpio listing of `/live/initrd.img` |
| Intel firmware inside the initramfs | 44 `i915/` blobs, including `kbl_dmc_ver1_04.bin`, `kbl_guc_70.1.1.bin`, `kbl_huc_4.0.0.bin` | same |
| Any GPU blacklist | **none anywhere** — the image ships no `/etc/modprobe.d` at all, and the initramfs's `/usr/lib/modprobe.d` holds only `aliases.conf`, `fbdev-blacklist.conf` and `systemd.conf` | squashfs listing, cpio listing |
| NVIDIA proprietary driver | not shipped; no Xorg configuration for it either | squashfs listing |
| Live menus | *Start*, *verbose boot*, *Memory report*, *Boot diagnostics* — no entry that changes a driver | `scripts/mkiso.sh` |
| Desktop | `labwc` on DRM, started from the account's own login on tty1; no X11, no display manager, no fallback compositor | `/etc/profile.d/zz-refurb-desktop.sh`, `/etc/xdg/labwc/*` |

`MODULES=most` is the part that matters. It does not just put every module in
the archive: udev's coldplug inside the initramfs **binds a driver to every
device it finds**, and on a machine with an NVIDIA GPU that means `nouveau`
runs its probe, firmware load and FIFO/DMA setup in early userspace — before
live-boot has mounted the squashfs, before systemd, before the desktop. If that
initialisation fails badly the boot stops there, and there is no console to
switch to, because the failure is below the console.

So the failing stage is **after GRUB, in the kernel/initramfs handover**, not in
GRUB and not in the desktop. That is consistent with everything the laptop
reports: r18.7 reads the kernel and the initrd correctly and the machine still
never gets as far as drawing anything.

## What is different about Mint and SMD

Neither of them is a Wayland-only, no-display-manager, bare-KMS system.

- **Mint and SMD are X11 distributions.** A graphics driver that fails under
  Xorg costs you the graphical server; the kernel's console is unaffected, so
  `Ctrl+Alt+F2` still works and the failure is visible. Reawakening has no X11
  and no display manager: its only desktop is `labwc`, which needs DRM/KMS, and
  its console is the kernel's framebuffer console. When the display pipeline
  fails there, there is nothing left to look at.
- **Their initramfs is built for their kernel and their module policy.** Whether
  a given distro loads `nouveau` in early userspace depends on that policy, not
  on the driver. This image loads it unconditionally on any machine that has
  the hardware.
- **The kernel is different.** Debian 13 ships 6.12; Mint 22 is on 6.8/6.11.
  A driver regression between those kernels is therefore a real possibility,
  and it is exactly why "it boots on Mint" does not clear the driver.

None of that proves nouveau is the only cause. It does mean the image has a
boot path on this hardware that **cannot be tested without it**, which is the
defect this round fixes.

## Three candidates, in order

| # | Candidate | Evidence for | How this round discriminates it |
| --- | --- | --- | --- |
| A | `nouveau` initialises the 940MX in early userspace and the machine stops there | driver present in the initramfs; `MODULES=most`; no blacklist; nouveau FIFO/DMA/memory errors reported; no VT recovery | boot **safe graphics**: nouveau is kept out of both the kernel's loader and libkmod |
| B | the compositor picks the wrong DRM device or finds no connected output (dead eDP panel) | no `WLR_DRM_DEVICES` is set anywhere; labwc has no fallback | if A is skipped and the kernel boots but no desktop appears, a text console is reachable and `refurb-diag` records `/sys/class/drm/*/status` and `wlr-randr` |
| C | the working display is wired to the discrete GPU, so nothing drives it once the firmware hands over | the panel is broken, so an external monitor is the only output; HDMI routing differs by board | boot **safe graphics**: if the external monitor is dGPU-wired, that entry goes black and the default entry stays the only option — the result itself is the answer |

Candidate A is first because it is the only one that is a property of the image
rather than of the board, and it is the only one for which the reported
symptoms (hard stop, no console, driver errors) are a direct match.

## The change

Two new entries in **both** menus, and one line in the installer. Nothing was
removed and no default changed.

```text
Start Reawakening OS (safe graphics)
    ... quiet splash module_blacklist=nouveau modprobe.blacklist=nouveau
Start Reawakening OS (recovery text console)
    ... module_blacklist=nouveau modprobe.blacklist=nouveau nomodeset
```

- **`module_blacklist=`** is read by the kernel itself, so it applies to the
  loads udev performs inside the initramfs, not only to the ones after systemd.
- **`modprobe.blacklist=`** is what libkmod honours for the alias lookups udev
  uses. The two together cover both paths; either alone leaves one of them open.
- **`nomodeset`** on the recovery entry keeps `efifb` holding the display the
  firmware set up, so the console survives even if a KMS driver is the problem.
  The desktop cannot start without KMS — that entry is for reading `dmesg` and
  running `refurb-diag`, not for working.
- **No default was changed.** "Start Reawakening OS" is byte for byte what it
  was, which is what keeps Craig and Larry where they are: neither machine has
  an NVIDIA GPU, and a blacklist for a module that is not there changes nothing.

`refurb-install` now writes the same two parameters into the installed
`/etc/default/grub`, but **only on a hybrid machine** — one that has an NVIDIA
display device *and* another display controller. That test is done from
`/sys/bus/pci/devices/*/class` and `.../vendor`, so it needs nothing installed
on the live medium. On a desktop whose only display controller is NVIDIA,
`nouveau` is the driver that draws the screen; blacklisting it there would
leave the installed system with no display at all, so that case deliberately
keeps the driver. A machine with no NVIDIA device is untouched.

## Why this should fix this laptop

The 940MX in the 15-cc is an Optimus part: HP's service documentation for the
series describes the graphics as "Hybrid graphics ... Support for Optimus",
and Optimus means the internal panel is driven by the Intel GPU. When the
NVIDIA GPU has no display outputs it enumerates as a **3D controller**
(`class 0x030200`), not as a VGA controller — which is exactly what the
installer's detection looks at. On that machine `nouveau` contributes no
display: it cannot light the panel and it cannot light HDMI, because HDMI on
this board is not wired to it. Removing it from the boot removes the failing
initialisation and costs nothing that was working.

The command that settles it on the laptop, from any console:

```sh
lspci -nn | grep -E 'VGA|3D'
```

`01:00.0 3D controller ... NVIDIA` means candidate A, and the safe entry is the
right boot. `01:00.0 VGA compatible controller ... NVIDIA` means the discrete
GPU can drive a display, and the default entry is the one to use.

## The image

| | |
| --- | --- |
| File | `reawakening-os-0.3.0-r18.8-amd64.iso` |
| Size | 1,388,429,312 bytes (the same size as r18.7) |
| SHA256 | `9ded7a43a8f5d042db4bc784d22b7b43467eb97a620d50afe9f84eb887bb23a8` |
| Built from | `.build/rootfs` + the changed `refurb-install`; `squashfs` and `iso` stages |

## Verified here, and what is not

Verified in this build environment:

- `scripts/check-config.sh` passes, including the new r18.8 group.
- The finished ISO contains what was intended, read back out of it rather than
  from the build tree: `/boot/grub/grub.cfg` has both new `menuentry` lines,
  the string is also in the embedded `/EFI/BOOT/BOOTX64.EFI`, the medium's
  `/isolinux/isolinux.cfg` has both new `LABEL`s, and the squashfs's
  `usr/lib/refurb/refurb-install` is the changed one (`GPU_CMDLINE`).
- **UEFI, safe graphics, booted to the finished desktop** — wallpaper, bar,
  Install shortcut, clock. This is the path the laptop is meant to use.
- **UEFI, recovery text console** — the console is visible with `nomodeset`, and
  the guest's `Kernel command line:` carries
  `module_blacklist=nouveau modprobe.blacklist=nouveau nomodeset` verbatim.
- **BIOS, default entry, booted to the finished desktop** — the syslinux menu
  and the unchanged entry still work after the rebuild.
- **The blacklist mechanism itself, with a module this machine can test:** a
  control build passed `module_blacklist=e1000` on the command line while QEMU
  presented an e1000 NIC. Without it, the same ISO loads the driver at 6.5 s
  (`e1000: Intel(R) PRO/1000 Network Driver`); with it, the line does not appear
  at all. That is the same initramfs and the same kernel, so the parameter does
  reach the early-userspace load path the fix depends on.
- The existing default entry is byte for byte unchanged, and the two new
  parameters are unknown to a machine without the hardware.

Not verified, and not claimable from here:

- **The laptop itself.** There is no NVIDIA GPU in this build environment, so
  the failing initialisation cannot be reproduced, and a virtual machine that
  boots proves only that the menu and the image are intact.
- **That nouveau is the whole cause.** The safe entry is also the test.
- **Secure Boot**, unchanged: the EFI binary is still unsigned.
- **The installed system on this laptop.** The installer change is one line and
  is written from the hardware, but it has not been run on a hybrid machine.

## What to do on the laptop

1. Write the r18.8 image with `dd` (not a file copy, not Ventoy) to a stick.
2. Boot it and choose **Start Reawakening OS (safe graphics)**.
3. Desktop appears → candidate A is confirmed. Install from that session; the
   installer carries the parameters into the installed GRUB automatically.
4. Still black → power off, boot again, choose **Start Reawakening OS (recovery
   text console)**. If that console is visible, the machine is alive and the
   failure is a graphics driver: run `refurb-diag` and photograph or copy
   `/tmp/refurb-diag-*`. If that console is *also* black, the working display is
   not being driven at all — try the external monitor on the other video port
   and report which entry was used.
5. A serial cable is not required, but if one is available the menu mirrors
   everything to `ttyS0` at 115200 and the whole boot can be captured as text.

The one thing not to do is rebuild and retry the same default entry: r18.7
already proved the menu reads the kernel, and the same boot will produce the
same black screen.
