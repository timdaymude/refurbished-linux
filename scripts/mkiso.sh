#!/bin/sh
# Build the Reawakening OS ISO without root on the build machine.
#
#   ./scripts/mkiso.sh toolbox     # assemble the build toolchain (once)
#   ./scripts/mkiso.sh bootstrap   # debootstrap Debian trixie, extract phase
#   ./scripts/mkiso.sh bootstrap2  # debootstrap second stage (configure)
#   ./scripts/mkiso.sh packages    # install the package lists + Brave (long)
#   ./scripts/mkiso.sh configure   # shell package, shipped files, hooks
#   ./scripts/mkiso.sh squashfs    # filesystem.squashfs
#   ./scripts/mkiso.sh iso         # bootable hybrid ISO
#   ./scripts/mkiso.sh all         # everything, in order
#
# Why "without root": this build host has no root account, but it does allow
# unprivileged user namespaces. Every privileged step therefore runs inside
# `unshare -r`, where the build user is uid 0 in its own namespace. That is also
# how the CI build of this project works, and it means the build never touches
# the host system.
set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
DISTRO="$ROOT/distro"
WORK=${WORK:-$ROOT/.build}
ROOTFS="$WORK/rootfs"
ISODIR="$WORK/iso"
TOOLBOX=${TOOLBOX:-$ROOT/.toolbox}
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$ROOT/shell/refurb-shell/Cargo.toml" | head -1)
# The release round is part of the file name, as it has been since r2. It is
# deliberately separate from the shell version: 0.3.0 has had nine images.
RELEASE=${RELEASE:-r10}
ISO_NAME="reawakening-os-${VERSION}-${RELEASE}-amd64.iso"
MIRROR=${MIRROR:-http://deb.debian.org/debian}
SUITE=${SUITE:-trixie}

PATH="$TOOLBOX/usr/bin:$TOOLBOX/usr/sbin:$TOOLBOX/sbin:$TOOLBOX/usr/sbin:$PATH"
export PATH
LD_LIBRARY_PATH="$TOOLBOX/usr/lib/x86_64-linux-gnu:$TOOLBOX/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export LD_LIBRARY_PATH

say() { printf '\n=== %s\n' "$*"; }

# Run a command as uid 0 inside a user namespace, with /proc available.
as_root() {
    unshare -r --map-root-user --mount --pid --fork --mount-proc -- "$@"
}

# ---------------------------------------------------------------- toolbox ---
stage_toolbox() {
    say "toolchain into $TOOLBOX"
    python3 "$ROOT/scripts/toolbox.py" \
        --ubuntu xorriso squashfs-tools mtools dosfstools isolinux \
                 syslinux-common syslinux-utils grub-common grub-pc-bin \
                 grub-efi-amd64-bin \
        --debian debootstrap
}

# -------------------------------------------------------------- bootstrap ---
stage_bootstrap() {
    say "debootstrap $SUITE into $ROOTFS"
    if [ -x "$ROOTFS/bin/sh" ]; then
        echo "already bootstrapped"
        return 0
    fi
    DEB="$TOOLBOX/usr/sbin/debootstrap"
    [ -x "$DEB" ] || DEB=$(command -v debootstrap)
    # debootstrap hard-codes EXTRACT_DEB_TAR_OPTIONS= (empty) in functions, and
    # tar preserves ownership by default, which cannot work with one mapped uid.
    FUNCS="$TOOLBOX/usr/share/debootstrap/functions"
    if [ -f "$FUNCS" ] && ! grep -q 'EXTRACT_DEB_TAR_OPTIONS="--no-same-owner"' "$FUNCS"; then
        sed -i 's/^EXTRACT_DEB_TAR_OPTIONS=$/EXTRACT_DEB_TAR_OPTIONS="--no-same-owner"/' "$FUNCS"
    fi
    mkdir -p "$WORK"
    # Only one uid is mapped in the user namespace, so nothing may chown to a
    # service group. Ownership is normalised to root when the squashfs is built
    # (-all-root), which is what the live system needs anyway.
    as_root env DEBOOTSTRAP_DIR="$TOOLBOX/usr/share/debootstrap" \
        EXTRACT_DEB_TAR_OPTIONS="--no-same-owner" TAR_OPTIONS="--no-same-owner" \
        "$DEB" --foreign --variant=minbase --arch=amd64 --no-check-gpg \
        --components=main,contrib,non-free,non-free-firmware \
        "$SUITE" "$ROOTFS" "$MIRROR"
}

# chown cannot work here (one mapped uid), so the second stage runs with a shim
# that makes chown a no-op. Ownership is normalised by mksquashfs -all-root.
stage_bootstrap2() {
    say "debootstrap second stage"
    [ -f "$WORK/libchownshim.so" ] || {
        echo "build the shim first: rustc --crate-type cdylib -O -o $WORK/libchownshim.so scripts/chown-shim.rs" >&2
        exit 1
    }
    install -m 644 "$WORK/libchownshim.so" "$ROOTFS/lib/libchownshim.so"
    as_root env LD_PRELOAD=/lib/libchownshim.so TAR_OPTIONS="--no-same-owner" \
        DEBIAN_FRONTEND=noninteractive chroot "$ROOTFS" /debootstrap/debootstrap --second-stage
}

# --------------------------------------------------------------- packages ---
stage_packages() {
    say "installing the Reawakening OS package set"
    install -d "$ROOTFS/etc/apt/apt.conf.d" "$ROOTFS/usr/share/keyrings"
    cp /etc/resolv.conf "$ROOTFS/etc/resolv.conf"

    cat > "$ROOTFS/etc/apt/sources.list" <<EOF
deb $MIRROR $SUITE main contrib non-free non-free-firmware
deb $MIRROR ${SUITE}-updates main contrib non-free non-free-firmware
deb http://security.debian.org/debian-security ${SUITE}-security main contrib non-free non-free-firmware
EOF

    # Third-party archives: every <name>.list.chroot is a source and the
    # matching <name>.key.chroot is the key it is signed with. Brave keeps its
    # upstream keyring file name because its list names that exact path.
    install -d "$ROOTFS/etc/apt/sources.list.d" "$ROOTFS/usr/share/keyrings" \
               "$ROOTFS/etc/apt/trusted.gpg.d"
    for list in "$DISTRO"/config/archives/*.list.chroot; do
        [ -e "$list" ] || continue
        name=$(basename "$list" .list.chroot)
        key="$DISTRO/config/archives/$name.key.chroot"
        dest="/usr/share/keyrings/$name.gpg"
        [ "$name" = brave ] && dest=/usr/share/keyrings/brave-browser-archive-keyring.gpg
        cp "$list" "$ROOTFS/etc/apt/sources.list.d/$name.list"
        if [ -f "$key" ]; then
            install -m 644 "$key" "$ROOTFS$dest"
            # A copy in trusted.gpg.d as well: it costs a couple of kilobytes
            # and covers an apt that does not honour signed-by for this file.
            install -m 644 "$key" "$ROOTFS/etc/apt/trusted.gpg.d/$name.gpg"
        fi
    done

    # Nothing may start services while the image is being built.
    printf '#!/bin/sh\nexit 101\n' > "$ROOTFS/usr/sbin/policy-rc.d"
    chmod 755 "$ROOTFS/usr/sbin/policy-rc.d"

    # dpkg is running as root inside a user namespace where only uid 0 is
    # mapped, so attempts to chown files to daemon users cannot succeed. The
    # chown/chgrp shims let maintainer scripts finish; real ownership is set
    # when the squashfs is created.
    install -d "$ROOTFS/usr/local/sbin"
    for shim in chown chgrp; do
        printf '#!/bin/sh\nexit 0\n' > "$ROOTFS/usr/local/sbin/$shim"
        chmod 755 "$ROOTFS/usr/local/sbin/$shim"
    done
    install -d "$ROOTFS/etc/apt/apt.conf.d"
    printf 'DPkg::Options { "--force-not-root"; };\n' \
        > "$ROOTFS/etc/apt/apt.conf.d/99-build-chroot"

    PKGS=$(sed -e 's/#.*//' -e '/^[[:space:]]*$/d' "$DISTRO"/config/package-lists/*.list.chroot | tr '\n' ' ')
    echo "packages: $(echo "$PKGS" | wc -w)"

    as_root env LD_PRELOAD=/lib/libchownshim.so TAR_OPTIONS="--no-same-owner" chroot "$ROOTFS" /bin/bash -c "
        set -e
        export DEBIAN_FRONTEND=noninteractive LC_ALL=C
        # apt normally drops to the _apt user via setgroups, which a user
        # namespace cannot do; running the fetch as root is fine in a build.
        # ca-certificates must exist before the HTTPS Brave archive can be read.
        apt-get -o APT::Sandbox::User=root update
        apt-get -y --no-install-recommends -o APT::Sandbox::User=root \
                install ca-certificates
        apt-get -o APT::Sandbox::User=root update
        apt-get -y --no-install-recommends \
                -o APT::Sandbox::User=root \
                -o Dpkg::Options::=--force-confold \
                -o Dpkg::Options::=--force-confdef install $PKGS
    " 2>&1 | tee "$WORK/packages.log" | tail -5
}

# -------------------------------------------------------------- configure ---
stage_configure() {
    say "shipping the shell, its configuration and the hooks"
    # Rebuild when the shell source is newer than the package: an existing .deb
    # made `configure` ship the previous round's binary in an image whose
    # session scripts were new, which looks exactly like a UI change that did
    # not work.
    shell_deb="$DISTRO/config/packages.chroot/refurb-shell_${VERSION}_amd64.deb"
    if [ ! -f "$shell_deb" ] || \
       [ -n "$(find "$ROOT/shell/refurb-shell/src" "$ROOT/shell/refurb-shell/Cargo.toml" \
                 -newer "$shell_deb" -print -quit 2>/dev/null)" ]; then
        "$ROOT/scripts/build-shell.sh"
    fi

    # The package stage removed the resolver with the rest of the live-only
    # files, but the store hook refreshes the AppStream catalogue from the
    # archive. Give the chroot a working resolver for as long as it is built,
    # and take it out again at the end, where the live system replaces it.
    cp /etc/resolv.conf "$ROOTFS/etc/resolv.conf" 2>/dev/null || true

    # An earlier build may have shipped read-only files (sudoers.d is 0440);
    # as the unprivileged build user that makes this copy fail and silently
    # skips every hook after it. Make the tree writable for its owner first.
    chmod -R u+rwX "$ROOTFS" 2>/dev/null || true

    # Git does not store directory modes: a checkout made under a restrictive
    # umask has 0700 directories, and `cp -a` copies that onto /etc, /usr and
    # the image root. A session running as a normal user then cannot traverse
    # /usr, and login fails with "no shell: Permission denied". Normalise the
    # directory modes only; file modes are meaningful (sudoers 0440, shadow
    # 0640) and are deliberately left alone.
    find "$DISTRO/config/includes.chroot" -type d -exec chmod 0755 {} +
    cp -a "$DISTRO/config/includes.chroot/." "$ROOTFS/"

    # The wallpapers are kept once, in the repository's assets directory, and
    # installed into the image here: an ISO build never depends on a copy that
    # only exists in a build tree.
    install -d "$ROOTFS/usr/share/backgrounds/reawakening"
    # Every picture in assets/wallpapers is shipped; the catalogue in
    # wallpaper.rs names them, and check-config.sh verifies the two lists match.
    install -m 644 "$ROOT"/assets/wallpapers/*.png \
                   "$ROOT"/assets/wallpapers/*.jpg \
                   "$ROOTFS/usr/share/backgrounds/reawakening/"

    # The boot menu theme. The installed system gets the same files the live
    # ISO uses, at the path /etc/default/grub points to, so one artwork and one
    # theme.txt serve both. Rendered by scripts/make-boot-theme.py.
    install -d "$ROOTFS/boot/grub/themes/reawakening"
    cp -a "$DISTRO/config/boot-theme/." "$ROOTFS/boot/grub/themes/reawakening/"
    # Replace rather than add: a package removed from packages.chroot must not
    # survive in the image because an earlier build left its .deb in /tmp.
    rm -rf "$ROOTFS/tmp/debs"
    install -d "$ROOTFS/tmp/debs"
    cp "$DISTRO"/config/packages.chroot/*.deb "$ROOTFS/tmp/debs/"

    as_root env LD_PRELOAD=/lib/libchownshim.so TAR_OPTIONS="--no-same-owner" chroot "$ROOTFS" /bin/bash -c "
        set -e
        export DEBIAN_FRONTEND=noninteractive LC_ALL=C
        dpkg -i /tmp/debs/*.deb || apt-get -y -f install
        rm -rf /tmp/debs
    "

    # The hooks are the same files the live-build tree uses.
    for hook in "$DISTRO"/config/hooks/normal/*.hook.chroot; do
        echo "hook $(basename "$hook")"
        install -m 755 "$hook" "$ROOTFS/tmp/hook.sh"
        as_root chroot "$ROOTFS" /bin/bash -c 'set -e; export PATH=/usr/sbin:/usr/bin:/sbin:/bin; /tmp/hook.sh'
        rm -f "$ROOTFS/tmp/hook.sh"
    done

    # The build is rootless: dpkg runs with --force-not-root behind a chown
    # shim, so a postinst that sets a setuid bit records it and the file still
    # lands 0755. The list of files and modes lives in one place now; round
    # 18.2 kept it inline here and omitted the polkit agent helper and
    # fusermount3, which silently disabled every password prompt and Flatpak's
    # revokefs mount.
    "$ROOT/scripts/setuid-restore.sh" "$ROOTFS"

    # live-boot needs an initramfs that knows how to find the squashfs.
    as_root env LD_PRELOAD=/lib/libchownshim.so TAR_OPTIONS="--no-same-owner" chroot "$ROOTFS" /bin/bash -c "
        set -e
        export PATH=/usr/sbin:/usr/bin:/sbin:/bin
        mkdir -p /etc/initramfs-tools/conf.d
        echo 'MODULES=most' > /etc/initramfs-tools/conf.d/refurb.conf
        update-initramfs -u -k all
    "

    # flatpak refuses to create its repository without
    # /proc/sys/kernel/random/boot_id, and the hook above runs inside a chroot
    # that has no /proc. Do it here, in a namespace that has both, from the
    # remote file the image already ships: no network, no DNS, no /proc in the
    # chroot.
    as_root bash -c "mount -t proc proc '$ROOTFS/proc' 2>/dev/null || true; chroot '$ROOTFS' flatpak remote-add --system --if-not-exists --from flathub /etc/flatpak/remotes.d/flathub.flatpakrepo" \
        || echo "WARNING: the flatpak repository was not initialised" >&2

    # Flathub's catalogue (appstream) is downloaded once, here, and shipped. The
    # alternative is a first-run download of 52 MB from inside the store, which
    # a 2 GB live session cannot even do (flatpak refuses to leave less than
    # 500 MB free on the overlay), and which leaves the store empty on a machine
    # with no network. Baking it means browsing works immediately and offline;
    # it costs about 30 MB in the compressed image.
    as_root bash -c "mount -t proc proc '$ROOTFS/proc' 2>/dev/null || true; chroot '$ROOTFS' flatpak update --appstream" \
        || echo "WARNING: the Flathub catalogue was not downloaded" >&2

    # Placeholder for a machine-specific installation tool; see docs/install.md.
    rm -f "$ROOTFS/usr/sbin/policy-rc.d" "$ROOTFS/etc/apt/apt.conf.d/99-build-chroot"
    rm -f "$ROOTFS/usr/local/sbin/chown" "$ROOTFS/usr/local/sbin/chgrp"
    rm -f "$ROOTFS/lib/libchownshim.so"
    rm -f "$ROOTFS/etc/resolv.conf"
    echo "reawakening-pc" > "$ROOTFS/etc/hostname"
}

# --------------------------------------------------------------- squashfs ---
stage_squashfs() {
    say "squashfs"

    # Directory modes must not depend on the machine that assembled the tree.
    # An archive restore, a restrictive umask or a copied includes/ directory
    # can leave /etc and /usr at 0700, and then the finished image cannot even
    # log the user in:
    #   -- refurb: no shell: Permission denied
    # The file modes are unaffected, so only the directories are normalised here,
    # and the few that are private on purpose are put back explicitly.
    find "$ROOTFS" -xdev -type d -exec chmod 0755 {} +
    # The session helpers are shell scripts, not data: a copy or an archive
    # restore that loses the executable bit turns them into files that can only
    # fail ("bash: /usr/lib/refurb/refurb-diag: Permission denied").
    find "$ROOTFS/usr/lib/refurb" -maxdepth 1 -type f -exec chmod 0755 {} +
    for d in root home etc/ssl/private; do
        [ -d "$ROOTFS/$d" ] && chmod 0700 "$ROOTFS/$d"
    done
    for d in "$ROOTFS"/home/*; do
        [ -d "$d" ] && chmod 0700 "$d"
    done
    [ -d "$ROOTFS/tmp" ] && chmod 1777 "$ROOTFS/tmp"
    [ -d "$ROOTFS/var/tmp" ] && chmod 1777 "$ROOTFS/var/tmp"
    [ -d "$ROOTFS/var/spool/cron/crontabs" ] && chmod 1730 "$ROOTFS/var/spool/cron/crontabs"
    [ -d "$ROOTFS/etc/polkit-1/rules.d" ] && chmod 0755 "$ROOTFS/etc/polkit-1/rules.d"

    # Restore the setuid bits the packages ask for, then prove it. A filesystem
    # assembled from an extracted squashfs (or extracted without privileges)
    # has them cleared, and then sudo refuses to run at all:
    #   sudo: /usr/bin/sudo must be owned by uid 0 and have the setuid bit set
    # which leaves the machine with no way to perform an administrative task.
    # The verification step is what stops a future edit from dropping one
    # silently: a wrong mode here is a broken password dialog, not a warning.
    "$ROOT/scripts/setuid-restore.sh" "$ROOTFS"
    "$ROOT/scripts/setuid-restore.sh" "$ROOTFS" --verify

    install -d "$ISODIR/live"
    cp "$ROOTFS/boot/vmlinuz-"* "$ISODIR/live/vmlinuz"
    cp "$ROOTFS/boot/initrd.img-"* "$ISODIR/live/initrd.img"
    rm -f "$WORK/filesystem.squashfs"
    mksquashfs "$ROOTFS" "$WORK/filesystem.squashfs" \
        -comp zstd -Xcompression-level 19 -b 1M -no-progress -wildcards -all-root \
        -e 'tmp/*' -e 'var/cache/apt/*' -e 'var/lib/apt/lists/*' \
        -e 'root/*' -e 'proc/*' -e 'sys/*' -e 'dev/*' -e 'run/*'
    cp "$WORK/filesystem.squashfs" "$ISODIR/live/filesystem.squashfs"
    du -h "$ISODIR/live/filesystem.squashfs"
}

# -------------------------------------------------------------------- iso ---
stage_iso() {
    say "boot loaders"
    install -d "$ISODIR/isolinux" "$ISODIR/boot/grub" "$ISODIR/EFI/boot"

    ISOLINUX_DIR="$TOOLBOX/usr/lib/ISOLINUX"
    SYSLINUX_DIR="$TOOLBOX/usr/lib/syslinux/modules/bios"
    cp "$ISOLINUX_DIR/isolinux.bin" "$ISODIR/isolinux/"
    for f in ldlinux.c32 libcom32.c32 libutil.c32 menu.c32 vesamenu.c32; do
        [ -f "$SYSLINUX_DIR/$f" ] && cp "$SYSLINUX_DIR/$f" "$ISODIR/isolinux/"
    done

    # The BIOS menu is drawn by syslinux's graphical menu when its module is
    # present, and by the plain text menu when it is not: the image must boot
    # either way, so the module choice is made here, not assumed.
    MENU_UI=menu.c32
    [ -f "$SYSLINUX_DIR/vesamenu.c32" ] && MENU_UI=vesamenu.c32

    install -d "$ISODIR/boot-theme"
    cp "$DISTRO/config/boot-theme/isolinux.png" "$ISODIR/boot-theme/"

    cat > "$ISODIR/isolinux/isolinux.cfg" <<'EOF'
UI __MENU_UI__
PROMPT 0
TIMEOUT 50
DEFAULT live

MENU RESOLUTION 1024 768
MENU BACKGROUND /boot-theme/isolinux.png
MENU TITLE
MENU MARGIN 12
MENU ROWS 6
MENU COLOR border 30;44 #00000000 #00000000 none
MENU COLOR title 1;36;44 #ff35c2a3 #00000000 none
MENU COLOR sel 7;37;40 #ffeceef2 #3a2320 none
MENU COLOR unsel 37;40 #ffa7aebb #00000000 none
MENU COLOR hotkey 1;37;44 #ffe8835c #00000000 none
MENU COLOR help 37;40 #ff737b8a #00000000 none
MENU COLOR timeout_msg 37;40 #ff737b8a #00000000 none
MENU COLOR timeout 1;37;40 #ffe8835c #00000000 none
MENU COLOR screen 37;40 #00000000 #00000000 none

LABEL live
  MENU LABEL Start Reawakening OS
  KERNEL /live/vmlinuz
  APPEND initrd=/live/initrd.img boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash

LABEL live-nosplash
  MENU LABEL Start Reawakening OS (verbose boot)
  KERNEL /live/vmlinuz
  APPEND initrd=/live/initrd.img boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin

LABEL live-diag
  MENU LABEL Memory report (support / benchmark boot)
  KERNEL /live/vmlinuz
  APPEND initrd=/live/initrd.img boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet refurb.measure=1

EOF

    sed -i "s|^UI __MENU_UI__|UI $MENU_UI|" "$ISODIR/isolinux/isolinux.cfg"

    # Testing hooks, off by default so the release menu is exactly as shipped:
    #   MENU_TIMEOUT=100      longer menu (lets a test send key presses)
    #   BOOT_EXTRA="..."      extra kernel args on the default entry
    sed -i "s|^TIMEOUT 50|TIMEOUT ${MENU_TIMEOUT:-50}|" "$ISODIR/isolinux/isolinux.cfg"
    if [ -n "${BOOT_EXTRA:-}" ]; then
        # A test boot wants the messages, so quiet goes away entirely.
        sed -i "s|quiet splash|${BOOT_EXTRA}|" "$ISODIR/isolinux/isolinux.cfg"
    fi

    # UEFI: a self-contained grub image, so no second filesystem is needed.
    GRUB_MOD="$TOOLBOX/usr/lib/grub/x86_64-efi"
    if [ -d "$GRUB_MOD" ]; then
        # GRUB starts with $root on the device it was itself loaded from. On
        # UEFI that is the 10 MB FAT image carrying this binary (label
        # REFURBEFI), which never contains /live/vmlinuz, so a bare
        # "linux /live/vmlinuz" fails on real hardware with
        #   error: file '/live/vmlinuz' not found.
        #   error: you need to load the kernel first.
        # Find the medium that really holds /live instead: by kernel file
        # first, then by squashfs, then by volume label. This works for a CD,
        # a DVD and an ISO dd-written to a USB stick.
        # Note: GRUB's script language has no ${VAR:-default} expansion, so
        # nothing here may use shell parameter syntax; BOOT_EXTRA, MENU_TIMEOUT
        # and the test title are patched in with sed below, as for syslinux.
        # The graphical theme is drawn by gfxterm, which needs a font: the
        # console font GRUB ships is embedded in the image below, so no file
        # outside the ISO is ever required for the menu to appear.
        install -d "$ISODIR/boot/grub/themes/reawakening"
        cp -a "$DISTRO/config/boot-theme/." "$ISODIR/boot/grub/themes/reawakening/"

        cat > "$WORK/grub-efi.cfg" <<'EOF'
set timeout=5
set default=0

# Video. `insmod all_video` alone is not enough on this standalone image:
# measured under OVMF, the menu stayed on the VGA text console (blue box,
# 800x600) because no platform video driver had been initialised. Name the
# UEFI driver explicitly; efi_uga is the fallback for firmware without GOP.
insmod efi_gop
insmod efi_uga
insmod all_video
insmod gfxterm
insmod gfxmenu
insmod png
set gfxmode=auto,1920x1080,1600x900,1366x768,1024x768,800x600
# $prefix is (memdisk) in this standalone image, where the font is embedded.
# The same file is also shipped as /boot/grub/grub.cfg on the medium for chain
# loaders (Ventoy's GRUB2 mode sources it), and there $prefix belongs to *their*
# GRUB: a missing font must print nothing instead of aborting the menu.
if [ -f ($prefix)/fonts/unicode.pf2 ]; then
    loadfont ($prefix)/fonts/unicode.pf2
fi

# Graphics only if the mode really switches. If it does not, GRUB stays on its
# text console: that is the working plain-text fallback, and it still boots.
if terminal_output gfxterm; then
    # The theme is embedded in this EFI image, so the artwork does not depend
    # on the medium being readable yet ($prefix is (memdisk)/boot/grub).
    if [ -f ($prefix)/themes/reawakening/theme.txt ]; then
        set theme=($prefix)/themes/reawakening/theme.txt
        export theme
    fi
fi

# Finding the live files.
#
# $root is NOT trusted here. On UEFI it starts as (memdisk) -- this program's
# own RAM disk, which holds the menu and the theme but never /live/vmlinuz --
# and on a USB stick it can also be the small FAT image the firmware loaded
# this program from. A menu entry that inherits either one dies with
#   error: file '/live/vmlinuz' not found.
#   error: you need to load the kernel first.
# only after the boot medium has been found.
#
# $live is empty unless a device really holds the kernel, and every candidate
# is checked for the file before it is used, so a partial answer from one
# method cannot poison the next one.
#
# There are two different views of the same ISO to be had, and a chain loader
# can hand us either:
#
#   $isofile  our own loopback mount of the ISO *file* on the medium. Reads go
#             through the partition's filesystem driver (fat/exfat/ntfs) and
#             then iso9660 -- the same path a file on a hard disk takes.
#   $live     a device GRUB finds that already holds /live/vmlinuz: the El
#             Torito CD image, a dd-written stick's ISO9660 volume, or a
#             virtual CD that a chain loader presents.
#
# Both are prepared, the loopback is preferred, and the kernel is loaded from
# the second one if the first fails. That matters on hardware where a virtual
# CD enumerates perfectly but its reads do not survive the handover:
#   error: invalid magic number.
#   error: you need to load the kernel first.
# The file name resolves, the bytes do not. That is what a physical UEFI
# laptop booting through Ventoy reported: its menu reached this one, and then
# the kernel load from Ventoy's virtual CD failed with exactly those two errors.
# Mirror the text console to a serial port when the machine has one: a boot
# that stops at an error can then be captured with a cable instead of a photo
# of the screen. Machines without a serial port simply skip this.
if serial --unit=0 --speed=115200; then
    terminal_output --append serial
fi

set live=
set isofile=
set isopart=

# 1. Our own loopback of the ISO file, before anything else. Ventoy's data
#    partition is exFAT by default, so the exfat module matters here; FAT32 and
#    NTFS cover the writing tools that copy an ISO onto a stick.
#
#    $hasisofile records whether the ISO file is readable on some partition at
#    all. That is what live-boot needs to know too: with findiso it mounts the
#    ISO file itself, and without it, it has to find a block device holding
#    /live. It is a fact about the medium, not a guess about a device name.
set hasisofile=
# 1a. Ask GRUB to find the file by name: this works whatever the device is
#     called, and it does not depend on a hand-written list of device names.
if search --set=isopart --file /__ISO_NAME__; then
    set hasisofile=1
    if loopback reiso ($isopart)/__ISO_NAME__; then
        if [ -f (reiso)/live/vmlinuz ]; then
            set isofile=(reiso)
        else
            loopback -d reiso
        fi
    fi
fi
# 1b. Walk the device names by hand for the media whose partition table the
#     firmware cannot parse, so `search` never reaches them. (hd0,1) is the
#     older name for a first partition, and it is the one chain loaders use.
for d in (hd0,1) (hd0,2) (hd1,1) (hd1,2) (hd2,1) \
         (hd0) (hd1) (hd2) (hd3) (cd0) (cd1) \
         (hd0,gpt1) (hd0,gpt2) (hd0,msdos1) (hd0,msdos2) \
         (hd1,gpt1) (hd1,gpt2) (hd1,msdos1) (hd1,msdos2) \
         (hd2,gpt1) (hd2,msdos1); do
    if [ -z "$hasisofile" ]; then
        if [ -f ($d)/__ISO_NAME__ ]; then
            set hasisofile=1
            if loopback reiso ($d)/__ISO_NAME__; then
                if [ -f (reiso)/live/vmlinuz ]; then
                    set isofile=(reiso)
                else
                    loopback -d reiso
                fi
            fi
        fi
    fi
done

# 2. Let GRUB search every device it can see: by kernel, by squashfs, then by
#    the volume label. --no-floppy is deliberately absent: firmware that
#    classifies a USB stick as a floppy-class device makes that flag skip it.
if search --set=live --file /live/vmlinuz; then
    if [ ! -f ($live)/live/vmlinuz ]; then
        set live=
    fi
fi
if [ -z "$live" ]; then
    if search --set=live --file /live/filesystem.squashfs; then
        if [ ! -f ($live)/live/vmlinuz ]; then
            set live=
        fi
    fi
fi
if [ -z "$live" ]; then
    if search --set=live --label REAWAKENING_OS; then
        if [ ! -f ($live)/live/vmlinuz ]; then
            set live=
        fi
    fi
fi

# 3. Walk the names GRUB gives to firmware block devices by hand. When the
#    partition table on the stick cannot be parsed, the search in step 2 can
#    stop before it reaches the medium even though the medium itself reads
#    fine by name. hd/cd/usb cover firmware naming; the partition suffixes
#    cover a stick whose partition table survived the write.
if [ -z "$live" ]; then
    for d in (hd0) (hd1) (hd2) (hd3) (hd4) (hd5) \
             (cd0) (cd1) (cd2) (usb0) (usb1) (usb2) \
             (hd0,gpt1) (hd0,gpt2) (hd0,msdos1) (hd0,msdos2) \
             (hd1,gpt1) (hd1,gpt2) (hd1,msdos1) (hd1,msdos2) \
             (hd2,gpt1) (hd2,gpt2) (hd2,msdos1) (hd2,msdos2) \
             (hd3,gpt1) (hd3,msdos1); do
        if [ -z "$live" ]; then
            if [ -f ($d)/live/vmlinuz ]; then
                set live=$d
            fi
        fi
    done
fi

# 2b. Ventoy's GRUB2 mode chain-loads this menu and then appends its own init
#     (rdinit=/vtoy/vtoy) to the kernel line. That init only works when the
#     kernel was booted from the virtual disk Ventoy prepared, so in that mode
#     the virtual disk has to be used: booting the ISO file instead would leave
#     the initramfs with no /live and stop at a prompt. The disk is testable by
#     name -- unlike comparing device names as strings, a device in a path is
#     ordinary GRUB syntax.
set vtoyvdisk=
if [ -f (loop)/live/vmlinuz ]; then
    set vtoyvdisk=1
fi

if [ -n "$isofile" ]; then
    set root=$isofile
elif [ -n "$live" ]; then
    set root=$live
fi

echo "reawakening: live=[$live] isofile=[$isofile] hasisofile=[$hasisofile] vtoyvdisk=[$vtoyvdisk] root=[$root]"

# If the theme is not embedded (an old build tree), fall back to the copy on
# the medium. A missing theme is not fatal: GRUB prints one error and shows its
# own text menu, which is why the fallback is safe.
if [ -z "$theme" ]; then
    if [ -f ($root)/boot/grub/themes/reawakening/theme.txt ]; then
        set theme=($root)/boot/grub/themes/reawakening/theme.txt
        export theme
    fi
fi

# Shown in place of a bare GRUB error when no device holds the live files.
function no_medium {
    echo '  Reawakening OS could not read its live files from this stick.'
    echo '  GRUB can see these devices:'
    ls
    echo '  Write the image in dd/raw mode, check the stick was written'
    echo '  completely, and keep the ISO file name unchanged if it was copied'
    echo '  onto the stick as a file.'
}

# Load the kernel and initrd from one candidate and hand over. If any step
# fails the function returns without booting, so the caller can try the other
# candidate; the error GRUB printed names the one that was bad. Loading from a
# device that reads garbage is not fatal any more: the next one gets a turn.
function try_boot {
    if [ -z "$1" ]; then
        return
    fi
    if [ ! -f ($1)/live/vmlinuz ]; then
        return
    fi
    if [ ! -f ($1)/live/initrd.img ]; then
        return
    fi
    echo "reawakening: loading the kernel from $1"
    if linux ($1)/live/vmlinuz boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin $2; then
        if initrd ($1)/live/initrd.img; then
            boot
        fi
    fi
    echo "The kernel did not load from $1; trying the next device."
}

# Both views of the medium, in the order described above.
function start_live {
    if [ -z "$isofile" ]; then
        if [ -z "$live" ]; then
            no_medium
            return
        fi
    fi
    if [ -z "$vtoyvdisk" ]; then
        if [ -n "$isofile" ]; then
            # findiso tells live-boot where the squashfs lives when the kernel
            # was loaded from an ISO *file*: there is no block device holding
            # /live for the initramfs to find on its own, so it loop-mounts
            # this file instead.
            try_boot "$isofile" "findiso=/__ISO_NAME__ $1"
        fi
    fi
    if [ -n "$live" ]; then
        if [ "$live" != "$isofile" ]; then
            # A chain loader can hand us a device that only exists inside GRUB
            # (Ventoy's virtual CD): the kernel boots from it but the initramfs
            # cannot see it, so live-boot would find no squashfs and stop at an
            # (initramfs) prompt. Whenever the ISO file is readable on a real
            # partition, findiso is the reliable answer for that case: the
            # initramfs then loop-mounts the ISO through the medium's own
            # filesystem driver, the same read path a hard disk takes.
            if [ -n "$vtoyvdisk" ]; then
                # Ventoy's own init expects the virtual disk it prepares.
                try_boot "$live" "$1"
            elif [ -n "$hasisofile" ]; then
                try_boot "$live" "findiso=/__ISO_NAME__ $1"
            else
                try_boot "$live" "$1"
            fi
        fi
    fi
    echo
    echo '  Neither device could load the kernel. Start "Boot diagnostics"'
    echo '  from this menu and photograph the screen; it shows what GRUB sees.'
}

menuentry "Start Reawakening OS" {
    start_live "quiet splash"
}
menuentry "Start Reawakening OS (verbose boot)" {
    start_live ""
}
menuentry "Memory report (support / benchmark boot)" {
    start_live "quiet refurb.measure=1"
}
# Physical-hardware failures are impossible to diagnose from a photo of the
# error alone: this prints what this GRUB instance can actually see, including
# the size it reads for the kernel. If that size does not match the ISO's own
# /live/vmlinuz, the medium is being read at the wrong offset.
menuentry "Boot diagnostics (support / report to the project)" {
    echo "GRUB       : $grub_version"
    echo "root       : $root"
    echo "live       : $live"
    echo "isofile    : $isofile"
    echo "isofile on a partition: $hasisofile"
    echo "chain loader's virtual disk present: $vtoyvdisk"
    echo
    echo "Devices GRUB can see:"
    ls
    echo
    for d in (hd0) (hd1) (hd2) (hd3) (cd0) (cd1) (cd2) (hd0,1) (hd1,1); do
        if [ -d ($d)/live ]; then
            echo "--- $d"
            ls -l ($d)/live/
        fi
    done
    echo
    echo "The ISO's own /live/vmlinuz is __KERNEL_BYTES__ bytes; every listing"
    echo "above should show that size. A different size means the medium is read"
    echo "at the wrong offset, and the kernel cannot load from it."
    sleep 300
}
EOF
        # The ISO's own file name (for the loopback mount) and the kernel size
        # (for the diagnostics entry, so its message is true after any rebuild).
        sed -i "s|__ISO_NAME__|$ISO_NAME|g" "$WORK/grub-efi.cfg"
        sed -i "s|__KERNEL_BYTES__|$(wc -c < "$ISODIR/live/vmlinuz")|g" "$WORK/grub-efi.cfg"
        sed -i "s|^set timeout=5|set timeout=${MENU_TIMEOUT:-5}|" "$WORK/grub-efi.cfg"
        if [ -n "${BOOT_EXTRA:-}" ]; then
            sed -i "s|quiet splash|${BOOT_EXTRA}|" "$WORK/grub-efi.cfg"
        fi
        if [ -n "${REFURB_GRUB_EXTRA:-}" ]; then
            sed -i "s|Start Reawakening OS\"|Start Reawakening OS${REFURB_GRUB_EXTRA}\"|" "$WORK/grub-efi.cfg"
        fi
        # iso9660/udf: reading the ISO volume itself; search_fs_file and
        # search_label: the --file and --label forms used above (plain
        # "search" alone only offers --fs-uuid).
        # efidisk, and NOTHING from the BIOS stack (ahci ata pata scsi usb
        # usbms uhci ohci ehci). Those drivers take the medium away from the
        # firmware's own block I/O, and GRUB then reads the kernel through its
        # own PCI/USB driver. That works for the kernel image but fails for the
        # initrd: it is read lazily from inside the EFI stub's
        # EFI_LOAD_FILE2_PROTOCOL callback, after Linux has taken over the CPU,
        # and the read comes back as a device error:
        #   EFI stub: ERROR: Failed to load initrd: 0x8000000000000001
        #   error: start_image() returned 0x8000000000000001.
        # Measured under OVMF: with the BIOS storage modules in the image the
        # live system never started; without them the same ISO boots to
        # userspace. Firmware block I/O (efidisk) stays valid across that
        # handover, which is why every other UEFI bootloader uses it.
        # Embed the theme in the EFI image itself: one file on the medium can be
        # present but unreadable (a damaged ISO, a USB stick written badly), and
        # the boot menu should still be the branded one. The files are the same
        # ones installed to /boot/grub/themes for the installed system's GRUB.
        theme_files=""
        for theme_file in "$DISTRO"/config/boot-theme/*; do
            theme_files="$theme_files boot/grub/themes/reawakening/$(basename "$theme_file")=$theme_file"
        done
        grub-mkstandalone --directory "$GRUB_MOD" -O x86_64-efi \
            --modules="part_gpt part_msdos fat exfat ext2 ntfs iso9660 udf normal linux search search_fs_uuid search_fs_file search_label test configfile echo sleep loopback all_video efi_gop efi_uga video_bochs video_cirrus gfxterm gfxmenu png font gfxterm_background" \
            --locales="" --fonts="unicode" --themes="" \
            --output="$WORK/bootx64.efi" \
            "boot/grub/grub.cfg=$WORK/grub-efi.cfg" $theme_files || echo "grub-mkstandalone failed: BIOS-only ISO" >&2
    fi
    if [ -f "$WORK/bootx64.efi" ]; then
        rm -f "$WORK/efi.img"
        dd if=/dev/zero of="$WORK/efi.img" bs=1M count=10 status=none
        mkfs.vfat -n REAWAKENING "$WORK/efi.img" >/dev/null
        mmd -i "$WORK/efi.img" ::EFI ::EFI/BOOT
        mcopy -i "$WORK/efi.img" "$WORK/bootx64.efi" ::EFI/BOOT/BOOTX64.EFI
        cp "$WORK/efi.img" "$ISODIR/boot/grub/efi.img"

        # ...and the same two files again in the ISO9660 tree, because a chain
        # loader does not boot the El Torito image: Ventoy (and rEFInd, and
        # anything else that loop-mounts the ISO as a file) can only see what
        # is in the filesystem. Ventoy's UEFI mode looks for
        # /EFI/BOOT/BOOTX64.EFI and its GRUB2 mode sources one of a fixed list
        # of grub.cfg paths; with neither present it prints
        #   No bootfile found for UEFI! Maybe the image does not support x64 UEFI
        # and returns to its menu. Both files are the ones built above, so the
        # firmware-visible boot entry and the one a chain loader finds are the
        # same binary and the same menu.
        install -d "$ISODIR/EFI/BOOT"
        cp "$WORK/bootx64.efi" "$ISODIR/EFI/BOOT/BOOTX64.EFI"
        cp "$WORK/bootx64.efi" "$ISODIR/EFI/boot/BOOTX64.EFI"
        cp "$WORK/grub-efi.cfg" "$ISODIR/boot/grub/grub.cfg"
    else
        echo "grub x86_64-efi modules missing: building a BIOS-only ISO" >&2
    fi

    say "xorriso"
    rm -f "$ROOT/$ISO_NAME"
    MBR="$TOOLBOX/usr/lib/ISOLINUX/isohdpfx.bin"
    # Rock Ridge and Joliet, as every other Linux image has them: without them
    # the medium's names exist only in the plain ISO9660 table, and a reader
    # that prefers the Joliet tree (or expects the Rock Ridge names) sees a
    # different layout from the one this build tested. It costs about 1 MB.
    xorriso -as mkisofs \
        -iso-level 3 \
        -R -J -joliet-long \
        -full-iso9660-filenames \
        -volid "REAWAKENING_OS" \
        -publisher "Reawakening OS" \
        -A "Reawakening OS $VERSION" \
        -isohybrid-mbr "$MBR" \
        -eltorito-boot isolinux/isolinux.bin \
        -eltorito-catalog isolinux/boot.cat \
        -no-emul-boot -boot-load-size 4 -boot-info-table \
        -eltorito-alt-boot -e boot/grub/efi.img -no-emul-boot \
        -isohybrid-gpt-basdat \
        -output "$ROOT/$ISO_NAME" \
        "$ISODIR"

    say "result"
    ls -l "$ROOT/$ISO_NAME"
    sha256sum "$ROOT/$ISO_NAME" | tee "$ROOT/$ISO_NAME.sha256"
}

case "${1:-all}" in
    toolbox)   stage_toolbox ;;
    bootstrap) stage_bootstrap ;;
    bootstrap2) stage_bootstrap2 ;;
    packages)  stage_packages ;;
    configure) stage_configure ;;
    squashfs)  stage_squashfs ;;
    iso)       stage_iso ;;
    all)
        stage_toolbox
        stage_bootstrap
        stage_bootstrap2
        stage_packages
        stage_configure
        stage_squashfs
        stage_iso
        ;;
    *) echo "usage: $0 {toolbox|bootstrap|packages|configure|squashfs|iso|all}" >&2; exit 2 ;;
esac
