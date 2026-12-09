# Limitations and known gaps

This is the list you should read before believing a claim about Reawakening
OS. It is ordered by how much it could hurt.

## Round 19.3: the installation candidate, and what is still open

- **No installation has been made on physical hardware.** Every install in this
  round was QEMU with a virtual disk: Calamares wrote to a blank 12 GiB image,
  reported All done, and that image then booted alone to its own desktop. Real
  firmware, a real internal disk and a real ESP are untested.
- **The earlier stops on Larry are recorded, not explained.** The normal entry
  now boots there twice, so the ordinary configuration is not definitively
  broken, but nothing here says what stopped the earlier attempts. Slower
  startup and an intermittent fault remain candidates. A boot that stops again
  should be followed with the trace entry, not with a guess.
- **The ACPI BIOS Error lines stay.** They come from the firmware defining the
  same named object twice; the boot reaches the desktop with them. No kernel
  option filters ACPI messages only: `loglevel=3` would hide every error-level
  line, and `acpi=off` would disable power and thermal handling. They remain in
  `journalctl -k` and `dmesg` either way. A machine that stops *and* prints them
  is a different fault and is not covered by this decision.
- **There is no in-place upgrade.** The installer erases the chosen disk: the
  previous system, its applications, its settings and its home directory are
  gone. The r18.7 ISO stays published for rollback, and a backup is needed
  before an install on any machine that is in use.
- **Boot time under SeaBIOS in QEMU is longer than under OVMF.** The same image
  was still at the tty1 text console when photographed at 330 s and showed the
  desktop at 430 s. That is a measurement here, not a limit of the image, and it
  is why a slow boot should not be read as a failure.
- **The installer's progress page draws its slide text on a white panel.** It is
  the r14 cosmetic bug, unchanged; the install itself is unaffected.

## Round 18.8: the black screen after the menu is not yet proven fixed

- **Nothing here was reproduced on the laptop.** The build environment has no
  NVIDIA GPU, so the failing initialisation cannot be run here at all. What is
  proven is a property of the image: its initramfs is built with `MODULES=most`
  and ships `nouveau`, so udev loads the driver for an NVIDIA GPU in early
  userspace on every boot of the live medium, with no blacklist anywhere and no
  menu entry that skips it. That is consistent with the reported evidence
  (nouveau FIFO/DMA/memory errors, a stop that no VT switch recovers) but it
  does not exclude the two other candidates: the compositor choosing a DRM
  device with no connected output, and the working display being wired to the
  discrete GPU. The new menu entries are also the test that separates them.
- **The new entries were verified in QEMU only.** Safe graphics reaches the
  desktop, the recovery entry keeps a visible console with `nomodeset`, and a
  control boot shows `module_blacklist=` preventing an initramfs module load.
  None of that exercises the 940MX.
- **`nouveau.modeset=0` does not disable the driver.** It skips the display
  mode and leaves the GPU initialisation that was failing. The new entries block
  the module instead, in both the kernel's loader and libkmod.
- **The installed system on a hybrid machine is a one-line change that has not
  run on hardware.** `refurb-install` adds the parameters when it sees an NVIDIA
  display device *and* another display controller; the hybrid path itself has
  not been executed.

## Round 18.7: what the fix can and cannot promise

- **The laptop still has to confirm it.** Every boot in this round was QEMU.
  What *is* proven is that r18.6 asked GRUB for the kernel with a doubled device
  name (`((reiso))`, which GRUB parses as a network path and answers with
  `error: no server is specified.`) — the exact first line on the laptop's
  screen — and that r18.7 reads the kernel and initrd from the same stick r18.6
  failed on. The machine itself has not run it.
- **GRUB's exFAT driver has a second fault that this round mitigates, not
  fixes.** On a stick whose ISO file occupies the volume's final clusters, GRUB
  2.12 refuses a valid cluster (`error: invalid cluster 48886.`) and the read
  returns zeros, which the kernel load reports as `invalid magic number.`. The
  kernel and initrd are now at the front of the ISO, so their reads stay in the
  file's first extent; a stick whose first extent is smaller than ~64 MiB would
  still fail, and the diagnostics entry will say so instead of blaming a device.
- **The recommended workarounds are the ones that avoid that driver.** Writing
  the image with `dd`/raw (which erases the whole USB device), copying the ISO
  onto an empty Ventoy stick so the file is one piece, or recreating the Ventoy
  data partition as NTFS.
- **Secure Boot** is unchanged and still only testable on hardware.
- **Nothing writes to an internal disk.** The installer was not run against one,
  and this round does not touch Calamares or the partitioning hooks.

## Round 18.6: the kernel load, and what could not be tested here

- **The laptop that reported the problem was not available again.** Every boot
  in this round was run in QEMU, and the report says so: r18.6 is proven not to
  read the kernel through a chain loader's virtual device when the ISO file is
  readable, and that read path is proven to work on a Ventoy stick here — but
  the machine that printed `invalid magic number` has not run it.
- **Ventoy on exFAT was not exercised.** Ventoy formats its data partition as
  exFAT by default and the test stick here is FAT32, because this build
  environment cannot create an exFAT filesystem. GRUB's `exfat` driver and the
  initramfs's `exfat` module are both in the image, but the path itself is
  untested.
- **Ventoy's GRUB2 mode still loads the kernel from Ventoy's virtual device.**
  It boots here, because that mode appends `rdinit=/vtoy/vtoy` and injects an
  init that needs the disk Ventoy prepared, so the menu deliberately leaves it
  on that path. If the virtual device is what fails on the laptop, normal mode
  is the one to use — that is the mode this round changed.
- **The Intel firmware load is still unobserved.** The r18.5 packages are in the
  image unchanged; only a boot that reaches the desktop on the laptop settles
  whether i915 finds its blobs.
- **Secure Boot** is unchanged and still only testable on hardware.

## Round 18.5: the GPU firmware, and what could not be tested here

- **The laptop that reported the problem was not available.** The fix is
  measured against its exact kernel messages — `i915/tgl_guc_70.bin: fetch
  failed -ENOENT`, `Enabling uc failed (-5)`, `declaring it wedged!` — and the
  image now contains that file, in the squashfs and in the initramfs, along
  with every other name the i915 module can request. But there is no Intel GPU
  in the build environment, so the firmware load itself was not observed. Only
  the IdeaPad can confirm it.
- **Ventoy was tested with a hand-built stick.** The build host has no root and
  no loop devices, so `Ventoy2Disk.sh` could not run. The stick was assembled
  from Ventoy 1.1.19's own `boot/boot.img`, `boot/core.img`, its
  `ventoy.disk.img` and its partition layout, with the ISO on a FAT32 data
  partition. Ventoy booted, showed its menu, listed the ISO and booted it in
  both UEFI modes. Ventoy's **legacy-BIOS** path and Secure Boot were not run;
  Secure Boot was off in the report, and the EFI binary is unsigned as before.
- **Installing onto the laptop's UFS disk was not tested.** The installer was
  only opened (in a VM with no disk, where it correctly refuses).
- **21 optional amdgpu blobs are still absent.** They are `*_cap.bin`,
  `*_ip_discovery.bin`, `*_kicker.bin`, `*_toc.bin` and `*_mes.bin` files that
  Debian's `firmware-amd-graphics` does not ship at all; the GCN/RDNA firmware
  that older AMD machines need is complete.
- **The `i915` blobs cost about 39 MB in the image.** The ISO grew from
  1,349,664,768 to 1,388,429,312 bytes. Nothing was removed to make room, and
  there is no extra service or daemon.

## Round 18.4: the launcher grid, and what it cannot promise

- **Brave's own *Install app* menu item was not exercised.** Brave cannot be
  driven through its tab and window UI in the build environment (a synthetic
  pointer drops most clicks under TCG), so the entry such a menu item writes
  was produced by hand over the serial console — a desktop entry in
  `~/.local/share/applications` with `Exec=brave-browser --app=…` and an `Icon=`
  name, plus a PNG in `hicolor/48x48/apps`. What is proven is that the shell
  treats an entry of that shape like any other application, live, while the
  launcher is open. If Brave ever writes its entry somewhere else, or points
  `Icon=` at an SVG that exists only inside a theme, the grid shows the
  Reawakening glyph instead of Brave's picture.
- **Icon lookup finds PNGs, not the whole icon theme system.** An absolute
  path, a `.png` name, or a name in `hicolor` under `~/.local/share/icons`,
  Flatpak's exports, `/usr/share/icons` or `/usr/share/pixmaps` is found. SVG
  icons fall back to the drawn glyph; there is no SVG renderer and no icon-theme
  package in the image.
- **The grid is only as complete as the desktop entries.** An application with
  no `.desktop` file, or one marked `NoDisplay=true` or `Hidden=true`, is
  correctly absent — that is the same rule every other menu uses. Terminal
  programs that ship no entry are not listed.
- **The catalogue watcher is new in this round.** The first
  `~/.local/share/applications` (the one Brave creates) was invisible until the
  launcher was reopened; the watcher now also watches each catalogue directory's
  parent and re-adds its watches after every event. Verified in the guest by
  creating and deleting an entry with the launcher open, but it is a fresh fix.
- **Memory was measured in an emulator, not on a 2 GB laptop.** With the
  launcher open on a 2048 MB guest the shell held 60 MB and the machine had
  1.5 GB available; the icon cache is capped at 128 pictures and only drawn
  tiles are loaded. The real proof is still Craig's Chromebook.
- **Pin to Taskbar is pointer-only.** The launcher's right-click menu has no
  keyboard equivalent, the same as the desktop's existing menus; unpinning an
  application the image pins (`X-Refurb-Taskbar`) is possible and is remembered
  in `taskbar-unpinned`.

## Round 18.3: the password dialog, the store, and the earbuds

- **The administrator password dialog is fixed and verified; the store's
  Install button now starts its work.** One file caused both reports:
  `/usr/lib/polkit-1/polkit-agent-helper-1` shipped `0755` instead of `4755`, so
  PAM could not read `/etc/shadow` and authentication failed before a password
  could be typed. It comes from one list again, `scripts/setuid-restore.sh`,
  which the build applies in both stages, verifies, and fails on.
- **A large Flatpak still cannot be installed from the live medium.** The
  overlay is 987 MB at 2 GB of RAM and 2.0 GB at 4 GB; VLC plus
  `org.kde.Platform` needs about 1.5 GB. The store now starts the install and
  says *Not enough disk space for operation* instead of sitting at *Preparing…*.
  Installing from the installed system is unaffected.
- **The Bluetooth volume change is configuration-only until Craig listens.**
  `bluez5.enable-hw-volume = false` is in the image, parses and loads, and the
  built-in output path is untouched. Whether the earbuds' own buttons and the
  bar now agree is a hardware test.
- **The store takes minutes to appear when it is not started from the desktop.**
  Started from a serial console during testing it printed *No App Data Found*
  and mapped its window about a minute later; started the way the desktop starts
  it, it listed the catalogue normally. That is the test harness, and it is why
  the store was driven in short windows.

## Round 18.2: the keyboard, and what is left

- **The keyboard fault is fixed where it was found, and still needs Craig.**
  It was reproduced in the emulator on the r18.1 ISO and it is gone on the r18.2
  ISO — the desktop's rename no longer holds the keyboard after the keyboard
  moves to a window. It is a compositor/protocol bug, not a hardware one, so the
  fix should hold on the Chromebook, but the owner's own machine is the test
  that counts. If it ever happens again, the shell logs
  `desktop keyboard interactivity: Held/Off` to its own log; a `Held` that never
  becomes `Off` is the thing to send.
- **`Super + Space` was verified once, not repeatedly.** It opens the launcher
  when Super is genuinely held down (seen from a cold session). Repeating the
  chord through QEMU's synthetic keyboard was unreliable — the modifier was
  dropped and the space reached the page — which is a limit of the test harness,
  not of labwc (the binding and keymap are r18.1's and unchanged). What the
  round *did* find through this is real, and is fixed: a panel whose first
  buffer could not be allocated used to hold the keyboard while showing nothing.
  If typing ever disappears again with no window to show for it, that is the
  shape of the fault to look for first.
- **A second display, Bluetooth hardware, Jellyfin through Brave and a real
  security patch** are still untested for the same reasons as in r18.1: no
  hardware, no server, and no patch on the day.
- **Desktop file management is one file at a time.** Cut/Copy act on a single
  icon (the last one selected); there is no multi-select rectangle on the
  desktop. Paste never overwrites and refuses to paste a folder into itself.
- **Permanent Delete can only reach `~/Desktop`.** That is deliberate: the
  desktop is not a general file manager, and Files still has its own delete.
- **A desktop rename is committed, not cancelled, when another window takes the
  keyboard.** That is the safe choice (the typed name is rarely meant to be
  thrown away), but it differs from a modal dialog that would refuse to lose
  focus.

## Round 18.1: the fixes that still need the laptop

- **Bluetooth reconnection is configuration-verified only.** The BlueZ policy
  (`JustWorksRepairing=always`, auto-enable, seven retries) and the sequential
  pair/trust/connect code were checked, but no adapter or earbuds were available
  here. The case in point — earbuds returned to their case, then taken out — is
  the one to repeat on Craig.
- **The Jellyfin-in-Brave audio delay has an identified cause and a fix, not a
  listening test.** WirePlumber 0.5 ignores `node.suspend-on-idle`; the built-in
  outputs now set `session.suspend-timeout-seconds = 0`. Jellyfin Media Player
  is deliberately still installed until the browser path is confirmed.
- **No security patch was actually installed.** The timer and the policy are
  verified, and `apt-daily-upgrade.service` was run on the live image: it loaded
  the security-only origins, completed `status=0/SUCCESS` with no interaction,
  and logged "No packages found that can be upgraded unattended". Nothing here
  proves a patch installs on a day Debian publishes one.
- **PCManFM 1.4 has no custom context-menu actions.** The archive entries are
  PCManFM's own (Compress…, Extract Here, Extract To…), routed through
  `libfm`'s archiver list to the tested helper. Labels are therefore libfm's,
  and "Compress to ZIP" appears as "Compress…" — one click, ZIP output.
- **Text Editor is slow to start the first time on 2 GB.** New Text Document,
  the inline rename and opening the file in Text Editor were driven on the live
  image, but the editor took several seconds to draw its window after the
  double-click; it looked like a dead click. This needs watching on Craig.
- **Open Archive** is set as the archive default and Xarchiver opens a ZIP
  correctly when launched directly; the double-click after that default was
  written was not re-checked.
- **Multi-monitor** is r18's, untouched; the taskbar is per-monitor in code, but
  no second display was attached in this round.

## Built and booted, but not finished

- **The ISO exists and boots** (`refurbished-linux-0.2.0-amd64.iso`, 773 MiB,
  BIOS + UEFI). It reaches a login prompt on the console with Cockpit listening.
- **The early images had no installer.** Up to r12 the ISO was live-only. r13
  added the terminal `refurb-install`; from r14 the desktop entry launches
  Calamares and the installed system boots without the live medium. Installing
  on physical hardware is still unverified (see Round 14 below).
- **The graphical session is unverified.** In QEMU the guest screen never left
  the boot loader frame, and the session unit's journal could not be read back
  because the live guest's console login requires a password. The Wayland client
  code has still never drawn a surface on a real compositor.
- **No hardware testing.** Every performance and hardware claim in these docs is
  a target or a budget, not a measurement.
- **Brave, YouTube, Microsoft 365 and Cockpit are untested** in this system.
- **The two Brave extensions are configured, not verified**: `normal_installed`
  + pinned in `/etc/brave/policies/managed/extensions.json`. Whether the Web
  Store IDs resolve and whether h264ify/ResoWarden behave needs a network and a
  real browser.
- **Dark theme coverage is complete for everything the shell draws**, plus GTK
  apps, the terminal and Brave's UI via `GTK_THEME`. Cockpit follows
  `prefers-color-scheme` and is not forced; some third-party GTK apps may still
  look light if they hard-code colours.

## Deliberate, and permanent unless someone changes their mind

- **One user, uid 1000, no display manager.** `refurb-session.service` logs in
  that specific account. Multiple accounts, a login screen and fast user
  switching are not supported. This is the cost of "turn it on and it is ready".
- **No screen blanking or auto-lock.** There is no idle daemon; the screen stays
  on until you lock it (`Super+L`) or suspend. Adding `swayidle` would cost a
  resident process; it was left out on purpose.
- **No notifications daemon.** Applications that post desktop notifications get
  no bubbles. The shell shows its own errors in its own windows.
- **No system tray.** Applications that only live in a tray (some chat clients,
  some VPN tools) will be awkward; their windows still work.
- **No printing.** CUPS is masked. Printing is not a core use case for this
  machine class, and `cupsd` plus `cups-browsed` is not free.
- **No Wine or Windows applications.** See `windows-migration.md`.
- **Hardware video decoding needs the right VA-API driver for the GPU
  generation.** `mesa-va-drivers` and `intel-media-va-driver` are installed; very
  old GPUs may still fall back to software decoding, and 1080p may stutter.
- **Suspend/resume depends on the firmware.** `logind` is configured to suspend
  on lid close, but old BIOSes and some Wi-Fi chipsets misbehave on resume. This
  is exactly what the hardware test is for.
- **Bluetooth audio needs a working PipeWire Bluetooth module.** It is installed;
  pairing is done through `bluetoothctl` inside the shell's quick settings, so
  unusual pairing flows (PIN entry on a keyboard, for example) may need the
  terminal.

## Rough edges you should expect

- **Keyboard handling** goes through `libxkbcommon` loaded at runtime (it is in
  the image). If it cannot be loaded, the shell falls back to a US layout, which
  makes non-US keyboards awkward. This fallback path is untested.
- **Launcher search** is substring matching over `Name` and `Comment` from
  `.desktop` files, with pins first. It does not know about applications that
  ship no desktop entry.
- **Software search** asks `apt-cache search` on a 320 ms debounce and shows the
  first results; obscure packages may need the terminal. There is no category
  browser, no screenshots and no ratings — those need an online catalogue, and
  an online catalogue needs a background service.
- **Updates are whole-system upgrades** through `apt-get upgrade`. There is no
  per-package selection in the GUI, and no automatic reboot handling beyond the
  hint that appears when a kernel update lands.
- **The installer wipes a whole disk.** Calamares offers erase-disk only: no
  resizing, no dual-boot install alongside Windows, no LUKS, no LVM and no swap
  partition (zram is the swap). Manual partitioning, LVM and LUKS are hidden in
  the configuration, so they are absent rather than untested.
- **Packages are installed from the App Store, APT or a terminal.** r14 removed
  the custom Software Center window, its `Super+S` binding and the `refurb-apt`
  helper; r15 adds DDE Store as the graphical store, and Settings → Updates
  still refreshes and installs system updates.
- **`sudo` rule without a password** for the two package helpers. On a machine
  that boots straight into a session, a password prompt would be theatre; the
  helpers validate their arguments and cannot be used to run anything else.
- **Fonts**: Inter and DejaVu are installed. CJK and emoji fonts are not, so some
  web pages will show boxes for those glyphs unless Brave downloads its own
  fallback.

## Round 11 additions

- **The power key itself is a hardware test.** QEMU delivers no `KEY_POWER` to
  the guest (the ACPI power button is not wired to the emulated keyboard), so
  what was verified is the two halves separately: `systemd-inhibit --list` shows
  the session holding exactly one `handle-power-key` lock, and
  `refurb-shell --send power` - the command labwc's `XF86PowerOff` binding runs -
  raises the dialog. That the physical key reaches labwc once logind is inhibited
  can only be seen on the Chromebook.
- **Server-side decorations for Brave are not in this build.** The window rule
  was removed while chasing a crash loop that turned out to be QEMU's `-cpu max`
  (see `docs/round-11.md` section 14), and it was not re-tested afterwards.
  Brave therefore keeps its own titlebar; maximize is `Alt+F10`, `Super+F`,
  `Super+Up` or a double-click on its header, and `F11` is full-screen.
- **The quick panel swallows the first click outside itself.** That is what a
  popup does, and it is the price of the panel being able to see that click at
  all. The panel also holds the keyboard while it is open, so typing goes to it
  until it is dismissed.
- **Jellyfin playback against a real server is untested.** What was verified is
  that Jellyfin Media Player 1.13 starts, draws its server-address screen and
  gets a taskbar entry. It is also the heaviest component in the image: about
  426 MB resident plus three Qt WebEngine children, which pushed a 2 GB emulated
  machine into swap with a browser open.
- **Cockpit's login from another computer is untested**, because the live
  account has no password: `refurb-cockpit status` says so, and `refurb-cockpit
  password` is the fix. Verified instead: the socket is active, serves
  `https://127.0.0.1:9090` locally, and the host-forwarded port is refused, which
  is the loopback binding doing its job.
- **The 160 % audio ceiling and the stuck cursor** were not reproduced. r11
  installs the diagnostics that will show what happens on the machine
  (`refurb-diag` collects the sink, the hardware mixer, `vainfo` and `/dev/dri`)
  and names the cursor theme, but neither is a proven fix.
- **The Chromebook top row is still a hardware test.** The hwdb entry matches
  only Google's internal atkbd, and `refurb-keys` reports what a key press
  produced, so the first session with the machine will say whether the mapping
  fires.
- **`iproute2` was missing up to r12**, so `refurb-diag` could not print `ss`
  output and `refurb-cockpit` could not name an address. r13 installs it; the
  script still falls back to `hostname -I` on an older image.

## Round 13 additions

- **The installer is verified against virtual disks, not firmware.** Two full
  installs (BIOS and UEFI) and an install to an emulated USB disk were run in
  QEMU; the installed disks booted with no ISO attached. Real USB enumeration,
  a machine whose internal disk already boots Windows, and firmware that
  ignores the removable `/EFI/BOOT/BOOTX64.EFI` path are hardware tests.
- **The installed system autologins the account on tty1.** That is the same
  startup path the live image uses and the reason the desktop comes up without
  a display manager. The account has a password, the lock screen uses it, and
  `sudo` requires it; choosing a root password is optional and off by default.
- **The live account has passwordless sudo.** It already autologins without a
  password, so this does not widen physical access; it is what makes the
  installer, Cockpit and the diagnostics usable. The installer deletes the rule
  from the installed system. Nothing is exposed over the network by it: Cockpit
  still asks for a password and stays off the network until switched on.
- **The installer carries live Wi-Fi profiles and desktop settings, not user
  files.** `~/.config/refurb`, `~/.config/reawakening`, `~/.config/labwc` and
  `/etc/NetworkManager/system-connections` are copied. Documents and downloads
  created during the live session are not; copy them to the target yourself
  before rebooting.
- **Audio loudness is not verified.** The QEMU codec lets the mechanism be
  checked (software mixer on, hardware at 0 dB, 160% applied, mute works) but
  not heard. Whether the Acer's speakers are loud enough at 100%, whether 160%
  distorts, and headphone level all need the machine. The codec may expose a
  different control name than the three `refurb-audio` normalises; `refurb-audio
  status` and `refurb-diag` show what it actually has.
- **Jellyfin's own volume is separate from the sink.** The fix makes the system
  volume real; if Jellyfin Media Player's in-app volume is low, or the server
  transcodes 5.1 to stereo at a lower gain, the player still needs its own
  slider. Playback against a real server was not tested.
- **Cockpit's UI and web terminal were not driven in a browser.** HTTPS, the
  login page, PAM authentication (Basic auth from the host through a forwarded
  port) and the local page all returned the expected status codes. The
  JavaScript application, its terminal and its administrative actions are not
  exercised.
- **The installer's password minimum is 8 characters** and a username must be
  lower-case. There is no strength meter and no dictionary check.

## Round 14 additions

- **The installer is Calamares, and it is verified only against virtual disks.**
  A BIOS install, a UEFI install (including a boot with an empty variable
  store), an install to an emulated USB disk, and a cancellation were run in
  QEMU; the installed disks booted with no ISO attached. Real firmware
  partitioning, real USB enumeration, an internal disk that already boots
  Windows, and the eMMC boot areas are Chromebook tests.
- **A pre-partition safety job does not exist.** Calamares does not publish the
  selected device until its partition module builds its jobs, so a job placed
  before it cannot know the target. The live medium and eMMC boot areas are made
  read-only by the wrapper for the duration of the installer instead, and a
  device that cannot be marked read-only stays visible — the summary and the
  confirmation are then the last gate.
- **The storage-device combo preselects the first disk Calamares enumerates.**
  With two disks attached, the USB disk (`/dev/sda`) was selected while the
  internal disk was `/dev/vda`. Nothing is erased from that default: "Erase
  disk" starts unchecked, Next stays disabled until it is chosen, and the
  summary and the confirmation dialog name the disk.
- **The progress slideshow renders white.** The QML slideshow panel paints its
  default white background instead of following the dark branding; the progress
  bar, percentage and status line are correct. Cosmetic only, and left in place
  rather than rebuilding a fully tested ISO.
- **Installation on the Chromebook is the outstanding test.** Virtual disks
  exercise the wizard, the partitioning, the bootloader module and the target
  system, but not the machine's firmware, its eMMC and its USB behaviour.

## Round 17 additions

- **The UEFI menu is a text menu, not the artwork.** On this GRUB (2.12, built
  standalone into the EFI image) a gfxmenu theme drew its frame, background and
  countdown bar but never the entry text, leaving a black panel with no visible
  entries. GRUB's own text menu lists all three entries correctly, so the UEFI
  image uses that and the artwork theme is the BIOS side's (`vesamenu`). The
  UEFI image did gain the storage drivers it was missing (`ahci`, `ata`, `pata`,
  `scsi`, `usb`, `usbms`, `uhci`, `ohci`, `ehci`); without them GRUB could not
  see the optical drive or a USB stick at all. Theming the UEFI menu needs a
  theme/font combination this GRUB accepts, which was not found this round.
- **Multi-monitor arrangement was not exercised with two real screens.** QEMU
  here cannot present two simultaneously active outputs. Drag, drop, Identify
  and the per-EDID restore were tested against a three-output headless
  compositor; real EDIDs, mixed DPI and cable order still need the hardware.
- **"Set as Desktop Wallpaper" replaces the r16 PCManFM custom action.** PCManFM
  1.4.0 does not load DES-EMA actions at all (the file is present in both the
  system and user directories and never appears), so the feature ships as a
  `MimeType` desktop entry instead. It appears in Files' right-click menu and in
  any other file manager that reads MIME handlers. The DES-EMA file is still
  installed for file managers that do support it, but it is the entry that is
  tested.
- **Installing to disk was not re-run.** Calamares is unchanged from r14/r16,
  but no install and reboot-without-medium was performed from this ISO.
- **The idle numbers are emulator numbers.** About 460–480 MB in use at
  1280×800 with a terminal open (shell RSS 54 MB), on TCG. They say the shell's
  own cost did not move; they are not a hardware measurement and the 2 GB
  viability check on Craig is still the owner's.
- **Google Drive was not updated.** CURRENT STATUS and the master index could
  not be reached from the build environment.

## Round 16 additions

- **The store is heavier than the 10 MiB target while it is open.** GNOME
  Software held 456,164 KiB resident with both catalogues loaded (Debian's
  AppStream pool and Flathub's 52 MB appstream) on a 2 GB guest, and it spent
  72 % CPU drawing on TCG. Nothing of it runs when the window is closed — no
  process, no helper, no daemon, and no boot start — so the idle budget is
  unchanged. On Craig, close the store when finished, exactly as with r15's
  DDE Store (257,520 KiB). A lighter store would mean writing one.
- **The Flathub catalogue is baked into the image.** That is 112 MB unpacked
  and about 60 MB compressed — the reason the ISO grew from 1,187,692,544 to
  1,237,876,736 bytes. The alternative, downloading it on first use, fails on
  the live medium (flatpak will not leave less than 500 MB free on the overlay)
  and leaves the store empty without a network.
- **A Flatpak cannot be installed from the live medium.** Same 500 MB
  free-space guard: a typical Flathub application plus its runtime needs several
  hundred megabytes. Installing from the installed system is unaffected. APT
  installation from the store is unaffected too.
- **The store's Install and Uninstall buttons were not exercised this round.**
  They exist and the polkit agent is present, but no Flatpak was installed
  through the interface, and the APT path was not repeated after the store
  changed. Everything else about the store was checked by hand.
- **The installed system's boot menu was not re-tested.** `calamares-finalize`
  now runs `update-grub` so the installed GRUB reads the shipped
  `/etc/default/grub` and uses the theme, and the theme files sit in the
  filesystem Calamares copies. That is reasoning, not a test: the round ran out
  of time before a full install to disk.
- **Cursor shapes are code-verified only.** The shell binds `cursor-shape-v1`
  and asks for `default` when the pointer enters a shell surface and when a
  toplevel closes. A pointer survives the store closing in QEMU, but the
  I-beam-after-a-text-field and stuck-resize-arrow cases need a real pointer,
  which a VNC capture cannot show.
- **Nothing was tested on real hardware.** Wi-Fi, Bluetooth, audio, Cockpit,
  Brave, Jellyfin and the Chromebook's 2 GB limit are all still the owner's
  tests to run, as they were in r15.

## Round 15 additions

- **The store is heavy while it is open.** `dde-store` held 257,520 KiB
  resident with the full catalogue loaded on a 2 GB guest. Nothing of it runs
  when the window is closed, so the idle budget is unchanged, but a machine
  already short of memory should close it when finished. This is DTK plus the
  whole 35k-component AppStream pool; trimming it would mean writing a
  different store.
- **The store window is white and its cards have no icons.** It uses DTK's own
  light palette instead of the Reawakening dark one (there is no DDE platform
  theme on this system) and the AppStream icon cache is not present, so
  category cards show names and summaries without artwork. Cosmetic; the
  functions are unaffected.
- **Store search covers the catalogue, not installed third-party packages.**
  Jellyfin Media Player ships a valid AppStream component, but it comes from
  the Jellyfin repository and is not in Debian's catalogue, so searching
  `jellyfin` in the store finds nothing. It stays in the launcher. VLC, GIMP and
  any Debian package are found.
- **The store's Uninstall button is verified on the live image only.** On a
  clean boot of the shipped ISO it was clicked, the polkit prompt "Authentication
  is required to remove software" was answered, and the package disappeared from
  `dpkg` while Brave, Cockpit, the store and Jellyfin stayed installed. The
  installed-system pass removed the package with APT instead, so the button has
  one clean run behind it, not two.
- **An empty catalogue and a locked package database were not exercised.**
  DDE Store keeps a single instance, so moving the AppStream data aside and
  restarting only raised the running window; no test has held APT's lock while
  Install is pressed. Both are open items for the next round.
- **Cockpit LAN access is off on a fresh install.** This is deliberate: the
  socket is loopback-only until Settings → Remote (or `refurb-cockpit on`) turns
  it on. A user who types `https://CHROMEBOOK-IP:9090` before doing that gets no
  connection, which is the report round 15 started from. The panel is the way
  to turn it on.
- **Cockpit's interactive login and web terminal are verified on loopback
  only.** In the guest's own Brave the login page authenticated `refurb` and the
  Terminal page ran commands (a file it created was found from the console).
  The same login has not been performed from a second computer's browser: the
  host browser cannot start in this environment and the VNC harness cannot type
  a URL with a colon. The forwarded URL answers HTTP 200 from the host. The live
  account also lands in Cockpit's limited-access mode because it is not in
  `sudo`; installed accounts are.
- **The credentials-before-hardware gap remains.** Everything in
  `round-15.md` is QEMU with TCG. Real Wi-Fi, real PackageKit downloads over it,
  and the Chromebook's own keyboard and display are still untested.

## Round 12 additions

- **Desktop icons belong to the primary screen.** The wallpaper is painted on
  every monitor, but files are shown only on the first one: a second monitor
  would otherwise present a second, independent arrangement of the same files.
- **Deleting from the desktop does not ask.** It moves the item to the
  freedesktop trash (restorable in PCManFM), but there is no confirmation
  dialog. Rename is committed with Enter and cancelled with Escape.
- **A desktop shortcut is only run when it is trusted**: owned by the user, not
  writable by group or others, executable, and not a symlink. A `.desktop` file
  copied by hand from `/usr/share/applications` works; one dropped by a browser
  normally will not, and the desktop says why instead of running it.
- **Shortcuts can only be added for installed applications listed in the pinned
  set.** Dragging a `.desktop` file into `~/Desktop` with PCManFM works too; a
  full application picker is not part of this round.
- **The icon grid is five rows of fixed cells.** Positions snap to the grid
  rather than free pixel placement, which is what makes them survive a change of
  resolution. A very small screen shows fewer columns, not smaller icons.
- **Alt+Z dictation is English-only and needs the 68 MB Vosk model**, which is
  downloaded while the image is built. It runs offline, but the first Alt+Z of a
  session loads the model (a second or two; emulated QEMU is slower).
- **Dictation has no punctuation or capitalisation**, because the small Vosk
  model does not produce it. Text is typed as each phrase completes and at the
  end, into whichever window has the focus at that moment; changing focus
  mid-dictation sends the text to the new window.
- **Dictation accuracy on the Chromebook's microphone is unverified.** The
  engine, model and typing path are tested; microphone response, gain and
  accuracy are hardware tests.
- **The Jellyfin audio-delay fix is unverified on the real codec.** The
  WirePlumber rule is verified to load and to leave `node.suspend-on-idle =
  false` on the analog sink, but the emulated QEMU codec still reports the node
  as `suspended` (QEMU has no working host audio backend here), so neither the
  keep-awake behaviour nor "sound starts with the picture" could be observed.
  Both need the Chromebook's codec and speakers.
- **Keeping the analog sink awake costs idle power.** That is the trade for the
  audio fix; HDMI and USB outputs still suspend when idle.
- **No SMD Linux source was available**, so r12's dictation is a new
  implementation rather than a port. See `docs/round-12.md` section 3.
- **The desktop rescans `~/Desktop` every two seconds at most**, comparing a
  signature rather than using inotify. A file written and deleted within one
  interval is not noticed; ordinary use is unaffected.
- **A click on the wallpaper can be lost after a window closes under the
  pointer.** The shell learns which surface the pointer is on from the
  compositor's enter/leave events; in QEMU a right-click on the empty desktop was
  ignored until the pointer crossed the bar and came back. Moving the pointer
  restores it, and clicks on icons or windows are unaffected.
- **A microphone that produces no audio for six seconds is treated as a
  failure.** Dictation then says "no microphone is available" and exits instead
  of showing "Listening" forever. On hardware with a working microphone the
  stream always carries data, so this only surfaces for a missing, muted or
  permission-blocked device.

## Round 17.1 additions

- **The graphical boot menu is proven under OVMF and SeaBIOS, not on the
  owner's firmware.** Both menu paths were booted from the shipped image and
  captured (`docs/screenshots/r17-1-uefi-menu.png`,
  `docs/screenshots/r17-1-bios-menu.png`), but a machine whose UEFI video
  driver behaves differently, or that has no GOP and no UGA, can still fall back
  to the text menu. That fallback is deliberate and was observed on purpose
  during the investigation: if `terminal_output gfxterm` fails, GRUB keeps its
  text console and every entry remains selectable.
- **"Open on the monitor you clicked" is labwc's cursor placement policy, not
  shell code that moves windows.** A Wayland client cannot place another
  application's surface; forcing it would break applications that map their
  window late. The consequence is that a client which asks for a specific
  position through `xdg-shell` may still choose it, and a single-instance
  application only gets focused where it already is. The policy was verified as
  a setting and on one output; two physical monitors remain the owner's test.
- **A desktop shortcut is a copy of the desktop entry, not a reference.** It
  keeps working if the entry is edited, but if the application is uninstalled
  the shortcut stays behind and fails to open; remove it with **Move to Trash**.
  A Flatpak shortcut keeps its `flatpak run` command and application id, so it
  stops rather than launching a similarly named binary.
- **The picker is the launcher in a second mode, not a second manager.** It
  lists exactly what the launcher lists, so an installed programme without a
  desktop entry still cannot be placed on the desktop, and a newly installed
  one appears because the same inotify watch refreshes both.
- **The live installer shortcut is created by `0500-session.hook.chroot` and
  removed by `calamares-finalize`.** Renaming the live account or its desktop
  folder means changing both places; the check in `scripts/check-config.sh`
  names the file so a rename cannot pass silently.

## Round 17.2 additions

- **The USB boot fix is proven against OVMF and an emulated USB stick, not on
  Craig's firmware.** It covers the known ways firmware can hide the volume
  holding `/live` from GRUB — a floppy-class device skipped by `--no-floppy`, a
  stick whose partition table GRUB cannot parse, and an ISO stored as a file —
  and the initrd handover that failed behind it. Only the Chromebook can confirm
  it; a second different failure there would be a new fault, not this one.
- **The ISO-file (loopback) route is implemented but not exercised end to end.**
  No stick was written in "ISO image mode" for this round, so that branch is
  syntax-checked only.
- **The name walk covers `hd*`, `cd*` and `usb*` device names.** Anything the
  firmware names differently is left to the three `search` stages in front of it,
  which do not depend on naming.
- **The BIOS (syslinux) path is unchanged** and was not re-run this round; it was
  verified for r17.1.
- **No desktop, installer, store or hardware test was repeated** for r17.2,
  because no code behind them changed. Those results stand from r17.1.

## Round 18 additions

- **The security timer has never actually run.** The test guest has no network
  and no day has passed. What was verified is the configuration (security origin
  only, no automatic reboot, no pruning), that the timer is enabled rather than
  masked, and that the Settings switch writes the file and reports the state.
  The first real proof is an installed machine that receives a security upload
  with nobody touching it; if it does not, check
  `systemctl list-timers apt-daily-upgrade` and
  `/var/log/unattended-upgrades/` before anything else.
- **The one-time security notice appears at every live boot**, not once: a live
  session starts with a fresh home directory, so `~/.config/reawakening/` is new
  each time. On an installed system the marker survives and the notice appears
  once.
- **Snapping and the Right Alt remap were not driven end to end.** No
  drag-to-edge or sign-out/back-in cycle was performed in QEMU. The 24 px range
  and 100 ms overlay delay are labwc's own settings and the XKB option is wired
  through `refurb-session` and the evdev rules, both checked statically by
  `scripts/check-config.sh`; the pages render and respond. How snapping and the
  remap feel is the owner's test.
- **Right Alt is AltGr on many layouts.** Choosing it deliberately overrides
  AltGr; the panel warns that characters such as `@` or `€` may stop working, and
  the choice is per-user and reversible on the same page.
- **The taskbar alignment is one setting for the whole session.** It is saved in
  `~/.config/reawakening/taskbar` and every monitor's bar follows it; there is no
  per-monitor alignment. The status cluster always stays on the right.
- **No clean install was made this round**, so installed disk usage is not
  measured and the Calamares path was not re-run. The installer, the store, the
  wallpaper picker and the desktop shortcuts are unchanged from r17.2.
- **Craig's Chromebook and a second physical monitor** remain untested. The USB
  boot fixes are r17.2's and were not changed.

## r19 (safety, build, workspaces)

- **The workspace occupancy indicator is derived, not reported.**
  `ext-workspace-unstable-v1` says which workspace is active, not which ones
  hold windows. The shell files a window under the workspace that was showing
  when it appeared or when it was last focused, so opening and closing are
  exact; a window moved with `SendToDesktop` keeps its old box occupied until it
  is next focused on its new workspace. Everywhere else the four boxes are the
  real thing, because they come from the compositor.
- **Clicking a workspace box, the `Super+1..4` / `Ctrl+Alt+Arrow` keybinds,
  multiple monitors and suspend/resume were not exercised in these tests.** The
  screenshots show the boxes and the active highlight; the occupied state was
  driven in a headless labwc harness. The click path calls the same
  `activate()` request that was verified there.
- **The launcher memory leak was not reproduced and is therefore not fixed.**
  Two hundred launcher cycles and sixty launcher + quick-settings cycles against
  real labwc left RSS, file descriptors and memfd counts flat (the only growth
  was the buffer pair while a panel is open, returned on close, and the one-time
  icon catalogue). If the audit's 8 MB figure was sampled during opens, it was
  measuring that buffer pair. Re-measuring on the audit's own hardware would
  settle it.
- **No clean Calamares installation was made this round.** `calamares-verify`
  was tested in its failing direction (chrooted on the live tree: six named
  problems, exit 1); the passing direction, the rewritten Cockpit deny list on
  an installed system, and the installed Safe Graphics menu need a real install.
  The terminal installer's size check and account removal were tested on the
  live medium.
- **The HP Pavilion's installed system is still unverified.** Safe Graphics
  reaches the live desktop on the machine; whether the installed menu keeps
  `module_blacklist=nouveau` after an install started from that entry is the
  owner's test.
- **Ventoy, direct USB boot, Craig and Larry were not re-run.** The ISO's menus,
  boot images and kernel/initrd are verified by the build's read-back; the boot
  paths themselves are r18.7's and unchanged.

## Round 19.1 — the Larry boot report

- **The cause of the Larry failure is not known, and r19.1 does not fix it.**
  The two published images were compared directly: same kernel binary, same
  command line on the normal entry, same modules in the initramfs, same 904
  packages, same systemd units, same firmware. Nothing between the GRUB menu
  and the compositor differs, so there is no boot-path change to bisect. r19.1
  is r19's rootfs byte for byte with one added trace entry; it exists to name
  the stage that stops, not to repair it.
- **The three candidate explanations are untested on hardware.** They are, in
  order of the evidence: the USB medium or port (the ACPI objects in the report
  are the host controller's root hub, the one a boot stick is attached to), the
  display/seat stage, or a change outside the image since the r18.7 test. Only
  the owner's trace boot can separate them.
- **`console=ttyS0` is on every entry and is unchanged from r18.7.** It is not a
  regression, but it is the one parameter that could stall a boot on a machine
  whose firmware describes a serial port that does not drain; the trace entry
  omits it so the next test distinguishes that case. No default entry was
  changed on the strength of a hypothesis.
- **The trace entry was only booted in QEMU/OVMF** (to the desktop, with the
  four workspace boxes). QEMU has no Intel graphics and no real USB stick, which
  is precisely why it cannot reproduce the reported failure and why the earlier
  rounds' tests did not catch it.
- **Larry's installed r18.7 system was not touched, and no release was
  replaced.** r18.7 and r18.8 remain published exactly as they were.

- **The working and failing boots were not the same environment.** r18.7 is confirmed on
  Larry's internal drive; r19 failed from USB. The live command line and kernel are
  identical between the two releases, so that pairing does not by itself prove either a
  code regression or a medium problem; `docs/round-19-1.md` lists what is still open and
  the one observation that would settle it.
- **The r18.7-desktop experiment (`r19.1b`) is a local build, not a release.** It boots in
  QEMU with the r18.7 bar (no workspace boxes), which proves the file swap works and
  nothing about Larry. Its sha256 is recorded in `docs/round-19-1.md` and it was not
  published.

## Round 19.2 — one parameter at a time

- **r19.1's trace boot is confirmed on Larry, but the normal entry is not.** The
  owner's photo shows labwc, the Rust shell and the four workspace boxes, so the r19
  desktop runs on this machine. That does not make the ordinary boot work, and no
  correction is confirmed yet.
- **The r19.1 trace entry on UEFI still set `console=ttyS0,115200`.** Reading the
  published menus showed that `try_boot` names both consoles and the entry's extra
  parameters are appended after them; only the BIOS (isolinux) trace entry omitted
  the serial port. So if the successful boot came from the GRUB menu, the serial
  console was present, so the serial console is not proven to be the cause. The owner
  has since photographed the graphical GRUB menu: Larry booted **UEFI**, so the
  successful trace boot did carry `console=ttyS0,115200` and the serial theory is less
  likely. The diagnostic logging and the pace of startup are the next thing to examine.
- **r19.2 adds one test entry and changes nothing else.** It is the normal entry
  minus `console=ttyS0,115200`, on the same kernel, initrd and squashfs. It is a
  local build, not a published release, because the brief was to isolate the
  parameter before shipping a fix. If the entry boots and the normal entry does not,
  the serial console is a confirmed contributing factor and the default entries can
  drop it; if neither boots, it is ruled out.
- **No ACPI workaround, kernel change or driver change was made.** `AE_ALREADY_EXISTS`
  is printed by the firmware's own tables on machines that boot normally; it is a
  clue, not a cause.
- **Both r19.2 boots were checked in QEMU only.** QEMU has no i915 and no phantom
  UART, so it cannot reproduce the failure or confirm the fix. Larry's normal boot is
  the acceptance test.
