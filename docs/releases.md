# Release archive

Every image this project has built, its recorded hash, and where a copy lives.
Hashes are the ones published with the release; `releases/*.sha256` holds the
full per-release report.

**r19.9 is published as a test candidate and prerelease, not a stable release.
No physical hardware test yet.** It includes the r19.8 usability work and the
r19.9 session recovery change. The r19.7 release below stays untouched as the
previous fallback. See `docs/round-19-9-session-recovery.md`.

| Release | Size (bytes) | SHA256 | Published | Local copy |
|---|---|---|---|---|
| 0.3.0-r19.9 graphics session recovery: r19.8 usability work (Debian-first Gaming, movable Settings, taller bar, power menu) plus the session supervisor that tries hardware GL first and retries labwc once with `WLR_RENDERER=pixman` after a startup failure; both failures leave a text console and stop tty1 automatic login from looping; boot menus, kernel command line, initramfs, Safe Graphics and Calamares are unchanged; QEMU live UEFI, live BIOS, Safe Graphics and installed-disk boot passed **(prerelease; test candidate, no physical test yet)** | 1,294,565,376 | `d48f70360a32cf2f958b37dd1584435f927cd232791273297acf00eb3e805230` | `v0.3.0-r19.9` — `reawakening-os-0.3.0-r19.9-amd64.iso` | none (release is the copy) |
| 0.3.0-r19.7 Gaming through Flathub: Steam, Lutris, Heroic and ProtonUp-Qt install without a password via Flatpak (same path as App Store), Debian system components keep the confirmation card and password dialog, i386 is never enabled, per-app Not installed/Installing/Installed/Failed with Retry/Unavailable states refresh on reopen and after installs, accurate 64-bit wording, automatic sign-in checked again (greeter login, re-enable, persistence, live USB locked on); no boot, kernel, Safe Graphics, installer, base, appearance or portal change **(prerelease; test candidate, no physical test yet)** | 1,413,529,600 | `58b967cb8024f25b952b201a79e48f442ee8270fc132f36b3f4f6e038ef56a6c` | `v0.3.0-r19.7` — `reawakening-os-0.3.0-r19.7-amd64.iso` | none (release is the copy) |
| 0.3.0-r19.6 Flatpak file dialogs through xdg-desktop-portal: the r8 portal masks are removed and the refurb desktop selects the GTK file chooser and wlroots capture backends; Popsicle, GNOME Boxes and Text Editor open/select/save local files, removable USB works and native apps are unchanged; no boot, kernel, kernel parameter, Safe Graphics, installer, base or appearance change; no new package **(prerelease; test candidate, no physical test yet)** | 1,413,529,600 | `eb9b50328a7b30171f044cae68143e5edf31caa935a486da2292c6b514052ba0` | `v0.3.0-r19.6` — `reawakening-os-0.3.0-r19.6-amd64.iso` | none (release is the copy) |
| 0.3.0-r19.5 Driver Manager, optional gaming setup, automatic sign-in control with a graphical login screen, desktop Rename/Move to Trash verified and the improved welcome page; no boot, kernel, kernel parameter, Safe Graphics or installer change **(prerelease; test candidate, no physical test yet)** | 1,413,529,600 | `fcf58991283030732eb078f5be551c18d130d699d37b9babb0f032d9e8ab6611` | `v0.3.0-r19.5` — `reawakening-os-0.3.0-r19.5-amd64.iso` | none (release is the copy) |
| 0.3.0-r19.4 pictures open in Ristretto (arrow keys through the folder, zoom, fullscreen; the file manager still offers Brave) and the launcher's All Applications scrollbar drags; no boot, kernel, driver, firmware or installer change **(prerelease; test candidate, no physical test yet)** | 1,413,529,600 | `3b7dddea02214001a2e1d160aa61b40cb12595af037b05bdce537549103d8cc9` | `v0.3.0-r19.4` — `reawakening-os-0.3.0-r19.4-amd64.iso` | none (release is the copy) |
| 0.2.0 "Focus" | 810,549,248 | `777b498360dc218e02a88a4622fbc10ce1094d579d9c51c14dd48f77814db003` | `v0.2.0` — `refurbished-linux-0.2.0-amd64.iso` | none |
| 0.3.0 "First Desktop" | 810,549,248 | `b933349293d72034c86288f4c4a40b3ac086b1ee18fc95307befb4878fe00bff` | `v0.3.0` — `refurbished-linux-0.3.0-amd64.iso` | none |
| 0.3.0-r2 UEFI boot fix | 810,549,248 | `676c08c9532e75881a4119b0e5868c2b2fa0a15772030b7f5b575cff5eb06d27` | `v0.3.0-r2` — `refurbished-linux-0.3.0-r2-amd64.iso` | none |
| 0.3.0-r3 hardware | 824,180,736 | `7262e2dc5470fc4ee41e67ac22f58d9a6c1e73ff203edd061e7d950f3d9417e1` | `v0.3.0-r3` — asset is named `r3.iso` | none |
| 0.3.0-r4 displays | 824,180,736 | `b1707dd575729786022768df37dc636ded16262b3c955ec59a5136cd9cbcd821` | `v0.3.0-r4` — `refurbished-linux-0.3.0-r4-amd64.iso` | none |
| 0.3.0-r5 controls | 824,180,736 | `a3342d3ac2ae90185afa8ec79ed8cbbbb25dada56c351b243ba91f3d6d60bdd9` | `v0.3.0-r5` — `refurbished-linux-0.3.0-r5-amd64.iso` | none |
| 0.3.0-r6 hardware | 824,180,736 | `5cdce8ee0e9dfba8d4f1ec6324887504c3d50822fb9318605bdf481c9bbe2e7e` | **never published** (no tag, no release) | `~/refurbished-linux-releases/` |
| 0.3.0-r7 components | 930,086,912 | `320a42e55ed129fb6741994e8bbeeea47444fa0065bf3c9b915d22728c5fd019` | `v0.3.0-r7` — `refurbished-linux-0.3.0-amd64.iso` | none |
| 0.3.0-r8 session | 929,038,336 | `38f428fa5497126e8f436a53c069dbf2cfb3e87e125b5cfe92d2af381bf04a10` | `v0.3.0-r8` — `refurbished-linux-0.3.0-r8-amd64.iso` | none |
| 0.3.0-r9 chromebook | 929,038,336 | `4c7548668ee635d0e60f8722ff879507a3b7445a0f7468f92e7f470344b7387e` | `v0.3.0-r9` — `refurbished-linux-0.3.0-r9-amd64.iso` | none (release is the copy) |
| 0.3.0-r10 Reawakening OS | 933,232,640 | `68e1bece9ab62a13aac8212966908e2556c758ab1afa026e50a01d4e4950ae12` | `v0.3.0-r10` — `reawakening-os-0.3.0-r10-amd64.iso` | none (release is the copy) |
| 0.3.0-r11 | 1,107,296,256 | `7de10aa35bdd678f3053cfcca518822acaf086ae02f839d97af91ebcd641ed59` | `v0.3.0-r11` — `reawakening-os-0.3.0-r11-amd64.iso` | none (release is the copy) |
| 0.3.0-r12 desktop, dictation, audio **(prerelease)** | 1,158,348,800 | `9291a33cf1e7d9db7f329795ff478729f28550e4fa186c94496b5b813cd685c6` | `v0.3.0-r12` — `reawakening-os-0.3.0-r12-amd64.iso` | none (release is the copy) |
| 0.3.0-r13 installer, administrator, Cockpit, amplification **(prerelease)** | 1,176,059,904 | `40ed8f124f29d3f5c7f3f926b78617b3324df982df96ca833d41015e3c9130b9` | `v0.3.0-r13` — `reawakening-os-0.3.0-r13-amd64.iso` | none (release is the copy) |
| 0.3.0-r14 Calamares installer, Software Center removed **(prerelease)** | 1,205,600,256 | `37abc90b59923e42da88a0030be3a627b5b892f89b6358cfdca234b3ea905bb6` | `v0.3.0-r14` — `reawakening-os-0.3.0-r14-amd64.iso` | none (release is the copy) |
| 0.3.0-r15 DDE Store, Cockpit remote fixed **(prerelease)** | 1,187,692,544 | `21c7477d05f6c4e7d9f8fb5832809fd49d379d9377ed8b63d26b73909745e9f3` | `v0.3.0-r15` — `reawakening-os-0.3.0-r15-amd64.iso` | none (release is the copy) |
| 0.3.0-r16 GNOME Software store, launcher discovery, boot theme, cursor and updater fixes **(prerelease)** | 1,237,876,736 | `2fb11d141a2d8d3354dd99acdc58b3c539513e54591a4a6249898534b55554e3` | `v0.3.0-r16` — `reawakening-os-0.3.0-r16-amd64.iso` | none (release is the copy) |
| 0.3.0-r17 wallpapers, Set as Desktop Wallpaper, multi-monitor panel, 12/24-hour clock, boot menu scaling **(prerelease)** | 1,263,861,760 | `b6941bf5b57b5f9952d4df469fef8f31af720c9f6f05570d0a2c58737459395a` | `v0.3.0-r17` — `reawakening-os-0.3.0-r17-amd64.iso` | none (release is the copy) |
| 0.3.0-r17.1 graphical UEFI menu, live installer shortcut, every app on the desktop, per-monitor launches **(prerelease)** | 1,272,578,048 | `007318ce6d733d643c61030ca30b77de333c0ee783110a9ec84cb36de312ddbf` | `v0.3.0-r17.1` — `reawakening-os-0.3.0-r17.1-amd64.iso` | none (release is the copy) |
| 0.3.0-r17.2 USB boot: the medium is found by four routes, and the UEFI initrd handover works **(prerelease)** | 1,272,578,048 | `44f8bdf7e5f90349f5ff47a55c1a0b8c8e72243a408e65ae27bc0694c803159e` | `v0.3.0-r17.2` — `reawakening-os-0.3.0-r17.2-amd64.iso` | none (release is the copy) |
| 0.3.0-r18 automatic security updates, centred taskbar, forgiving snapping, Right Alt as Super, Desktop Preferences hidden **(prerelease)** | 1,293,287,424 | `7139cec308dc7a9f2294fed932cc55bf11917573efcb102e019423bb41954bd0` | `v0.3.0-r18` — `reawakening-os-0.3.0-r18-amd64.iso` | none (release is the copy) |
| 0.3.0-r18.1 Craig regressions: stable centred taskbar, five-second notifications, Bluetooth repair, WirePlumber audio, unattended updates, 12-hour clock, archive menu, Text Editor **(prerelease)** | 1,317,634,048 | `8c982096f7e146857dfa6d7d17bb270bec93977bb3c15f8358e32bfd18f7a32a` | `v0.3.0-r18.1` — `reawakening-os-0.3.0-r18.1-amd64.iso` | none (release is the copy) |
| 0.3.0-r18.2 the keyboard is held only while renaming, rename replaces the old name, the taskbar never left-aligns, per-application icons, desktop cut/copy/paste/trash/delete/properties, a launcher that always paints **(prerelease)** | 1,335,623,680 | `86dbfe8ccc4b22bb35285b5c236b4d340a3870265ac7d7a9fbf1e6e90a7e72e7` | `v0.3.0-r18.2` — `reawakening-os-0.3.0-r18.2-amd64.iso` | none (release is the copy) |
| 0.3.0-r18.3 the polkit agent helper and fusermount3 are setuid again (administrator password dialogs and Flatpak installs), Bluetooth volume applied in software **(prerelease)** | 1,339,555,840 | `b17e4e06348e9c288467009d5515720d6b44253d32d18a0a3b09829d82a2790f` | `v0.3.0-r18.3` — `reawakening-os-0.3.0-r18.3-amd64.iso` | none (release is the copy) |
| 0.3.0-r18.4 **All Applications** grid in the launcher: every installed app, alphabetical, real icons, scrolling, arrow-key selection, Pin/Unpin to Taskbar **(prerelease)** | 1,349,664,768 | `85079586d503401445e2d83bff0e8e351bd76b95cf76755a0c0d6f2b55ea5032` | `v0.3.0-r18.4` — `reawakening-os-0.3.0-r18.4-amd64.iso` | none (release is the copy) |
| 0.3.0-r18.5 Intel GPU firmware (i915 GuC/HuC/DMC) is installed and in the initramfs, so Alder Lake-N hardware no longer boots to a black screen; the EFI binary and `grub.cfg` are on the medium, so Ventoy's UEFI Normal and GRUB2 modes find them **(prerelease)** | 1,388,429,312 | `a8e8ad8562b48bfd420d79de63df3bad79f34538ff09f2aeb30f42abad315deb` | `v0.3.0-r18.5` — `reawakening-os-0.3.0-r18.5-amd64.iso` | none (release is the copy) |

| 0.3.0-r18.6 the kernel is read from the ISO file on the stick instead of a chain loader's virtual CD, so `invalid magic number` cannot come from that device; `findiso=` lets live-boot mount the ISO itself, Ventoy's GRUB2 mode keeps Ventoy's own device, and a "Boot diagnostics" menu entry reports what GRUB sees **(prerelease)** | 1,388,429,312 | `73611906d1dd138b8d53ddb46f605d12daf89a3374dca87a498046847409a450` | `v0.3.0-r18.6` — `reawakening-os-0.3.0-r18.6-amd64.iso` | none (release is the copy) |

| 0.3.0-r19.3 **installation candidate**: the r19 system byte for byte with the r19.2 test entry removed and the normal entry unchanged; QEMU install into a blank disk reached *All done* and the installed disk booted alone; **no in-place upgrade, the installer erases the disk** **(prerelease; no install on physical hardware yet)** | 1,399,652,352 | `08db940edb5af4d7e86b547326a48df4e5e2291c770bf95749218702dc7ab2ed` | `v0.3.0-r19.3` — `reawakening-os-0.3.0-r19.3-amd64.iso` | none (release is the copy) |
| 0.3.0-r19.2 boot parameter test: **diagnostic, not a fix** — r19.1 byte for byte plus one entry in each menu, the normal boot with `console=ttyS0,115200` removed and nothing else changed, for comparison on Larry (UEFI confirmed) **(prerelease; not a confirmed boot fix)** | 1,399,652,352 | `61bf5e485e6ce40f6c6c76731c0b39f141088f9ef4967ce1369272c047258d23` | `v0.3.0-r19.2` — `reawakening-os-0.3.0-r19.2-amd64.iso` | none (release is the copy) |
| 0.3.0-r19.1 Larry boot report: **diagnostic, not a fix** — r19's rootfs byte for byte plus one trace boot entry in each menu (`loglevel=7`, splash off, live-boot's device search, and no `console=ttyS0`), after comparing the published r18.7 and r19 images component by component and finding no boot-path difference **(prerelease; exists to name the stage that stops on Larry)** | 1,399,652,352 | `fccb5d775fa7eaaac0ae3bc10930efe18780cffc91e910bf61a8db8bcc3ab697` | `v0.3.0-r19.1` — `reawakening-os-0.3.0-r19.1-amd64.iso` | none (release is the copy) |
| 0.3.0-r19 safety and stability: Cockpit refuses passwordless accounts and the live account cannot survive an install quietly; the installer measures the real space it needs and refuses an undersized disk before erasing it; Calamares fails the job when the install is not usable; the ISO build verifies the artifact it produced; Safe Graphics carries into the installed menu only when it was chosen; four MATE-style workspace boxes at the far-left of the bar; an 11 px launcher scrollbar **(prerelease, awaiting physical verification)** | 1,399,652,352 | `e14284c8474563af45fd3bafd088486e397f05a2e76fda72a851366baca6e8fa` | `v0.3.0-r19` — `reawakening-os-0.3.0-r19-amd64.iso` | none (release is the copy) |
| 0.3.0-r18.8 hybrid NVIDIA laptops: safe graphics (nouveau kept out of the kernel's loader and libkmod) and a recovery text console in both menus, and the installed system gets the same parameters on a hybrid machine only **(prerelease; the owner's laptop boots Safe Graphics — see r19)** | 1,388,429,312 | `9ded7a43a8f5d042db4bc784d22b7b43467eb97a620d50afe9f84eb887bb23a8` | `v0.3.0-r18.8` — `reawakening-os-0.3.0-r18.8-amd64.iso` | none (release is the copy) |
| 0.3.0-r18.7 the boot menu no longer wraps a device name twice (that was `error: no server is specified.`), the fallback is a genuinely different device, the kernel and initrd are written to the front of the ISO, and the diagnostics read the kernel and initrd instead of only listing them **(prerelease, awaiting physical verification)** | 1,388,429,312 | `c1ff0f3198ac4110d2fe709b2059dfae9171d477e7563200c90cfcb15675b646` | `v0.3.0-r18.7` — `reawakening-os-0.3.0-r18.7-amd64.iso` | none (release is the copy) |

## Naming

Images up to and including **r9** were published as *Refurbished Linux* with
file names starting `refurbished-linux-`. From **r10** the product is
*Reawakening OS* and the file names start `reawakening-os-`. The repository,
the branch, the tags and the internal program names (`refurb-shell`,
`refurb-control`, `refurb-diag`, `refurb-keys`, `refurb-session`) are unchanged,
and the old ISO files keep their published names and checksums — the rename
applies to new images only.

## How each one was verified

- **r19.9**: published as a prerelease test candidate with the ISO and its
  `.sha256` report; r19.7 is unchanged. Verified in GitHub Actions: `cargo test`
  107 passed; `check-config.sh` all passed; session-compositor tests 8 passed;
  real Debian 13 chroot (labwc 0.8.3, wlroots 0.18.2) hardware GLES2 without a
  DRM node exits 1, the supervisor retries once with pixman, real labwc and
  refurb-shell stay up, and grim writes a screenshot; ISO `verify_iso` and
  `sha256sum -c` passed. QEMU with KVM (Ubuntu 24.04): live UEFI desktop
  through the hardware attempt, live BIOS desktop, Safe Graphics entry desktop
  with the nouveau blacklist on the kernel command line, and `refurb-install`
  over serial into a 12 GB disk followed by a boot of the installed disk alone
  to the desktop. Not verified: physical hardware and real GPU/driver behaviour
  (Craig 2 GB, Larry IdeaPad Slim 3, Dell Inspiron, HP Pavilion hybrid NVIDIA,
  older gaming desktop). QEMU has no real GPU, so it cannot prove hardware GL
  or recovery from a compositor that hangs without exiting. See
  `docs/round-19-9-session-recovery.md`.
- **r19.7**: published as a prerelease with the ISO and its `.sha256` report.
  Verified in QEMU: live ISO boots straight to the desktop and Settings → Sign in
  is locked on (live USB always signs in automatically); full Calamares install
  reaches the desktop automatically; Gaming page installs Steam and Lutris from
  Flathub without a password, shows Installing progress, Installed with launcher
  footer, Failed + Retry + error on a test-repo failure, and launcher entries
  start both apps; GameMode, MangoHud and Mesa Vulkan drivers install through the
  confirmation card and polkit password dialog (wrong password rejected); the
  portal file chooser works from Lutris (r19.6 fix intact); after reboot the
  installed states persist; automatic sign-in wrong-password/Cancel unchanged,
  Off shows the graphical greeter and testuser reaches the desktop, re-enable
  and reboot go straight to the desktop; uninstalling Steam and Lutris in the App
  Store makes Gaming show Not installed again; no gaming helper, apt, dpkg,
  Steam or Lutris process remains. Steam/Lutris downloads used a temporary local
  signed Flatpak test repository in the guest (TCG network was too slow); the
  shipped ISO keeps the normal Flathub remote. `cargo test` 102 passed;
  `check-config.sh` all passed; helper checks passed; `verify_iso` passed. Not
  verified: physical hardware, hardware GL/Vulkan rendering (VM has no active GL
  driver, Steam showed no-i386-compat/no-input-dev-perms), Heroic/ProtonUp
  individual installs, App Store install, in-game effects. See
  `docs/round-19-7.md`.
- **r18.7**: published as a prerelease labelled *awaiting physical verification*
  with the ISO and its `.sha256` report. Verified out of the finished image:
  `/live/vmlinuz` is still the built kernel byte for byte
  (`f080f76ab2012d27d408635dab803f4cda43a706639c8f98515702762df60b2d`), and
  `xorriso … report_lba` shows the kernel and initrd at LBA 49 and 5,996, i.e.
  the first ~11.7 MiB of the volume instead of 1.28 GiB. Booted in QEMU with the
  menu's own state line read back from the serial console: optical UEFI
  (`live=[cd0]`), optical BIOS, dd-written USB under UEFI, Ventoy 1.1.19 UEFI
  normal mode on FAT32 and on **exFAT**, and Ventoy GRUB2 mode
  (`live=[loop] vtoyvdisk=[1]`) — all reach `reawakening-pc login:`. The exFAT
  stick is the layout r18.6 failed on: 48,886 clusters of 128 KiB, the ISO file
  in three runs, the first 600 MiB. The "Boot diagnostics" entry was run with
  the entry preselected and prints `OK: the whole kernel image was read` and
  `OK: the initrd was read`. `check-config.sh` passes with a new r18.7 group.
  Two root causes were found and are written up in `round-18-7.md`: the menu
  wrapped an already-parenthesised device name (`((reiso))`, which GRUB reads
  as a network path and answers with `no server is specified.`), and GRUB
  2.12's exFAT driver mis-reads an ISO file whose clusters reach the end of the
  volume (reproduced as `error: invalid cluster 48886.` under both Ventoy's GRUB
  and this ISO's, on a FAT chain verified valid). Not proven: the laptop itself,
  Secure Boot, and the installer writing to an internal disk.
- **r18.6**: published as a prerelease with the ISO and its `.sha256` report.
  Verified out of the finished image, not the build tree: `/live/vmlinuz`
  extracted from the ISO is identical to the built kernel
  (`f080f76ab2012d27d408635dab803f4cda43a706639c8f98515702762df60b2d`), both
  name trees list it at the recorded size, and `check-config.sh` passes with a
  new r18.6 group for the loopback-first menu, the fallback loader, the
  diagnostics entry and the Rock Ridge/Joliet tree. Booted in QEMU, with the
  kernel command line read back from the running guest: optical UEFI, optical
  BIOS, dd-written USB UEFI, Ventoy 1.1.19 UEFI normal mode and Ventoy GRUB2
  mode all reach the login prompt or the desktop. Normal mode now boots
  `(reiso)/live/vmlinuz` with `findiso=/reawakening-os-0.3.0-r18.6-amd64.iso`
  and shows the stick's partition as `/run/live/findiso`. Not proven: the laptop
  itself, Ventoy on exFAT (the test stick is FAT32), Secure Boot, and the Intel
  firmware load. See `round-18-6.md`.
- **r18.5**: published as a prerelease with the ISO and its `.sha256` report.
  Verified out of the finished image, not the build tree: 59 `i915/` blobs in
  the squashfs (`tgl_guc_70.bin`, `adlp_guc_70.bin`, `tgl_huc_7.9.3.bin`), 44
  of them inside the 46 MB `live/initrd.img`, and every one of the 44 firmware
  names the `i915` module can request present in the booted image (0 missing).
  Boots at 2048 MB: optical BIOS, optical UEFI (OVMF), dd-written USB under
  BIOS and under UEFI, and Ventoy 1.1.19 UEFI in **both** Normal and GRUB2
  modes (the mode that used to report *No bootfile found for UEFI!* now
  sources `/boot/grub/grub.cfg` and boots the desktop; Normal mode booted with
  `BOOT_IMAGE=(cd1)/live/vmlinuz`, GRUB2 with `(loop)/live/vmlinuz`). Calamares
  opens; the r18.4 launcher grid is intact. `check-config.sh` passes with a new
  r18.5 group. Not proven: the Lenovo IdeaPad itself (no Intel GPU here),
  Ventoy's installer/legacy-BIOS path, Secure Boot, and 21 optional amdgpu
  `*_cap`/`*_ip_discovery`/`*_kicker` blobs Debian does not ship — see
  `round-18-5.md`.
- **r18.4**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped ISO in QEMU (BIOS optical boot, **2048 MB**,
  1280×800), driven over the serial console: the launcher's five shortcuts
  unchanged, the **All Applications** grid with 24 installed applications in
  alphabetical order and their own icons, three rows of five and a wheel that
  scrolls one row, a query (`term`) filtering the catalogue, Enter starting the
  selected tile after the arrow keys moved a highlight, a click starting
  PCManFM from the grid, the right-click menu's **Pin to Taskbar** writing
  `refurb-cockpit` to `~/.config/reawakening/taskbar-pins` and the bar growing
  the Cockpit icon, **Unpin from Taskbar** removing it again, and a hand-made
  web-app desktop entry (with its hicolor PNG) appearing in the open launcher
  within a second as the 25th application and disappearing when the entry was
  deleted. `free -m`: 1,973 MB total, 428 MB used, 1,544 MB available at idle;
  `refurb-shell` RSS 60 MB. `cargo test` 83 passed; `check-config.sh` unchanged
  and passing. Not proven: Brave's own *Install app* menu item (the entry was
  written by hand in the same shape — see `round-18-4.md`), SVG-only icons, and
  real 2 GB hardware.
- **r18.3**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped ISO in QEMU (BIOS optical boot, 1280×800): the three
  setuid modes in the image (`polkit-agent-helper-1`, `fusermount3`, `sudo` are
  `-rwsr-xr-x`); Settings → Remote's administrator dialog stayed open with the
  password field focused, accepted the password and turned remote access on with
  a password set; the App Store found VLC on Flathub, its Install button started
  a transaction in which `flatpak-system-helper` pulled and installed the four
  runtimes VLC needs (the step that never began on r18.2), and the only stop was
  the live overlay's free space (503 MB left of 2.0 GB, *Not enough disk space
  for operation*); `spa-json-dump` reads the new Bluetooth rule as
  `bluez5.enable-hw-volume = false` and WirePlumber starts with it without error.
  `check-config.sh` all passed with a new r18.3 group; the setuid list is
  verified by the build itself. Not proven: a complete install of VLC through
  the button on the live medium (needs ~1.5 GB), the audible Bluetooth volume on
  the earbuds, and the built-in codec — see `round-18-3.md`.
- **r18.2**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped image in QEMU (BIOS optical boot, 2 GB): the
  desktop-rename fault driven end to end (a New Text Document renamed by typing,
  then a click into PCManFM and its Rename dialog accepting text, with the
  desktop rename committed as the keyboard left it), typing in Terminal after
  launching it from the launcher and after the hidden desktop rename, the
  centred taskbar with several applications open and their own icons, and the
  desktop menu's Copy/Paste/Properties/Delete Permanently/Move to Trash.
  `cargo test` 73 passed; `check-config.sh` all passed with a new r18.2 group
  that fails if the timed downgrade or the on-demand state returns. Not proven:
  Craig's own keyboard, a second display, Bluetooth hardware, Jellyfin through
  Brave — see `round-18-2.md`.
- **r18.1**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped image in QEMU (BIOS optical boot): the centred
  taskbar with a running application, the launcher, a client-requested "never
  expire" notification (Blueman's exact case) gone after five seconds with an
  empty `makoctl list`, Compress… creating a ZIP, Extract Here producing a
  collision-safe `Documents (2)`, and the shipped squashfs carrying the mako
  config in every home and skel, the `[refurb-archive]` first entry in libfm's
  archiver list, the helper link, no dead action files, and xarchiver as the
  archive default. `cargo test` 60 passed; `check-config.sh` all passed with a
  rewritten r18.1 group. Not proven: Bluetooth reconnection, Jellyfin through
  Brave, the daily security install, the desktop New Text Document rename and
  double-click, and multi-monitor behaviour — see `round-18-1.md`.
- **r18**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped ISO: `filesystem.squashfs` was extracted from it and
  the corrected Welcome text, the security policy and a `refurb-shell` binary
  carrying the new Settings strings were read back; UEFI USB boot reached the
  live desktop with the centred bar and the one-time security notice; UEFI
  optical and BIOS boots reached the login prompt; Settings → Updates,
  Appearance and Keyboard were pressed on the live image (the toggle switched
  to Off and logged it, Left moved the bar, Right Alt showed the AltGr warning);
  `cargo test` 60 passed and `check-config.sh` passed with a new r18 group. Not
  proven: the daily security timer never ran, snapping and the Super-key remap
  were not driven, no clean install was made — see `round-18.md`.
- **r17.2**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped image in QEMU: the branded menu, kernel 6.12.118
  loading with its initrd and the live desktop when booted from a virtual
  optical drive **and** from an emulated USB stick (EHCI under OVMF), and
  `check-config.sh` including a new group that fails if GRUB's BIOS storage
  drivers or `--no-floppy` return to the EFI image. The two faults are explained
  in `round-17-2.md`: GRUB's `$root` stayed on its own RAM disk when one
  `search --no-floppy` missed the stick, and the initrd was read through GRUB's
  own AHCI/USB driver after Linux had taken the controller over
  (`start_image() returned 0x8000000000000001`).
- **r17.1**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped ISO in QEMU: the UEFI menu is the branded graphical
  GRUB theme (artwork, three entries, selection highlight and countdown) and the
  BIOS menu is unchanged; the live desktop shows **Install Reawakening OS** with
  a readable two-line label, and Calamares starts from it; the desktop's "Add
  Application Shortcut" opens a picker of every installed application, and a
  right-click in the launcher offers **Add to Desktop**; a full Calamares
  install booted from the disk with no medium, with no installer shortcut and no
  installer entry in its launcher; APT and Flatpak shortcuts were added from
  the picker, VLC started from its shortcut, all six shortcuts survived a
  reboot, and idle memory on the installed system was 451 MB of 1,973 MB with
  the shell at 56 MB. The two boot-menu faults were found and fixed: the theme
  asked for a font name unicode.pf2 does not register, and gfxterm never left
  the VGA text console because no UEFI video driver was initialised. Details in
  `round-17-1.md`.
- **r17**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped ISO in QEMU (BIOS, `-cpu qemu64`, 2 GB): the
  desktop and bar survive boot; Settings → Appearance shows six wallpapers and
  applies one live; the 12-hour clock reads `3:14 AM`; Settings → Display lists
  the QEMU output with its connector and six modes, applies 1920×1080 with
  **Keep**, and reverts at 15 s when Keep is not pressed; right-clicking a
  picture in Files → **Set as Desktop Wallpaper** changes the background
  immediately with a toast; the BIOS menu shows the three entries clear of the
  wordmark. The UEFI image now finds the medium on SATA/USB (storage drivers
  added) and shows GRUB's text menu. A startup race that committed a buffer to
  an unconfigured layer surface (black desktop, shell restarted every 2 s) was
  found and fixed. Not verified: a full install and reboot without the medium,
  two monitors on real hardware, and the themed UEFI menu (GRUB 2.12 draws no
  entry text here, so UEFI uses the text fallback). Details in `round-17.md`.
- **r16**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped ISO in QEMU (BIOS and UEFI, TCG): the themed GRUB
  menu renders with branding, a clay selection and a five-second countdown; the
  live desktop reaches the Welcome page; the App Store opens from the launcher
  tile in dark mode; searching `vlc` returns real Flathub results with icons,
  and VLC's page offers Install; `apt-get install galculator` in a running
  session appears in the launcher immediately, with no reboot (the r15 bug);
  Settings → Updates reported 3 updates (3 security), installed exactly those
  three and immediately read *No known updates*; closing the store leaves no
  process and idle memory returns to 759 MB of 1,931 MB; only
  `dpkg-db-backup`, `systemd-tmpfiles-clean` and `fstrim` timers are active, so
  nothing checks for updates on its own. Not verified: a full Calamares install
  and reboot without the medium, a Flatpak installed through the store's
  button, cursor shapes, and anything on real hardware. Details in
  `round-16.md`.
- **r15**: published as a prerelease with the ISO and its `.sha256` report.
  Verified from the shipped ISO in QEMU: the App Store appears in the launcher
  and opens without crashing; the catalogue loads with real applications in
  every category; searching `vlc` and `gimp` returns the right entries; on a
  system installed from this ISO, installing `galculator` through the store
  raised the polkit password prompt, installed the package, and it survived a
  reboot, with Brave, Cockpit, the store and Jellyfin all intact. Cockpit was
  checked on that installed system: socket active and enabled at boot, login
  page served over HTTPS on loopback and through a forwarded port, LAN access
  off until Settings → Remote (or `refurb-cockpit on`) turns it on, after which
  the URL answers HTTP 200 from another machine. The published asset was then
  downloaded again, and its SHA-256 matches the one shipped. From that download
  in a fresh boot: installing `galculator` through the store raised the polkit
  prompt, and the store's own *Uninstall* button removed it again (dpkg: no
  packages found) with Brave, Cockpit, the store and Jellyfin intact; the
  launcher's Cockpit tile opened Brave, `refurb` logged in to Cockpit, and the
  web terminal ran commands that were confirmed from the local console. Not
  verified: an empty catalogue and a locked package database (the store's
  single-instance guard blocked the first), Cockpit's login from a second
  computer's browser, and anything on real hardware. Details in `round-15.md`.
- **r14**: published as a prerelease with the ISO and its `.sha256` report.
  Verified before publishing, from the shipped ISO in QEMU: a full BIOS install
  and a full UEFI install (the UEFI disk booted with an empty variable store),
  both booting with no ISO attached; an install to an emulated USB disk whose
  attached bystander disk stayed byte-identical and which booted alone; a
  cancelled install that wrote nothing; and on the installed systems login with
  the account password, sudo, group membership, `apt-get update`, file
  persistence across a cold boot, Cockpit enabled, the live account absent, and
  no Software Center entry anywhere. `scripts/check-config.sh` passes. Known
  cosmetic issue: the progress slideshow panel renders white. Physical-hardware
  installation remains untested. See `docs/round-14.md`. The published asset
  was then downloaded again with `gh release download`: it is 1,205,600,256
  bytes and hashes to the same SHA256, so the release is a complete backup of
  the image that was tested. (The repository is private, so an anonymous
  `curl` of the asset URL answers 404; that is access control, not a missing
  asset.)
- **r13**: published as a prerelease with the ISO and its `.sha256` report.
  Verified before publishing: a full BIOS install and a full UEFI install to
  blank virtual disks, both booted without the ISO (the UEFI disk also with an
  empty firmware variable store); an external-USB install whose marked internal
  disk stayed byte-identical and which booted alone; sudo, root lock state,
  Cockpit HTTPS login from the host, file persistence, and the audio
  soft-mixer/160%/mute mechanism. `scripts/check-config.sh` passes; the shell
  sources were unchanged, so its 35 tests were not re-run (cargo is not in this
  build session). See `docs/round-13.md`.
- **r12**: published as a prerelease with the ISO and its `.sha256` report. The
  uploaded asset's size (1,158,348,800 bytes) matches the local file; the bytes
  were not re-downloaded. The local r10 copy was replaced during this build by a
  mislabelled r12 image and was deleted rather than kept; the published r10
  asset is the copy, as recorded above.
- **r19.4**: the uploaded asset's size (1,413,529,600 bytes) matches the local
  file, and GitHub's own digest for the asset is
  `sha256:3b7dddea02214001a2e1d160aa61b40cb12595af037b05bdce537549103d8cc9`,
  the same value as `releases/0.3.0-r19.4-pictures.sha256`. The bytes were not
  re-downloaded. Uploaded with the toolbox `gh` client, which reported
  "Successfully uploaded 2 assets to v0.3.0-r19.4".
- **r19.6**: the uploaded asset's size (1,413,529,600 bytes) matches the local
  file, and GitHub's own digest for the asset is
  `sha256:eb9b50328a7b30171f044cae68143e5edf31caa935a486da2292c6b514052ba0`, the
  same value as `releases/0.3.0-r19.6-flatpak-files.sha256`. The bytes were not
  re-downloaded; a HEAD request to the release download URL answered HTTP 200
  with content-length 1,413,529,600. The `.sha256` checksum asset is 103 bytes,
  digest `sha256:47779be33631cfe524f9c75f0fb51d6a73e689cefbeba361b1e10c59528f313e`,
  the local file's hash. Uploaded with the toolbox `gh` client (exit 0); the
  release API shows both assets in state `uploaded`, the release as a
  prerelease (draft false), and `/releases/latest` still returns `v0.3.0-r5`;
  r19.5's assets are unchanged.
- **r19.5**: the uploaded asset's size (1,413,529,600 bytes) matches the local
  file, and GitHub's own digest for the asset is
  `sha256:fcf58991283030732eb078f5be551c18d130d699d37b9babb0f032d9e8ab6611`,
  the same value as `releases/0.3.0-r19.5-everyday.sha256`. The bytes were not
  re-downloaded; a HEAD request to the release download URL answered HTTP 200
  with content-length 1,413,529,600. The `.sha256` report asset is 145 bytes,
  digest `sha256:03b88500ed3a3b007bd38233746b75bbdc1f88cd4fc2c1fdd24f1c1dad9f8f0d`,
  the local file's hash. Uploaded with the toolbox `gh` client (exit 0); the
  release API shows both assets in state `uploaded`.
- **r11**: published as a prerelease with the ISO and its `.sha256` report. The
  uploaded asset's size (1,107,296,256 bytes) matches the local file; the bytes
  were not re-downloaded.
- **r9 and r8**: the published asset was downloaded again and hashed. Both match
  the local file byte for byte, so the release is a complete backup, not just a
  recorded number.
- **r3, r4, r5, r7, 0.2.0, 0.3.0**: the local ISO hashed to the value recorded
  with the release, and the published asset has the same byte size. The bytes
  themselves were not re-downloaded.
- **r6** is the exception: it was superseded before it was published, so the
  local ISO is the only copy and is kept for that reason.

Local copies of published images were removed once the checks above passed.
A published asset plus its hash in this file is the durable copy; `gh release
download v0.3.0-r9 --pattern '*.iso'` brings any of them back.

## Rebuilding

Every image above is reproducible from its tag:

    git checkout v0.3.0-r9
    ./scripts/mkiso.sh all

The build needs ~6 GB of free disk. `scripts/clean.sh` reclaims it afterwards;
see `docs/iso-build.md`.
