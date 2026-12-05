# Round 18.7 — the two reasons the kernel would not load

Round 18.7 is a boot fix. It changes the boot menu and the order in which two
files are written into the ISO, and nothing else: the desktop, the launcher, the
installer, the sessions, the package set, the firmware packages and the update
configuration are exactly what r18.6 shipped.

r18.6 did not boot on the laptop either. It reached its own menu — the new one,
with the diagnostics entry — and then failed:

```
error: no server is specified.
reawakening: loading the kernel from reiso
error: invalid magic number.
The kernel did not load from reiso; trying the next device.

Neither device could load the kernel.
```

This round answers each of those lines with a measurement, and it found that the
first line is a bug in the menu itself, not in the stick, the firmware or GRUB.

## What the laptop's lines actually say

| Line on the screen | What produces it | Was it this menu's fault? |
| --- | --- | --- |
| `error: no server is specified.` | GRUB's `net.mod`, when a path is parsed as a *network* path whose server is empty | **Yes.** The menu wrote the device as `((reiso))`. |
| `reawakening: loading the kernel from reiso` | this menu, before it asks GRUB to read anything | — |
| `error: invalid magic number.` | GRUB's `linux` command: the bytes it read are not a kernel header | No. That is GRUB reading the ISO file. |
| `trying the next device` / `Neither device` | this menu | **Yes.** The "next device" was the same device. |

## Root cause 1: the device name was wrapped twice

`search --set=live` stores a device name **without** parentheses (`hd1,msdos1`),
which is why ordinary GRUB paths are written `($live)/file`. The r18.6 menu built
its own names **with** them — `set isofile=(reiso)` — and then handed them to a
function that wraps its argument again:

```sh
function try_boot {
    if [ ! -f ($1)/live/vmlinuz ]; then   # $1 is "(reiso)" -> ((reiso))
```

GRUB parses `((reiso))/live/vmlinuz` as a network path whose *server* is
`(reiso)`, and `net.mod` answers `no server is specified.` The file test on that
path then fails, so `try_boot` returned before it echoed anything, the loopback
candidate was never attempted, and the only candidate that ran was the one
`search` had found — the same device, spelled without parentheses. That is also
why the menu could print "trying the next device" after one real attempt: the
two variables pointed at the same device but compared as different strings
(`reiso` versus `(reiso)`).

Measured with the stock GRUB 2.12 this ISO ships, in QEMU, on an exFAT stick
holding this image as a file (full log in the next section):

| Command in the test menu | Result |
| --- | --- |
| `if [ -f (reiso)/live/vmlinuz ]` | **OK** |
| `set d=(reiso)` then `if [ -f ($d)/live/vmlinuz ]` | **fails** |
| `linux (reiso)/live/vmlinuz` | **OK — the whole 12,179,392-byte kernel is read** |
| `set d=(reiso)` then `linux ($d)/live/vmlinuz` | **`error: no server is specified.`** |
| `initrd (reiso)/live/initrd.img` | **OK** (after a successful `linux`) |

So on that stick the ISO file was perfectly readable, and the menu was asking for
it in a form GRUB cannot parse. The stick's copy of the ISO was checked
independently: its three cluster runs were reassembled on the build machine and
hashed, and the result is the published ISO byte for byte
(`sha256 7ba2a9d7…`, an intermediate r18.7 build made before the device-name
correction).

## Root cause 2: GRUB's exFAT driver and the last clusters of a volume

The `invalid magic number` is a different fault, and it is not in this project's
code. It appears when the ISO *file* on an exFAT volume occupies the volume's
final clusters.

Reproduced here, twice, on a stick Ventoy 1.1.19 formatted itself (`mkexfatfs`,
128 KiB clusters, the same tool and cluster size Ventoy2Disk uses) with the ISO
file stored in four runs, the last of them ending on the volume's last cluster:

```
error: invalid cluster 48886.
error: you need to load the kernel first.
```

…from Ventoy's own GRUB **and** from the stock GRUB 2.12 this ISO ships,
identically. The file's FAT chain was walked by hand on the image and is valid:
`FAT[48887] = 4805`, the last run ends `0xffffffff`, the volume has 48,886
clusters so the valid range is 2…48,887. GRUB rejects a valid cluster — an
off-by-something in its bound check at the end of the volume — and the kernel
read returns zeros. On the laptop the same fault is quiet instead of loud, and
the kernel's header check reports it as `invalid magic number`.

r18.6 put the kernel 1.28 GiB into the ISO file, so whether it could be read
depended on where the file's tail happened to land on the stick. That is why
r18.6 passed here (its test stick was one contiguous run) and failed there.

## What changed

All of it is in `scripts/mkiso.sh` (the boot-menu generator and the `xorriso`
call), plus the r18.7 group in `scripts/check-config.sh`.

**1. Device names are stored the way `search` stores them.** `$isofile` is
`reiso`, `$live` is `hd0,msdos1`/`cd0`/`loop`, and every path wraps the name
exactly once: `($isofile)/live/vmlinuz`. `set root=($isofile)` keeps `root` a
real device reference. This is the fix for `no server is specified.` and for the
kernel load from the loopback that never happened.

**2. The fallback is genuinely independent.** Devices that already hold
`/live/vmlinuz` are found **before** our loopback exists, by walking device
names. A `search` is only run when that walk finds nothing *and* we have no
loopback of our own — otherwise `search --file /live/vmlinuz` would return
`(reiso)`, the device that just failed, and the menu would try it twice under
two names (what r18.6 did). When only one device exists, the menu now says so.

**3. `search` is no longer the first answer, which also removes the noise.**
`search` probes every device GRUB can see, firmware network devices included;
that is one of the ways `net.mod` gets asked for a server. The ordinary path now
walks names and never calls `search` at all.

**4. The kernel and the initrd are written to the front of the ISO.**
`--sort-weight 1000 /live/vmlinuz` and `--sort-weight 900 /live/initrd.img`
place them at LBA 49 and 5,996 (≈100 KiB and ≈11.7 MiB into the volume) instead
of 1.28 GiB and 1.24 GiB. Their reads therefore stay in the ISO file's first
extent wherever the file ends, which is what keeps a stick whose file touches the
volume's last clusters bootable. Measured layout after the change, from
`xorriso … report_lba`:

```
File data lba:  0 ,       49 ,     5947 , 12179392 , '/live/vmlinuz'
File data lba:  0 ,     5996 ,    23534 , 48197610 , '/live/initrd.img'
File data lba:  0 ,    38876 ,   638554 , 1307758592 , '/live/filesystem.squashfs'
```

This is a mitigation, not a repair of GRUB: an ISO file whose first extent is
smaller than about 64 MiB still cannot be read on exFAT. That case now produces
a message that says so instead of blaming a device.

**5. Diagnostics read the files, not just the names.** `try_boot` already
treated a `linux`/`initrd` failure as a failure, but it announced "loading the
kernel" before knowing, and the summary claimed a second device it may never
have tried. The menu now says "kernel and initrd read from …" only after both
commands return successfully, and the failure text distinguishes the only-device
case from the two-device case. The "Boot diagnostics" entry prints the state and
then, for every candidate, `ls -l` of `/live` followed by an actual
`linux`+`initrd` read, reported as `OK`/`FAILED` per file.

**6. The `check-config.sh` greps follow the new logic**, including a check that
no device name is stored with parentheses (the r18.6 bug in one line).

## Verified here

Every boot below is QEMU, against the published r18.7 ISO, with the kernel
command line and the menu's own state line read back from the serial console —
not inferred from a screenshot. "Login" means the serial console reached
`reawakening-pc login:`; the desktop was not photographed in every case.

| Boot path | Media | Menu state | Result |
| --- | --- | --- | --- |
| Optical, UEFI (OVMF) | El Torito image of the ISO | `live=[cd0] isofile=[]` | login |
| Optical, BIOS (isolinux) | the ISO as a CD | (isolinux: no GRUB menu) | login |
| USB image written with `dd`, UEFI | `.build/usb187.img` | (state line not captured) | login |
| Ventoy 1.1.19, UEFI, normal mode | FAT32 data partition, ISO contiguous | `live=[] isofile=[reiso]` | login |
| Ventoy 1.1.19, UEFI, GRUB2 mode | FAT32 data partition | `live=[loop] vtoyvdisk=[1]` | login |
| **Ventoy 1.1.19, UEFI, normal mode** | **exFAT, ISO in 3 runs, run 1 = 600 MiB** | `live=[] isofile=[reiso]` | **login** |
| Boot diagnostics entry, preselected | the exFAT stick above | `isofile=[reiso]`, then reads | `OK` for kernel and initrd |

Every row was run against the published image (`sha256 c1ff0f31…`), on sticks
whose copy of the ISO was under test at the same time: for the exFAT stick the
file was reassembled from its cluster runs and hashed, and it is the published
ISO byte for byte.

The exFAT row is the one that matters: it is the layout r18.6 failed on, and the
serial console shows

```
reawakening: loading the kernel from reiso
reawakening: kernel and initrd read from reiso; starting
Reawakening OS 0.3.0  reawakening-pc  ttyS0
```

with no `no server is specified.` anywhere in the log. The stick was built the
way a used Ventoy stick is built: the volume filled, three holes freed, the ISO
copied into them, giving `NoFatChain False` and runs of 4,800 + 4,800 + 993
clusters (`exfatmap.py`, which reads the cluster chain read-only from the image).

Also checked on the published ISO:

- `/live/vmlinuz` extracted from the image is still the built kernel, byte for
  byte: 12,179,392 bytes,
  `f080f76ab2012d27d408635dab803f4cda43a706639c8f98515702762df60b2d`;
- the ISO is 1,388,429,312 bytes, the same size as r18.6, with the kernel and
  initrd moved to LBA 49 and 5,996;
- `scripts/check-config.sh` passes, including the new r18.7 group.

## What is still unproven

- **The laptop.** There is no physical access to it from this build environment.
  r18.7 is proven to fix a defect that made the menu's primary candidate
  unusable on every medium this round tested, and it is proven to boot the exact
  media layout that failed here. It has not run on the machine that reported the
  error, and this section is the reason the release is labelled *awaiting
  physical verification*.
- **Where the laptop's ISO file sits on its stick.** Root cause 1 hit it
  regardless of layout. Root cause 2 depends on the file's clusters reaching the
  end of the volume; the kernel-at-the-front change removes the exposure for the
  kernel and initrd, but a stick whose ISO starts with less than ~64 MiB of
  contiguous space would still fail, and the diagnostics entry will say so.
- **Secure Boot.** Unchanged and still only testable on hardware.
- **The installer on the laptop's internal disk.** Not run; this round does not
  touch Calamares, and nothing here writes to an internal disk.

## If the laptop still fails

1. Photograph the "Boot diagnostics" screen: it now prints `OK`/`FAILED` for the
   kernel and the initrd on each device, which separates "the stick is
   unreadable" from "the menu asked for the wrong thing".
2. Test the same image written directly with `dd` — it is the path that does not
   involve anyone else's chain loader or exFAT. **That erases the whole USB
   device**, so pick the device by size and name before writing.
3. Recreate the Ventoy stick with its data partition as NTFS rather than exFAT,
   or copy the ISO onto an empty Ventoy stick so the file is stored in one
   extent. Both avoid the exFAT chain walk entirely.
