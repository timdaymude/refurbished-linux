# Round 19.2 — one parameter at a time

This round follows the owner's first confirmed physical boot of the newer system
on Larry (Lenovo IdeaPad Slim 3, Intel Core i3-N305). It changes **one thing**:
it adds a test entry that is the normal boot with `console=ttyS0,115200` removed
and nothing else changed. The normal entry, the kernel, the initrd, the squashfs
and every package stay exactly as r19.1 shipped them.

## 1. What the owner confirmed

- **r19.1's "trace boot" reaches the graphical desktop on Larry.** The photo
  shows labwc running, the Rust shell drawing its bar and the four workspace
  boxes on the taskbar. This is the first confirmed physical boot of an
  r19-series image on Larry.
- The ordinary entry was **not** confirmed on r19.1. The r19 and r18.8 reports
  stand: the normal entry and Safe Graphics stopped before the desktop, on a
  console whose last lines were ACPI messages containing `AE_ALREADY_EXISTS`,
  and `Ctrl+Alt+F2` showed no prompt.
- The ACPI messages remain **unconfirmed as the cause**. Nothing here disables
  ACPI, changes a driver, or replaces the kernel.

The ACPI messages matter as a clue, not a verdict: `AE_ALREADY_EXISTS` is a
namespace collision in the firmware's own tables. It is printed while the kernel
reads those tables, and it appears on machines that boot normally too. A boot
that stops while printing is better explained by something that holds the
console than by the text of the message.

## 2. The exact command lines, read out of the published images

Both menus were extracted from the published ISOs with `xorriso` and compared
with `diff`; this is the text those files contain, not the text this repository
was expected to contain.

`diff` of r19 against r19.1 reports one kind of change per menu: the new trace
entry, plus the ISO's own file name in the loopback search. **The normal entry
is byte-identical in r19 and r19.1**, on both firmware paths.

### UEFI (GRUB)

Every live boot on this menu goes through `try_boot`, which names the consoles
itself:

```
boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin $2
```

| image | entry | effective kernel command line |
| --- | --- | --- |
| r19 | Start Reawakening OS | `boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash` |
| r19.1 | Start Reawakening OS | the same string |
| r19.1 | Start Reawakening OS (trace boot) | `boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin loglevel=7 plymouth.enable=0 systemd.show_status=1 debug` |

### BIOS (isolinux)

| image | entry | effective kernel command line |
| --- | --- | --- |
| r19 | Start Reawakening OS | `boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash` |
| r19.1 | Start Reawakening OS | the same string |
| r19.1 | Start Reawakening OS (trace boot) | `boot=live components live-config.nottyautologin loglevel=7 plymouth.enable=0 systemd.show_status=1 debug` |

When the kernel is loaded from the ISO *file* on a partition (Ventoy, or a
copied ISO), `findiso=/reawakening-os-0.3.0-rNN-amd64.iso` is inserted in front
of `$2` on the first candidate. It is the same on every entry.

### The two conclusions this comparison forces

1. **On UEFI, the trace entry still sets `console=ttyS0,115200`.** The r19.1
   text claimed the trace entry "leaves `console=ttyS0` out on purpose". That is
   true of the BIOS menu only. `try_boot` hard-codes both consoles, and the
   entry's extra parameters are appended after them, so the UEFI trace entry
   shipped with the serial console present.
2. **Therefore a successful trace boot does not by itself implicate the serial
   console.** If Larry booted the UEFI menu, the working boot had `ttyS0` on it,
   and the only difference from the failing normal entry is
   `quiet splash` versus `loglevel=7 plymouth.enable=0 systemd.show_status=1
   debug`. If Larry booted the legacy (BIOS) menu, the working boot had no
   `ttyS0`, and the serial console is still a live candidate.

The firmware mode Larry used is the one fact that separates these two readings,
and the boot menu itself shows it: the GRUB screen with the project's graphical
theme is UEFI, and the blue `vesamenu` list with the ASCII artwork is BIOS.

**The owner has since photographed the graphical GRUB menu, so Larry booted
UEFI.** That settles it: the successful r19.1 trace boot carried
`console=ttyS0,115200`, and the serial-console explanation is therefore
**less** likely than the r19.1 text suggested. What remains as the difference
between the working trace boot and the failing normal boot is the diagnostic
logging - `loglevel=7`, `systemd.show_status=1`, `debug` - and the effect that
more output has on the pace of startup. The new test entry still has value: it
removes one variable on its own, and if the normal entry fails while it boots,
the serial console becomes a contributing factor anyway. If both behave the
same, the logging and timing path is the one to study next.

What the other parameters actually do on this image:

| parameter | effect here |
| --- | --- |
| `console=tty0 console=ttyS0,115200` | kernel prints to both; the last `console=` becomes `/dev/console`, so systemd's output goes to the serial port as well. A UART that is described by the firmware but never drains holds the write. |
| `quiet` | lowers the kernel and systemd log level; it does not change any driver or service. |
| `splash` | inert: this image has no Plymouth binary, so nothing reads it. |
| `plymouth.enable=0` | also inert, for the same reason. |
| `loglevel=7` | prints kernel messages the default level hides. |
| `systemd.show_status=1` | prints each unit as it starts. |
| `debug` | systemd prints at debug level, and live-boot's own scripts print each device they examine for the squashfs. |

So on UEFI the trace boot differs by **verbosity and pacing**, not by hardware
configuration. A boot that succeeds when it prints more, and fails when it
prints less, points at timing or at whatever consumes the log (the console),
not at a driver.

## 3. The controlled test in the r19.2 image

The test entry is the normal entry with one parameter removed:

```
menuentry "Start Reawakening OS (no serial console)"
    boot=live components console=tty0 live-config.nottyautologin quiet splash

LABEL live-noserial
    boot=live components console=tty0 live-config.nottyautologin quiet splash
```

Everything else is r19.1, verified rather than asserted:

- `filesystem.squashfs` in the r19.2 ISO is the r19.1 file, taken from the
  published ISO and checked by md5 (`50ac7340a1eb894779157b22c4da8f17`) before
  and after the build.
- the kernel and the initrd are the same files, and the ISO read-back compares
  their sizes inside the image against the build tree.
- the normal entry, Safe Graphics, Recovery Text Console, Verbose Boot, Trace
  Boot and Memory Report are unchanged.
- the serial console is still available: the normal entry, the other entries
  and the GRUB serial mirroring are untouched. Only the new entry omits it.

The change is one line in each menu plus the `try_boot` refactor needed to let
an entry choose its consoles. `scripts/check-config.sh` fails the build if the
normal entry, the new entry or the serial console is altered in the wrong way.

## 4. What Larry's next test decides

Boot the r19.2 image and choose **Start Reawakening OS (no serial console)**.
Then, in the same session, choose the ordinary **Start Reawakening OS** and note
whether it differs. Note which menu appeared (GRUB theme = UEFI, blue text menu
= BIOS).

| observation | conclusion | next step |
| --- | --- | --- |
| no-serial boots, normal does not | `console=ttyS0,115200` is a confirmed cause on this machine | remove it from the default entries in both menus, keep it on a serial entry |
| both boot | the serial console is not the cause; the trace entry's success came from its other parameters (pacing) or from the medium | compare against the r18.7 stick on the same port, and keep the trace entry for logs |
| both stop | the serial console is not the cause, and the ACPI text is still only a clue | the next test is the BIOS trace entry, which really does omit `ttyS0`, then the `journalctl` path below |
| the new entry does not appear | the image was not written in full | rewrite with dd; compare the sha256 |

If a boot still stops, `Ctrl+Alt+F2` gives a getty on tty1–tty6 in this image.
A prompt means the kernel and systemd are alive and the stop is at the desktop;
no prompt means the kernel is wedged. With a prompt, `journalctl -b -p 3 |
tail -60` names the unit.

## 5. What was tested here, and what was not

Tested: `scripts/check-config.sh` (all groups, including the new r19.2 group);
the ISO read-back (`verify_iso`: both menus, both El Torito images, the
isohybrid MBR, the kernel, the initrd and the squashfs against the build tree);
the r19.2 squashfs taken back out of the ISO and compared by md5 with the r19.1
file (`50ac7340a1eb894779157b22c4da8f17`, unchanged); the shipped normal entry
compared line by line with the r19.1 one (identical in both menus); QEMU/OVMF
boots of the normal entry and of the no-serial entry.

Both reached the desktop: wallpaper, centred launcher group, four unnumbered
workspace boxes at the far left with the active one filled, sound and network
icons in the bar. The GRUB menu highlighted `Start Reawakening OS (no serial
console)` in the second boot, and GRUB then printed `loading the kernel from
cd0` / `kernel and initrd read from cd0; starting`, so the entry and the
`$live_console` refactor work on the real menu, not only in the text of the
config.

One side observation that confirms the parameter reaches the kernel: on the
no-serial boot the serial log stops at GRUB's own output, because the kernel has
no console on `ttyS0` to write to; the normal entry's boot is unchanged in every
other way.

The BIOS (isolinux) path was booted too, normal entry: the blue text menu, then
the same desktop and the same four workspace boxes.

![r19.2 normal entry, QEMU/OVMF desktop](screenshots/r19-2-normal-desktop.png)

![r19.2 no-serial entry, QEMU/OVMF desktop](screenshots/r19-2-no-serial-desktop.png)

![r19.2 normal entry, QEMU/BIOS desktop](screenshots/r19-2-bios-desktop.png)

The images look alike because the boots succeed the same way; they are there to
show that both firmware paths finish, not to compare the entries.

The **trace boot** was booted as well, because it is the entry the owner has
confirmed on hardware and the refactor must not change it: same result, desktop
with the welcome window open and four workspace boxes on the bar. Its parameters
are the r19.1 ones, unchanged.

![r19.2 trace entry, QEMU/OVMF desktop](screenshots/r19-2-trace-desktop.png)

Safe Graphics was **not** re-booted here. Its parameters and code path are
unchanged from r19.1, and the UEFI normal boot exercises the same `try_boot` and
`live_boot` code with the same extra arguments. It stays in both menus.

Not tested, and not claimable from here: Larry, any physical machine, USB
hardware, i915, or which of the two readings of the trace success is true. QEMU
has no i915, no phantom UART and no real stick, so it cannot reproduce the
failure. **The correction is not confirmed until the ordinary boot reaches the
desktop on Larry.**

Status of the image: built and verified locally on 2026-12-09, **not
published**. It is held until the owner confirms that its normal entry boots,
because publishing it as a fix would claim a cause that hardware has not shown
yet.

## 6. Files changed

- `scripts/mkiso.sh` — `try_boot` takes its consoles from `$live_console`;
  `start_live` sets the serial list, `start_live_noserial` sets the screen only,
  and both call the unchanged body as `live_boot`; new `live-noserial` label and
  `Start Reawakening OS (no serial console)` entry; the trace entry's comment
  now states the UEFI truth; `verify_iso` checks the new label and entry.
- `scripts/check-config.sh` — new "r19.2" group (test entry in both menus, one
  parameter changed, normal entry and serial console preserved).
- `README.md`, `docs/limitations.md` — confirmed physical trace boot, the UEFI
  trace finding, and the open question.
