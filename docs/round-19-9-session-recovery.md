# Round 19.9 — graphics session recovery (software renderer retry)

**Status: published as GitHub prerelease test candidate `v0.3.0-r19.9`
(2026-12-22). ISO `reawakening-os-0.3.0-r19.9-amd64.iso`, 1,294,565,376 bytes,
SHA256 `d48f70360a32cf2f958b37dd1584435f927cd232791273297acf00eb3e805230`.
No physical hardware test yet. r19.7 remains the previous fallback.**

This round implements the first proposed correction from
`docs/round-19-9-boot-compatibility.md` (item A). It does not change the boot
loader, boot menus, kernel command line, initramfs, NVIDIA module loading, Safe
Graphics, Calamares, or installed-system boot configuration. It does not
replace labwc or redesign the desktop.

## What changed

| File | Change |
| --- | --- |
| `distro/config/includes.chroot/usr/lib/refurb/session-compositor` (new) | Runs labwc in the foreground with hardware GL first. If labwc exits with an error inside the startup window (20 s), it logs the failure and its output, writes bounded graphics facts, and retries **once** with `WLR_RENDERER=pixman`. No third attempt. Clean exit (status 0) ends the session without a retry. A failure after the startup window is not retried. |
| `usr/lib/refurb/session-launch` | The final line is now `exec /usr/lib/refurb/session-compositor` instead of `exec labwc`. Audio setup is unchanged. |
| `etc/profile.d/zz-refurb-desktop.sh` | Before starting the desktop, it checks for the recovery marker in `/run/refurb/session-failed-<uid>` (and the older runtime-directory location). If a marker exists, it stays in the tty1 login shell and prints the log path and the recovery commands. This stops automatic login from repeating a failed start. |
| `usr/lib/tmpfiles.d/refurb-session.conf` (new) | Creates `/run/refurb` with mode 1777 at boot, so the desktop account can write its marker. |
| `usr/lib/refurb/refurb-diag` | `44-renderer.sh` also records `WLR_RENDERER` and whether the recovery marker exists. The existing `60-session-log.sh` already includes the compositor output in `session.log`. |
| `hooks/normal/0500-session.hook.chroot` | Makes `session-compositor` executable (0755) in the image. |
| `scripts/check-config.sh` | Static checks for the first-attempt path, the one pixman retry, the clean-exit rule, no automatic reboot or watchdog, the wlroots pixman check, the recovery marker and console steps, the unchanged shell autostart, and the diagnostics. |
| `scripts/session-compositor-test.sh` (new) | Stub-compositor tests for the retry rules and for marker lifetime across removal of the runtime directory. |
| `scripts/qemu-iso-test.py` (new) | Test-only QEMU harness for live UEFI, live BIOS, Safe Graphics and installed-disk boot checks. Not shipped in the ISO. |

`etc/xdg/labwc/autostart` is unchanged. The Rust shell (`refurb-shell`) is
still started by `shell-supervisor` from labwc's autostart in both rendering
modes. It draws with `tiny-skia` through `wl_shm` and does not use the GPU
renderer. No Rust source file changed.

## Behavior in order

1. `refurb-session` → `session-launch` → audio setup → `session-compositor`.
2. Attempt 1: `labwc` with no renderer override. Hardware GL is tried first.
   There is no timer, no background monitor and no sleep before start, so a
   working computer sees the same startup sequence as before.
3. Labwc output goes to `${XDG_STATE_HOME:-$HOME/.local/state}/refurb/session.log`.
   The file is trimmed to 200 lines when it exceeds 400.
4. If labwc exits with status 0, the session ends normally. No retry.
5. If labwc exits with a non-zero status before the startup window ends, the
   script records the exit status and time, the GPU driver, connector status and
   the last kernel graphics messages. Then:
   - If the installed wlroots library exports `wlr_pixman_renderer_create`
     (Debian 13 ships wlroots 0.18.2, which does), attempt 2 runs once with
     `WLR_RENDERER=pixman`.
   - If it does not, the retry is skipped and the log says so.
6. If attempt 2 starts the desktop and later exits cleanly, the session ends.
   If attempt 2 exits with an error during the startup window, no further
   attempt is made.
7. Both attempts failed during startup: a marker
   `/run/refurb/session-failed-<uid>` is written (with a fallback in
   `$XDG_RUNTIME_DIR/refurb-session-failed` if `/run/refurb` cannot be written).
   The console shows the log path and three commands: `refurb-session` (try
   again), `refurb-diag` (collect logs), `reboot`. `/run` is cleared at reboot,
   and the marker does not vanish when the failed login session ends (logind
   removes `/run/user/<uid>` at that point). A new start removes it first.
8. On the next tty1 automatic login, the profile hook sees the marker, prints the
   same short message and returns to the interactive login shell. The desktop
   start does not repeat, so there is no automatic login loop. From that shell
   the user can run `refurb-session` again or use tty2–tty6 as before.

## Compositor hangs and "labwc is running but the desktop is unusable"

This round does **not** add a hang watchdog or automatic reboot. Investigation
result:

- A shell crash is already handled: `shell-supervisor` restarts `refurb-shell`
  and logs why it exited. It cannot help if the compositor itself fails.
- If labwc is still running but the screen is frozen, black, or shows tearing,
  the session cannot reliably tell "slow live boot on 2 GB RAM" from "hung GPU
  or stuck page flip". Killing and retrying labwc on a timer could interrupt a
  slow start, discard open windows, choose the wrong renderer, or loop when the
  kernel DRM driver is wedged and neither renderer can work.
- A safe automatic hang recovery needs a readiness signal from inside the
  session (for example, the Rust shell writes a "first frame shown" marker, or
  exposes the same state for a bounded check) before anything may restart the
  compositor. That is a separate change and needs separate approval. It is not
  included here.
- Manual path today: Ctrl+Alt+F2 opens tty2 with a normal login prompt because
  tty2–tty6 stay consoles. The user can run `refurb-diag` there and read the
  session log. Ending the user session (`loginctl terminate-user <name>`) lets
  tty1 start a fresh session. Holding the power key still switches the machine
  off. These steps are manual.

## Tests run here (simulated, not physical)

Results below are from scripts, stubs, a Debian 13 labwc/wlroots probe and QEMU,
not from physical hardware with a real GPU.

| Test | Result |
| --- | --- |
| `sh scripts/session-compositor-test.sh` | 8 passed, 0 failed: normal hardware start; startup failure then pixman success; repeated failure stops at 2 attempts with marker and recovery text; marker survives removal of the runtime directory; unsupported pixman skips retry; post-window failure is not retried; clean shutdown is not retried; manual retry clears the marker. |
| `sh scripts/check-config.sh` | All checks passed, including the new r19.9 group. |
| `cargo test` in `shell/refurb-shell` | 107 passed, 0 failed. No Rust file changed. |
| Real Debian 13 chroot (labwc 0.8.3-1, libwlroots-0.18 0.18.2-3) | Passed: hardware GLES2 without a DRM node exits 1; `session-compositor` retries once with pixman; real labwc and `refurb-shell` stay alive under pixman; `grim` writes a screenshot; direct pixman also works. |
| ISO build and `verify_iso` | Passed; `sha256sum -c` passed; image size and hash are above. |
| QEMU live UEFI (2 GB RAM, KVM) | Passed: live desktop starts; `session.log` shows the first hardware attempt and no pixman retry; `labwc` and `refurb-shell` run; `/run/refurb` is 1777; no recovery marker. |
| QEMU live BIOS | Passed: live desktop starts through the hardware attempt. |
| QEMU Safe Graphics entry (UEFI) | Passed: kernel command line has `module_blacklist=nouveau` and no `nomodeset`; desktop starts through the hardware attempt. |
| QEMU `refurb-install --uefi` into a 12 GB disk, then installed disk alone | Passed: installation exits 0 and reports `Reawakening OS is installed`; the installed disk boots alone to the desktop. The install test uses the account name `refurb`. |

Not tested here: physical hardware, a real GPU driver, the tty1 profile hook on
a physical login, 2 GB physical memory use, clean shutdown on hardware, recovery
from a compositor that stays running but draws wrong, and graphics on Craig,
Larry, the Dell Inspiron, the HP Pavilion and the older gaming desktop.

## Limits and what still needs hardware

- **Older gaming desktop (red flashes/tearing).** If the cause is wlroots GL
  rendering, the pixman retry helps only when labwc exits. If labwc stays
  running and draws wrong, this round does not change that; the hang path above
  applies. Owner evidence is still needed.
- **HP Pavilion hybrid NVIDIA.** A nouveau wedge happens before the compositor
  starts. This change cannot fix it: both compositor attempts will fail, and the
  user gets the recovery console. Safe Graphics remains the manual workaround
  until boot-level item B is approved.
- **Working computers.** The normal path is the same `labwc` process in the
  foreground with one extra shell script wrapper. Boot-time work is a few
  builtins; no extra delay or daemon was added. This needs a physical stopwatch
  or timestamp check on Craig (2 GB).
- The test ISO was built and tested in GitHub Actions only. Boot-critical
  files (GRUB, menus, kernel parameters, initramfs, Safe Graphics, Calamares,
  installed boot) are unchanged.

## Rollback

Revert this round's commit on `refurb/19.9-boot-compat`; r19.8 (`05543a4`) and
the r19.7 release stay untouched. The recovery marker is under `/run/refurb`
and is cleared at reboot.
