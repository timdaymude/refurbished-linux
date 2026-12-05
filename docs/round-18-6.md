# Round 18.6 — the kernel that would not load

Round 18.6 is a boot fix. It changes how the boot menu finds and loads the
kernel and the live files, and nothing else: the desktop, the launcher grid,
the installer, the sessions, the package set and every firmware package added
in r18.5 are unchanged.

## What was reported

r18.5 fixed the missing UEFI boot file, and the laptop now reaches this menu
from Ventoy in both modes. Selecting the operating system then prints:

```
error: invalid magic number.
error: you need to load the kernel first.
```

The same two lines appear for Ventoy's normal mode and for its GRUB2 mode, so
the fix has to hold whichever way the stick hands the image over.

## What was checked before changing anything

The message says the kernel file was found and read, and what came back was not
a kernel. So the first question is whether the image itself is intact:

| Check | Result |
| --- | --- |
| `/live/vmlinuz` extracted from the r18.5 ISO | 12,179,392 bytes, `f080f76ab2012d27d408635dab803f4cda43a706639c8f98515702762df60b2d` |
| The same file in the build tree | identical, byte for byte |
| ISO9660 recorded sizes | `vmlinuz` 12,179,392, `initrd.img` 48,197,610, `filesystem.squashfs` 1,307,758,592 — all correct |
| Boot file for UEFI | `/EFI/BOOT/BOOTX64.EFI` and `/boot/grub/grub.cfg` present on the medium |

The image is not corrupt and the file name resolves. What fails is the read
itself: the bytes GRUB gets back are not the bytes in the file.

## Root cause: the kernel was loaded from a device only the chain loader sees

The r18.5 menu searched for a device that already held `/live/vmlinuz` and
loaded the kernel from it. On a stick written with Ventoy, that device is not
the ISO on the stick: it is Ventoy's *virtual CD*, a device GRUB is handed by
Ventoy's own driver. Enumerating it works — the file is listed, its size is
known, the menu appears — but the block reads behind that device do not survive
the handover on this firmware. GRUB reads twelve megabytes of something that is
not the kernel and stops with `invalid magic number`.

The r18.5 menu had no second option, because it trusted whatever device it was
given.

## What changed

All of it is in `scripts/mkiso.sh` (the boot-menu generator) plus one new
`check-config.sh` group. No package, no session, no firmware blob and no desktop
file was touched.

**1. The ISO file is mounted and read directly.** The menu now looks for the ISO
file on the medium — first by name with GRUB's own search, then by walking the
device names including the `(hd0,1)` form chain loaders use — and loop-mounts it
as `(reiso)`. The kernel is then read through the partition's filesystem driver
(fat, exfat or ntfs) and the ISO's own ISO9660, which is the same path a file on
a hard disk takes. On the laptop's stick that read no longer involves Ventoy's
virtual CD at all.

**2. The old path stayed, as a fallback.** `try_boot` loads the kernel and
initrd from one device, hands over, and returns if either step fails, so the
second candidate gets a turn and the surviving error names the device that was
bad. Nothing that worked before was removed.

**3. `findiso` when the ISO file is readable on a partition.** Booting the kernel
out of an ISO *file* leaves the initramfs with no block device holding `/live`,
so live-boot would stop at an `(initramfs)` prompt. When the ISO file is
readable on a partition, the kernel line now carries
`findiso=/reawakening-os-…-amd64.iso` and live-boot loop-mounts the ISO itself,
through the medium's own filesystem driver. When it is not (a real CD, a
dd-written stick), the plain kernel line is used, exactly as before.

**4. Ventoy's GRUB2 mode keeps Ventoy's own device.** GRUB2 mode appends
`rdinit=/vtoy/vtoy` to the kernel line and injects its own init, which only
works with the virtual disk Ventoy prepared. Booting the ISO file in that mode
booted the kernel and then dropped to an `(initramfs)` prompt. The menu now
detects that virtual disk and lets that mode boot the way it always did.

**5. A diagnostics entry for the next report.** "Boot diagnostics" prints the
GRUB version, `root` / `live` / `isofile`, whether the ISO file was found on a
partition and whether a chain loader's virtual disk is present, then `ls` of
every device GRUB can see and `ls -l` of `/live` on each one, next to the size
the kernel should be. A size that differs from the image's own means the medium
is being read at the wrong offset, which is this bug. It also mirrors the text
console to a serial port when the machine has one, so a failing boot can be
captured with a cable instead of a photograph.

**6. Rock Ridge and Joliet names on the ISO.** The image now carries the same
name trees every other Linux image has, so a reader that prefers the Joliet tree
sees the layout this build tested rather than the name table alone.

One detail worth recording, because it cost a build: in GRUB's script language
`(loop)` inside quotes is still parsed as a device reference, so
`[ "$dev" = "(loop)" ]` is a syntax error, and GRUB's own test then takes the
wrong branch. The virtual-disk check above is a *path* test
(`[ -f (loop)/live/vmlinuz ]`), which is ordinary syntax and does what it says.

## Verified here

Every boot below was run against the published ISO in QEMU, and the kernel
command line was read back from the running guest, not inferred from a
screenshot. "Desktop" means the session reached its shell prompt over the serial
console and the framebuffer showed the desktop.

| Boot path | Kernel came from | Command line | Result |
| --- | --- | --- | --- |
| Optical, UEFI (OVMF) | `(cd0)` | plain | login prompt |
| Optical, BIOS (isolinux) | `/live/vmlinuz` | plain | login prompt |
| USB image written with dd, UEFI | `(cd0)` | plain | desktop |
| Ventoy 1.1.19, UEFI, normal mode | **`(reiso)`**, the ISO file on the stick | `findiso=… quiet splash` | desktop |
| Ventoy 1.1.19, UEFI, GRUB2 mode | `(reiso)` | plain, plus Ventoy's `rdinit=/vtoy/vtoy` | desktop |

The Ventoy row is the one that matters: in normal mode the kernel is now read
from the stick's own filesystem and the virtual CD is not used. Inside the
running guest, `/run/live/findiso` is the stick's partition and
`/run/live/medium` is the ISO file loop-mounted from it.

Also re-checked, on the published ISO:

- `/live/vmlinuz` extracted from the ISO is still identical to the build tree
  (`f080f76a…`), and Rock Ridge and Joliet name trees both list `live/vmlinuz`
  at the recorded size;
- `scripts/check-config.sh` passes with a new r18.6 group asserting the loopback-first
  menu, the fallback loader, the diagnostics entry and the Rock Ridge/Joliet tree;
- the r18.5 firmware work is untouched: `firmware-intel-graphics` and
  `firmware-amd-graphics` are still named in
  `distro/config/package-lists/refurb-firmware.list.chroot`, and the i915 blobs
  are still in the squashfs and the initramfs.

## Not verified here, and what that means

- **The laptop itself.** There is no physical access to it from this build
  environment, so the fix is not proven on the hardware that reported the error.
  What is proven is that this image no longer loads the kernel through a chain
  loader's virtual device when the ISO file is readable, and that the read path
  it uses instead works on a Ventoy stick here.
- **Intel graphics firmware on real hardware.** Still unvalidated: that needs a
  boot that reaches the desktop on the laptop. The r18.5 firmware packages are
  present and unchanged, so a successful boot now also settles that question.
- **Ventoy on exFAT.** Ventoy formats its data partition as exFAT by default;
  the test stick here is FAT32, because the build environment cannot create an
  exFAT filesystem. GRUB's exfat driver and the initramfs's exfat module are both
  in the image (`check-config.sh` covers the modules), but the exFAT path itself
  was not exercised.
- **Secure Boot.** Unchanged and still only testable on hardware.
- **Ventoy's GRUB2 mode on this laptop.** It now boots here, but it still loads
  the kernel from Ventoy's virtual device, so if that device is what fails on
  the laptop, normal mode is the one to use. If GRUB2 mode still fails, the
  diagnostics entry prints what it sees.
