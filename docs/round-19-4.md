# Round 19.4: a picture viewer, and a scrollbar you can drag

**Status: published as prerelease `v0.3.0-r19.4` (test candidate).** r19.3 is
still published and unchanged as the known-good release; this round is a
candidate, not a replacement, and it has not run on physical hardware.

Two small usability changes only. The boot system, the kernel, the installer,
automatic login, the taskbar, the update mechanism and the Debian base are
untouched.

## 1. Pictures open in a viewer, not a browser

`ristretto` 0.13.3 (XFCE's image viewer) is now installed. The 0960 hook makes
it the handler for the common picture formats in `/etc/xdg/mimeapps.list`:

    image/jpeg, image/png, image/gif, image/webp, image/bmp,
    image/x-bmp, image/tiff

- **Browsing:** the arrow keys move through the pictures in the same folder,
  and the thumbnail strip shows where the current picture sits (`[2/6]`).
- **Zoom and fullscreen:** the toolbar has zoom in, zoom out, 100 %, fit and
  fullscreen; `F` is fullscreen and `Esc` leaves it.
- **Brave stays available:** Brave keeps its own `image/*` registrations, so
  the file manager's menu still offers "Brave Web Browser" for a picture and
  the default handler list shows both programs.
- **No custom viewer.** No second image stack: Ristretto is a normal GTK 3
  program that uses the same toolkit the file manager already pulls in.

`tumbler` is installed with it. Without it Ristretto shows a modal
"thumbnailer-service can not be reached" warning on the first picture and the
thumbnail strip stays empty. It is D-Bus activated: nothing starts at login,
and it only runs while a program asks for a thumbnail. It costs about 6.5 MB
installed, most of it poppler for PDF thumbnails.

**What it costs while it is open** (measured on the build machine, inside the
image's own filesystem, with a 1920x1080 JPEG loaded):

    ristretto   123 MB
    tumblerd     25 MB   (only while thumbnails are requested)
    xfconfd       6 MB   (Ristretto stores its settings in xfconf)

That is the price of a GTK 3 viewer. Nothing of it runs at login.

## 2. The launcher scrollbar can be dragged

The All Applications grid draws an 11 px scrollbar. Before this round it was a
picture of a scrollbar: a press on it hit the launcher's background, so the
mouse did nothing while the wheel and the arrow keys worked.

- The painted strip and the clickable strip now come from one function
  (`ui::launcher::scrollbar`), so they cannot disagree.
- A press grabs the thumb where it was touched, or takes its middle when the
  press lands on the track, and the grid jumps to that place at once.
- While the button is down, each pointer motion maps back to a row
  (`ui::launcher::row_at`), so the thumb follows the pointer. Release ends the
  drag.
- The clickable strip is 3 px wider on each side than the painted one. The
  appearance, the card size, the wheel behaviour and the keyboard navigation
  are unchanged.

## Files changed

    distro/config/package-lists/refurb-apps.list.chroot   ristretto, tumbler
    distro/config/hooks/normal/0960-desktop-apps.hook.chroot
                                                          picture associations
    shell/refurb-shell/src/ui/launcher.rs                 scrollbar geometry,
                                                          hit region, tests
    shell/refurb-shell/src/ui/mod.rs                      LauncherScrollbar action
    shell/refurb-shell/src/session/mod.rs                 press, drag, release
    docs/round-19-4.md                                    this report

## Checks

- `cargo test` in `shell/refurb-shell`: **88 passed** (two of them new for the
  scrollbar: the press reaches the session, and a drag maps the pointer back to
  a row).
- `scripts/check-config.sh`: **all checks passed**. The normal and safe-graphics
  entries are byte-identical to the ones the owner tested, and there is no ACPI
  or modeset workaround.
- `mkiso.sh iso`: the ISO verify step passed (menus, boot images,
  kernel/initrd/squashfs, unpacked size).
- In the build chroot: `gio mime image/png` and `image/jpeg` report
  `org.xfce.ristretto.desktop` as the default and list Brave as a registered
  application.
- A picture opened from the file manager in QEMU: screenshot
  `r19-4-viewer.png`; zoom `r19-4-viewer-zoom.png`; fullscreen
  `r19-4-viewer-fullscreen.png`; the menu that still offers Brave
  `r19-4-open-with-brave.png`; the launcher before and during a drag
  `r19-4-launcher-top.png`, `r19-4-launcher-dragged-down.png`,
  `r19-4-launcher-dragged-up.png`.
- QEMU live session, UEFI (advisory test, not physical hardware):
  - the launcher scrollbar follows the pointer both ways while the button is
    held, and the grid stays put when the button is released;
  - the arrow keys still walk the grid;
  - a picture double-clicked in the file manager opens Ristretto, no
    thumbnailer warning, with the folder's pictures in the strip;
  - the right arrow moves to the next picture, the toolbar zoom changes the
    scale, and fullscreen fills the screen;
  - the file manager's menu for a picture still offers "Brave Web Browser".

## Known issues

- `xdg-open` on this image is not a reliable test of the association: its
  generic path calls `xdg-mime` without a type and then falls back to "Opening
  in existing browser session" (Brave). The file manager, which is the path the
  report came from, uses the association correctly.
- QEMU is not a physical machine. The viewer was not measured on Larry, Craig
  or the Pavilion.
- The installer still erases the disk. There is no in-place upgrade from r19.3.

## Rollback

Boot r19.3. It is unchanged and still published. r19.4 is a separate prerelease
asset, so nothing has to be undone to go back.
