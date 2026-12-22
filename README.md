# Reawakening OS

**Give Your Computer a Second Life.**

A small, quick, browser-first operating system for computers that modern systems
have left behind: dual-core, 2 GB of RAM, an old integrated GPU, a spinning disk.
Version **0.3.0** (candidate r19.7; known-good r19.6) — dark by default, with a bootable ISO that
installs with the Calamares graphical installer and ships the Reawakening
wallpapers.

Formerly named *Refurbished Linux*: the images up to r9 were published under that
name, and the repository, internal program names (`refurb-shell`,
`refurb-control`, `refurb-diag`, `refurb-keys`, `refurb-session`) and package
paths still use it. Only what the system shows to its user was renamed.

Built on Debian 13 “trixie”, but not a Debian with a different wallpaper. The
desktop is a new shell written from scratch — its own drawing code, its own
icons, its own font, its own interaction model — running on top of the tiny
`labwc` compositor.

    +--------------------------------------------------------------+
    |  ◠   Brave      Files  Settings  Cockpit  Terminal ...  [] |
    |                                                              |
    |                                                              |
    |            Super + Space  ->  launcher                       |
    |                                                              |
    |            Super + ,      ->  settings                       |
    +--------------------------------------------------------------+

## What is in here

| Path | What it is |
|---|---|
| `shell/refurb-shell/` | The desktop shell: a Rust program that draws the bar, launcher, quick settings and settings windows itself, and takes over the session after `labwc`. |
| `shell/refurb-shell/preview/` | Screenshots rendered by the same drawing code that runs on screen (`--render-preview`). |
| `assets/wallpapers/` | The two shipped wallpapers: `reawakening-default.png` (Tux in a blue stained-glass window, the default) and `reawakening-moonlight.png` (Tux on a moonlit beach). Installed to `/usr/share/backgrounds/reawakening/` and chosen in Settings → Appearance. |
| `distro/` | The live-build tree that turns Debian + the shell into an ISO. |
| `scripts/` | Build and measurement scripts. `scripts/clean.sh` reclaims the build output once an image is verified. |
| `docs/` | ISO build guide, release reports, hardware findings (0.4, 0.5, 0.6), component integration (0.7), the session rewrite (0.8), design, memory budget, test protocol, limitations, Windows-migration notes, and `releases.md` — every image built, its SHA256 and where a copy lives. |

## Status: read this before trusting anything

**r19.8 development (no ISO yet):** branch `refurb/19.8-usability` carries the
r19.8 usability work on top of r19.7: Gaming is Debian-first again (Steam
`steam-installer`, Lutris, GameMode, MangoHud and Mesa Vulkan from Debian 13;
Heroic Games Launcher and ProtonUp-Qt are the Flathub fallbacks), the Settings
window can be dragged by its titlebar, the taskbar is taller with larger icons,
a power menu button sits at the far left, and the workspace indicators are an
animated oval plus circles of fixed group width. `cargo test` (107 passed) and
`scripts/check-config.sh` pass. No ISO was rebuilt; r19.7 stays the current
candidate and fallback. See `docs/round-19-8.md`.

**Verified**

- **The ordinary boot works on Larry (owner, physical hardware).** r19.1's
  **trace boot** reached the graphical desktop on the Lenovo IdeaPad Slim 3
  first, and then **r19.2's normal entry reached it twice**, with no key press:
  labwc, the Rust shell's bar, the four workspace boxes. The no-serial entry
  booted as well. So the ordinary configuration is not definitively broken, the
  serial console is ruled out, and the earlier stops are still unexplained.
  ACPI `AE_ALREADY_EXISTS` lines print on those successful boots.
- `reawakening-os-0.3.0-r19.7-amd64.iso` is the **current candidate**
  (`v0.3.0-r19.7`, prerelease; 1,413,529,600 bytes, sha256
  `58b967cb8024f25b952b201a79e48f442ee8270fc132f36b3f4f6e038ef56a6c`). It is
  r19.6 plus a Gaming setup fix and no boot-menu, kernel, kernel-parameter,
  Safe Graphics, installer, Debian base, taskbar, workspace, appearance or
  portal change: Steam and Lutris now come from Flathub (no password prompt,
  same Flatpak path as the App Store), GameMode/MangoHud/Vulkan drivers stay
  Debian 13 system components with the password dialog, the helper never
  enables i386, each row shows its real state (Not installed, Installing,
  Installed, Failed with Retry, Unavailable) and refreshes on reopen and after
  installs, the 64-bit wording is accurate, and the automatic sign-in workflow
  was checked again end to end (wrong password unchanged, off shows the
  graphical greeter, re-enable and reboots work, live USB stays locked on).
  Verified in QEMU only, with a test-only local Flatpak repository for the
  Steam/Lutris downloads. **No in-place upgrade** — the installer erases the
  disk. See `docs/round-19-7.md`.
- `reawakening-os-0.3.0-r19.6-amd64.iso` is the **previous candidate and
  rollback**
  (`v0.3.0-r19.6`, prerelease; 1,413,529,600 bytes, sha256
  `eb9b50328a7b30171f044cae68143e5edf31caa935a486da2292c6b514052ba0`). It is
  r19.5 plus one shared system-level fix and no boot-menu, kernel,
  kernel-parameter, Safe Graphics, installer, Debian base, Driver Manager,
  Gaming, automatic sign-in, appearance or taskbar change: the three
  xdg-desktop-portal user units that r8 had masked are no longer masked, and
  `refurb-portals.conf` selects the GTK file-chooser backend and the wlroots
  capture backend. Flatpak applications (Popsicle, GNOME Boxes, Text Editor)
  now open, choose and save local files, including files on a removable USB
  stick; native apps and the file manager are unchanged. No new package and no
  broad Flatpak permission. Verified in QEMU only. **No in-place upgrade** — the
  installer erases the disk. See `docs/round-19-6.md`.
- `reawakening-os-0.3.0-r19.5-amd64.iso` is an **earlier candidate**
  (`v0.3.0-r19.5`, prerelease; 1,413,529,600 bytes, sha256
  `fcf58991283030732eb078f5be551c18d130d699d37b9babb0f032d9e8ab6611`). It is
  r19.4 plus five usability changes and no boot-menu, kernel, kernel-parameter,
  Safe Graphics or installer change: a graphical Driver Manager
  (Settings → Drivers), optional gaming setup with the separate
  `reawakening-gaming` helper (Settings → Gaming; nothing gaming-related in the
  image), an automatic sign-in checkbox that asks for the account password and
  shows a graphical login screen when off, desktop Rename and Move to Trash
  (the r18.2 implementation, verified again), and the improved welcome page.
  Verified in QEMU only. **No in-place upgrade** — the installer erases the
  disk. See `docs/round-19-5.md`.
- `reawakening-os-0.3.0-r19.4-amd64.iso` is an **earlier candidate**
  (`v0.3.0-r19.4`, prerelease; 1,413,529,600 bytes, sha256
  `3b7dddea02214001a2e1d160aa61b40cb12595af037b05bdce537549103d8cc9`). It is
  r19.3 with two usability changes and no boot, kernel, driver, firmware or
  installer change: a picture opens in Ristretto and the arrow keys move
  through its folder, with zoom and fullscreen, and the file manager still
  offers Brave; the launcher's All Applications scrollbar can be dragged while
  the wheel and the arrow keys keep working. Verified in QEMU only. See
  `docs/round-19-4.md`.
- `reawakening-os-0.3.0-r19.3-amd64.iso` was the **installation candidate**
  (1,399,652,352 bytes, sha256
  `08db940edb5af4d7e86b547326a48df4e5e2291c770bf95749218702dc7ab2ed`). It is the
  r19 root system byte for byte - the squashfs read back out of the ISO is md5
  `50ac7340a1eb894779157b22c4da8f17`, the same file as r19, r19.1 and r19.2 - so
  every r19 improvement is present and unchanged: the four unnumbered workspace
  boxes, the centred launcher group, the 11 px launcher scrollbar, Cockpit's
  refusal of passwordless accounts, the installer's space floor and the fatal
  live-account removal, and the HP Safe Graphics path. The only change is the
  boot menu: the r19.2 test entry is gone, and the **normal entry is unchanged**,
  character for character, from the one that booted twice on Larry. The other
  entries (safe graphics, recovery text console, verbose, trace, memory report,
  diagnostics) stay as support paths. Verified in QEMU: UEFI, BIOS and safe
  graphics boot to the desktop; a full Calamares install into a blank 12 GiB
  virtual disk reached **All done** (a page Calamares only shows when the
  finalize and verify jobs pass, so the live account and its sudoers rule were
  gone, the new account was in `sudo` with a password, and fstab and the
  initramfs were correct); and the installed disk booted **alone**, with no
  medium attached, to its own desktop. Not verified: an install on physical
  hardware. **There is no in-place upgrade**: the installer erases the chosen
  disk, so an installation on Larry replaces r18.7 and every file on that disk.
  The ACPI error lines Larry prints were left alone and documented instead - no
  kernel option filters ACPI messages without also hiding real errors. See
  `docs/round-19-3.md`.
- `reawakening-os-0.3.0-r19.2-amd64.iso` is a published **diagnostic** image
  (`v0.3.0-r19.2`, prerelease), not a fix
  (1,399,652,352 bytes, sha256
  `61bf5e485e6ce40f6c6c76731c0b39f141088f9ef4967ce1369272c047258d23`). It is
  r19.1 with **one added entry**: the normal boot with `console=ttyS0,115200`
  removed and nothing else changed, so Larry can compare two boots that differ
  by one parameter on the same kernel, initrd and squashfs (md5
  `50ac7340…`, taken from the r19.1 ISO). Reading the published menus showed
  that r19.1's UEFI trace entry *still* carried `console=ttyS0` — only the BIOS
  trace entry omitted it. The owner then photographed the graphical GRUB menu,
  which confirms Larry booted UEFI: the working trace boot **did** have
  `console=ttyS0`. On Larry the normal entry then booted to the desktop **twice**
  without any key press, and the no-serial entry booted as well - so the serial
  console is ruled out, and the ordinary configuration is not definitively
  broken. The earlier stops are still unexplained. See `docs/round-19-2.md`.
- `reawakening-os-0.3.0-r19.1-amd64.iso` builds end to end and is
  **1,399,652,352 bytes** with SHA256
  (`fccb5d775fa7eaaac0ae3bc10930efe18780cffc91e910bf61a8db8bcc3ab697`). r19.1 is
  a **diagnostic** image, not a fix: the owner reports that r19 does not reach
  the desktop on Larry while r18.7 does, and the two published images were
  compared component by component before anything was changed. The kernel
  binary (md5 `906ffe4b…`), the normal entry's kernel command line, the BIOS
  menu, the live-boot and initramfs configuration, the systemd units and all
  904 packages are identical; the initrds carry the same 863 entries including
  `i915.ko` and `xhci-pci.ko`. No boot-path difference exists to bisect, so the
  image is r19's rootfs **byte for byte** (the squashfs md5 matches inside both
  ISOs) with one added entry in each menu: a trace boot that prints at
  `loglevel=7`, turns the splash off, prints live-boot's device search, and
  leaves out `console=ttyS0` so a phantom serial port cannot be the thing that
  stalls it. It boots to the desktop in QEMU; Larry is the owner's test. See
  `docs/round-19-1.md`.
- `reawakening-os-0.3.0-r19-amd64.iso` builds end to end and is
  **1,399,652,352 bytes** with SHA256
  (`e14284c8474563af45fd3bafd088486e397f05a2e76fda72a851366baca6e8fa`). r19 is
  the safety and stability round. Cockpit refuses an account with no password
  (`refurb-cockpit on` says so instead of opening a login page, and the live
  account is not a Cockpit login at all), and the live account cannot survive
  an install quietly: the terminal installer treats its removal as fatal, and
  Calamares runs a verification job after removing it that fails the install
  rather than showing "finished". The installer measures the space it needs
  from the image (3.83 GB unpacked here) and refuses a 4 GiB disk *before*
  writing anything — a QEMU test confirmed the disk was still blank afterwards.
  Safe Graphics now carries into the installed menu **only when it was chosen**
  (read from `/proc/cmdline`, no hardware detection), so Craig and Larry are
  untouched. The desktop gains four unnumbered, MATE-style workspace boxes at
  the far-left of the bar (click to switch, `Super+1..4`) and an 11 px launcher
  scrollbar. The ISO build now deletes the old boot tree, fails on a failed
  bootloader, and reads the produced ISO back before hashing it. Everything was
  tested in QEMU; the HP install, Craig and Larry are the owner's to confirm.
  See `docs/round-19.md`.
- `reawakening-os-0.3.0-r18.8-amd64.iso` builds end to end and is
  **1,388,429,312 bytes** with SHA256
  (`9ded7a43a8f5d042db4bc784d22b7b43467eb97a620d50afe9f84eb887bb23a8`). r18.8 is
  the first round that looks at what happens **after** the menu on the HP
  Pavilion 15-cc593ca, because r18.7 now reads the kernel there and the machine
  still goes black. This image builds its initramfs with `MODULES=most`, so udev
  loads `nouveau` for the 940MX in early userspace — before the live filesystem
  is mounted and below the console, which is why no VT switch helps and why
  disabling Nouveau as it was tried (`nouveau.modeset=0`, which skips the mode
  but keeps the initialisation that fails) changed nothing. Both menus now offer
  **safe graphics** (`module_blacklist=nouveau modprobe.blacklist=nouveau`) and
  a **recovery text console** (the same, plus `nomodeset`); the default entry is
  unchanged, and the installer writes the same two parameters only on a hybrid
  machine, so Craig and Larry are untouched. Verified in QEMU: UEFI safe
  graphics reaches the desktop, the recovery entry shows a console whose
  `/proc/cmdline` carries the parameters, BIOS boots to the desktop, and a
  control boot proves `module_blacklist=` stops the initramfs from loading a
  module at all (e1000 loaded at 6.5 s without it, absent with it). Not
  verified: the laptop itself. See `docs/round-18-8.md`.
- `reawakening-os-0.3.0-r18.7-amd64.iso` builds end to end and is
  **1,388,429,312 bytes** with SHA256
  (`c1ff0f3198ac4110d2fe709b2059dfae9171d477e7563200c90cfcb15675b646`). r18.7
  fixes the kernel load for the laptop r18.5 and r18.6 could not boot, and it
  found two separate causes. **The menu asked GRUB for the kernel with a doubled
  device name.** r18.6 stored its devices as `(reiso)` and then wrapped them
  again in `($1)/…`, so GRUB parsed `((reiso))/live/vmlinuz` as a network path
  and answered `error: no server is specified.` — the first line on the
  laptop's screen. The loopback candidate was therefore never attempted, and
  the "second" device was the first one again spelled differently, which is why
  the menu said "trying the next device" after one attempt. Device names are now
  stored the way `search` stores them and wrapped exactly once, the second
  candidate is found before our loopback exists (so it is genuinely a different
  device), and the failure text says "the only device" when only one was tried.
  **GRUB 2.12's exFAT driver mis-reads an ISO file that reaches the end of the
  volume** — reproduced as `error: invalid cluster 48886.` under Ventoy's GRUB
  and under this ISO's, on a FAT chain verified valid — and r18.6 left the
  kernel 1.28 GiB into the file, so whether it read depended on where the file's
  tail landed. The kernel and initrd are now written to the front of the ISO
  (LBA 49 and 5,996), so their reads stay in the file's first extent; and the
  "Boot diagnostics" entry now reads the kernel and initrd from each candidate
  and prints `OK`/`FAILED` instead of only listing them. Verified in QEMU
  against the published image: optical UEFI, optical BIOS, dd-written USB, and
  Ventoy 1.1.19 in normal mode on FAT32, normal mode on **exFAT with the ISO in
  three runs**, and GRUB2 mode all reach the login prompt; the exFAT stick is the
  layout r18.6 failed on. Not verified: the laptop itself, Secure Boot. See
  `docs/round-18-7.md`.
- `reawakening-os-0.3.0-r18.6-amd64.iso` builds end to end and is
  **1,388,429,312 bytes** with SHA256
  (`73611906d1dd138b8d53ddb46f605d12daf89a3374dca87a498046847409a450`). r18.6 is
  a boot fix for the same laptop. r18.5 now reached the menu and then failed
  with `error: invalid magic number.` / `error: you need to load the kernel
  first.` The image was intact: `/live/vmlinuz` extracted from the ISO is byte
  for byte the built kernel, and the recorded sizes are right — so the fault was
  in *where* the kernel was read from, the device a chain loader presented,
  whose enumeration works while its reads do not survive the handover on that
  firmware. The menu now loop-mounts the ISO **file** and reads the kernel
  through the stick's own filesystem, keeps the old device as a fallback, passes
  `findiso=` so live-boot mounts the ISO itself, leaves Ventoy's GRUB2 mode on
  Ventoy's own device (its injected init needs it), adds a "Boot diagnostics"
  entry that prints what GRUB can see, and ships Rock Ridge and Joliet names.
  Verified in QEMU against the published ISO and reported as such in
  `docs/round-18-6.md`: optical UEFI, optical BIOS, dd-written USB and both
  Ventoy modes boot, and on the Ventoy stick the kernel now comes from
  `(reiso)` — the ISO file — instead of the virtual CD. Not verified: the
  laptop itself, Ventoy on exFAT (the test stick is FAT32), Secure Boot.
- `reawakening-os-0.3.0-r18.5-amd64.iso` builds end to end and is
  **1,388,429,312 bytes** with SHA256
  (`a8e8ad8562b48bfd420d79de63df3bad79f34538ff09f2aeb30f42abad315deb`). r18.5 is
  a boot fix for newer Intel hardware, and it has two separate causes. **The
  image never shipped Intel's GPU firmware.** Debian splits linux-firmware per
  vendor, and `firmware-linux` — the metapackage this image installed — depends
  only on `firmware-amd-graphics` and `firmware-misc-nonfree`; the i915/xe GuC,
  HuC and DMC images are in `firmware-intel-graphics`, which nothing pulled in,
  so `/usr/lib/firmware/i915` simply did not exist (the AMD one did). On an
  Alder Lake-N laptop the kernel loaded `i915`, every firmware request failed
  with `ENOENT`, the driver declared the GPU wedged and never set a mode: a
  black screen with a cursor. `firmware-intel-graphics` (and
  `firmware-amd-graphics` by name) is now installed, and because it is installed
  before the initramfs is built, the blobs are in the initramfs too, where i915
  actually probes. **The UEFI entry was invisible to chain loaders.** The ISO
  carried its EFI binary only inside the El Torito FAT image, so Ventoy — which
  mounts the ISO as a file — printed *No bootfile found for UEFI! Maybe the
  image does not support x64 UEFI*. `/EFI/BOOT/BOOTX64.EFI` and
  `/boot/grub/grub.cfg` are now on the medium as well. Verified from the shipped
  ISO: 59 i915 blobs and 44 of them inside the 46 MB initramfs, including
  `tgl_guc_70.bin`; every one of the 44 firmware names the i915 module can
  request exists in the booted image (0 missing); boots at **2 GB** from the
  optical drive under BIOS and UEFI, from a dd-written stick under BIOS and
  UEFI, and through **Ventoy 1.1.19 in both UEFI Normal and GRUB2 modes** — the
  GRUB2 mode that used to fail now sources the ISO's menu and boots; the
  installer opens; the r18.4 launcher grid is unchanged. `check-config.sh`
  passes with a new r18.5 group. Not proven: the laptop itself (there is no
  Intel GPU in the build environment, so the GuC load could not be observed),
  Ventoy's own installer and legacy-BIOS path, Secure Boot, and the 21 optional
  `*_cap`/`*_ip_discovery`/`*_kicker` amdgpu blobs Debian does not ship — see
  `docs/round-18-5.md`.

- `reawakening-os-0.3.0-r18.4-amd64.iso` builds end to end and is
  **1,349,664,768 bytes** with SHA256
  (`85079586d503401445e2d83bff0e8e351bd76b95cf76755a0c0d6f2b55ea5032`). r18.4
  makes the launcher show the machine instead of asking you to remember its
  programs. Below the five untouched shortcuts (Brave, Files, Settings, Cockpit,
  Terminal) there is now an **All Applications** heading and an alphabetical
  grid of every installed graphical application — APT, Flatpak, and desktop
  entries such as the ones Brave writes for an installed web app — each drawing
  its own icon when the machine has one. Three rows of five fit at 1280×800 and
  the wheel scrolls a row; only the rows on screen are drawn. The search field,
  the shortcuts, the dark styling and the launch behaviour are unchanged; the
  arrow keys move a highlighted tile (Enter starts it, the old "Enter opens the
  best match" still applies when nothing is selected). Right-clicking a tile
  offers **Open**, **Pin to Taskbar** / **Unpin from Taskbar** and **Add to
  Desktop**; pinning writes the taskbar's existing list in
  `~/.config/reawakening/taskbar-pins`, so there is no second pinning system.
  A desktop entry created or removed while the launcher is open appears or
  disappears without a restart, through the existing inotify watch — which was
  also fixed to notice `~/.local/share/applications` being created for the
  first time. Verified from the shipped ISO in QEMU at 2 GB of RAM: the grid
  with 24 installed applications in alphabetical order and their real icons,
  wheel scrolling, click and arrow-key + Enter launching, `term` filtering the
  list and Enter opening Terminal, the pin menu writing `taskbar-pins` and the
  bar growing the pinned icon, and a hand-made web-app entry appearing (25
  installed, own icon) and disappearing live while the launcher was open;
  `refurb-shell` sits at 60 MB with the launcher open and 1.5 GB of the 1,973 MB
  stays available. `cargo test` 83 passed; `check-config.sh` is unchanged and
  passes. Not proven: Brave's own *Install app* menu item (the entry was written
  by hand in the same shape), SVG-only icons, and real 2 GB hardware — see
  `docs/round-18-4.md`.

- `reawakening-os-0.3.0-r18.3-amd64.iso` builds end to end and is
  **1,339,555,840 bytes** with SHA256
  (`b17e4e06348e9c288467009d5515720d6b44253d32d18a0a3b09829d82a2790f`). r18.3
  fixes the three defects Craig reported after r18.2, and **two of them were one
  file**. `polkit-agent-helper-1` shipped without its setuid bit, so it ran as
  the desktop user, could not read `/etc/shadow`, and refused every password
  before one could be typed: Settings → Remote's dialog appeared and was already
  over (`pkexec: Not authorized`), and the App Store's VLC install sat at
  *Preparing…* because the same authorization had already failed. `fusermount3`
  was missing its bit for the same reason, which is why Flatpak warned that it
  could not unmount revokefs. Both modes now come from one list,
  `scripts/setuid-restore.sh`, which the build applies in both stages, verifies,
  and **fails on** if a mode is wrong; `check-config.sh` keeps the list honest.
  Bluetooth output no longer hands the sink volume to the earbuds as an AVRCP
  step (`bluez5.enable-hw-volume = false`), so the bar's percentage is the level
  PipeWire actually applies — configuration-verified only, because there is no
  Bluetooth radio in the build environment. Not proven: Craig's earbuds, the
  built-in speakers on Craig, and Cockpit's web login from another computer — see
  `docs/round-18-3.md`.

- `reawakening-os-0.3.0-r18.2-amd64.iso` builds end to end and is
  **1,335,623,680 bytes** with SHA256
  (`86dbfe8ccc4b22bb35285b5c236b4d340a3870265ac7d7a9fbf1e6e90a7e72e7`). r18.2 is
  the corrective round after Craig's second session with r18.1, and it fixes the
  worst of it: **the keyboard no longer dies**. The cause was ours — a desktop
  icon's inline rename held an *exclusive* keyboard grab on the wallpaper layer
  surface, so every keystroke went to an invisible text field behind whatever
  window was in front. That is why clicking Brave's address bar did not restore
  typing and why PCManFM's Rename dialog refused text; closing windows only
  helped because a desktop rescan cleared the rename. The grab is now held for
  exactly as long as a name is being typed and released when the keyboard moves
  to a window (`wl_keyboard::leave`), when the pointer presses elsewhere, or
  when the rename ends — with no timer, because a field that stops accepting
  text after a pause is the same bug again. Closing a shell panel hands the
  keyboard back to the active window (and keeps its hands off when it closed
  because an application was launched). A panel whose first frame could not be
  allocated — a full-screen buffer is a real request on a 2 GB session — used to
  stay invisible while still holding the keyboard, so typing vanished into a
  panel nobody could see; the shell now retries such a surface every second, so
  the panel it opened is always the panel on screen. Typing a name now **replaces the old
  name and keeps the extension** (`notes.txt` → `budget.txt`). The **taskbar
  group can no longer be pushed to left alignment**: it is one centred group
  that drops icons rather than sliding, while Center/Left remains a saved
  setting. Every application draws **its own icon** — launcher and taskbar share
  one lookup that also matches `StartupWMClass`, which is why foot, Mousepad,
  xarchiver and Jellyfin had all shown the same four-square placeholder.
  Right-clicking a desktop file now offers **Open, Rename, Cut, Copy, Paste,
  Move to Trash, Delete Permanently (with a confirmation card) and Properties**,
  with a one-file clipboard and `notes 2.txt` collision handling. Verified from
  the shipped ISO in QEMU: the rename fault driven end to end, typing in
  Terminal after using the launcher and after a hidden desktop rename, the
  centred taskbar with several applications and their own icons, the desktop
  file menu with copy/paste/properties/delete/move-to-trash, and PCManFM's
  Rename dialog. `cargo test` 73 passed; `check-config.sh` all passed with the
  new r18.2 group. Not proven: Craig's own keyboard, a second display, Bluetooth
  hardware, Jellyfin through Brave — see `docs/round-18-2.md`.

- `reawakening-os-0.3.0-r18.1-amd64.iso` builds end to end and is
  **1,317,634,048 bytes** with SHA256
  (`8c982096f7e146857dfa6d7d17bb270bec93977bb3c15f8358e32bfd18f7a32a`). r18.1
  is the corrective round after r18 was used on Craig (Acer Chromebook,
  2 GB RAM). The **taskbar keeps its centred group with compact icons** — one
  icon per application, a running pip, the active one accented, centred on the
  full screen width and clamped clear of the clock — while Center/Left remains
  a saved setting. The first-login security announcement is **gone**; a real
  installed update still earns one five-second "restart recommended" notice.
  **Bluetooth reconnection** no longer needs a forgotten pairing
  (`JustWorksRepairing=always`, auto-enable, seven retries, sequential
  pair/trust/connect, and no code that deletes a pairing). The **Jellyfin
  audio delay in Brave** is traced to WirePlumber 0.5 dropping
  `node.suspend-on-idle`, fixed with `session.suspend-timeout-seconds = 0` for
  the built-in outputs; **Jellyfin Media Player stays** until Brave playback is
  retested. **Notifications expire after five seconds even when a client asks
  for "never"** — mako 1.10 only reads `$HOME/.config/mako/config`, so the old
  `/etc/xdg` file was dead, and its `max-icon-size=0` made mako reject the whole
  file; both are fixed and the file is copied into every home. New accounts
  start at **12-hour time**. The file manager gains working **Compress… /
  Extract Here / Extract To…** (PCManFM 1.4's own entries, routed to the tested
  archive helper through `libfm`'s archiver list, with safe paths and ` (2)`
  collisions) and xarchiver as the archive default; the dead custom-action
  files were removed. **Text Editor** (Mousepad), the `.txt` default and
  Right-click → New → Text Document are added. Verified from the shipped ISO in
  QEMU: taskbar centring, launcher, the five-second notification with
  `notify-send -t 0` and an empty `makoctl list` afterwards, Compress… creating
  a ZIP, Extract Here creating `Documents (2)`, `cargo test` 60 passed, and
  `check-config.sh` with a rewritten r18.1 group. A real
  `apt-daily-upgrade.service` run on the live image loaded the security-only
  origins and finished unattended, but found no patch to install. Not proven:
  no Bluetooth hardware, no Jellyfin server, no second display, and no watched
  patch install — see `docs/round-18-1.md`.

- `reawakening-os-0.3.0-r18-amd64.iso` builds end to end and is
  **1,293,287,424 bytes** with SHA256
  (`7139cec308dc7a9f2294fed932cc55bf11917573efcb102e019423bb41954bd0`). r18 is
  five changes asked for after living with r17.2. Debian **security patches now
  install on their own** from Debian's daily timer — security archive only, no
  feature upgrades, no dependency pruning and never a reboot; Settings → Updates
  has an on/off button that writes `99-refurb-security-auto`, shows a quiet
  "restart recommended" line when Debian asks for one, and still holds the
  manual updater for everything else. The **taskbar is centred by default**
  with Settings → Appearance offering Left, applied immediately and remembered;
  **edge snapping** uses labwc's own 24 px range and a 100 ms preview instead of
  a one-pixel target; **Right Alt can be the Super key** (Settings → Keyboard)
  as an XKB option applied at sign-in, with Left Alt untouched and an AltGr
  warning; and the inactive **Desktop Preferences** entry is hidden while
  PCManFM keeps working. The build also refuses to ship a stale `refurb-shell`
  `.deb`. Verified from the shipped image: the squashfs inside the ISO carries
  the new welcome text, the security policy and a shell binary with the new
  Settings strings; UEFI USB boot reaches the live desktop with the centred bar
  and the one-time security notice; UEFI optical and BIOS boots reach the login
  prompt; the Updates, Appearance and Keyboard pages were pressed on screen
  (the toggle switched to Off and logged it, Left moved the bar, Right Alt showed
  the warning); `cargo test` 60 passed; `scripts/check-config.sh` all passed,
  with a new r18 group. Not yet verified: the daily timer never ran (no network
  in the guest), snapping and the Super-key remap were not driven, no clean
  install was done, and Craig's Chromebook and a second physical monitor remain
  untested — see `docs/round-18.md`.

- `reawakening-os-0.3.0-r17.2-amd64.iso` builds end to end and is
  **1,272,578,048 bytes** with SHA256
  (`44f8bdf7e5f90349f5ff47a55c1a0b8c8e72243a408e65ae27bc0694c803159e`). r17.2 is
  the USB boot fix, made after r17.1's graphical menu appeared on Craig's
  Chromebook but selecting Linux printed `error: file '/live/vmlinuz' not
  found`. Two faults in the UEFI path: GRUB starts on its own RAM disk and a
  single `search --no-floppy` can miss a stick the firmware classifies as a
  floppy-class device, leaving `root` on the RAM disk; and the EFI image
  carried GRUB's BIOS storage drivers, so the initrd was read through GRUB's
  own driver from inside the kernel's `EFI_LOAD_FILE2` callback, after Linux
  had taken the controller over, and came back as
  `0x8000000000000001`. The menu now finds the medium four ways — file search
  without `--no-floppy`, squashfs search, volume label, a walk of the device
  names including `usb*` and partition suffixes, and loopback for an ISO
  stored as a file — and only accepts a device that really holds
  `/live/vmlinuz`; the EFI image now uses firmware block I/O only, as Debian's
  own UEFI image does. Verified in QEMU from this image: the branded menu and
  the live desktop when booted from a virtual optical drive **and** from an
  emulated USB stick (EHCI, OVMF), where kernel 6.12.118 loaded, the initrd was
  accepted, the session reached the live desktop and Cockpit was listening.
  `scripts/check-config.sh` passes, with a new r17.2 group that fails if a BIOS
  storage driver or `--no-floppy` returns. Not yet verified: Craig's firmware, a
  stick written in ISO-image mode, and the BIOS path (unchanged this round) —
  see `docs/round-17-2.md`.

- `reawakening-os-0.3.0-r17.1-amd64.iso` builds end to end and is
  **1,272,578,048 bytes** with SHA256
  (`007318ce6d733d643c61030ca30b77de333c0ee783110a9ec84cb36de312ddbf`). r17.1
  finishes the desktop. The **branded graphical boot menu is back on UEFI**: the
  two faults behind r17's text fallback were found and fixed — `theme.txt`
  asked for a font name the shipped `unicode.pf2` does not register (`GNU
  Unifont Regular 16`), and no UEFI video driver was loaded, so
  `terminal_output gfxterm` never left the VGA console. The live desktop shows
  **Install Reawakening OS**, and the installed system has neither that
  shortcut nor an installer entry. **Every installed application** — APT or
  Flatpak, including one installed while the session is running — can be put on
  the desktop from a picker behind **Add Application Shortcut** or from a
  launcher right-click, through a copy of its own desktop entry (so a Flatpak
  keeps `flatpak run`). A launch opens on the monitor whose launcher was used,
  through labwc's cursor placement. Verified from the shipped ISO in QEMU: both
  boot menus render as designed; the live shortcut wraps onto two readable
  lines and starts Calamares; a full installation boots from its disk with no
  medium, an empty desktop and no installer in the launcher; Brave, Files,
  Terminal, `galculator` (APT), VLC and KCalc (both Flatpak) were added from the
  picker, VLC started from its shortcut, and all six survived a reboot; the
  launcher lists 23 applications; idle memory is 451 MB of 1,973 MB with the
  shell at 56 MB and no swap in use. Not yet verified: two physical monitors, a
  Flatpak installed through the store's button, and anything on real hardware,
  including Craig's 2 GB machine — see `docs/round-17-1.md`.

- `reawakening-os-0.3.0-r16-amd64.iso` builds end to end and is
  **1,237,876,736 bytes** with SHA256
  (`2fb11d141a2d8d3354dd99acdc58b3c539513e54591a4a6249898534b55554e3`). r16
  replaces DDE Store with **GNOME Software 48.3** and its Flatpak plugin, with
  the Flathub remote and the whole Flathub catalogue shipped in the image: dark,
  Flatpak-first, APT still underneath, and nothing left running when the window
  closes. The launcher now notices software installed while the session is
  running — APT or Flatpak, through an inotify watch on the desktop-entry
  directories including Flatpak's exports — so VLC appears without a reboot.
  The boot menus are a branded dark GRUB and syslinux theme with a five-second
  countdown and a text fallback, the shell asks for the default pointer when it
  gains a surface and when a window closes, and Settings → Updates reports real
  totals, real security counts and held-back packages, recounting after every
  install. Verified from the shipped ISO in QEMU: the themed UEFI menu renders;
  the store opens from the launcher tile and searches Flathub; `galculator`
  installed mid-session appears in the launcher immediately; 3 security updates
  were reported, installed and then shown as 0; closing the store leaves no
  process and idle memory returns to 759 MB of 1,931 MB; no apt-daily timer
  exists. Not yet verified: a full Calamares install, a Flatpak installed
  through the store's button, cursor shapes, and anything on real hardware —
  see `docs/round-16.md`.

- `reawakening-os-0.3.0-r15-amd64.iso` (previous release) builds end to end and is
  **1,187,692,544 bytes** with SHA256
  (`21c7477d05f6c4e7d9f8fb5832809fd49d379d9377ed8b63d26b73909745e9f3`). r15 adds
  **DDE Store** as the graphical application store, and repairs Cockpit's remote
  access. Three store faults are fixed with a locally built
  `dde-store 1.2.5-2.2~refurb2` (the Qt Wayland plugin, the home-page crash
  Debian fixed in 1.2.5-2.1, and a star-ratings request that could keep the
  catalogue empty forever), the AppStream catalogue now ships in
  `/usr/share/swcatalog/yaml` instead of dangling symlinks into the deleted apt
  lists, and PackageKit is D-Bus activated instead of masked. Verified from the
  shipped ISO in QEMU: the App Store is in the launcher and opens; every
  category lists real applications; `vlc` and `gimp` searches return the right
  results; and on a system installed from this ISO, installing `galculator`
  through the store asked for the account password, installed it, and it
  survived a reboot. Cockpit is active and enabled at boot, serves its login
  page over HTTPS on loopback and through a forwarded port, and becomes
  reachable from another machine once Settings → Remote is switched on. The
  published asset was downloaded again and re-tested from a fresh boot: its
  hash matches, the store's own Uninstall button removed `galculator` after the
  password prompt, and Brave logged in to Cockpit and ran commands in its web
  terminal. Not yet verified: an empty catalogue and a locked package database,
  Cockpit's login from a second computer's browser, and anything on real
  hardware — see `docs/round-15.md`.
- `reawakening-os-0.3.0-r14-amd64.iso` (previous release) builds end to end and
  is **1,205,600,256 bytes** with SHA256
  (`37abc90b59923e42da88a0030be3a627b5b892f89b6358cfdca234b3ea905bb6`). r14
  replaces the terminal installer with **Calamares 3.3.14** and retires the
  custom Software Center. The desktop entry launches Calamares, which walks
  through Welcome, Location, Keyboard, Partitions, Users, Summary, progress and
  Finish with the Reawakening branding; the disk is never preselected as a
  destructive target ("Erase disk" starts unchecked and Next stays disabled),
  and `prompt-install` asks again before the first write. The live medium and
  eMMC boot areas are marked read-only by the `refurb-installer` wrapper, a
  bystander disk is left alone, and the live account and its passwordless sudo
  rule are removed from the target. The Software window, its `Super+S`
  binding, its pin and the `refurb-apt` helper are gone; APT and Settings →
  Updates are unchanged. Verified in QEMU from the shipped ISO: a BIOS install,
  a UEFI install (booting with an empty variable store), an install to an
  emulated USB disk whose bystander internal disk stayed byte-identical and
  which then booted alone, cancellation leaving the disk untouched, and on the
  installed systems login, sudo, group membership, `apt-get update`, file
  persistence, Cockpit, the removed live account and the absence of any
  Software entry. `scripts/check-config.sh` passes. The progress slideshow's
  white panel is a known cosmetic bug. Physical-hardware installation is still
  to be tested; see `docs/round-14.md` section 5.7.
- `reawakening-os-0.3.0-r13-amd64.iso` builds end to end and is
  **1,176,059,904 bytes** with SHA256
  (`40ed8f124f29d3f5c7f3f926b78617b3324df982df96ca833d41015e3c9130b9`). r13 is
  the first installable image. `refurb-install` runs from the live desktop or a
  terminal, lists every disk with its size, model and whether it is removable,
  refuses the disk the live medium is running from, and writes nothing until
  the user types `erase <disk>`. It installs a UEFI (ESP + ext4) or BIOS (BIOS
  boot + ext4) system, creates the chosen account with sudo, optionally sets a
  root password and otherwise leaves root locked, carries the live session's
  desktop and saved Wi-Fi settings into the new home, installs GRUB on the
  target only (and always writes the `/EFI/BOOT` fallback, so a disk boots even
  with an empty firmware variable store or when a USB install is moved), removes
  itself and the live passwordless-sudo rule from the installed system, and can
  reboot into it. The live medium also
  gained usable administration (its already-passwordless autologin account can
  now sudo), a Cockpit remote switch that takes effect (the loopback drop-in
  used to sort after the remote one and always win), HTTPS URLs and
  `refurb-cockpit ip`, and real amplification above 100%: WirePlumber now uses
  the software mixer for ALSA cards (`api.alsa.soft-mixer = true`) while the
  codec stays at 0 dB, and `refurb-audio init` normalises the speaker controls
  once per session. Verified in QEMU: a BIOS install to a blank disk, boot of
  that disk with no ISO attached, sudo for the created account, root locked,
  Cockpit HTTPS login from the host through the forwarded port, 160% software
  gain with the hardware mixer unchanged at 0 dB, mute on/off, and file
  persistence across a reboot. Also run: a full UEFI install and boot under
  OVMF (including a boot with an empty variable store), an install to an
  emulated USB disk whose marked internal disk stayed byte-identical and which
  then booted alone, and the live `refurb-cockpit on/off` switch from the
  host's side of the forwarded port. See `docs/round-13.md`.
- `reawakening-os-0.3.0-r12-amd64.iso` builds end to end and is
  **1,158,348,800 bytes** with SHA256
  (`9291a33cf1e7d9db7f329795ff478729f28550e4fa186c94496b5b813cd685c6`). r12 makes
  the desktop usable without a full desktop environment: Brave and Files are
  pinned to the bar (the chips stay when the application is closed, one click
  starts or focuses it, closing clears only the running state, and no duplicate
  chip appears); `~/Desktop` is drawn as icons on the wallpaper (double click
  opens, dragging snaps to a grid that persists in
  `~/.config/refurb/desktop-layout`, right-click menus rename and move to the
  freedesktop trash, new files appear within two seconds); Alt+Z toggles
  offline voice dictation (Vosk small model, `pw-record`, text typed with
  `wtype`, helper and microphone gone on stop); and a WirePlumber rule sets
  `node.suspend-on-idle = false` on the built-in analog output so Jellyfin audio
  is not waiting for a suspended codec. Verified in QEMU from the shipped ISO:
  pins launch/focus/close with no duplicates, desktop files appear and open,
  rename and trash work, dragging persists, the right-click menus open, Alt+Z
  shows Starting…/Listening and the second press removes the pill, helper and
  recorder, `refurb-dictate type` inserts text into a focused window, the
  analog sink carries `node.suspend-on-idle = "false"`, 0 zombies, 537 MB idle,
  `cargo test --release` 35/35, `scripts/check-config.sh` clean. The audio fix
  itself could not be observed because this QEMU has no working host audio
  backend. See `docs/round-12.md` and `docs/performance-r12.md`.
- `reawakening-os-0.3.0-r11-amd64.iso` builds end to end and is
  **1,107,296,256 bytes** with SHA256
  (`7de10aa35bdd678f3053cfcca518822acaf086ae02f839d97af91ebcd641ed59`). r11 is
  the image that asks before it shuts down: the power key, the quick panel's
  buttons and the settings panel all raise the same modal dialog, Cancel is the
  default, Escape cancels and a click outside does nothing. The quick panel now
  closes on a click anywhere outside it (including on an application window) and
  on Escape, because it covers the output instead of being a small surface. This
  image also reaps zombie processes, ships Jellyfin Media Player, adds Cockpit
  with a loopback-only remote switch, names the cursor theme, maps the Chromebook
  top row through hwdb and `refurb-keys`, and honours Alt+F10. Verified in QEMU
  from the shipped ISO: the dialog appears and cancels, the panel closes both
  ways, Alt+F10 maximizes and keeps the bar, closing Brave removes its taskbar
  entry, Jellyfin starts to its server screen, Cockpit answers on
  `https://127.0.0.1:9090` and is refused through the forwarded port, 0 zombies,
  `cargo test --release` 24/24, `scripts/check-config.sh` clean. See
  `docs/round-11.md` and `docs/performance-r11.md`. The installer is deliberately
  not in this release; `docs/round-11.md` section 13 explains why.
- `refurbished-linux-0.3.0-r9-amd64.iso` builds end to end and is
  **929,038,336 bytes** with a published SHA256
  (`4c7548668ee635d0e60f8722ff879507a3b7445a0f7468f92e7f470344b7387e`). It
  carries both a BIOS (`isolinux.bin`) and a UEFI (`boot/grub/efi.img`) boot
  entry on an isohybrid MBR+GPT layout. The r8 and r7 ISOs stay published.
- **Wi-Fi joins instead of failing on `key-mgmt`** (r9). The panel no longer
  asks NetworkManager to guess the security method from its scan cache: the
  scan result decides (`wpa-psk` for WPA2 and transitional APs, `sae` for
  WPA3-only, `owe`, `none` for open networks, WEP with a WEP key) and the profile
  is created with exactly that method. Verified in QEMU against a WPA2 access
  point running in the VM: joining from the panel produced a profile with
  `802-11-wireless-security.key-mgmt: wpa-psk` instead of the reported
  `property is missing`, and the passphrase never entered an argument list.
- **The Wi-Fi status is real** (r9): it is read from the active connection. The
  old query used an `nmcli` form that failed every time, so the panel said "Not
  connected" on a working link.
- **One launcher and usable window controls** (r9): the brand mark is the only
  launcher, and the decoration is a theme that ships in the image (r8 named a
  theme that was not installed) with iconify/maximize/close, titlebar
  double-click, `Super+F`/`Super+Up` to maximize and F11 for full-screen; a
  maximized window stops above the bar.
- **The desktop is now a real login session** (r8). It starts from the account's
  own login on tty1, so `pam_systemd` registers a logind session with a seat, an
  `XDG_SESSION_ID`, a systemd user instance and a user D-Bus. Verified on the
  shipped ISO: `loginctl` shows session 1 as `uid 1000, seat0, tty1, user`; the
  pipewire, pipewire-pulse and wireplumber **user units** are running;
  `pkcheck` authorizes `network-control`, `settings.modify.system`,
  `udisks2.filesystem-mount`, `udisks2.eject-media`, `blueman.rfkill.setstate`
  and `login1.power-off` for the shell's own process; a second login on ttyS0 no
  longer disturbs the desktop's runtime directory (that r7 limitation is gone).
- **The taskbar is at the bottom of the screen** by default (r8), and monitors
  plugged in or unplugged while the desktop runs are picked up: registry events
  rebuild the per-screen wallpaper and bar, and the screen list is also
  reconciled against the registry once a second, so an output that appears late
  cannot be missed. Two *active* screens at once could not be produced in QEMU —
  its second GPU stays inactive under software rendering — so that path is
  code-reviewed rather than observed; see below.
- **The compositor keymap loads** (r8): the keyboard layout now comes from the
  compositor instead of a silent US fallback.
- The ISO **boots in QEMU/OVMF to the desktop from the shipped image**: the bar
  draws, the session log contains no panic, no restart and no keymap warning.
- **The Wi-Fi path works up to the password.** Clicking a network gives the panel
  the keyboard, 11 typed characters produce 11 dots, and NetworkManager stores
  exactly what was typed (`wpa-psk` / the typed password). `polkitd` and a
  `netdev` rule ship in the image, so `pkcheck` now authorizes
  `network-control` for the desktop user instead of the previous
  `Not authorized to control networking.`
- **Volume and brightness behave.** A click on the volume row shows 155% and
  `wpctl get-volume` reports `1.55`; `refurb-control volume up|down|mute` moves
  the sink and returns 0. Against a fake `/sys/class/backlight` the brightness
  row appears, writes, hides itself when the device turns read-only, and the
  shell keeps running; `refurb-control brightness` exits non-zero with a reason
  instead of claiming success.
- `refurb-diag` runs on the live image and writes its archive.
- **Established programs cover the parts the shell should not reimplement:**
  `nm-connection-editor` (Wi-Fi), `blueman` (Bluetooth) and `pavucontrol`
  (sound) open from the quick panel and Settings as child processes, and
  `mako-notifier` provides notifications. All four were verified running under
  labwc on the r7 image; a real Wi-Fi association, Bluetooth pairing and audio
  routing are still hardware tests.
- `refurb-shell` compiles (including the Wayland session backend) and 16 unit
  tests pass: desktop-entry parsing, launcher ranking, `nmcli` parsing,
  battery/memory, clock, text measure/draw, and every surface rendering
  non-empty.
- The keymap handed over by the compositor is used as-is (the NUL-termination
  bug that forced a US layout on every machine is fixed).
- The dark interface is rendered by the shipping drawing code into
  `shell/refurb-shell/preview/` and was inspected screen by screen.
- Full distro build works **without root** (`scripts/mkiso.sh all`, user
  namespace + chroot), or with `live-build` on a normal Debian host.
- `scripts/check-config.sh` validates the distribution tree (shell scripts,
  XML, JSON, pins, sudoers, masked daemons).

**Not verified — do not assume these work**

- **A real radio associating with an access point.** In the emulated test the
  client reached the DHCP stage with the correct password, but the access point
  and the client share one machine and NetworkManager's own scan tears the AP
  down, so a complete lease was not reproduced. The password path, the stored
  PSK and the authorization are verified; the radio is not.
- **A real backlight panel, and the reported brightness crash.** No backlight
  exists in the VM. The row was exercised against a fake
  `/sys/class/backlight`; the crash is addressed structurally (unwind, panic
  hook, `catch_unwind`, worker thread), not reproduced.
- **The Acer Chromebook's own top-row keys.** Whether brightness and volume
  reach the compositor as `XF86MonBrightnessUp`/`XF86Audio*` — and whether they
  arrive as F6–F10 instead — depends on the machine's firmware and EC driver and
  cannot be reproduced here. `refurb-keys` shows the keycodes the kernel
  delivers, `refurb-diag` collects the keyboard sections, and `Super+F6`…`F10`
  run the same brightness/mute/volume commands if the top row does not.
- **The media keys and `Super` combinations themselves.** QEMU's PS/2 keyboard
  never delivers `XF86Audio*`/`XF86MonBrightness*` keycodes. What is verified is
  the command each binding runs.
- **Audio through real speakers or headphones**, and therefore the Chromebook's
  actual loudness. What was verified in the emulated machine is the mechanism:
  the software mixer is enabled on the ALSA card, the codec's own controls sit
  at 0 dB, 160% is applied above that, and mute works. Whether that is loud
  enough on the Acer's codec, and whether 160% distorts, needs the hardware.
- **The browser interface of Cockpit and its web terminal.** The HTTPS endpoint,
  the login page, PAM authentication with the installed account and the
  forwarded port were verified with `curl` from the host; no browser was driven
  through the UI.
- **Installation on physical hardware.** The installer was exercised against
  virtual disks (BIOS, UEFI and an external USB target). Real firmware
  partitioning, real USB enumeration and an existing Windows installation are
  not reproduced here.
- **A second, simultaneously active screen.** QEMU gives a second GPU no usable
  mode (`Display output is not active.`), so the per-screen bar and wallpaper
  path could not be observed with two live outputs; the single-screen layout and
  the reconciliation code are what was verified.
- **A real Wi-Fi association, Bluetooth pairing/audio and a real backlight**
  remain hardware tests; see the checklist at the end of
  [docs/session-0.8.md](docs/session-0.8.md) and
  [docs/hardware-0.6.md](docs/hardware-0.6.md).
- **Volume against real hardware.** In this VM the only sink is PipeWire's
  *Dummy Output*, which ignores volume writes, so r8 could not repeat r7's
  end-to-end 100%→48% sink test; the shell's path (`wpctl set-volume` with the
  160% ceiling, then a read-back) is unchanged and was verified in r6/r7.
- **A non-US keyboard layout.** The keymap now loads, but this image is built
  with a US layout, so a German/French map was not exercised.
- **The Brave extensions.** They are configured (`normal_installed`, pinned,
  removable) but no running Brave was available to confirm they install, that
  h264ify switches YouTube to H.264, or that ResoWarden holds quality.
- **Idle memory.** `docs/memory.md` is a budget, not a measurement;
  `scripts/measure-memory.sh` has never been run on a booted system.

## Building

### The ISO (this is the product)

    RELEASE=r14 ./scripts/mkiso.sh all   # no root needed, -> reawakening-os-0.3.0-r14-amd64.iso
    ./scripts/mkiso.sh squashfs && ./scripts/mkiso.sh iso   # rebuild from a staged .build/rootfs

On a Debian/Ubuntu host with root, the same image comes from
`./scripts/build-shell.sh && sudo ./scripts/build-iso.sh` (live-build).

Boot it without hardware:

    ./scripts/qemu-boot.sh                          # QEMU, software emulation
    python3 scripts/serial-tee.py .build/serial.log &
    python3 scripts/shot.py .build/shot.png

See [docs/iso-build.md](docs/iso-build.md) for the pipeline, the rootless
workarounds, requirements and external downloads.

### The shell alone

    ./scripts/build-shell.sh        # release build + .deb
    cd shell/refurb-shell && cargo run --release -- --render-preview preview

### Measure idle memory

    ./scripts/measure-memory.sh     # on a booted system, nothing open

## How it is put together

- **Compositor**: `labwc` (wlroots). No animations, no shadows, stacked windows,
  `Alt+Tab`, `Super+Space`. Everything a Windows user already knows.
- **Shell**: one Rust process, one `poll(2)` loop, a CPU rasteriser
  (`tiny-skia`) and `fontdue` for text. No GTK, no Qt, no icon theme, no
  wallpaper daemon (the shell decodes the shipped PNGs itself, with the pure-Rust
  `png` crate, and paints every screen cover-fit at its own size), no
  notification daemon, no tray.
- **Privilege**: an installed system administers through `sudo` with the
  account's own password; Updates goes through its validating helper
  (`refurb-update`). The live medium's account is passwordless by design (it
  autologins), so the live image grants it passwordless sudo to make the
  installer and Cockpit usable; Calamares deletes that rule from the target.
  r14 removed the Software Center window together with `refurb-apt`: packages
  are installed with APT or a terminal, and Settings → Updates remains.
- **Updates**: no checker. A once-a-day, short-lived metadata refresh keeps
  “check for updates” instant; installing is always a deliberate action.
- **Cockpit**: installed and socket-activated, and loopback-only — on the live
  medium and on an installed system alike — until Settings → Remote is switched
  on (or `refurb-cockpit on` runs). HTTPS with a self-signed certificate, PAM
  login with the account password, plus `cockpit-networkmanager` and
  `cockpit-storaged` for the Network and Disks pages.

## Philosophy

1. Idle memory first, everything else second.
2. Reliability is not negotiable for a lower number.
3. If it is not needed to browse, connect, or recover, it is not installed.
4. Background work is a bug unless the user asked for it.

See [docs/components-0.7.md](docs/components-0.7.md) for this round's component
work, [docs/hardware-0.6.md](docs/hardware-0.6.md) for the hardware round and its
test report, [docs/release-0.3.md](docs/release-0.3.md) for the desktop round,
[docs/design.md](docs/design.md) for the desktop rationale,
[docs/limitations.md](docs/limitations.md) for the honest gaps, and
[docs/testing.md](docs/testing.md) for the acceptance protocol.

## Licence

The shell and distribution configuration are GPL-3.0. Bundled Inter fonts are
under the SIL Open Font License (see `shell/refurb-shell/assets/fonts/`).
Debian packages keep their own licences.
