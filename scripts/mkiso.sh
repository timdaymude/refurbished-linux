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
die() { printf 'mkiso: %s\n' "$*" >&2; exit 1; }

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
    #
    # Verification of the bootstrap: debootstrap checks the archive's Release
    # signature when it is given the Debian keyring, and --no-check-gpg is only
    # the fallback for a toolbox assembled without one. Say which is in use, so
    # an unverified bootstrap is visible in the build log instead of implicit.
    debootstrap_verify=--no-check-gpg
    for keyring in "$TOOLBOX/usr/share/keyrings/debian-archive-keyring.gpg" \
                   "$TOOLBOX/usr/share/keyrings/debian-keyring.gpg"; do
        if [ -s "$keyring" ]; then
            debootstrap_verify="--keyring=$keyring"
            echo "bootstrap: verifying $SUITE against $(basename "$keyring")"
            break
        fi
    done
    if [ "$debootstrap_verify" = --no-check-gpg ]; then
        echo "WARNING: no Debian archive keyring in $TOOLBOX/usr/share/keyrings," >&2
        echo "         so the bootstrap archive is fetched without signature" >&2
        echo "         verification. Install debian-archive-keyring in the toolbox" >&2
        echo "         to check it." >&2
    fi
    as_root env DEBOOTSTRAP_DIR="$TOOLBOX/usr/share/debootstrap" \
        EXTRACT_DEB_TAR_OPTIONS="--no-same-owner" TAR_OPTIONS="--no-same-owner" \
        "$DEB" --foreign --variant=minbase --arch=amd64 $debootstrap_verify \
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

    # The staged live files are rebuilt every time, never refreshed in place: a
    # previous round's kernel left beside this round's initrd is a kernel and an
    # initrd that do not belong together, and a stale unpacked-size would make
    # the installer refuse a disk for the wrong reason. live/ is the one
    # directory the iso stage keeps, so it is cleared here.
    rm -rf "$ISODIR/live"
    install -d "$ISODIR/live"

    # Exactly one kernel and one initrd. With two, the old `cp vmlinuz-*` fails
    # after the tree has been assembled, and with a leftover boot file the medium
    # and the installed system can disagree about which one they are.
    set -- "$ROOTFS"/boot/vmlinuz-*
    [ "$#" -eq 1 ] && [ -f "$1" ] ||
        die "expected exactly one kernel in $ROOTFS/boot, found $#; run the configure stage first"
    KERNEL_IMAGE=$1
    set -- "$ROOTFS"/boot/initrd.img-*
    [ "$#" -eq 1 ] && [ -f "$1" ] ||
        die "expected exactly one initrd in $ROOTFS/boot, found $#; run the configure stage first"
    INITRD_IMAGE=$1
    cp "$KERNEL_IMAGE" "$ISODIR/live/vmlinuz" || die "could not stage $KERNEL_IMAGE"
    cp "$INITRD_IMAGE" "$ISODIR/live/initrd.img" || die "could not stage $INITRD_IMAGE"

    rm -f "$WORK/filesystem.squashfs"
    mksquashfs "$ROOTFS" "$WORK/filesystem.squashfs" \
        -comp zstd -Xcompression-level 19 -b 1M -no-progress -wildcards -all-root \
        -e 'tmp/*' -e 'var/cache/apt/*' -e 'var/lib/apt/lists/*' \
        -e 'root/*' -e 'proc/*' -e 'sys/*' -e 'dev/*' -e 'run/*' \
        > "$WORK/squashfs.log" 2>&1 || {
        cat "$WORK/squashfs.log" >&2
        die "mksquashfs failed; no filesystem was written"
    }
    grep -E 'Filesystem size|uncompressed filesystem size' "$WORK/squashfs.log" || true
    cp "$WORK/filesystem.squashfs" "$ISODIR/live/filesystem.squashfs" ||
        die "could not stage the squashfs into $ISODIR/live"

    # live/unpacked-size: how many bytes the installed system needs once the
    # squashfs is unpacked. The installer reads it to refuse an undersized disk
    # before it erases anything, so it has to be the size mksquashfs actually
    # measured, not a ratio applied to the compressed image.
    unpacked_kb=$(awk '/% of uncompressed filesystem size/ {
                          gsub(/[()]/, ""); print $6; exit
                      }' "$WORK/squashfs.log")
    case $unpacked_kb in '' | *[!0-9.]*) unpacked_kb= ;; esac
    if [ -n "$unpacked_kb" ]; then
        unpacked_bytes=$(awk -v kb="$unpacked_kb" 'BEGIN { printf "%.0f", kb * 1024 }')
    else
        # An older mksquashfs does not print the uncompressed size. Sum the
        # files the squashfs keeps instead: a lower bound on the unpacked tree,
        # and the installer adds its own free-space allowance on top.
        unpacked_bytes=$(find "$ROOTFS" -xdev \
            \( -path "$ROOTFS/tmp/*" -o -path "$ROOTFS/var/cache/apt/*" \
               -o -path "$ROOTFS/var/lib/apt/lists/*" -o -path "$ROOTFS/root/*" \
               -o -path "$ROOTFS/proc/*" -o -path "$ROOTFS/sys/*" \
               -o -path "$ROOTFS/dev/*" -o -path "$ROOTFS/run/*" \) -prune -o \
            -type f -printf '%s\n' 2>/dev/null |
            awk '{ s += $1 } END { printf "%.0f", s }')
    fi
    case $unpacked_bytes in '' | *[!0-9]*) die "could not measure the unpacked filesystem size" ;; esac
    [ "$unpacked_bytes" -gt 0 ] || die "the unpacked filesystem size came out as zero"
    printf '%s\n' "$unpacked_bytes" > "$ISODIR/live/unpacked-size"
    echo "unpacked size: $unpacked_bytes bytes"
    du -h "$ISODIR/live/filesystem.squashfs"
}

# ------------------------------------------------------------ verification ---
# Check the ISO file that was just written, not the tree it was made from.
# Every item below has been shipped wrong at least once: a menu without an
# entry, an ISO whose /live/vmlinuz came from an older build, a squashfs with no
# initrd beside it. The checks below are the only ones that see the finished
# artifact, so a build that gets this far and fails is a build that would have
# been published broken.
iso_file_size() {
    xorriso -indev "$1" -find "$2" -type f -exec lsdl 2>/dev/null |
        awk -v want="'$2'" '$NF == want { print $5; exit }'
}

iso_extract() {
    xorriso -osirrox on -indev "$1" -extract "$2" "$3" >/dev/null 2>&1
}

verify_iso() {
    iso=$1
    say "verify $iso"
    [ -s "$iso" ] || die "the ISO was not written"
    iso_bytes=$(wc -c < "$iso")
    [ "$iso_bytes" -gt $((700 * 1024 * 1024)) ] ||
        die "the ISO is only $iso_bytes bytes; it cannot hold a live system"

    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT INT TERM HUP

    iso_extract "$iso" /boot/grub/grub.cfg "$tmp/grub.cfg" ||
        die "the ISO has no /boot/grub/grub.cfg"
    iso_extract "$iso" /isolinux/isolinux.cfg "$tmp/isolinux.cfg" ||
        die "the ISO has no /isolinux/isolinux.cfg"
    iso_extract "$iso" /EFI/BOOT/BOOTX64.EFI "$tmp/BOOTX64.EFI" ||
        die "the ISO has no /EFI/BOOT/BOOTX64.EFI"
    iso_extract "$iso" /live/unpacked-size "$tmp/unpacked-size" ||
        die "the ISO has no /live/unpacked-size"

    # Both menus, entry by entry. The EFI binary embeds its own copy of the menu,
    # so it is checked as a binary: a menu that exists only on the medium is not
    # the menu a UEFI machine boots.
    for entry in "Start Reawakening OS" \
                 "Start Reawakening OS (no serial console)" \
                 "Start Reawakening OS (safe graphics)" \
                 "Start Reawakening OS (recovery text console)" \
                 "Start Reawakening OS (trace boot)"; do
        grep -qF "menuentry \"$entry\"" "$tmp/grub.cfg" ||
            die "the GRUB menu has no \"$entry\" entry"
        grep -aqF "$entry" "$tmp/BOOTX64.EFI" ||
            die "the UEFI boot image does not carry the \"$entry\" entry"
    done
    for label in live live-noserial live-safe live-recovery live-trace; do
        grep -q "^LABEL $label\$" "$tmp/isolinux.cfg" ||
            die "the BIOS menu has no $label entry"
    done

    # Kernel, initrd and squashfs as sizes inside the ISO, compared with the
    # files this build staged. A difference means the ISO carries a file from
    # another build, which is what a stale staging tree produces.
    for pair in "vmlinuz:$ISODIR/live/vmlinuz" \
                "initrd.img:$ISODIR/live/initrd.img" \
                "filesystem.squashfs:$ISODIR/live/filesystem.squashfs"; do
        name=${pair%%:*}
        staged=${pair#*:}
        [ -s "$staged" ] || die "$staged is missing or empty"
        in_iso=$(iso_file_size "$iso" "/live/$name")
        want=$(wc -c < "$staged")
        [ -n "$in_iso" ] || die "the ISO has no /live/$name"
        [ "$in_iso" = "$want" ] ||
            die "/live/$name is $in_iso bytes in the ISO but $want bytes in this build"
    done

    # The kernel and initrd in the ISO must be the pair in the build tree: a
    # kernel from one build with an initrd from another boots to a prompt, and a
    # tree with two of either means the ISO carries only one of them.
    set -- "$ROOTFS"/boot/vmlinuz-*
    [ "$#" -eq 1 ] || die "the build tree has $# kernels; the ISO can only carry one"
    [ "$(wc -c < "$1")" = "$(wc -c < "$ISODIR/live/vmlinuz")" ] ||
        die "/live/vmlinuz is not the kernel in $ROOTFS/boot"
    set -- "$ROOTFS"/boot/initrd.img-*
    [ "$#" -eq 1 ] || die "the build tree has $# initrds; the ISO can only carry one"
    [ "$(wc -c < "$1")" = "$(wc -c < "$ISODIR/live/initrd.img")" ] ||
        die "/live/initrd.img is not the initrd in $ROOTFS/boot"

    unpacked=$(cat "$tmp/unpacked-size")
    case $unpacked in '' | *[!0-9]*) die "/live/unpacked-size is not a number" ;; esac
    [ "$unpacked" -gt $((1024 * 1024 * 1024)) ] ||
        die "/live/unpacked-size ($unpacked) is too small to be this image"

    # The two El Torito boot images and the isohybrid MBR/GPT are what make this
    # one file boot from a CD, a dd-written stick and a Ventoy stick.
    xorriso -indev "$iso" -report_el_torito plain 2>/dev/null |
        grep -q 'El Torito img path :   1  /isolinux/isolinux.bin' ||
        die "the ISO has no BIOS El Torito boot image"
    xorriso -indev "$iso" -report_el_torito plain 2>/dev/null |
        grep -q 'El Torito img path :   2  /boot/grub/efi.img' ||
        die "the ISO has no UEFI El Torito boot image"
    xorriso -indev "$iso" -report_system_area plain 2>/dev/null |
        grep -q 'isohybrid' ||
        die "the ISO has no isohybrid MBR"

    trap - EXIT INT TERM HUP
    rm -rf "$tmp"
    echo "verified: menus, boot images, kernel/initrd/squashfs and unpacked-size"
}

# -------------------------------------------------------------------- iso ---
stage_iso() {
    # r19: boot artifacts are rebuilt, never reused. A build whose GRUB step
    # failed used to leave the previous round's bootx64.efi and efi.img in
    # $WORK, and the next run copied them into a new ISO while the rest of the
    # image was new. live/ is kept: it is this round's kernel, initrd and
    # squashfs, and it is checked here so an ISO is never assembled around a
    # missing or empty file.
    for f in vmlinuz initrd.img filesystem.squashfs unpacked-size; do
        [ -s "$ISODIR/live/$f" ] ||
            die "$ISODIR/live/$f is missing or empty; run the squashfs stage first"
    done
    rm -rf "$ISODIR/isolinux" "$ISODIR/boot" "$ISODIR/EFI" "$ISODIR/boot-theme"
    rm -f "$WORK/bootx64.efi" "$WORK/efi.img" "$WORK/grub-efi.cfg"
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
    # A menu module is what draws the BIOS menu; without one syslinux boots to a
    # "boot:" prompt and the medium is unusable on a legacy machine.
    MENU_UI=
    [ -f "$SYSLINUX_DIR/vesamenu.c32" ] && MENU_UI=vesamenu.c32
    if [ -z "$MENU_UI" ] && [ -f "$SYSLINUX_DIR/menu.c32" ]; then
        MENU_UI=menu.c32
    fi
    [ -n "$MENU_UI" ] ||
        die "no syslinux menu module in $SYSLINUX_DIR (menu.c32 or vesamenu.c32 is required)"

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

LABEL live-noserial
  MENU LABEL Start Reawakening OS (no serial console)
  KERNEL /live/vmlinuz
  APPEND initrd=/live/initrd.img boot=live components console=tty0 live-config.nottyautologin quiet splash

LABEL live-safe
  MENU LABEL Start Reawakening OS (safe graphics)
  KERNEL /live/vmlinuz
  APPEND initrd=/live/initrd.img boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin quiet splash module_blacklist=nouveau modprobe.blacklist=nouveau

LABEL live-recovery
  MENU LABEL Start Reawakening OS (recovery text console)
  KERNEL /live/vmlinuz
  APPEND initrd=/live/initrd.img boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin module_blacklist=nouveau modprobe.blacklist=nouveau nomodeset

LABEL live-nosplash
  MENU LABEL Start Reawakening OS (verbose boot)
  KERNEL /live/vmlinuz
  APPEND initrd=/live/initrd.img boot=live components console=tty0 console=ttyS0,115200 live-config.nottyautologin

LABEL live-trace
  MENU LABEL Start Reawakening OS (trace boot)
  KERNEL /live/vmlinuz
  APPEND initrd=/live/initrd.img boot=live components live-config.nottyautologin loglevel=7 plymouth.enable=0 systemd.show_status=1 debug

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
# r18.6 preferred the loopback and kept "a device that already holds
# /live/vmlinuz" as the fallback. On the laptop that fallback never ran: the
# kernel search happened *after* the loopback was created, so it found (reiso)
# -- the device that had just failed -- and the menu compared the two names,
# found them equal, and skipped it. One device was tried, and the screen said
# "trying the next device" and then "Neither device". Both statements were
# false. The order below fixes that: devices are found before the loopback
# exists, so the second candidate is a different device or there is none.
#
# The other fault is this menu's own syntax, and it is the one the laptop
# photographed. `search --set=live` stores a device name WITHOUT parentheses
# ("hd1,msdos1"), so an ordinary GRUB path is written ($live)/file. r18.6 also
# built its own names WITH them ("set isofile=(reiso)") and then passed them to
# a function that wrapped them again, ($1)/..., so the path became
# ((reiso))/live/vmlinuz. GRUB reads that as a network path whose server is
# "(reiso)", and net.mod answers:
#     error: no server is specified.
# which is exactly the first line on the laptop's screen. The file test on that
# path then failed, so the loopback candidate was never attempted at all, and
# the "second" candidate -- the same device, from `search`, spelled without
# parentheses -- was the only one that ran. That is why the round printed
# "trying the next device" and then "Neither device" after one real attempt.
#
# Measured with the stock GRUB 2.12 this ISO ships, on an exFAT stick holding
# this image as a file:
#     linux (reiso)/live/vmlinuz            -> the whole kernel image is read
#     initrd (reiso)/live/initrd.img        -> the initrd is read
#     set d=(reiso); [ -f ($d)/live/vmlinuz ]  -> fails
#     set d=(reiso); linux ($d)/live/vmlinuz   -> "no server is specified."
# The file on the stick is byte for byte the published ISO (checked by
# reassembling its cluster runs and hashing them), so the medium was fine and
# the menu was asking for it in a form GRUB cannot parse. Every device name
# below is therefore stored the way `search` stores it, without parentheses,
# and written as ($name)/... exactly once.
#
# The last fault is not ours, and this round can only stay out of its way. On a
# stick whose ISO file occupies the volume's last clusters, even the literal
# read fails:
#     error: invalid cluster 48886.
# from Ventoy's own GRUB and from this ISO's GRUB identically, twice, on a FAT
# chain that was walked by hand and is valid (cluster_count 48886, last valid
# cluster 48887, the last run ends 0xffffffff). Read as a bound check, GRUB
# rejects the last clusters of an exFAT volume; the laptop's quiet version of
# the same fault is `error: invalid magic number.` where the kernel should be.
# r18.6 left the kernel 1.28 GiB into the file, so whether it could be read
# depended on where the file's tail landed. r18.7 writes the kernel and the
# initrd to the front of the volume (--sort-weight, at the bottom of this
# script), so their reads stay in the file's first extent wherever the file
# ends. That is a mitigation, not a repair of GRUB: a file whose first extent
# is smaller than ~64 MiB still cannot be read, and the message below says so
# instead of blaming a device that was never tried.

# Mirror the text console to a serial port when the machine has one: a boot
# that stops at an error can then be captured with a cable instead of a photo
# of the screen. Machines without a serial port simply skip this.
if serial --unit=0 --speed=115200; then
    terminal_output --append serial
fi

set live=
set isofile=
set isopart=
set hasisofile=
set vtoyvdisk=
set cand=

# Load the kernel and initrd from one candidate and hand over. Both commands
# read the whole file into memory -- `linux` reads the entire kernel image,
# not just its header, and `initrd` reads the whole initramfs -- so a command
# that succeeds here is proof that those bytes were readable. That is the test
# the "Boot diagnostics" entry below repeats for every candidate.
#
# $1 is a device name WITHOUT parentheses ("reiso", "hd0,msdos1", "cd0"), the
# form `search` produces, and every path below wraps it exactly once. Wrapping
# a name that already has parentheses makes ((...)), which GRUB treats as a
# network path and answers with "no server is specified." -- the r18.6 bug.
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
    if linux ($1)/live/vmlinuz boot=live components $live_console live-config.nottyautologin $2; then
        if initrd ($1)/live/initrd.img; then
            echo "reawakening: kernel and initrd read from $1; starting"
            boot
        fi
    fi
    echo "The kernel did not load from $1."
}

# A device that already holds /live/vmlinuz, walked by name. No `search` here
# on purpose. `search` probes every device GRUB can see, firmware network
# boot devices included, and probing one of those is what prints
#     error: no server is specified.
# on the laptop: net.mod was asked to open a device with no server behind it.
# That line is noise, but it is the line the report quoted, so the ordinary
# boot no longer calls `search` at all; it is only a fallback below.
function find_live {
    for d in cd0 cd1 cd2 usb0 usb1 \
             hd0,msdos1 hd1,msdos1 hd2,msdos1 \
             hd0,gpt1 hd1,gpt1 hd2,gpt1 \
             hd0,1 hd1,1 hd2,1 \
             hd0,msdos2 hd1,msdos2 hd0,gpt2 hd1,gpt2 \
             hd0 hd1 hd2 hd3; do
        if [ -f ($d)/live/vmlinuz ]; then
            set live=$d
            return
        fi
    done
}

# The ISO file itself, also walked by name first: a stick whose partition table
# the firmware cannot parse is invisible to `search` but readable by these
# names, so `search` is the fallback again, not the first answer.
function find_iso {
    for d in hd0,msdos1 hd1,msdos1 hd2,msdos1 \
             hd0,gpt1 hd1,gpt1 hd2,gpt1 \
             hd0,1 hd1,1 hd2,1 \
             hd0,msdos2 hd1,msdos2 hd0,gpt2 hd1,gpt2 \
             hd0 hd1 hd2 hd3 usb0 usb1 cd0 cd1; do
        if [ -f ($d)/__ISO_NAME__ ]; then
            if loopback reiso ($d)/__ISO_NAME__; then
                if [ -f (reiso)/live/vmlinuz ]; then
                    set hasisofile=1
                    set isopart=$d
                    set isofile=reiso
                    return
                fi
                loopback -d reiso
            fi
        fi
    done
}

# 1. Devices that already hold the live files, before anything of ours exists.
find_live

# 2. Our own loopback of the ISO file, which is the path a Ventoy stick needs.
find_iso
if [ -z "$isofile" ]; then
    if search --set=isopart --file /__ISO_NAME__; then
        if loopback reiso ($isopart)/__ISO_NAME__; then
            if [ -f (reiso)/live/vmlinuz ]; then
                set hasisofile=1
                set isofile=reiso
            else
                loopback -d reiso
            fi
        fi
    fi
fi

# 3. Ventoy's GRUB2 mode chain-loads this menu and then appends its own init
#    (rdinit=/vtoy/vtoy) to the kernel line. That init only works when the
#    kernel was booted from the virtual disk Ventoy prepared, so in that mode
#    the virtual disk has to be used: booting the ISO file instead would leave
#    the initramfs with no /live and stop at a prompt. The disk is testable by
#    name -- unlike comparing device names as strings, a device in a path is
#    ordinary GRUB syntax. On the laptop this was correctly absent in Ventoy's
#    normal mode: it reports the mode as No because this test, not a guess
#    about the boot chain, says so.
set vtoyvdisk=
if [ -f (loop)/live/vmlinuz ]; then
    set vtoyvdisk=1
    if [ -z "$live" ]; then
        set live=loop
    fi
fi

# 4. Still nothing by name: ask GRUB -- but only while we do not hold a loopback
#    of the ISO file. Once (reiso) exists, `search --file /live/vmlinuz` finds
#    it, and "falling back" to it would be trying the failed device twice under
#    two names, which is exactly what r18.6 did. This is also the only branch
#    that can print "no server is specified.", and it is not reached on a
#    medium that the walk above can read.
if [ -z "$live" ]; then
    if [ -z "$isofile" ]; then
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
    fi
fi

# $root is a device reference, so it needs its parentheses; $isofile and $live
# are stored without them (see the note above try_boot).
if [ -n "$isofile" ]; then
    set root=($isofile)
elif [ -n "$live" ]; then
    set root=($live)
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

# Both views of the medium, in an order that makes the second candidate a
# genuinely different device. $cand records how many were tried, so the failure
# message can say "the only device" when that is the truth.
# The console parameters. Both entries below keep the screen console (tty0),
# so a machine that stops still shows its messages; they differ by the serial
# port, which kernel printk writes to as well and which becomes /dev/console
# because it is named last.
function start_live {
    set live_console=console=tty0 console=ttyS0,115200
    live_boot "$1"
}

# The normal entry's parameters minus the serial console, and nothing else.
# r19.2 adds it as a test entry so the owner can compare two boots that differ
# by one parameter, on the same kernel, initrd and squashfs.
function start_live_noserial {
    set live_console=console=tty0
    live_boot "$1"
}

function live_boot {
    set cand=
    if [ -n "$vtoyvdisk" ]; then
        # Ventoy's GRUB2 mode: Ventoy's own init needs Ventoy's own device.
        set cand=1
        try_boot "$live" "$1"
    else
        if [ -n "$isofile" ]; then
            # findiso tells live-boot where the squashfs lives when the kernel
            # was loaded from an ISO *file*: there is no block device holding
            # /live for the initramfs to find on its own, so it loop-mounts
            # this file instead.
            set cand=1
            try_boot "$isofile" "findiso=/__ISO_NAME__ $1"
        fi
        if [ -n "$live" ]; then
            if [ "$live" != "$isofile" ]; then
                set cand=2
                if [ -n "$hasisofile" ]; then
                    # A chain loader's device that only exists inside GRUB
                    # (Ventoy's virtual CD): the kernel boots from it but the
                    # initramfs cannot see it, so live-boot would find no
                    # squashfs and stop at an (initramfs) prompt. The ISO file
                    # is readable on a real partition, so findiso gives the
                    # initramfs the medium's own read path.
                    try_boot "$live" "findiso=/__ISO_NAME__ $1"
                else
                    try_boot "$live" "$1"
                fi
            fi
        fi
    fi
    if [ -z "$cand" ]; then
        no_medium
        return
    fi
    echo
    if [ "$cand" = "1" ]; then
        echo '  GRUB could not read the kernel from the only device this boot'
        echo '  offered, so there was no second device to try.'
    else
        echo '  Neither device could load the kernel.'
    fi
    if [ -n "$isofile" ]; then
        echo '  The ISO file was found and mounted, so the name and the size'
        echo '  are right and the bytes are not. GRUB 2.12 mis-reads an ISO'
        echo '  file on exFAT whose clusters reach the end of the volume; copy'
        echo '  the ISO onto an empty stick, or write this image with dd/raw,'
        echo '  so the file is stored in one piece.'
    fi
    echo '  Start "Boot diagnostics" from this menu and photograph the screen:'
    echo '  it reads the kernel and the initrd from each device and says which'
    echo '  one is readable.'
}

menuentry "Start Reawakening OS" {
    start_live "quiet splash"
}
# The controlled test: the entry above, with `console=ttyS0,115200` removed and
# no other change. On a machine whose firmware lists a serial port that never
# drains, printk waits in that port and the boot stops while it is printing,
# which looks exactly like a frozen console. A boot here and a stop on the entry
# above is that case; a stop on both rules it out.
menuentry "Start Reawakening OS (no serial console)" {
    start_live_noserial "quiet splash"
}
# Hybrid graphics. This image sets MODULES=most, so nouveau is inside the
# initramfs and udev binds it to an NVIDIA GPU before the live filesystem is
# even mounted. On a laptop where that GPU is a 3D controller with no display
# outputs (HP Pavilion 15-cc, GM108M/940MX), the driver still runs its FIFO and
# DMA setup, fails it, and the machine stops there: a black screen, and no
# console on another VT because the failure is below the console. The two
# entries below keep nouveau out of both the kernel's module loader and
# libkmod's alias lookup, which is what udev uses in early userspace.
# `nouveau.modeset=0` is NOT enough: it skips the display mode while the same
# initialisation runs. The recovery entry adds nomodeset, so efifb keeps the
# firmware's display and the console stays visible even if a KMS driver is the
# problem; the desktop cannot start without KMS, so that entry is for reading
# dmesg, not for working.
menuentry "Start Reawakening OS (safe graphics)" {
    start_live "quiet splash module_blacklist=nouveau modprobe.blacklist=nouveau"
}
menuentry "Start Reawakening OS (recovery text console)" {
    start_live "module_blacklist=nouveau modprobe.blacklist=nouveau nomodeset"
}
menuentry "Start Reawakening OS (verbose boot)" {
    start_live ""
}
# A boot that says where it is, for a machine that stops before the desktop and
# does not say why. Three things differ from the normal entry: every kernel and
# systemd message is printed at loglevel=7 instead of the default warn level,
# the graphical splash is off, and live-boot's own `debug` prints each device it
# looks at for the squashfs. Nothing else changes - same kernel, same initrd,
# same squashfs. On the BIOS menu this entry also leaves `console=ttyS0` out;
# on the GRUB menu it does not, because try_boot names the consoles and r19.1
# shipped it that way. The "no serial console" entry above is the one that
# removes the serial port and nothing else, so it is the entry to compare.
menuentry "Start Reawakening OS (trace boot)" {
    start_live "loglevel=7 plymouth.enable=0 systemd.show_status=1 debug"
}
menuentry "Memory report (support / benchmark boot)" {
    start_live "quiet refurb.measure=1"
}

# Read the files from one device, not just list them. `linux` reads the whole
# kernel image and fails with `invalid magic number` when the header it read is
# not a kernel header, which is the difference between "the medium is mounted"
# and "the medium works". Nothing here boots.
function read_test {
    echo "--- $1"
    if [ ! -d ($1)/live ]; then
        echo "    no /live directory on this device"
        return
    fi
    ls -l ($1)/live/
    if [ ! -f ($1)/live/vmlinuz ]; then
        echo "    /live/vmlinuz is not readable here"
        return
    fi
    if linux ($1)/live/vmlinuz boot=live components; then
        echo "    OK: the whole kernel image was read"
        if initrd ($1)/live/initrd.img; then
            echo "    OK: the initrd was read"
        else
            echo "    FAILED: the initrd could not be read"
        fi
    else
        echo "    FAILED: the kernel bytes could not be read"
    fi
}

# Physical-hardware failures are impossible to diagnose from a photo of the
# error alone: this prints what this GRUB instance can actually see, and then
# tries to read the kernel and the initrd from every candidate. A listing with
# the right size and a read that fails together mean the medium is being read
# at the wrong offset, which is the exFAT fault above.
menuentry "Boot diagnostics (support / report to the project)" {
    # $grub_version is not set in this standalone image; the platform is what
    # a report needs (efi versus pc), and it is always available.
    echo "platform   : $grub_platform"
    echo "root       : $root"
    echo "live       : $live"
    echo "isofile    : $isofile"
    echo "ISO file found on a partition: $hasisofile"
    echo "chain loader's virtual disk present: $vtoyvdisk"
    echo
    echo "Devices GRUB can see:"
    ls
    echo
    echo "Reading the files, not just listing them:"
    if [ -n "$isofile" ]; then
        read_test "$isofile"
    fi
    if [ -n "$live" ]; then
        if [ "$live" != "$isofile" ]; then
            read_test "$live"
        fi
    fi
    if [ -z "$live" ]; then
        if [ -z "$isofile" ]; then
            echo "--- nothing: no device offers /live/vmlinuz"
        fi
    fi
    echo
    echo "A file that lists with the right size and then FAILS to read as a"
    echo "kernel is being read at the wrong offset. Measured on an exFAT stick:"
    echo "that is what GRUB 2.12 does when the ISO file occupies the volume's"
    echo "last clusters. Copying the ISO onto an empty stick, or writing this"
    echo "image with dd/raw, keeps the file in one piece and avoids it."
    echo "The ISO's own /live/vmlinuz is __KERNEL_BYTES__ bytes."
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
            "boot/grub/grub.cfg=$WORK/grub-efi.cfg" $theme_files ||
            die "grub-mkstandalone failed: the UEFI boot image could not be built"
    else
        [ "${ALLOW_BIOS_ONLY:-0}" = 1 ] ||
            die "the x86_64-efi GRUB modules are missing from $GRUB_MOD, so this build would produce a BIOS-only ISO (set ALLOW_BIOS_ONLY=1 to allow that)"
        echo "ALLOW_BIOS_ONLY=1: building a BIOS-only ISO" >&2
    fi
    if [ -f "$WORK/bootx64.efi" ]; then
        rm -f "$WORK/efi.img"
        dd if=/dev/zero of="$WORK/efi.img" bs=1M count=10 status=none ||
            die "could not create the EFI El Torito image"
        mkfs.vfat -n REAWAKENING "$WORK/efi.img" >/dev/null ||
            die "mkfs.vfat failed on the EFI image"
        mmd -i "$WORK/efi.img" ::EFI ::EFI/BOOT ||
            die "could not create EFI/BOOT inside the EFI image"
        mcopy -i "$WORK/efi.img" "$WORK/bootx64.efi" ::EFI/BOOT/BOOTX64.EFI ||
            die "could not copy BOOTX64.EFI into the EFI image"
        cp "$WORK/efi.img" "$ISODIR/boot/grub/efi.img" ||
            die "could not stage the EFI image"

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
        echo "ALLOW_BIOS_ONLY=1: the ISO will have no UEFI boot entry" >&2
    fi

    say "xorriso"
    rm -f "$ROOT/$ISO_NAME"
    MBR="$TOOLBOX/usr/lib/ISOLINUX/isohdpfx.bin"
    # Rock Ridge and Joliet, as every other Linux image has them: without them
    # the medium's names exist only in the plain ISO9660 table, and a reader
    # that prefers the Joliet tree (or expects the Rock Ridge names) sees a
    # different layout from the one this build tested. It costs about 1 MB.
    # --sort-weight puts the kernel and the initrd at the front of the volume
    # instead of at its end, where r18.6 left them. GRUB's exFAT driver
    # mis-reads a file stored in more than one extent (measured; see the boot
    # menu's comments), and a Ventoy stick that already had an image on it keeps
    # the ISO *file* in several extents. r18.6 needed 1.3 GiB of contiguous
    # space for the kernel to be readable; the first ~64 MiB is enough now.
    # Higher weight is written earlier -- measured with report_lba, where a
    # weight of 1000 put the file at LBA 33 and the default files after it.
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
        --sort-weight 1000 /live/vmlinuz \
        --sort-weight 900 /live/initrd.img \
        -output "$ROOT/$ISO_NAME" \
        "$ISODIR" ||
        die "xorriso failed: no ISO was written"

    verify_iso "$ROOT/$ISO_NAME"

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
