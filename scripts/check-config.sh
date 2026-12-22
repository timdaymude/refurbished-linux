#!/bin/sh
# Static checks on the distribution tree. Catches the mistakes that would
# otherwise only show up after a 40 minute ISO build.
set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
DISTRO="$ROOT/distro"
INC="$DISTRO/config/includes.chroot"
fail=0

err() { printf '  FAIL %s\n' "$*"; fail=$((fail + 1)); }
ok()  { printf '  ok   %s\n' "$*"; }

echo "== shell scripts parse with the shell that will run them"
for f in "$ROOT"/scripts/*.sh "$DISTRO"/config/hooks/normal/*.hook.chroot \
         "$INC/usr/bin/refurb-session" "$INC"/usr/lib/refurb/*; do
    [ -f "$f" ] || continue
    # refurb-dictate is Python, not shell; it is syntax-checked below with the
    # interpreter that will run it.
    case "$f" in *refurb-dictate) continue ;; esac
    if sh -n "$f" 2>/dev/null; then ok "${f#$ROOT/}"; else err "${f#$ROOT/} (sh -n)"; fi
done

echo "== XML, JSON and desktop files are well formed"
python3 - "$DISTRO" <<'PY' || fail=$((fail + 1))
import json, pathlib, sys, xml.etree.ElementTree as ET
root = pathlib.Path(sys.argv[1])
bad = 0
for p in list(root.rglob("*.xml")):
    try:
        ET.parse(p)
        print(f"  ok   {p.relative_to(root.parent)}")
    except Exception as e:
        print(f"  FAIL {p.relative_to(root.parent)}: {e}"); bad += 1
for p in list(root.rglob("*.json")):
    try:
        json.loads(p.read_text())
        print(f"  ok   {p.relative_to(root.parent)}")
    except Exception as e:
        print(f"  FAIL {p.relative_to(root.parent)}: {e}"); bad += 1
for p in list(root.rglob("*.desktop")):
    text = p.read_text()
    if not text.startswith("[Desktop Entry]") or "Name=" not in text or "Exec=" not in text:
        print(f"  FAIL {p.relative_to(root.parent)}: incomplete desktop entry"); bad += 1
    else:
        print(f"  ok   {p.relative_to(root.parent)}")
sys.exit(1 if bad else 0)
PY

echo "== live-build configuration is complete"
for f in package-lists/refurb-base.list.chroot \
         package-lists/refurb-desktop.list.chroot package-lists/refurb-browser.list.chroot \
         archives/brave.list.chroot archives/brave.key.chroot \
         archives/jellyfin.list.chroot archives/jellyfin.key.chroot \
         package-lists/refurb-apps.list.chroot \
         hooks/normal/0700-input.hook.chroot \
         includes.chroot/etc/udev/hwdb.d/70-refurb-chromebook-keys.hwdb \
         includes.chroot/usr/lib/refurb/refurb-cockpit \
         includes.chroot/usr/lib/refurb/refurb-install \
         includes.chroot/usr/lib/refurb/refurb-audio \
         includes.chroot/usr/share/applications/refurb-install.desktop \
         includes.chroot/etc/sudoers.d/50-refurb-live \
         includes.chroot/etc/systemd/system/cockpit.socket.d/10-refurb-loopback.conf \
         includes.chroot/usr/lib/refurb/refurb-dictate \
         includes.chroot/etc/wireplumber/wireplumber.conf.d/51-refurb-audio.conf \
         hooks/normal/0800-dictation.hook.chroot \
         includes.chroot/usr/share/applications/refurb-cockpit-remote.desktop \
         hooks/normal/0100-identity.hook.chroot hooks/normal/0200-no-background-work.hook.chroot \
         includes.chroot/usr/share/wayland-sessions/refurb.desktop \
         includes.chroot/etc/xdg/labwc/rc.xml \
         includes.chroot/usr/lib/systemd/system/refurb-session-prepare.service; do
    [ -s "$DISTRO/config/$f" ] && ok "config/$f" || err "config/$f missing or empty"
done

echo "== pinned launcher entries are contiguous"
python3 - "$INC" <<'PY'
import pathlib, sys
pins = {}
for p in pathlib.Path(sys.argv[1]).rglob("*.desktop"):
    for line in p.read_text().splitlines():
        if line.startswith("X-Refurb-Pin="):
            pins[int(line.split("=", 1)[1])] = p.name
want = list(range(1, len(pins) + 1))
print(f"  {'ok  ' if sorted(pins) == want else 'FAIL'} pins {sorted(pins)}")
for k in sorted(pins):
    print(f"       {k}: {pins[k]}")
PY

echo "== the taskbar carries Brave and Files when they are closed"
python3 - "$INC" <<'PY'
import pathlib, sys
entries = []
for p in pathlib.Path(sys.argv[1]).rglob("*.desktop"):
    for line in p.read_text().splitlines():
        if line.strip() == "X-Refurb-Taskbar=1":
            entries.append(p.name)
want = ["brave-browser.desktop", "refurb-files.desktop"]
print(f"  {'ok  ' if sorted(entries) == want else 'FAIL'} taskbar pins {sorted(entries)}")
PY

echo "== the graphical installer is Calamares with Reawakening settings"
if grep -q '^calamares$' "$DISTRO/config/package-lists/refurb-base.list.chroot" && \
   grep -q '^branding: reawakening$' "$INC/etc/calamares/settings.conf" && \
   grep -q '^initialPartitioningChoice: none$' "$INC/etc/calamares/modules/partition.conf" && \
   [ -s "$INC/etc/calamares/branding/reawakening/branding.desc" ] && \
   [ -x "$INC/usr/lib/refurb/refurb-installer" ] && \
   grep -q 'blockdev --setro' "$INC/usr/lib/refurb/refurb-installer" && \
   grep -q 'installEFIFallback: true' "$INC/etc/calamares/modules/bootloader.conf"; then
    ok "Calamares has branding, an explicit erase choice, live-disk protection and the UEFI fallback"
else
    err "the Calamares configuration or its safety pieces are missing"
fi
if [ -x "$INC/usr/lib/refurb/calamares-finalize" ] && \
   grep -q '50-refurb-live' "$INC/usr/lib/refurb/calamares-finalize" && \
   grep -q 'cockpit.socket' "$INC/usr/lib/refurb/calamares-finalize" && \
   grep -q '^username: refurb$' "$INC/etc/calamares/modules/removeuser.conf"; then
    ok "the installed system loses the live account, its sudo rule and the installer"
else
    err "the Calamares finalization does not remove the live-only state"
fi
if sh -n "$INC/usr/lib/refurb/calamares-finalize"; then
    ok "the post-install finalization script parses"
else
    err "the post-install finalization script is not valid shell"
fi

echo "== the withdrawn Software window is gone"
if [ ! -e "$INC/usr/share/applications/refurb-software.desktop" ] && \
   [ ! -e "$INC/usr/lib/refurb/refurb-apt" ] && \
   ! grep -Rqs 'refurb-software\|WindowKind::Software' "$ROOT/shell/refurb-shell/src" && \
   ! grep -q 'refurb-apt' "$INC/etc/sudoers.d/refurb-helpers"; then
    ok "no Software launcher, window, helper or passwordless rule remains"
else
    err "a Software Center entry point or privilege remains"
fi

echo "== Alt+Z dictation is wired to a working pipeline"
if [ -x "$INC/usr/lib/refurb/refurb-dictate" ] && \
   python3 -c 'import ast,sys; ast.parse(open(sys.argv[1]).read())' \
       "$INC/usr/lib/refurb/refurb-dictate" && \
   grep -q 'refurb-dictate toggle' "$INC/etc/xdg/labwc/rc.xml" && \
   grep -q 'key="A-z"' "$INC/etc/xdg/labwc/rc.xml" && \
   grep -q 'wtype' "$INC/usr/lib/refurb/refurb-dictate"; then
    ok "Alt+Z runs the offline dictation helper"
else
    err "Alt+Z is not connected to a dictation helper"
fi
if grep -q '^wtype$' "$DISTRO/config/package-lists/refurb-desktop.list.chroot" && \
   grep -q 'import vosk' "$DISTRO/config/hooks/normal/0800-dictation.hook.chroot"; then
    ok "wtype and the speech engine are installed at build time"
else
    err "the dictation dependencies are missing from the image"
fi

echo "== the analog sink is kept awake (the Jellyfin audio delay)"
if grep -q 'suspend-on-idle = false' "$INC/etc/wireplumber/wireplumber.conf.d/51-refurb-audio.conf" && \
   grep -q 'alsa_output.*analog' "$INC/etc/wireplumber/wireplumber.conf.d/51-refurb-audio.conf" && \
   grep -q 'HiFi__Speaker' "$INC/etc/wireplumber/wireplumber.conf.d/51-refurb-audio.conf"; then
    ok "the built-in output (HDA analog and SOF speaker) opts out of idle suspension"
else
    err "the built-in output still suspends on idle"
fi

echo "== amplification above 100% is real software gain"
if grep -q 'api.alsa.soft-mixer = true' "$INC/etc/wireplumber/wireplumber.conf.d/51-refurb-audio.conf" && \
   grep -q 'refurb-audio init' "$INC/usr/lib/refurb/session-launch" && \
   [ -x "$INC/usr/lib/refurb/refurb-audio" ]; then
    ok "software mixer enabled and the codec levels are normalised once per session"
else
    err "the mixer setup that makes 100-160% audible is missing"
fi

echo "== the installer is present and keeps its safety rules"
if [ -x "$INC/usr/lib/refurb/refurb-install" ] && \
   grep -q 'erase \$name' "$INC/usr/lib/refurb/refurb-install" && \
   grep -q 'is the disk this live medium is running from' "$INC/usr/lib/refurb/refurb-install" && \
   grep -q -- '--removable' "$INC/usr/lib/refurb/refurb-install"; then
    ok "refurb-install requires a typed confirmation and never writes the live or internal disk"
else
    err "the installer or its safety rules are missing"
fi
for p in squashfs-tools dosfstools e2fsprogs fdisk grub-common grub2-common \
         grub-pc-bin grub-efi-amd64-bin; do
    grep -q "^$p\$" "$DISTRO/config/package-lists/refurb-base.list.chroot" || \
        err "$p is missing, so the installer cannot finish"
done
if grep -q 'rm -f "$MNT/usr/lib/refurb/refurb-install"' "$INC/usr/lib/refurb/refurb-install" && \
   grep -q '50-refurb-live' "$INC/usr/lib/refurb/refurb-install"; then
    ok "installed systems do not keep the installer or the live passwordless sudo"
else
    err "the installer does not remove its live-only pieces from the target"
fi

echo "== Cockpit can be reached from another computer"
if [ -f "$INC/etc/systemd/system/cockpit.socket.d/10-refurb-loopback.conf" ] && \
   [ "$(ls "$INC/etc/systemd/system/cockpit.socket.d/" | wc -l)" = 1 ] && \
   grep -q 'ListenStream=127.0.0.1:9090' "$INC/etc/systemd/system/cockpit.socket.d/10-refurb-loopback.conf" && \
   grep -q '50-refurb-remote.conf' "$INC/usr/lib/refurb/refurb-cockpit" && \
   grep -q 'https://' "$INC/usr/lib/refurb/refurb-cockpit" && \
   grep -q 'ip | address' "$INC/usr/lib/refurb/refurb-cockpit"; then
    ok "loopback is the shipped default and the remote drop-in sorts after it"
else
    err "the Cockpit drop-in order or URLs are wrong"
fi
if grep -q '^cockpit$' "$DISTRO/config/package-lists/refurb-cockpit.list.chroot" && \
   grep -q 'cockpit.socket' "$DISTRO/config/hooks/normal/0400-cockpit.hook.chroot"; then
    ok "Cockpit is installed and socket activated"
else
    err "Cockpit is not installed or not enabled"
fi

echo "== sudoers rule is limited to the two helpers"
if [ "$(grep -c 'NOPASSWD' "$INC/etc/sudoers.d/refurb-helpers")" = 1 ] && \
   grep -q 'refurb-update' "$INC/etc/sudoers.d/refurb-helpers"; then
    ok "one NOPASSWD rule, the update helper only"
else
    err "unexpected sudoers content"
fi

echo "== the power key is handled by the desktop, not by logind alone"
# The desktop takes a low-level inhibitor; logind keeps its normal action for
# the case where no desktop is running at all.
if [ -x "$INC/usr/lib/refurb/session-inhibit" ] && \
   grep -q 'systemd-inhibit' "$INC/usr/lib/refurb/session-inhibit" && \
   grep -q 'handle-power-key' "$INC/usr/lib/refurb/session-inhibit" && \
   grep -q 'session-inhibit' "$INC/etc/xdg/labwc/autostart"; then
    ok "the session inhibits logind's power-key handling"
else
    err "nothing takes the power key away from logind"
fi
if grep -q '^HandlePowerKey=poweroff' "$INC/etc/systemd/logind.conf.d/99-refurb.conf"; then
    ok "without a desktop the power key still switches off"
else
    err "logind no longer has a power-key action for a machine with no session"
fi
if grep -q 'XF86PowerOff' "$INC/etc/xdg/labwc/rc.xml" && \
   grep -q 'refurb-shell --send power' "$INC/etc/xdg/labwc/rc.xml"; then
    ok "labwc sends the power key to the confirmation dialog"
else
    err "the power key is not bound to the confirmation dialog"
fi

# Every top-row control the Chromebook remap promises. A missing line here means
# a key that silently does nothing on the hardware it was written for.
missing=""
for code in 40 41 42 43 44; do
    grep -q "KEYBOARD_KEY_$code=" "$INC/etc/udev/hwdb.d/70-refurb-chromebook-keys.hwdb" || missing="$missing $code"
done
[ -z "$missing" ] && ok "hwdb maps the whole Chromebook top row" || err "hwdb is missing KEYBOARD_KEY_$missing"

echo "== r16: one store, Flatpak first, and it does not stay running"
if grep -q '^gnome-software$' "$DISTRO/config/package-lists/refurb-store.list.chroot" && \
   grep -q '^gnome-software-plugin-flatpak$' "$DISTRO/config/package-lists/refurb-store.list.chroot" && \
   grep -q '^flatpak$' "$DISTRO/config/package-lists/refurb-store.list.chroot" && \
   ! grep -q '^dde-store$' "$DISTRO/config/package-lists/refurb-store.list.chroot"; then
    ok "GNOME Software with the Flatpak backend, and no second store"
else
    err "the store package list does not describe one Flatpak-first store"
fi
if grep -q 'flathub.flatpakrepo' "$DISTRO/config/hooks/normal/0450-store.hook.chroot" && \
   grep -q 'remote-add --system' "$DISTRO/config/hooks/normal/0450-store.hook.chroot"; then
    ok "Flathub is configured system-wide by the build, not by the user"
else
    err "the build does not configure the Flathub remote"
fi
if grep -q 'remote-add --system --if-not-exists --from flathub' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'flatpak update --appstream' "$ROOT/scripts/mkiso.sh"; then
    ok "the image ships an initialised flatpak repository and the Flathub catalogue"
else
    err "flatpak would reach first boot with no repository or no catalogue"
fi
if grep -q 'disable gnome-software.service' "$DISTRO/config/hooks/normal/0450-store.hook.chroot" && \
   grep -q 'apt-daily.timer' "$DISTRO/config/hooks/normal/0450-store.hook.chroot" && \
   grep -q 'download-updates=false' "$INC/etc/dconf/db/distro.d/50-refurb-store"; then
    ok "no background store service, no daily apt timer, no automatic downloads"
else
    err "the store can still start or download on its own"
fi
if grep -q 'DBusActivatable=false' "$INC/usr/local/share/applications/org.gnome.Software.desktop" && \
   grep -q 'Name=App Store' "$INC/usr/local/share/applications/org.gnome.Software.desktop"; then
    ok "the menu entry launches a normal process and is called App Store"
else
    err "the store's menu entry is not the one this image wants"
fi

if grep -q 'inotify' "$ROOT/shell/refurb-shell/Cargo.toml" && \
   grep -q 'flatpak/exports/share/applications' "$ROOT/shell/refurb-shell/src/apps.rs" && \
   grep -q 'AppsChanged' "$ROOT/shell/refurb-shell/src/session/mod.rs"; then
    ok "the launcher watches desktop entries, including Flatpak's exports"
else
    err "the launcher would still need a reboot to see new software"
fi

if [ -f "$DISTRO/config/boot-theme/theme.txt" ] && \
   [ -f "$DISTRO/config/boot-theme/background.png" ] && \
   grep -q 'GRUB_THEME="/boot/grub/themes/reawakening/theme.txt"' "$INC/etc/default/grub" && \
   grep -q 'boot-theme' "$ROOT/scripts/mkiso.sh"; then
    ok "the boot theme exists and both the ISO and the installed menu use it"
else
    err "the boot theme is not wired into the image"
fi
# The UEFI menu is the same gfxmenu theme as the BIOS side, embedded in the
# EFI image. Two things once kept its text invisible: no platform video driver
# was loaded (the menu silently stayed on the VGA text console) and theme.txt
# asked for "Unifont Regular 16" while unicode.pf2 registers as "GNU Unifont
# Regular 16". The check asserts both fixes and the text fallback.
if grep -q 'set theme=' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'insmod efi_gop' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'if terminal_output gfxterm' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'GNU Unifont Regular 16' "$DISTRO/config/boot-theme/theme.txt" && \
   grep -q 'boot/grub/themes/reawakening' "$ROOT/scripts/mkiso.sh"; then
    ok "the UEFI menu is the graphical theme, with a gfxterm text fallback"
else
    err "the UEFI menu would fall back to text or draw no labels"
fi
if grep -q 'GRUB_FONT="/boot/grub/fonts/unicode.pf2"' "$INC/etc/default/grub"; then
    ok "the installed system loads the font the theme names"
else
    err "the installed GRUB would draw a theme with no text"
fi

echo "== r17: more wallpapers, a right-click route, screens and the clock"
# Every id in the shell's catalogue must have a picture in the repository, or
# the Appearance page offers a thumbnail that cannot be drawn.
missing=""
for file in $(grep -o 'reawakening-[a-z]*\.\(png\|jpg\)' "$ROOT/shell/refurb-shell/src/wallpaper.rs" | sort -u); do
    [ -f "$ROOT/assets/wallpapers/$file" ] || missing="$missing $file"
done
if [ -z "$missing" ] && [ "$(ls "$ROOT/assets/wallpapers" | wc -l)" -ge 6 ]; then
    ok "every catalogue entry has artwork, and at least six pictures ship"
else
    err "the wallpaper catalogue and assets/wallpapers disagree:$missing"
fi
if grep -q 'assets/wallpapers/\*\.png' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'assets/wallpapers/\*\.jpg' "$ROOT/scripts/mkiso.sh"; then
    ok "the ISO installs every picture, not a hand-written pair"
else
    err "the ISO would install only some of the wallpapers"
fi
if [ -x "$INC/usr/lib/refurb/refurb-wallpaper" ] && \
   grep -q 'refurb-shell --wallpaper-set' "$INC/usr/lib/refurb/refurb-wallpaper" && \
   grep -q '^Exec=/usr/lib/refurb/refurb-wallpaper %f$' \
        "$INC/usr/share/file-manager/actions/set-wallpaper.desktop" && \
   grep -q 'image/jpeg' "$INC/usr/share/file-manager/actions/set-wallpaper.desktop" && \
   [ -f "$INC/etc/skel/.local/share/file-manager/actions/set-wallpaper.desktop" ]; then
    ok "Files can set a wallpaper by right click, through the same command Settings uses"
else
    err "the file manager action or its helper is missing"
fi
if grep -q '^libnotify-bin$' "$DISTRO/config/package-lists/refurb-desktop.list.chroot"; then
    ok "the file manager action can report success or failure"
else
    err "notify-send is not installed, so the action would fail silently"
fi
if grep -q 'wallpaper-set' "$ROOT/shell/refurb-shell/src/main.rs" && \
   grep -q 'spawn_wallpaper_watch' "$ROOT/shell/refurb-shell/src/session/mod.rs" && \
   grep -q 'WallpaperChanged' "$ROOT/shell/refurb-shell/src/session/mod.rs"; then
    ok "a wallpaper change reaches a running desktop without a restart"
else
    err "a wallpaper set from Files would not appear until the next login"
fi
if grep -q 'image = ' "$ROOT/shell/refurb-shell/Cargo.toml" && \
   grep -q 'jpeg' "$ROOT/shell/refurb-shell/Cargo.toml" && \
   grep -q 'webp' "$ROOT/shell/refurb-shell/Cargo.toml"; then
    ok "PNG, JPEG and WebP pictures can be read by the shell itself"
else
    err "the shell has no decoder for the pictures people actually have"
fi

if [ -f "$ROOT/shell/refurb-shell/src/displays.rs" ] && \
   grep -q 'wlr-randr' "$DISTRO/config/package-lists/refurb-desktop.list.chroot" && \
   grep -q 'pub fn apply' "$ROOT/shell/refurb-shell/src/displays.rs" && \
   grep -q 'same-as' "$ROOT/shell/refurb-shell/src/displays.rs"; then
    ok "the display panel configures the compositor through wlr-randr"
else
    err "display arrangement has no way to reach the compositor"
fi
if grep -q 'reawakening/displays' "$ROOT/shell/refurb-shell/src/displays.rs" && \
   grep -q 'fn spawn_display_restore' "$ROOT/shell/refurb-shell/src/session/mod.rs" && \
   grep -q 'DisplaysRestored' "$ROOT/shell/refurb-shell/src/session/mod.rs"; then
    ok "a reconnected monitor gets its saved arrangement back, once, on a registry event"
else
    err "display arrangements would not survive a reconnect"
fi
if grep -q 'from_secs(15)' "$ROOT/shell/refurb-shell/src/session/mod.rs" && \
   grep -q 'DisplayKeep' "$ROOT/shell/refurb-shell/src/session/mod.rs" && \
   grep -q 'DisplayRevert' "$ROOT/shell/refurb-shell/src/session/mod.rs" && \
   ! grep -q 'systemd.*refurb-display\|refurb-display.service' "$DISTRO/config/hooks/normal/0500-session.hook.chroot"; then
    ok "a display change that is not confirmed reverts inside 15 seconds, with no daemon"
else
    err "display changes have no countdown or no way back"
fi

if grep -q 'prefs::Clock' "$ROOT/shell/refurb-shell/src/ui/settings.rs" && \
   grep -q 'reawakening/clock' "$ROOT/shell/refurb-shell/src/prefs.rs" && \
   grep -q 'ClockFormat' "$ROOT/shell/refurb-shell/src/session/mod.rs"; then
    ok "the 12/24-hour clock is a saved setting, not a hard-coded format"
else
    err "the clock style cannot be chosen or remembered"
fi
if grep -q 'left = 20%' "$DISTRO/config/boot-theme/theme.txt" && \
   grep -q 'top = 40%' "$DISTRO/config/boot-theme/theme.txt" && \
   grep -q 'GRUB_GFXMODE=auto,1920x1080' "$INC/etc/default/grub" && \
   grep -q '1366x768' "$ROOT/scripts/mkiso.sh"; then
    ok "the boot menu is laid out in percentages with fallback resolutions"
else
    err "the boot menu still assumes one screen size"
fi
if grep -q 'wordmark == "right"' "$ROOT/scripts/make-boot-theme.py"; then
    ok "the BIOS backdrop keeps its wordmark clear of the entry list"
else
    err "the BIOS backdrop wordmark can overlap the menu entries"
fi

echo "== r17.1: graphical UEFI menu, live installer icon, every app on the desktop"
if grep -q 'Install Reawakening OS.desktop' \
       "$DISTRO/config/hooks/normal/0500-session.hook.chroot" && \
   grep -q 'Install Reawakening OS.desktop' \
       "$INC/usr/lib/refurb/calamares-finalize" && \
   [ -f "$INC/usr/share/applications/refurb-install.desktop" ]; then
    ok "the live desktop gets an installer shortcut, and installation removes it"
else
    err "the installer shortcut is missing, or would survive an installation"
fi
if grep -q '<policy>cursor</policy>' "$INC/etc/xdg/labwc/rc.xml"; then
    ok "new windows open on the monitor under the pointer (labwc placement)"
else
    err "a launch on a second monitor would open on the primary one"
fi
if grep -q 'Action::LauncherAdd' "$ROOT/shell/refurb-shell/src/session/mod.rs" && \
   grep -q 'launcher_menu' "$ROOT/shell/refurb-shell/src/ui/launcher.rs" && \
   grep -q 'shortcut_in_dir' "$ROOT/shell/refurb-shell/src/desktop.rs" && \
   grep -q 'DeskMenuShortcuts' "$ROOT/shell/refurb-shell/src/session/mod.rs"; then
    ok "the launcher can add any installed application to the desktop"
else
    err "the desktop shortcut picker does not cover every application"
fi

if ! grep -q 'No gfxmenu theme on UEFI' "$ROOT/scripts/mkiso.sh"; then
    ok "the old UEFI text-menu workaround is gone"
else
    err "the UEFI menu still forces the text fallback"
fi

echo "== r17.2: the medium is found, and the UEFI handover works"
# The efi image must not carry GRUB's BIOS storage drivers: they take the
# medium away from firmware block I/O and the initrd read then fails inside
# the kernel's EFI_LOAD_FILE2 callback (start_image() 0x8000000000000001).
if sed -n '/--modules=/p' "$ROOT/scripts/mkiso.sh" | grep -q 'efi_gop' && \
   ! sed -n '/--modules=/p' "$ROOT/scripts/mkiso.sh" | \
       grep -Eq 'ahci|pata|usbms|uhci|ohci|ehci'; then
    ok "the UEFI image reads the medium through firmware block I/O only"
else
    err "GRUB's BIOS storage drivers are still in the UEFI image"
fi
if grep -q 'set live=' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'hd0 hd1 hd2 hd3' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'if loopback reiso' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'no_medium' "$ROOT/scripts/mkiso.sh"; then
    ok "the kernel is located by search, by device name and inside an ISO file"
else
    err "the boot menu can still inherit a wrong root device"
fi
if ! grep -q 'search --no-floppy' "$ROOT/scripts/mkiso.sh"; then
    ok "medium detection does not skip floppy-class USB devices"
else
    err "--no-floppy can skip a USB stick the firmware calls a floppy"
fi

echo "== r18: security updates, taskbar, snapping, Super key, Desktop Preferences"
# Automatic security updates: security archive only, no reboots, from Debian's
# own daily timer. Feature upgrades must still wait for the user.
origins=$(sed -n '/Origins-Pattern/,/};/p' "$INC/etc/apt/apt.conf.d/51-refurb-security" | grep -c 'origin=' || true)
security=$(sed -n '/Origins-Pattern/,/};/p' "$INC/etc/apt/apt.conf.d/51-refurb-security" | grep 'origin=' | grep -vc 'label=Debian-Security' || true)
if [ "$origins" -gt 0 ] && [ "$security" -eq 0 ] && \
   grep -q 'Automatic-Reboot "false"' "$INC/etc/apt/apt.conf.d/51-refurb-security"; then
    ok "unattended-upgrades is limited to the security archive, with no reboot"
else
    err "the unattended-upgrade policy could install feature upgrades or reboot"
fi
if grep -q 'Unattended-Upgrade "1"' "$INC/etc/apt/apt.conf.d/99-refurb" && \
   grep -q 'systemctl enable apt-daily-upgrade.timer' "$DISTRO/config/hooks/normal/0200-no-background-work.hook.chroot" && \
   ! grep -q '^    apt-daily-upgrade\.timer' "$DISTRO/config/hooks/normal/0200-no-background-work.hook.chroot"; then
    ok "the daily timer is enabled, not masked, and installs security patches"
else
    err "security updates are still masked or unscheduled"
fi
if grep -q '\-\-security-auto-on' "$INC/usr/lib/refurb/refurb-update" && \
   grep -q '99-refurb-security-auto' "$INC/usr/lib/refurb/refurb-update" && \
   grep -q 'SecurityAutoToggle' "$ROOT/shell/refurb-shell/src/session/mod.rs"; then
    ok "Settings → Updates can turn automatic security updates on and off"
else
    err "the security-update switch is not wired to the helper"
fi
if grep -q '^unattended-upgrades$' "$DISTRO/config/package-lists/refurb-base.list.chroot"; then
    ok "unattended-upgrades is installed"
else
    err "unattended-upgrades is not in the package list"
fi
# Taskbar alignment: a saved preference with a centred default.
if grep -q 'pub enum Taskbar' "$ROOT/shell/refurb-shell/src/prefs.rs" && \
   grep -q 'TaskbarAlign' "$ROOT/shell/refurb-shell/src/ui/settings.rs" && \
   grep -q 'taskbar_align' "$ROOT/shell/refurb-shell/src/ui/bar.rs"; then
    ok "the taskbar group can be centred or left-aligned, and the choice is saved"
else
    err "taskbar alignment is not a saved setting the bar obeys"
fi
# Snapping: labwc's own range, widened from the default single pixel.
if grep -q '<snapping>' "$INC/etc/xdg/labwc/rc.xml" && \
   sed -n '/<snapping>/,/<\/snapping>/p' "$INC/etc/xdg/labwc/rc.xml" | \
       grep -q '<range>2[0-9]</range>'; then
    ok "edge snapping has a forgiving range and a quick preview"
else
    err "window snapping is still a one-pixel target"
fi
# Super key: XKB option declared in the rules, chosen by the session.
if grep -q 'ralt_super' "$INC/usr/share/X11/xkb/symbols/refurb" && \
   grep -q 'refurb:ralt_super' "$DISTRO/config/hooks/normal/0900-keyboard.hook.chroot" && \
   grep -q 'XKB_DEFAULT_OPTIONS' "$INC/usr/bin/refurb-session" && \
   grep -q 'pub enum SuperKey' "$ROOT/shell/refurb-shell/src/prefs.rs"; then
    ok "Right Alt can be Super, applied as an XKB option at sign-in"
else
    err "the Super-key choice does not reach the keyboard map"
fi
# Desktop Preferences: hidden, and PCManFM itself untouched.
if grep -q 'NoDisplay=true' "$INC/usr/local/share/applications/pcmanfm-desktop-pref.desktop" && \
   grep -q '^pcmanfm$' "$DISTRO/config/package-lists/refurb-desktop.list.chroot"; then
    ok "the inactive Desktop Preferences entry is hidden and PCManFM still ships"
else
    err "Desktop Preferences is either still listed or PCManFM was removed"
fi

echo "== r18.1: taskbar icons, notifications, Bluetooth, audio, clock, archives, editor"
# Running windows are compact icons in one centred group, each with a running
# pip; a titled chip per window is what pulled the group sideways.
if grep -q 'fn running_pip' "$ROOT/shell/refurb-shell/src/ui/bar.rs" && \
   grep -q 'fn group_glyph' "$ROOT/shell/refurb-shell/src/ui/bar.rs" && \
   grep -q 'Action::ActivateToplevel(target)' "$ROOT/shell/refurb-shell/src/ui/bar.rs" && \
   ! grep -q 'chip_w' "$ROOT/shell/refurb-shell/src/ui/bar.rs"; then
    ok "running windows are compact icons in the centred group, with a pip"
else
    err "the taskbar still draws a titled chip per window"
fi
# mako must cap the timeout, not merely supply a default: a client asking for
# "never expire" is what left the Bluetooth notification on screen.
# mako 1.10 reads only $HOME/.config/mako/config and rejects the entire file on
# one out-of-range value (max-icon-size has a minimum of 1), so both the copy
# into each home and the valid value are required.
if grep -q '^ignore-timeout=1$' "$INC/etc/xdg/mako/config" && \
   grep -q '^default-timeout=5000$' "$INC/etc/xdg/mako/config" && \
   grep -q '^max-icon-size=1$' "$INC/etc/xdg/mako/config" && \
   ! grep -q '^max-icon-size=0$' "$INC/etc/xdg/mako/config" && \
   grep -q 'install -D -m 0644 /etc/xdg/mako/config "$home/.config/mako/config"' \
       "$DISTRO/config/hooks/normal/0500-session.hook.chroot"; then
    ok "every notification, including Bluetooth, expires after five seconds"
else
    err "a client can still pin a notification on screen forever"
fi
# No first-login announcement; only a real installed update earns a message.
if ! grep -q 'security-auto-noticed' "$INC/usr/bin/refurb-session" && \
   grep -q 'reboot_notice_once' "$ROOT/shell/refurb-shell/src/system.rs" && \
   grep -q 'Security updates installed' "$ROOT/shell/refurb-shell/src/system.rs"; then
    ok "the security-update announcement is gone; a restart recommendation is not"
else
    err "the first-login announcement is back, or the restart notice is missing"
fi
# BlueZ: accept a re-pair instead of refusing stale keys, and retry reconnects.
bt_hook="$DISTRO/config/hooks/normal/0950-bluetooth.hook.chroot"
if grep -q 'JustWorksRepairing always' "$bt_hook" && \
   grep -q 'AutoEnable true' "$bt_hook" && \
   grep -q 'ReconnectAttempts 7' "$bt_hook" && \
   grep -q 'ReconnectIntervals 1,2,4,8,16,32,64' "$bt_hook" && \
   grep -q 'trust", &mac' "$ROOT/shell/refurb-shell/src/system.rs"; then
    ok "BlueZ accepts re-pairing, trusts paired devices and retries reconnection"
else
    err "the Bluetooth reconnect policy is missing or a pairing is not trusted"
fi
# WirePlumber 0.5 ignores node.suspend-on-idle; the session-manager property is
# what keeps the speaker awake so Brave's first audio frame is not silent.
if grep -q 'session.suspend-timeout-seconds = 0' \
       "$INC/etc/wireplumber/wireplumber.conf.d/51-refurb-audio.conf" && \
   grep -q 'node.suspend-on-idle = false' \
       "$INC/etc/wireplumber/wireplumber.conf.d/51-refurb-audio.conf"; then
    ok "the built-in output does not idle-suspend under WirePlumber 0.5"
else
    err "the audio sink can still suspend and delay the first seconds of playback"
fi
# 12-hour is the default for a new account; a saved choice still wins.
if grep -q 'impl Default for Clock' "$ROOT/shell/refurb-shell/src/prefs.rs" && \
   sed -n '/impl Default for Clock/,/^}/p' "$ROOT/shell/refurb-shell/src/prefs.rs" | \
       grep -q 'Clock::H12'; then
    ok "a new account starts with a 12-hour clock"
else
    err "the clock still defaults to 24-hour time"
fi
# PCManFM 1.4 has no custom context-menu actions; its own Compress/Extract
# entries are routed to the helper through libfm's archiver list, and Xarchiver
# opens archives. The old DES-EMA files must not come back: they are inert.
archiver_hook="$DISTRO/config/hooks/normal/0955-libfm-archiver.hook.chroot"
actions="$INC/usr/share/file-manager/actions"
if [ -x "$INC/usr/lib/refurb/refurb-archive" ] && \
   grep -q 'extract-into)' "$INC/usr/lib/refurb/refurb-archive" && \
   grep -q '^\[refurb-archive\]$' "$archiver_hook" && \
   grep -q '^create=/usr/local/bin/refurb-archive compress %F$' "$archiver_hook" && \
   grep -q '^extract=/usr/local/bin/refurb-archive extract-here %F$' "$archiver_hook" && \
   grep -q '^extract_to=/usr/local/bin/refurb-archive extract-into %d %F$' "$archiver_hook" && \
   grep -q 'file-manager/actions/set-wallpaper.desktop' \
       "$DISTRO/config/hooks/normal/0500-session.hook.chroot" && \
   [ ! -e "$actions/refurb-extract-here.desktop" ] && \
   [ ! -e "$actions/refurb-compress-zip.desktop" ] && \
   grep -q '^xarchiver$' "$DISTRO/config/package-lists/refurb-desktop.list.chroot" && \
   grep -q '^libarchive-tools$' "$DISTRO/config/package-lists/refurb-desktop.list.chroot" && \
   grep -q 'application/zip=xarchiver.desktop' \
       "$DISTRO/config/hooks/normal/0960-desktop-apps.hook.chroot"; then
    ok "Files' Compress/Extract Here/Extract To entries run the archive helper, and Xarchiver opens archives"
else
    err "the file manager's archive entries are not wired to a working helper"
fi
if grep -q '^mousepad$' "$DISTRO/config/package-lists/refurb-desktop.list.chroot" && \
   grep -q 'Name=Text Editor' "$DISTRO/config/hooks/normal/0960-desktop-apps.hook.chroot" && \
   grep -q 'New Text Document.txt' "$DISTRO/config/hooks/normal/0500-session.hook.chroot" && \
   grep -q 'DeskNewText' "$ROOT/shell/refurb-shell/src/session/mod.rs"; then
    ok "Text Editor and New Text Document are wired on the desktop and in the file manager"
else
    err "the text editor or the new-document action is missing"
fi

# The service that must stay masked is the offline updater, not the security
# timer: an outage here would silently stop security patches.
echo "== r18.2: keyboard focus, taskbar geometry, icons, desktop file management"
SESS="$ROOT/shell/refurb-shell/src/session/mod.rs"
# The keyboard died because the desktop held an EXCLUSIVE grab for renaming and
# never gave it back when the user clicked into an application. The desktop
# holds it only while a name is being typed and must release it on leave, on a
# press outside the field and when the rename ends. No timer may change the
# state under the user — a field that stops accepting text after 1.5 s is the
# same bug again — so `OnDemand` and any timed downgrade must be gone.
if grep -q 'enum DeskKeys' "$SESS" && \
   grep -q 'DeskKeys::Held' "$SESS" && \
   grep -q 'KeyboardInteractivity::Exclusive' "$SESS" && \
   ! grep -q 'KeyboardInteractivity::OnDemand' "$SESS" && \
   ! grep -q 'desk_keys_at' "$SESS" && \
   grep -q 'wl_keyboard::Event::Leave' "$SESS" && \
   grep -q 'fn refocus_active_toplevel' "$SESS" && \
   ! grep -q 'desk_keys: bool' "$SESS"; then
    ok "the desktop releases the keyboard when focus moves to a window"
else
    err "the desktop can still hold an exclusive keyboard grab after a rename"
fi

# Typing a name over a desktop icon replaces the old one and keeps the
# extension, as every desktop has done since Windows 95; it must not append to
# the old name or drop the `.txt`.
if grep -q 'fn begin_rename' "$ROOT/shell/refurb-shell/src/desktop.rs" && \
   grep -q 'fn rename_char' "$ROOT/shell/refurb-shell/src/desktop.rs" && \
   grep -q 'typing_a_new_name_replaces_the_old_base_name' "$ROOT/shell/refurb-shell/src/desktop.rs"; then
    ok "desktop rename replaces the old name and keeps the extension"
else
    err "desktop rename still appends to the old name"
fi

# The taskbar group is centred by a pure function that drops icons instead of
# sliding the group left, and the running-window glyphs come from the shared
# application icon table (with StartupWMClass matching).
if grep -q '^pub fn layout(' "$ROOT/shell/refurb-shell/src/ui/bar.rs" && \
   grep -q 'too_many_applications_drop_icons_instead_of_moving_left' "$ROOT/shell/refurb-shell/src/ui/bar.rs" && \
   grep -q 'fn glyph_for_window' "$ROOT/shell/refurb-shell/src/ui/mod.rs" && \
   grep -q 'StartupWMClass' "$ROOT/shell/refurb-shell/src/apps.rs" && \
   grep -q 'Jellyfin Media Player' "$ROOT/shell/refurb-shell/src/ui/mod.rs"; then
    ok "the taskbar centres its group and every shipped application has its own icon"
else
    err "the taskbar layout or the per-application icons are incomplete"
fi

# Desktop file management: the menu offers Open/Rename/Cut/Copy/Move to Trash/
# Delete Permanently/Properties, and Paste on the empty desktop. A permanent
# delete is confirmed first and can only reach files in ~/Desktop.
if grep -q 'Action::DeskCut' "$ROOT/shell/refurb-shell/src/ui/deskicons.rs" && \
   grep -q 'Action::DeskPaste' "$ROOT/shell/refurb-shell/src/ui/deskicons.rs" && \
   grep -q 'Delete Permanently' "$ROOT/shell/refurb-shell/src/ui/deskicons.rs" && \
   grep -q 'Action::DeskProperties' "$ROOT/shell/refurb-shell/src/ui/deskicons.rs" && \
   grep -q 'DeskDeleteConfirm' "$ROOT/shell/refurb-shell/src/ui/deskicons.rs" && \
   grep -q 'fn paste_into' "$ROOT/shell/refurb-shell/src/desktop.rs" && \
   grep -q 'Only items on the desktop can be deleted' "$ROOT/shell/refurb-shell/src/desktop.rs"; then
    ok "desktop files can be opened, renamed, cut, copied, pasted, trashed, deleted and inspected"
else
    err "desktop file management is incomplete"
fi

echo "== r18.3: password prompts, Flatpak installs, Bluetooth volume"
# Every polkit password prompt (Settings -> Remote, the App Store) was refused
# the instant it opened on r18.2 because polkit-agent-helper-1 shipped 0755: it
# could not read /etc/shadow, so pkexec answered "Not authorized" before anyone
# could type. The rootless build drops the bit dpkg's postinst sets, so one
# shared list has to name it - and Flatpak's revokefs mount needs fusermount3
# setuid for the same reason. The build applies the list and then verifies it.
setuid="$ROOT/scripts/setuid-restore.sh"
if [ -x "$setuid" ] && \
   grep -q 'usr/lib/polkit-1/polkit-agent-helper-1' "$setuid" && \
   grep -q 'usr/bin/fusermount3' "$setuid" && \
   grep -q '4755' "$setuid" && \
   [ "$(grep -c 'scripts/setuid-restore.sh' "$ROOT/scripts/mkiso.sh")" -ge 2 ] && \
   grep -q 'polkit-mate-authentication-agent-1' "$INC/etc/xdg/labwc/autostart"; then
    ok "the polkit agent helper and fusermount3 are restored setuid, and verified, by the build"
else
    err "a password prompt or a Flatpak install can still fail on a missing setuid bit"
fi

# Cockpit stays an administrative action that runs the helper through pkexec.
if grep -q 'org.freedesktop.policykit.exec.path' \
       "$INC/usr/share/polkit-1/actions/org.reawakening.cockpit.policy" && \
   grep -q 'auth_admin' \
       "$INC/usr/share/polkit-1/actions/org.reawakening.cockpit.policy" && \
   grep -q 'pkexec' "$ROOT/shell/refurb-shell/src/system.rs"; then
    ok "Cockpit network access still asks for the account password through pkexec"
else
    err "the Cockpit action no longer goes through the polkit agent"
fi

# Bluetooth: AVRCP absolute volume is defined by the earbuds. If PipeWire hands
# the sink volume to the device, 5% can be as loud as 100% and the keys barely
# do anything; applying it in software makes the setting mean what it says.
if grep -q 'bluez5.enable-hw-volume = false' \
       "$INC/etc/wireplumber/wireplumber.conf.d/52-refurb-bluetooth.conf"; then
    ok "Bluetooth output takes the sink volume in software, not as a device step"
else
    err "Bluetooth volume can still be quantised or ignored by the earbuds"
fi

echo "== r18.5: Intel/AMD graphics firmware, and a UEFI entry a chain loader can see"
# The GPU blobs are their own Debian packages and firmware-linux does not
# depend on them. Without firmware-intel-graphics an Alder Lake-N laptop boots
# and then wedges the GPU before it can set a mode (black screen, cursor).
FW="$DISTRO/config/package-lists/refurb-firmware.list.chroot"
if grep -qx 'firmware-intel-graphics' "$FW" && grep -qx 'firmware-amd-graphics' "$FW"; then
    ok "the image ships the Intel i915/xe and AMD amdgpu firmware packages"
else
    err "the graphics firmware packages are missing from the firmware list"
fi
# A chain loader (Ventoy, rEFInd) mounts the ISO as a filesystem, so the EFI
# binary and the GRUB config must be in the ISO9660 tree, not only inside the
# El Torito image. Without them Ventoy prints
#   No bootfile found for UEFI! Maybe the image does not support x64 UEFI
if grep -q 'ISODIR/EFI/BOOT/BOOTX64.EFI' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'ISODIR/boot/grub/grub.cfg' "$ROOT/scripts/mkiso.sh"; then
    ok "the EFI binary and grub.cfg are on the medium for chain loaders"
else
    err "only the El Torito image carries the UEFI boot files"
fi

echo "== r18.6: the kernel is loaded through the medium's own filesystem first"
# A chain loader can present the ISO as a virtual CD whose reads do not survive
# the handover ("invalid magic number" on physical UEFI hardware). The boot menu
# now loop-mounts the ISO file itself first, falls back to the pre-mounted
# device, and has a diagnostics entry for hardware that still fails.
if grep -q 'set isofile=' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'loopback reiso (\$isopart)' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'function try_boot' "$ROOT/scripts/mkiso.sh"; then
    ok "the boot menu tries its own ISO loopback before a chain loader's device"
else
    err "the boot menu still trusts whatever device it is handed"
fi
if grep -q 'Boot diagnostics (support' "$ROOT/scripts/mkiso.sh" && \
   grep -q '__KERNEL_BYTES__' "$ROOT/scripts/mkiso.sh"; then
    ok "a diagnostics entry prints the devices and the kernel size it reads"
else
    err "there is no way to see what GRUB reads on failing hardware"
fi
if grep -q -- '-R -J -joliet-long' "$ROOT/scripts/mkiso.sh"; then
    ok "the ISO carries Rock Ridge and Joliet names, like other Linux images"
else
    err "the ISO has no Rock Ridge or Joliet tree"
fi

echo "== r18.7: the kernel is at the front of the ISO, and the fallback is independent"
# r18.6 put the kernel 1.28 GiB into the ISO and offered two candidates that
# were the same device. GRUB 2.12's exFAT driver mis-reads a file stored in more
# than one extent (measured on a Ventoy-format stick), so the kernel and initrd
# now live in the first ~64 MiB, devices are walked by name before `search` is
# called at all (`search` probes firmware network devices and prints
# "no server is specified"), and the diagnostics read the kernel instead of
# only listing it.
if grep -q -- '--sort-weight 1000 /live/vmlinuz' "$ROOT/scripts/mkiso.sh" && \
   grep -q -- '--sort-weight 900 /live/initrd.img' "$ROOT/scripts/mkiso.sh"; then
    ok "vmlinuz and initrd are written to the first extents of the ISO"
else
    err "the kernel still sits ~1.3 GiB into the ISO file"
fi
if grep -q 'function find_live' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'function find_iso' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'function read_test' "$ROOT/scripts/mkiso.sh"; then
    ok "the menu walks device names first, and can read-test each one"
else
    err "the menu still asks search before it looks at the devices"
fi
if grep -q 'if \[ -z "\$isofile" \]; then' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'if \[ "\$live" != "\$isofile" \]; then' "$ROOT/scripts/mkiso.sh"; then
    ok "a search cannot return our own loopback as the second candidate"
else
    err "the fallback can still be the device that just failed"
fi
if grep -q 'if linux (\$1)/live/vmlinuz' "$ROOT/scripts/mkiso.sh"; then
    ok "try_boot checks that the kernel bytes were read, not just the name"
else
    err "a failed kernel read is not detected"
fi
# The r18.6 bug, in one grep: a device name stored with parentheses and then
# wrapped again by try_boot becomes ((reiso)), which GRUB parses as a network
# path and answers with "no server is specified." -- the first error line on
# the laptop. Names must be stored the way `search` stores them.
if ! grep -q '^ *set isofile=(reiso)' "$ROOT/scripts/mkiso.sh" && \
   ! grep -q '^ *set live=(loop)' "$ROOT/scripts/mkiso.sh" && \
   grep -q '^ *set isofile=reiso' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'set root=(\$isofile)' "$ROOT/scripts/mkiso.sh"; then
    ok "device names are stored without parentheses, so paths wrap them once"
else
    err "a device name carries its own parentheses, so (\$dev) becomes ((dev))"
fi

if grep -q 'if \[ "\$cand" = "1" \]' "$ROOT/scripts/mkiso.sh"; then
    ok "the failure text says \"the only device\" when only one was tried"
else
    err "the menu claims a second device it may never have tried"
fi

if grep -q 'if \[ -z "\$theme" \]; then' "$ROOT/scripts/mkiso.sh"; then
    ok "the theme falls back to the medium when it is not embedded"
else
    err "the theme fallback is missing"
fi

echo "== no offline packagekit update daemon or indexer is enabled"
# Only the units passed to mask() count. Round 18's stale-mask cleanup loop
# mentions unattended-upgrades.service on purpose (it removes the /dev/null
# link an older round wrote), and a plain grep cannot tell that from a mask.
mask_list=$(awk '/^mask \\$/{on=1; next} on && /^[[:space:]]*$/{on=0} on' \
    "$DISTRO/config/hooks/normal/0200-no-background-work.hook.chroot")
if printf '%s\n' "$mask_list" | grep -q 'packagekit-offline-update.service' && \
   ! printf '%s\n' "$mask_list" | grep -q 'unattended-upgrades\.service'; then
    ok "masked in 0200-no-background-work"
else
    err "masking hook does not cover the update daemons"
fi

echo "== r18.8: a hybrid NVIDIA laptop has a boot path that skips nouveau"
# The HP Pavilion 15-cc keeps its 940MX as a 3D controller, and MODULES=most
# puts nouveau in the initramfs, so udev loads it before the live filesystem
# exists. Both menus therefore have to offer a boot without it - a fix that
# only changes the default would leave nobody able to compare the two.
if grep -q 'LABEL live-safe' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'LABEL live-recovery' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'menuentry "Start Reawakening OS (safe graphics)"' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'menuentry "Start Reawakening OS (recovery text console)"' "$ROOT/scripts/mkiso.sh"; then
    ok "BIOS and UEFI menus both offer safe graphics and a text console"
else
    err "the menus still boot nouveau with no way to skip it"
fi
# nouveau.modeset=0 leaves the risky initialisation in place; the module has to
# be blocked where it is loaded, in the kernel and in libkmod/udev.
if grep -q 'module_blacklist=nouveau modprobe.blacklist=nouveau' "$ROOT/scripts/mkiso.sh"; then
    ok "nouveau is blocked for the kernel and for udev, not only for modeset"
else
    err "only nouveau.modeset is handled, so the driver still initialises"
fi
if grep -q 'module_blacklist=nouveau modprobe.blacklist=nouveau nomodeset' "$ROOT/scripts/mkiso.sh"; then
    ok "the recovery entry keeps efifb, so a KMS failure still shows a console"
else
    err "the recovery entry can go black the same way the normal one does"
fi
# The installed system needs the same choice, but r19 changed the trigger: the
# block is carried over when the user booted the safe-graphics entry, not
# because the hardware looks hybrid. A desktop whose only display controller is
# NVIDIA needs nouveau to draw at all, and a hybrid machine that booted normally
# must not be altered behind its owner's back, so hardware detection alone may
# not add the parameters.
if grep -q 'module_blacklist=nouveau' "$INC/usr/lib/refurb/refurb-install" && \
   ! grep -q 'nvidia_display=1' "$INC/usr/lib/refurb/refurb-install"; then
    ok "the installed system blocks nouveau only when safe graphics was chosen"
else
    err "the installer still decides from the hardware instead of the chosen entry"
fi

echo "== r19: the ISO that is tested is the ISO that is built"
# The build findings of the audit, in the form a grep can check. Each of these
# was a way to produce an image that looked complete and was not.
if grep -q 'rm -rf "$ISODIR/isolinux" "$ISODIR/boot" "$ISODIR/EFI" "$ISODIR/boot-theme"' \
        "$ROOT/scripts/mkiso.sh"; then
    ok "the iso stage clears the boot tree before generating it"
else
    err "boot artifacts from an earlier build can survive into a new ISO"
fi

if ! grep -q 'grub-mkstandalone failed: BIOS-only ISO' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'die "grub-mkstandalone failed' "$ROOT/scripts/mkiso.sh"; then
    ok "a failed grub-mkstandalone stops the build"
else
    err "the build carries on after grub-mkstandalone fails"
fi

if grep -q 'verify_iso "$ROOT/$ISO_NAME"' "$ROOT/scripts/mkiso.sh"; then
    ok "the finished ISO is read back and checked before it is reported"
else
    err "the ISO is published without being verified"
fi

# The installer refuses an undersized disk from this file, so it has to be
# written from the size mksquashfs measured, next to the squashfs it describes.
if grep -q 'live/unpacked-size' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'uncompressed filesystem size' "$ROOT/scripts/mkiso.sh"; then
    ok "the ISO carries live/unpacked-size from mksquashfs's own measurement"
else
    err "the installer has no measured unpacked size to check a disk against"
fi

if grep -q 'debootstrap_verify="--keyring=' "$ROOT/scripts/mkiso.sh"; then
    ok "debootstrap verifies the archive when the toolbox has its keyring"
else
    err "the bootstrap cannot verify its archive even when a keyring exists"
fi

echo "== r19.1: a boot that reports where it stopped, in both menus"
# A machine that stops before the desktop has to be diagnosable from its own
# screen: the trace entry prints every stage, turns the splash off, and leaves
# the serial console out so a phantom UART cannot be the thing that stalls it.
if grep -q 'LABEL live-trace' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'menuentry "Start Reawakening OS (trace boot)"' "$ROOT/scripts/mkiso.sh"; then
    ok "BIOS and UEFI menus both offer a trace boot"
else
    err "a boot that stops early still has no way to say which stage it reached"
fi
trace_entry=$(sed -n '/^LABEL live-trace/,/^$/p' "$ROOT/scripts/mkiso.sh")
if printf '%s\n' "$trace_entry" | \
       grep -q 'loglevel=7 plymouth.enable=0 systemd.show_status=1 debug' && \
   printf '%s\n' "$trace_entry" | grep -q 'APPEND' && \
   ! printf '%s\n' "$trace_entry" | grep -q 'console=ttyS0'; then
    ok "the trace entry prints every stage and does not use the serial console"
else
    err "the trace entry does not show the stage it reached"
fi

echo "== r19.3: the working normal boot, with no test entry left in the menu"
# r19.2's single-parameter test entry did its job on Larry: the normal entry
# reached the desktop twice, and the no-serial entry booted as well. The menu of
# an installation candidate should not carry a test entry, so it is gone. The
# normal entry must stay byte for byte the one that booted, or this image is not
# the one the owner tested.
if grep -q 'menuentry "Start Reawakening OS (no serial console)"' "$ROOT/scripts/mkiso.sh" || \
   grep -q 'LABEL live-noserial' "$ROOT/scripts/mkiso.sh" || \
   grep -q 'start_live_noserial' "$ROOT/scripts/mkiso.sh"; then
    err "the r19.2 test entry is still in the menu"
else
    ok "the single-parameter test entry is gone from both menus, as intended for an installable image"
fi
if grep -q 'set live_console=console=tty0 console=ttyS0,115200$' "$ROOT/scripts/mkiso.sh" && \
   grep -q 'start_live "quiet splash"$' "$ROOT/scripts/mkiso.sh" && \
   ! grep -q 'live_console=.*\(loglevel\|nomodeset\|acpi\)' "$ROOT/scripts/mkiso.sh"; then
    ok "the normal entry is the tested one: quiet, splash, screen and serial console, no extra parameter"
else
    err "the normal entry was changed"
fi
normal_and_safe=$(sed -n '/^menuentry "Start Reawakening OS" {/,/^}/p;/^menuentry "Start Reawakening OS (safe graphics)" {/,/^}/p' \
    "$ROOT/scripts/mkiso.sh")
if printf '%s\n' "$normal_and_safe" | grep -q 'nomodeset\|acpi=off\|acpi=ht\|acpi_enforce_resources'; then
    err "an ACPI or modeset workaround was added to the normal or safe-graphics entry"
else
    ok "the normal and safe-graphics entries carry no ACPI or modeset workaround"
fi

echo "== r19.5: Drivers, Gaming, Sign in and the welcome page"
for helper in refurb-drivers reawakening-gaming refurb-autologin; do
    if [ -x "$INC/usr/lib/refurb/$helper" ]; then
        ok "$helper is executable"
    else
        err "$helper is missing or not executable"
    fi
done
if grep -qx 'greetd' "$DISTRO/config/package-lists/refurb-desktop.list.chroot" && \
   grep -qx 'gtkgreet' "$DISTRO/config/package-lists/refurb-desktop.list.chroot" && \
   grep -qx 'cage' "$DISTRO/config/package-lists/refurb-desktop.list.chroot"; then
    ok "the optional sign-in screen packages are in the desktop list"
else
    err "greetd, gtkgreet and cage must be listed for the sign-in screen"
fi
if grep -Eq '^[[:space:]]*(steam|steam-installer|lutris|gamemode|mangohud|gamescope|protonup-qt|mesa-vulkan-drivers)[[:space:]]*$' \
       "$DISTRO"/config/package-lists/*.list.chroot; then
    err "a gaming component leaked into the default package lists"
else
    ok "no gaming component is installed by the default image"
fi
if grep -q '^vt = 1$' "$INC/etc/greetd/config.toml" && \
   grep -q '/usr/bin/gtkgreet' "$INC/etc/greetd/config.toml" && \
   grep -q -- '-c /usr/bin/refurb-session' "$INC/etc/greetd/config.toml" && \
   grep -q 'WLR_RENDERER_ALLOW_SOFTWARE=1' "$INC/etc/greetd/config.toml"; then
    ok "the sign-in screen runs gtkgreet inside cage on tty1 and starts refurb-session"
else
    err "the greetd configuration is not the tested gtkgreet-on-tty1 setup"
fi
if grep -q 'display-manager.service' "$DISTRO/config/hooks/normal/0970-drivers-gaming-signin.hook.chroot" && \
   grep -q 'getty@tty1.service' "$DISTRO/config/hooks/normal/0970-drivers-gaming-signin.hook.chroot"; then
    ok "the hook keeps greetd disabled and tty1 autologin as the default boot path"
else
    err "the hook does not restore the default tty1 autologin"
fi
if grep -q 'live' "$INC/usr/lib/refurb/refurb-autologin" && \
   grep -q 'pkexec' shell/refurb-shell/src/system.rs && \
   grep -q 'refurb-autologin' shell/refurb-shell/src/system.rs; then
    ok "the live USB is excluded from the sign-in change and the Settings change goes through pkexec"
else
    err "the automatic sign-in control is missing its live-USB guard or password check"
fi
if grep -q 'refurb-drivers --install' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'reawakening-gaming --install' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'pkexec /usr/lib/refurb/refurb-drivers' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'pkexec /usr/lib/refurb/reawakening-gaming' shell/refurb-shell/src/session/mod.rs; then
    ok "Drivers and Gaming system components install through pkexec and the fixed helpers"
else
    err "Drivers or Gaming system components do not use the pkexec helpers"
fi
if grep -q 'steam-installer' "$INC/usr/lib/refurb/reawakening-gaming" && \
   grep -q 'lutris' "$INC/usr/lib/refurb/reawakening-gaming" && \
   grep -q 'com.heroicgameslauncher.hgl' "$INC/usr/lib/refurb/reawakening-gaming" && \
   grep -q 'net.davidotek.pupgui2' "$INC/usr/lib/refurb/reawakening-gaming" && \
   grep -q 'mesa-vulkan-drivers' "$INC/usr/lib/refurb/reawakening-gaming" && \
   grep -q 'gamemode' "$INC/usr/lib/refurb/reawakening-gaming" && \
   grep -q 'mangohud' "$INC/usr/lib/refurb/reawakening-gaming"; then
    ok "the gaming helper covers the Debian packages and the Flathub fallback apps"
else
    err "the gaming helper is missing a component"
fi
welcome="$INC/usr/share/refurb/welcome/index.html"
if grep -q 'Super + Space' "$welcome" && grep -q 'Alt + Tab' "$welcome" && \
   grep -q 'Super + L' "$welcome" && grep -q 'Super + D' "$welcome" && \
   grep -q 'Ctrl + Alt + Left' "$welcome" && grep -q 'Super + 1' "$welcome" && \
   grep -q 'App Store' "$welcome" && grep -q 'Automatic security updates' "$welcome"; then
    ok "the welcome page explains the launcher, workspaces, shortcuts, store, updates and help"
else
    err "the welcome page is missing a beginner topic"
fi
# Every shortcut the welcome page names must really be bound in labwc, except
# the ones that are ordinary application keys or the bar's own launcher click.
for key in 'W-space' 'W-comma' 'W-e' 'W-Return' 'W-l' 'A-Tab' 'W-f' 'W-Up' 'F11' 'W-q' 'A-F4' 'A-z' 'W-d' 'Print'; do
    if ! grep -q "keybind key=\"$key\"" "$INC/etc/xdg/labwc/rc.xml"; then
        err "welcome page shortcut is not bound in rc.xml: $key"
    fi
done
if grep -q 'keybind key="W-1"' "$INC/etc/xdg/labwc/rc.xml" && \
   grep -q 'keybind key="W-4"' "$INC/etc/xdg/labwc/rc.xml" && \
   grep -q 'keybind key="C-A-Left"' "$INC/etc/xdg/labwc/rc.xml" && \
   grep -q 'keybind key="C-A-Right"' "$INC/etc/xdg/labwc/rc.xml"; then
    ok "the workspace shortcuts named on the welcome page are bound in rc.xml"
else
    err "a workspace shortcut named on the welcome page is not bound"
fi

echo "== r19.6: Flatpak file dialogs through xdg-desktop-portal"
# The portal user units must be available to D-Bus activation. r8 masked them
# when the live image had no FUSE, which left every Flatpak file picker dead.
portal_hook="$DISTRO/config/hooks/normal/0500-session.hook.chroot"
if ! grep -q 'ln -sf /dev/null "/etc/systemd/user/\$unit"' "$portal_hook" && \
   grep -q 'rm -f "/etc/systemd/user/\$unit"' "$portal_hook" && \
   grep -q 'xdg-desktop-portal.service' "$portal_hook" && \
   grep -q 'xdg-document-portal.service' "$portal_hook" && \
   grep -q 'xdg-permission-store.service' "$portal_hook"; then
    ok "the portal user units are not masked and old masks are removed"
else
    err "the portal user units are masked, so Flatpak file dialogs cannot start"
fi
portal_conf="$INC/usr/share/xdg-desktop-portal/refurb-portals.conf"
if grep -qx 'xdg-desktop-portal-gtk' "$DISTRO/config/package-lists/refurb-store.list.chroot" && \
   grep -qx 'xdg-desktop-portal-wlr' "$DISTRO/config/package-lists/refurb-desktop.list.chroot" && \
   grep -q '^default=gtk$' "$portal_conf" && \
   grep -q '^org.freedesktop.impl.portal.FileChooser=gtk$' "$portal_conf" && \
   grep -q '^org.freedesktop.impl.portal.ScreenCast=wlr$' "$portal_conf" && \
   grep -q '^org.freedesktop.impl.portal.Screenshot=wlr$' "$portal_conf"; then
    ok "the GTK file chooser and wlroots capture backends are selected for the refurb desktop"
else
    err "the refurb portal configuration or a portal backend is missing"
fi

echo "== r19.7: per-app states, compatibility wording and Gaming refresh"
if grep -q 'InstallState' shell/refurb-shell/src/gaming.rs && \
   grep -q 'NotInstalled' shell/refurb-shell/src/gaming.rs && \
   grep -q 'Installing' shell/refurb-shell/src/gaming.rs && \
   grep -q 'Failed' shell/refurb-shell/src/gaming.rs && \
   grep -q 'Unavailable' shell/refurb-shell/src/gaming.rs && \
   grep -q 'Retry' shell/refurb-shell/src/ui/settings.rs; then
    ok "Gaming rows show Not installed, Installing, Installed, Failed with Retry and Unavailable"
else
    err "the Gaming page is missing one of the per-application states"
fi
if grep -q 'COMPAT_NOTE' shell/refurb-shell/src/gaming.rs && \
   grep -q '64-bit' shell/refurb-shell/src/gaming.rs && \
   grep -q 'most modern games are 64-bit' shell/refurb-shell/src/gaming.rs && \
   ! grep -q 'Steam turns them on when' shell/refurb-shell/src/gaming.rs; then
    ok "the compatibility wording explains 64-bit and optional 32-bit compatibility"
else
    err "the 32-bit compatibility wording is still misleading"
fi
if grep -q 'Section::Gaming => self.spawn_gaming(),' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'Action::GamingRefresh => self.spawn_gaming(),' shell/refurb-shell/src/session/mod.rs && \
   [ "$(grep -c 'self.spawn_gaming();' shell/refurb-shell/src/session/mod.rs)" -ge 2 ]; then
    ok "Gaming rescans when Settings reopens and after each install finishes"
else
    err "Gaming does not refresh its real state on reopen or after installing"
fi
if grep -q 'failed.retain' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'reload_apps' shell/refurb-shell/src/session/mod.rs; then
    ok "Gaming clears stale failures and asks the launcher to reload after an install"
else
    err "Gaming does not reconcile failure or launcher state after an install"
fi

echo "== r19.8: Debian-first Gaming, movable Settings, taskbar and power menu"
gaming_helper="$INC/usr/lib/refurb/reawakening-gaming"
if grep -q 'steam-installer' "$gaming_helper" && \
   grep -q 'lutris' "$gaming_helper" && \
   grep -q 'dpkg --add-architecture i386' "$gaming_helper" && \
   grep -q 'need_i386=1' "$gaming_helper" && \
   grep -q 'com.heroicgameslauncher.hgl' "$gaming_helper" && \
   grep -q 'net.davidotek.pupgui2' "$gaming_helper" && \
   grep -q 'flatpak install -y --system --noninteractive flathub' "$gaming_helper" && \
   ! grep -q 'com.valvesoftware.Steam' "$gaming_helper" && \
   ! grep -q 'net.lutris.Lutris' "$gaming_helper"; then
    ok "Gaming installs Steam and Lutris from Debian 13 and keeps Flathub only as the fallback"
else
    err "Gaming is not Debian-first with a Flathub fallback for Heroic and ProtonUp-Qt"
fi
if grep -q 'steam-installer' shell/refurb-shell/src/gaming.rs && \
   grep -q 'package: "lutris"' shell/refurb-shell/src/gaming.rs && \
   grep -q 'needs_i386: true' shell/refurb-shell/src/gaming.rs && \
   grep -q 'Steam from Debian 13' shell/refurb-shell/src/gaming.rs && \
   grep -q 'needs_i386' shell/refurb-shell/src/ui/settings.rs && \
   grep -q 'turns on the 32-bit (i386) package architecture' shell/refurb-shell/src/ui/settings.rs; then
    ok "the Gaming page names Debian packages and explains Steam's i386 libraries accurately"
else
    err "the Gaming page does not match the Debian-first sources or the 32-bit wording"
fi
if grep -q 'reawakening-gaming --app-install' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'pkexec /usr/lib/refurb/reawakening-gaming --install' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'if is_app' shell/refurb-shell/src/session/mod.rs; then
    ok "Debian packages use the fixed pkexec helper, Flathub fallbacks stay password-free, and the footer names launcher entries only for apps"
else
    err "Gaming install routing or the app/system footer wording is wrong"
fi
if grep -q 'serverDecoration="no"' "$INC/etc/xdg/labwc/rc.xml" && \
   grep -q 'Action::WindowDrag' shell/refurb-shell/src/ui/settings.rs && \
   grep -q 'Action::WindowDrag' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'toplevel._move(&seat, serial)' shell/refurb-shell/src/session/mod.rs; then
    ok "the Settings titlebar starts a compositor interactive move from both launch paths"
else
    err "the Settings window titlebar cannot move the window"
fi
if grep -q 'pub const BAR_H: f32 = 40.0;' shell/refurb-shell/src/theme.rs && \
   grep -q 'pub const T_BAR: f32 = 13.0;' shell/refurb-shell/src/theme.rs && \
   grep -q 'Action::PowerMenuToggle' shell/refurb-shell/src/ui/bar.rs && \
   grep -q 'indicator_shapes' shell/refurb-shell/src/ui/bar.rs && \
   grep -q 'pub fn draw_power_menu' shell/refurb-shell/src/ui/quick.rs && \
   grep -q 'Action::Power(PowerAction::Restart)' shell/refurb-shell/src/ui/quick.rs && \
   grep -q 'Action::Power(PowerAction::ShutDown)' shell/refurb-shell/src/ui/quick.rs && \
   grep -q 'step_workspace_animation' shell/refurb-shell/src/session/mod.rs && \
   grep -q 'power_open' shell/refurb-shell/src/session/mod.rs; then
    ok "the taller bar has a far-left power menu and animated oval/circle workspace indicators of fixed group width"
else
    err "the taskbar height, power menu or workspace indicators are incomplete"
fi

echo "== r19.9: a failed compositor start retries once with the software renderer"
COMP="$INC/usr/lib/refurb/session-compositor"
PROFILE="$INC/etc/profile.d/zz-refurb-desktop.sh"
# The normal session must still try labwc first, and the session launcher must
# go through the supervisor instead of exec'ing labwc directly.
if grep -q 'exec /usr/lib/refurb/session-compositor' "$INC/usr/lib/refurb/session-launch" && \
   ! grep -q '^exec labwc' "$INC/usr/lib/refurb/session-launch"; then
    ok "session-launch hands the compositor to session-compositor"
else
    err "session-launch still starts labwc without the retry path"
fi
if [ -s "$COMP" ] && sh -n "$COMP" && \
   grep -q 'run_attempt 1 hardware' "$COMP" && \
   grep -q 'WLR_RENDERER=pixman "$labwc_cmd"' "$COMP" && \
   grep -q 'run_attempt 2 pixman' "$COMP" && \
   ! grep -q 'run_attempt 3' "$COMP" && \
   grep -q "if \[ \"\$elapsed\" -lt \"\$window\" \]; then" "$COMP" && \
   grep -q "if \[ \"\$attempt_status\" -eq 0 \]; then" "$COMP"; then
    ok "hardware GL runs first; startup failure retries once with pixman; clean exits are not retried"
else
    err "the compositor retry rules are missing or allow more than one retry"
fi
if ! grep -qE 'systemctl (reboot|poweroff)|reboot -f|killall|pkill labwc' "$COMP"; then
    ok "the recovery path has no automatic reboot and no compositor watchdog"
else
    err "the recovery path reboots or kills the compositor on its own"
fi
if grep -q 'wlr_pixman_renderer_create' "$COMP" && \
   grep -q 'software renderer (pixman) is not available' "$COMP"; then
    ok "the pixman retry checks the installed wlroots library first"
else
    err "the pixman retry does not check that wlroots supports it"
fi
if grep -q 'refurb-session-failed' "$COMP" && \
   grep -q 'refurb-session' "$COMP" && grep -q 'refurb-diag' "$COMP" && \
   grep -q 'refurb-session-failed' "$PROFILE" && \
   grep -q 'could not start the desktop' "$PROFILE"; then
    ok "both failures write a recovery marker and the console gives retry, diagnostics and reboot steps"
else
    err "the recovery marker or the console recovery message is missing"
fi
marker_line=$(grep -n 'refurb-session-failed' "$PROFILE" | head -1 | cut -d: -f1)
exec_line=$(grep -n 'exec /usr/bin/refurb-session' "$PROFILE" | head -1 | cut -d: -f1)
if [ -n "$marker_line" ] && [ -n "$exec_line" ] && [ "$marker_line" -lt "$exec_line" ] && \
   sed -n "${marker_line},${exec_line}p" "$PROFILE" | grep -q 'return 0'; then
    ok "tty1 autologin stays in a text shell when the recovery marker exists"
else
    err "tty1 autologin would start the failed desktop again in a loop"
fi
if grep -q '/usr/lib/refurb/session-compositor' "$DISTRO/config/hooks/normal/0500-session.hook.chroot" && \
   grep -q 'shell-supervisor /usr/bin/refurb-shell' "$INC/etc/xdg/labwc/autostart" && \
   [ -s "$ROOT/scripts/session-compositor-test.sh" ]; then
    ok "the build makes the supervisor executable, the Rust shell autostart is unchanged, and the simulated test exists"
else
    err "the supervisor is not executable in the image, the shell autostart changed, or the test is missing"
fi
if grep -q 'WLR_RENDERER=${WLR_RENDERER:-unset}' "$INC/usr/lib/refurb/refurb-diag" && \
   grep -q 'refurb-session-failed' "$INC/usr/lib/refurb/refurb-diag"; then
    ok "refurb-diag records the renderer choice and the recovery marker"
else
    err "refurb-diag does not record the software-fallback state"
fi
# The marker must not live only in XDG_RUNTIME_DIR: logind removes that
# directory when the failed login session ends, so the next tty1 automatic
# login would not see it and would repeat the failed start faster than a user
# can read the recovery message. /run/refurb is a tmpfs directory created by
# tmpfiles.d at boot, so it survives later logins and is empty after a reboot.
if grep -q 'd /run/refurb 1777 root root -' "$INC/usr/lib/tmpfiles.d/refurb-session.conf" && \
   grep -q 'recovery_dir=${REFURB_RECOVERY_DIR:-/run/refurb}' "$COMP" && \
   grep -q 'session-failed-$uid' "$COMP" && \
   grep -q '/run/refurb/session-failed-' "$PROFILE" && \
   grep -q 'recovery marker survives removal of the runtime directory' "$ROOT/scripts/session-compositor-test.sh"; then
    ok "the recovery marker lives in /run/refurb across logins and resets at reboot"
else
    err "the recovery marker can disappear with the runtime directory and loop tty1 autologin"
fi
if [ "$fail" -eq 0 ]; then
    echo ""
    echo "check-config: all checks passed"
else
    echo "check-config: $fail check group(s) failed"
    exit 1
fi
