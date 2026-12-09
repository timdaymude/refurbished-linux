# Round 19.3: the installation candidate

Larry's owner has now booted **r19.2's normal entry to the desktop twice**, and
the **no-serial entry** and **r19.1's trace entry** also reach the desktop. ACPI
warnings print during those boots. The cause of the earlier stops is still
unconfirmed, and this round does not claim to have fixed it: it changes the boot
menu only, and it asks the questions that a live boot cannot answer - the
installer's.

## 1. What the hardware results settle

| Test on Larry (Lenovo IdeaPad Slim 3, i3-N305, 8 GB) | Result |
| --- | --- |
| r19.1 trace boot (UEFI, `console=ttyS0` present) | desktop |
| r19.2 no serial console entry | desktop |
| r19.2 normal entry | desktop, twice, no keys pressed |
| r19.2 normal entry, ACPI BIOS Error lines on screen | desktop anyway |

Three consequences:

1. **The ordinary boot configuration is not definitively broken.** It booted
   twice from the same stick without help, so the earlier report describes a
   stop that does not always happen. Slow startup and an intermittent fault are
   back on the table; the evidence no longer supports "r19 never boots here".
2. **`console=ttyS0,115200` is not the cause.** The successful trace boot on
   UEFI carried it (the published UEFI menu sets it), and the normal entry that
   booted twice carries it. A parameter that is present on three working boots
   cannot be the thing that stops the normal boot.
3. **The diagnostic logging is not required.** The normal entry has no
   `loglevel=7`, no `debug`, and it reached the desktop.

What remains unknown is why the earlier attempts stopped. r19.3 does not guess:
it keeps the entry that boots, byte for byte, and changes nothing in the kernel,
the drivers, the firmware packages or the system.

## 2. The menu

r19.3 removes the r19.2 test entry and nothing else. Both menus now offer:

| Entry | Kernel command line |
| --- | --- |
| Start Reawakening OS | `boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash` |
| Start Reawakening OS (safe graphics) | the same + `module_blacklist=nouveau modprobe.blacklist=nouveau` |
| Start Reawakening OS (recovery text console) | the normal entry without `quiet splash`, + `module_blacklist=nouveau modprobe.blacklist=nouveau nomodeset` |
| Start Reawakening OS (verbose boot) | the normal entry without `quiet splash` |
| Start Reawakening OS (trace boot) | `boot=live components live-config.nottyautologin loglevel=7 plymouth.enable=0 systemd.show_status=1 debug` |
| Memory report (support / benchmark boot) | the normal entry + `refurb.measure=1` |
| Boot diagnostics (support / report to the project) | GRUB only: reads the kernel and initrd from each device |

The **removed** entry is `Start Reawakening OS (no serial console)` and its
`live-noserial` label. It was added in r19.2 to compare two boots that differ by
one parameter; that comparison is finished, and its result (the serial console is
not the cause) is above. An installation image should not offer two ways to boot
the same system.

The **normal entry is unchanged**, character for character, from r19, r19.1 and
r19.2, in both menus. `scripts/check-config.sh` now fails if it changes, if the
test entry comes back, or if an ACPI or modeset workaround is added to the
normal or safe-graphics entry.

## 3. Nothing else changed

The root filesystem of this image is the r19 root filesystem, byte for byte:
`filesystem.squashfs` read back out of the ISO is md5
`50ac7340a1eb894779157b22c4da8f17`, the same file as in the published r19, r19.1
and r19.2 images. So every r19 improvement is present and unmodified:

- the four unnumbered workspace boxes at the far left of the bar, with active
  and occupied indicators and `Super+1..4`;
- the centred launcher group and the 11 px launcher scrollbar;
- Brave and the web-app entries on the desktop and in the launcher;
- Cockpit refusing passwordless accounts, and the installer's live-account
  removal being fatal rather than cosmetic;
- the installer measuring the space it needs and refusing an undersized disk
  before writing anything;
- the live account, its passwordless sudo rule and the installer shortcut being
  removed from the target;
- the HP Pavilion Safe Graphics path, carried into the installed menu only when
  that entry was the one booted.

No package was upgraded in this round. That is deliberate: a package upgrade
inside an installation candidate would be a second change with no test of its
own, and this round exists to make the tested system installable, not newer.

## 4. The ACPI messages

Larry prints, during a boot that succeeds:

```text
ACPI BIOS Error (bug): Failure creating named object [\...], AE_ALREADY_EXISTS
ACPI Error: AE_ALREADY_EXISTS, During name lookup/catalog
```

These come from ACPICA, the kernel's ACPI interpreter, while it loads the
firmware's tables. `AE_ALREADY_EXISTS` means the firmware defined the same named
object twice (the reports name USB controller objects), ACPICA refuses the
second definition, prints the message and carries on. Nothing that the boot
needs stops there - the machine reached the desktop with them on screen.

**Why they appear at all.** The normal entry passes `quiet`, which sets the
console log level to 4; these messages are level 3 (KERN_ERR), so they pass that
filter. They are not printed because of `loglevel=7`; that entry would print
much more.

**What could hide them, and why this round does not do it.**

| Option | Effect | Why it was not used |
| --- | --- | --- |
| `loglevel=3` on the normal entry | hides **every** level-3 message from the screen | an error that matters would also be hidden; the requirement is to keep troubleshooting information |
| `acpi.debug_layer` / `acpi.debug_level` | only *adds* ACPI output | cannot subtract it |
| `acpi=off` / `acpi=ht` | stops ACPI table processing | disables power, battery, lid and thermal handling - banned by the request |
| a brand or splash screen that paints over the text | hides the text and any real message after it | a separate feature, and it can mask a real failure |

There is no kernel option that filters ACPI interpreter messages only. The
messages are still in the log either way: the ring buffer and the journal keep
what the console filter drops, so the information is not lost by a quieter boot,
only moved out of sight.

**Decision:** the boot parameters are unchanged. The messages are documented as
firmware noise that is safe to ignore **on a boot that reaches the desktop**, and
as a thing to report **on a boot that does not**. To read them on a running
system:

```sh
journalctl -k -p 3 | grep -i acpi
dmesg | grep 'ACPI BIOS Error'
```

A blank screen on the normal entry plus these lines in the trace boot is a
different, real fault and is not covered by this decision.

## 5. Installation readiness

| Requirement | Status |
| --- | --- |
| r19.2's configuration reviewed | done: one test entry, nothing else (section 2) |
| working normal boot preserved | done: entry byte-identical, checked by `check-config.sh` |
| temporary diagnostic entries removed where justified | done: the no-serial entry is gone; trace, recovery, verbose and memory report stay as support paths |
| live session starts reliably in the automated tests | QEMU: UEFI, BIOS and safe graphics, see section 6 |
| installer functions | QEMU: Calamares install into a blank 12 GiB virtual disk, see section 6 |
| r19 security fixes intact | same squashfs, so Cockpit's password rule and the fatal live-account removal are the r19 files |
| installation leaves no live account | `calamares-verify` runs in the target and fails the job if `refurb` survives, if its sudoers file is present, or if the new account has no password |
| disk-space check before erasing | `requiredStorage: 8` and the r19 module configuration are the r19 files; the r19 build refused a 4 GiB disk before writing |
| installed system configured | `calamares-finalize`: initramfs, `update-grub`, Cockpit socket, live files removed, desktop settings copied |
| installed boot path works | see section 6: the installed disk boots alone, with no medium attached |

## 6. Tests

Everything here is QEMU on the build machine. QEMU has no i915, no real
firmware and no serial port: it proves that the image does what it should, not
that Larry will.

| Test | Result |
| --- | --- |
| `scripts/check-config.sh` | all groups pass, including the r19.3 group |
| ISO read back (`verify_iso`) | menus, both El Torito images, isohybrid MBR, kernel, initrd, squashfs and `unpacked-size` |
| squashfs inside the ISO | md5 `50ac7340a1eb894779157b22c4da8f17`, the r19 file |
| QEMU/OVMF, normal entry | desktop, 1280x800, four workspace boxes, Install shortcut (screenshot) |
| QEMU/SeaBIOS, normal entry | desktop (screenshot). The first attempt was photographed at 330 s and still showed the tty1 text console; the same boot at 430 s showed the desktop. This is boot time, not a fault: with the same image, the live session needs longer under SeaBIOS in QEMU than under OVMF. |
| QEMU/OVMF, safe graphics entry | desktop (screenshot) |
| QEMU/OVMF, Calamares install into a blank 12 GiB virtual disk | "All done." page - Calamares only shows it when every job, including the finalize and verify jobs, exited 0 (screenshot) |
| the installed disk, alone | boots with **no medium attached** to the installed desktop: welcome page, bar, clock, and no Install shortcut (screenshot) |

The install was driven through the same Calamares pages a person uses: Welcome,
Location, Keyboard, Partitions (**Erase disk**, then the confirmation dialog),
Users (name, login, computer name, password twice), Summary, Install. The
default entry booted the live system; nothing was pre-seeded in the disk image.

What "All done" means here is specific, because `calamares-verify` fails the job
rather than showing that page: the live account `refurb` was gone from the
target, its sudoers file was gone, the new account `testuser` existed, was in
`sudo` and had a password, `/etc/fstab` had a root entry, and `/boot` had an
initramfs. "The installed disk boots alone" means the ESP, the bootloader and
`/etc/default/grub` produce a working menu without the stick in the machine.

![r19.3 normal entry, QEMU/OVMF desktop](screenshots/r19-3-uefi-normal.png)

![r19.3 BIOS boot, desktop](screenshots/r19-3-bios.png)

![r19.3 safe graphics entry, desktop](screenshots/r19-3-safe.png)

![Calamares installing r19.3 into a virtual disk](screenshots/r19-3-installer-running.png)

![the installed disk, booted with no medium attached](screenshots/r19-3-installed-boot.png)

## 7. Installing on Larry: what it costs

**There is no in-place upgrade, and this image does not add one.** The installer
is Calamares with `initialPartitioningChoice: none` and manual partitioning
disabled: the only choice it offers is which disk to **erase**. An installation
therefore replaces everything on the chosen disk - the r18.7 system, its
applications, its settings and the files in its home directory. It does not keep
a dual boot either, because manual partitioning is off.

Before installing, the owner should:

1. Copy every file that matters to another disk. `/home` is not preserved.
2. Write down the Wi-Fi password and any account password that will be needed.
3. Keep the r18.7 ISO (`v0.3.0-r18.7`, still published) so the machine can be
   put back the way it was.
4. Note that the installed system gets the account created in the installer, and
   `refurb` does not exist on it.

Rollback means installing r18.7 again from its ISO - the same erase - because
nothing of the old system is left on the disk.

## 8. Files changed

- `scripts/mkiso.sh` - removed the `live-noserial` label, the
  `start_live_noserial` function and the `Start Reawakening OS (no serial
  console)` entry; the trace entry's comment no longer refers to it; the ISO
  read-back lists no longer expect the entry. The normal, safe-graphics,
  recovery, verbose, trace and memory entries are unchanged.
- `scripts/check-config.sh` - the r19.2 group is replaced by an r19.3 group that
  asserts the test entry is gone, the normal entry is the tested one, and no
  ACPI or modeset workaround was added to the normal or safe-graphics entry.
- `docs/round-19-3.md` (this file), `README.md`, `docs/limitations.md`,
  `docs/releases.md`.

## 9. Not verified

- **The install on Larry.** Every install in this report was QEMU with a virtual
  disk. Real firmware, a real internal disk and a real ESP are untested.
- **The earlier stops.** They are recorded, not explained. A boot that stops
  again should be photographed and followed with the trace entry; the ACPI lines
  are not an explanation on their own.
- **Graphics on Larry's i915.** QEMU has no Intel GPU; the desktop there is
  llvmpipe on the emulated VGA.
- **Secure Boot**, unchanged and still unsigned.
