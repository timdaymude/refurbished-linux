#!/bin/sh
# Restore the setuid/setgid modes that Debian's own maintainer scripts set.
#
# This image is assembled without root: dpkg runs with --force-not-root behind a
# chown shim, so a postinst that runs `chmod 4755 /usr/bin/...` records the file
# and can still leave it 0755. Nothing complains at build time, and the finished
# desktop then fails in ways that look unrelated to each other:
#
#   * /usr/bin/sudo refuses to run at all ("must be owned by uid 0 and have the
#     setuid bit set"), which leaves the machine with no administrative path;
#   * /usr/lib/polkit-1/polkit-agent-helper-1 cannot read /etc/shadow, so every
#     password prompt - Settings -> Remote (pkexec), the App Store's Flatpak
#     install - is refused the instant it opens. The dialog appears, says
#     "Your authentication attempt was unsuccessful", and pkexec exits with
#     "Not authorized". That is exactly how round 18.3 was reported;
#   * /usr/bin/fusermount3 cannot mount the FUSE filesystem Flatpak uses, so a
#     Flatpak install warns "Could not unmount revokefs-fuse filesystem" and an
#     application installed from the store cannot run.
#
# The modes below are the ones the Debian packages set themselves: polkitd's
# postinst finishes with `set_perms root root 4755 polkit-agent-helper-1`, and
# fuse3's with `chmod 4755 /usr/bin/fusermount3`. Files that are not installed
# are skipped, so one list serves every image.
#
#   setuid-restore.sh <rootfs>            set the modes
#   setuid-restore.sh <rootfs> --verify   fail if a listed file is wrong
set -u

root=${1:?usage: setuid-restore.sh <rootfs> [--verify]}
mode=${2:-}
status=0

set_mode() {
    want=$1
    shift
    for rel in "$@"; do
        path=$root/$rel
        [ -e "$path" ] || continue
        if [ "$mode" = "--verify" ]; then
            have=$(stat -c %a "$path" 2>/dev/null || echo missing)
            if [ "$have" != "$want" ]; then
                printf 'setuid: /%s is %s, expected %s\n' "$rel" "$have" "$want" >&2
                status=1
            fi
        else
            if ! chmod "$want" "$path" 2>/dev/null; then
                printf 'setuid: could not set %s on /%s\n' "$want" "$rel" >&2
                status=1
            fi
        fi
    done
}

# Administrative and authentication helpers.
set_mode 4755 \
    usr/bin/sudo usr/bin/su usr/bin/passwd usr/bin/chsh usr/bin/chfn \
    usr/bin/newgrp usr/bin/gpasswd usr/bin/mount usr/bin/umount \
    usr/bin/pkexec \
    usr/bin/fusermount3 \
    usr/lib/dbus-1.0/dbus-daemon-launch-helper \
    usr/lib/polkit-1/polkit-agent-helper-1

# Helpers that must run with their group rather than as root.
set_mode 2755 \
    usr/sbin/unix_chkpwd \
    usr/lib/openssh/ssh-keysign

[ "$status" -eq 0 ] || exit 1
