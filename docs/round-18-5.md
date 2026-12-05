# Round 18.5 — the GPU firmware that was never shipped, and a UEFI entry Ventoy can see

Round 18.5 is a boot fix. It changes two things and nothing else: which firmware
packages the image installs, and which UEFI boot files the ISO carries. The
desktop, the launcher grid introduced in r18.4, the installer, the boot menus,
the session and the package set are otherwise unchanged.

## What was reported

On a Lenovo IdeaPad Slim 3 15IAN8 (Core i3-N305, Alder Lake-N graphics, 8 GB,
UEFI, Secure Boot off), two different releases booted to a black screen with a
cursor, and the kernel log showed:

```
GuC firmware i915/tgl_guc_70.bin: fetch failed -ENOENT
GuC initialization failed
Enabling uc failed (-5)
Failed to initialize GPU, declaring it wedged!
```

Ventoy's GRUB2 mode also printed:

```
No bootfile found for UEFI!
Maybe the image does not support x64 UEFI
```

The same Ventoy stick boots MX Linux on the same laptop, so the stick, the
firmware mode and the laptop are not the problem.

## Root cause 1: `firmware-intel-graphics` was never installed

Since Debian 12 the linux-firmware blobs are split into one package per vendor.
`firmware-linux` is a metapackage that pulls `firmware-linux-free` and
`firmware-linux-nonfree`, and in trixie `firmware-linux-nonfree` depends on
exactly two things:

```
firmware-amd-graphics
firmware-misc-nonfree
```

The Intel GPU blobs — every `i915/` GuC, HuC and DMC image, and the `xe/` ones —
live in a separate package, `firmware-intel-graphics`, which nothing in the
chain depends on or recommends. This image is built with
`--no-install-recommends`, so nothing else could have pulled it in either.

That is measurable in the r18.4 image itself:

- `/usr/lib/firmware/amdgpu` — 638 files, present (it is a dependency above);
- `/usr/lib/firmware/i915` — **absent**.

So the AMD firmware was there and the Intel firmware was not. On an Intel
machine the kernel loads `i915`, `i915` asks for `tgl_guc_70.bin` (Alder Lake-N
is a Gen12/Xe-LP part and uses the TGL GuC image), the request fails with
`ENOENT`, and the driver gives up:

```
GuC initialization failed
Enabling uc failed (-5)
Failed to initialize GPU, declaring it wedged!
```

A wedged GPU never sets a mode through KMS, so the display stays on the
framebuffer console the firmware left behind: a black screen with a cursor. It
is not a panic, the kernel is running, and the machine is reachable over the
network — it simply has no graphical output.

The initramfs matters too: this image sets `MODULES=most`, so `i915` is inside
the initramfs and probes there, before the squashfs is mounted. If the blobs are
only on the root filesystem, the driver has already wedged by the time it
appears. The firmware therefore has to be in the initramfs as well, which
`update-initramfs` does automatically for modules it ships — provided the
package is installed *before* the initramfs is built, which is the order this
build uses.

## Root cause 2: the UEFI boot files were only inside the El Torito image

The ISO has always been UEFI-bootable: `scripts/mkiso.sh` builds a standalone
GRUB EFI binary, puts it in a 10 MB FAT image (`boot/grub/efi.img`) and adds
that image as the ISO's alternate El Torito entry. Firmware that boots the
medium (a real CD/DVD, or a dd-written stick) follows that boot record and never
needs anything else.

A chain loader does not. Ventoy, rEFInd and similar tools mount the ISO **as a
file** and read its ISO9660 tree, so they can only see files that exist there.
The r18.4 ISO had:

- `/EFI/boot/` — an empty directory;
- `/boot/grub/efi.img` — the FAT image, useless to a loop-mounted reader;
- no `/boot/grub/grub.cfg`.

Ventoy's UEFI mode looks for `/EFI/BOOT/BOOTX64.EFI`, and its GRUB2 mode sources
one of a fixed list of GRUB configurations (`/boot/grub/grub.cfg` is the first),
inside the mounted ISO. With neither file present it prints exactly the message
that was reported and returns to its own menu.

## What changed

### `distro/config/package-lists/refurb-firmware.list.chroot`

`firmware-intel-graphics` is now named explicitly, with `firmware-amd-graphics`
next to it so the AMD side does not depend on a transitive dependency either.
Together they cover every i915 generation back to Skylake (GuC, HuC, DMC and
GSC images), the `xe` driver for newer parts, and amdgpu/radeon. Nothing was
removed, and there is no kernel argument, no `modprobe` blacklist and no
`i915.enable_guc=0`: the hardware acceleration is untouched — the driver now has
the firmware it was asking for.

### `scripts/mkiso.sh`

The EFI binary and the GRUB configuration are now also written into the ISO9660
tree, as the same files the El Torito image is built from:

- `/EFI/BOOT/BOOTX64.EFI` and `/EFI/boot/BOOTX64.EFI` (both spellings, because
  loaders differ);
- `/boot/grub/grub.cfg` — the generated configuration, including the medium
  search, the theme and the menu entries.

One line in that configuration had to be made safe for the new reader: the
embedded font is loaded from `($prefix)`, which is `(memdisk)` inside this
image but belongs to *the caller's* GRUB when the file is sourced from the
medium. `loadfont` is now guarded by a file test, so a chain loader without that
font gets no error and still shows the menu.

### `scripts/check-config.sh`

A new `r18.5` group fails the build if either firmware package leaves the list,
or if the EFI binary and `grub.cfg` stop being copied into the ISO tree.

## Verified

Image: `reawakening-os-0.3.0-r18.5-amd64.iso`, **1,388,429,312 bytes**, SHA256
`a8e8ad8562b48bfd420d79de63df3bad79f34538ff09f2aeb30f42abad315deb`.

### The firmware is in the image, and in the initramfs

Read out of the finished image, not just the build tree:

| Check | Result |
| --- | --- |
| `/usr/lib/firmware/i915/` in the squashfs | **59 blobs**; `tgl_guc_70.bin` is 325,056 bytes, `adlp_guc_70.bin` is present, `tgl_huc_7.9.3.bin` resolves to `tgl_huc.bin` |
| `/usr/lib/firmware/amdgpu/` in the squashfs | present (it already was; the list now names the package instead of relying on a dependency) |
| firmware inside `live/initrd.img` (46 MB) | **44 `i915/` blobs**, including `tgl_guc_70.bin`, `tgl_huc_7.9.3.bin` and `tgl_dmc_ver2_12.bin` |
| every firmware name the i915 module can request | read from `i915.ko.xz` in the booted image: **44 referenced, 0 missing** |
| every firmware name the amdgpu module can request | 646 referenced, **21 missing** — all of them optional `*_cap.bin`, `*_ip_discovery.bin`, `*_kicker.bin`, `*_toc.bin` and `*_mes.bin` files that Debian's `firmware-amd-graphics` does not ship at all; the GCN/RDNA firmware for older AMD machines is complete |

That last check is the closest this build host can get to the failure itself: it
proves that every filename the driver asks the kernel's firmware loader for
exists at the path the loader looks in. QEMU has no Intel GPU, so the load
itself cannot be observed here.

### Boots

All of these were run with **2048 MB** of RAM (QEMU, TCG), except where noted,
and reached the live desktop with the r18.4 launcher intact:

| Boot path | Result |
| --- | --- |
| Optical drive, BIOS (SeaBIOS) | desktop, installer present — [screenshot](screenshots/r18-5-bios.png) |
| Optical drive, UEFI (OVMF) | desktop — [screenshot](screenshots/r18-5-uefi.png) |
| dd-written USB image, BIOS | desktop; `/proc/cmdline` `BOOT_IMAGE=/live/vmlinuz`, `lsblk` shows the stick's own `REAWAKENING_OS` and `REAWAKENING` partitions and an empty `sr0` |
| dd-written USB image, UEFI (OVMF) | desktop |
| **Ventoy 1.1.19, UEFI, Normal mode** | Ventoy's menu lists `reawakening-os-0.3.0-r18.5-amd64.iso`; booting it shows the Reawakening GRUB menu and then the desktop, `BOOT_IMAGE=(cd1)/live/vmlinuz` — [screenshot](screenshots/r18-5-ventoy.png) |
| **Ventoy 1.1.19, UEFI, GRUB2 mode** | no `No bootfile found for UEFI!`; Ventoy sources `/boot/grub/grub.cfg` from the mounted ISO, shows the Reawakening GRUB menu and boots the desktop, `BOOT_IMAGE=(loop)/live/vmlinuz` |
| Installer | the launcher tile starts Calamares, which opens its window and correctly refuses to install on a VM with no disk |
| Launcher (r18.4) | **All Applications** grid, 24 applications, alphabetical, real icons, opens and scrolls |

The Ventoy stick was assembled on this build host from Ventoy 1.1.19's own
pieces — `boot/boot.img` in the MBR, `boot/core.img` at sector 1, its
`ventoy.disk.img` as the VTOYEFI partition, and a FAT32 data partition holding
the ISO — because the host has no root and no loop devices. Ventoy booted, showed
its own menu and listed the ISO, so the run exercises Ventoy's real boot path
for UEFI; it is not a stick written by Ventoy2Disk on a physical machine.

## What was not verified, and why

- **The Lenovo IdeaPad Slim 3 (Larry).** There is no Intel GPU in the build
  environment, so the GuC/HuC load itself could not be observed. What is proven
  is that the exact file the laptop's kernel asked for (`i915/tgl_guc_70.bin`)
  is now in the image and in the initramfs, along with every other name the
  driver can request. The machine itself is the only place the fix can be
  confirmed.
- **Ventoy's own installer, legacy BIOS boot via Ventoy, and Secure Boot.** The
  stick above was hand-assembled as described; Ventoy's legacy BIOS path needs
  its BIOS `core.img` to boot, which is present, but only the UEFI paths were
  run. Secure Boot was off, as in the report; the EFI binary is unsigned, as
  before.
- **Installing on the laptop's 128 GB UFS disk.** Not tested here; UFS support
  is the kernel's, and no disk was attached to these guests.
- **The 21 optional amdgpu blobs** listed above are absent from Debian's
  package; they are diagnostic/kicker files, not the firmware an older AMD
  machine needs to set a mode.
