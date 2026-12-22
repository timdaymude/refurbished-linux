#!/usr/bin/env python3
"""Boot a Reawakening OS ISO in QEMU and check it. Test-only (not in the ISO).

Modes:
  live-uefi, live-bios  normal boot; desktop, normal cmdline, hardware path
  safe-uefi             pick Safe Graphics in the UEFI menu; desktop + no nouveau
  install-uefi          refurb-install over serial, then boot the disk alone

Each mode writes serial logs, screenshots and result.json under --outdir.
A failed check exits non-zero.
"""
import argparse
import json
import os
import re
import select
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
import zlib
from pathlib import Path

ANSI = re.compile(r"\x1b\[[0-9;?]*[a-zA-Z]|\x1b\][^\x07]*\x07|\x1b[()][A-Z0-9]|\r")


class Err(RuntimeError):
    pass


class Sock:
    def __init__(self, path):
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        for _ in range(100):
            try:
                self.s.connect(str(path))
                break
            except OSError:
                time.sleep(0.1)
        else:
            raise Err(f"socket connect failed: {path}")
        self.s.settimeout(1.0)
        self.b = b""

    def pump(self):
        self.s.setblocking(False)
        while select.select([self.s], [], [], 0)[0]:
            try:
                chunk = self.s.recv(65536)
            except OSError:
                break
            if not chunk:
                break
            self.b += chunk
        self.s.setblocking(True)
        self.s.settimeout(1.0)

    def text(self):
        self.pump()
        return ANSI.sub("", self.b.decode("utf-8", "replace"))

    def wait(self, pattern, timeout):
        rx = re.compile(pattern, re.M)
        end = time.time() + timeout
        while time.time() < end:
            if rx.search(self.text()):
                return True
            time.sleep(0.4)
        return False

    def send(self, data):
        self.s.sendall(data.encode() if isinstance(data, str) else data)

    def cmd(self, text, wait=0.4):
        try:
            self.send(text + "\n")
        except OSError:
            return
        time.sleep(wait)
        self.pump()

    def close(self):
        try:
            self.s.close()
        except OSError:
            pass


def find_ovmf():
    pairs = [
        ("/usr/share/OVMF/OVMF_CODE_4M.fd", "/usr/share/OVMF/OVMF_VARS_4M.fd"),
        ("/usr/share/OVMF/OVMF_CODE.fd", "/usr/share/OVMF/OVMF_VARS.fd"),
        ("/usr/share/edk2/ovmf/OVMF_CODE.fd", "/usr/share/edk2/ovmf/OVMF_VARS.fd"),
    ]
    for code, var in pairs:
        if Path(code).is_file() and Path(var).is_file():
            return code, var
    raise Err("no OVMF firmware found (install ovmf)")


def convert(ppm, png):
    data = Path(ppm).read_bytes()
    tok, idx = [], 0
    while len(tok) < 4:
        while data[idx:idx + 1].isspace():
            idx += 1
        if data[idx:idx + 1] == b"#":
            while data[idx:idx + 1] != b"\n":
                idx += 1
            continue
        start = idx
        while not data[idx:idx + 1].isspace():
            idx += 1
        tok.append(data[start:idx])
    if tok[0] != b"P6":
        raise Err("screendump is not P6")
    idx += 1
    w, h = int(tok[1]), int(tok[2])
    px = data[idx:idx + w * h * 3]
    raw = b"".join(b"\x00" + px[y * w * 3:(y + 1) * w * 3] for y in range(h))

    def chunk(tag, payload):
        return (struct.pack(">I", len(payload)) + tag + payload
                + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF))

    png.write_bytes(b"\x89PNG\r\n\x1a\n"
                    + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                    + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))
    step = max(1, w * h // 30000)
    nb = total = 0
    cols = set()
    for n in range(0, w * h, step):
        off = n * 3
        r, g, b = px[off], px[off + 1], px[off + 2]
        total += 1
        nb += r + g + b > 45
        cols.add((r >> 5, g >> 5, b >> 5))
    return {"w": w, "h": h, "nonblack": round(nb / max(1, total), 3), "colors": len(cols)}


class VM:
    def __init__(self, outdir, iso=None, firmware="uefi", disk=None, vars_file=None):
        self.out = Path(outdir)
        self.out.mkdir(parents=True, exist_ok=True)
        self.tmp = Path(tempfile.mkdtemp(prefix="r199q-"))
        self.vars_copy = None
        cmd = ["qemu-system-x86_64", "-machine", "pc", "-m", "2048", "-smp", "2",
               "-display", "none", "-vga", "std", "-nic", "none", "-no-reboot", "-audio", "none"]
        if os.access("/dev/kvm", os.R_OK | os.W_OK):
            cmd += ["-enable-kvm", "-cpu", "host"]
        else:
            cmd += ["-cpu", "qemu64"]
        if firmware == "uefi":
            code, var = find_ovmf()
            self.vars_copy = self.tmp / "vars.fd"
            shutil.copyfile(vars_file or var, self.vars_copy)
            cmd += ["-drive", f"if=pflash,format=raw,readonly=on,file={code}",
                    "-drive", f"if=pflash,format=raw,file={self.vars_copy}"]
        if iso:
            cmd += ["-drive", f"if=none,id=cd,media=cdrom,readonly=on,file={iso}",
                    "-device", "ide-cd,drive=cd,bootindex=0"]
        if disk:
            cmd += ["-drive", f"if=none,id=disk,format=raw,file={disk}",
                    "-device", "virtio-blk-pci,drive=disk,bootindex=1"]
        ser, mon = self.tmp / "ser.sock", self.tmp / "mon.sock"
        cmd += ["-serial", f"unix:{ser},server=on,wait=off",
                "-monitor", f"unix:{mon},server=on,wait=off"]
        (self.out / "qemu-command.txt").write_text(" ".join(cmd) + "\n")
        self.con = open(self.out / "qemu-console.log", "ab")
        self.p = subprocess.Popen(cmd, stdout=self.con, stderr=subprocess.STDOUT)
        self.ser, self.mon = Sock(ser), Sock(mon)
        self.mon.cmd("", 0.3)

    def shot(self, name):
        ppm = self.tmp / "s.ppm"
        try:
            ppm.unlink()
        except FileNotFoundError:
            pass
        self.mon.cmd(f"screendump {ppm}", 0.8)
        end = time.time() + 8
        while time.time() < end and not ppm.exists():
            time.sleep(0.2)
        if not ppm.exists():
            raise Err("QEMU screendump produced no file")
        time.sleep(0.3)
        return convert(ppm, self.out / name)

    def save(self, name):
        (self.out / name).write_text(self.ser.text())

    def stop(self):
        if self.p.poll() is None:
            self.mon.cmd("quit", 0.4)
            try:
                self.p.wait(30)
            except subprocess.TimeoutExpired:
                self.p.terminate()
                try:
                    self.p.wait(10)
                except subprocess.TimeoutExpired:
                    self.p.kill()
                    self.p.wait(10)
        self.con.close()
        self.ser.close()
        self.mon.close()
        shutil.rmtree(self.tmp, ignore_errors=True)


KEYMAP = {" ": "spc", "-": "minus", "@": "shift-2", ".": "dot",
          "/": "slash", "_": "shift-minus", ":": "shift-semicolon"}


def send_text(vm, text):
    for ch in text:
        if ch == "\n":
            key = "ret"
        elif ch.isalpha():
            key = ch.lower() if ch.islower() else "shift-" + ch.lower()
        elif ch.isdigit():
            key = ch
        elif ch in KEYMAP:
            key = KEYMAP[ch]
        else:
            raise Err(f"no key for {ch!r}")
        vm.mon.send(f"sendkey {key} 40\n")
        time.sleep(0.09)
    time.sleep(0.4)
    vm.mon.pump()


def start_serial(vm, tag):
    # The live desktop logs in on tty1. The serial port has no getty, so switch
    # to tty2, log in, and start serial-getty@ttyS0. If tty2 does not take the
    # keys, fall back to Super+Return (the Terminal shortcut) on the desktop.
    cmd = "sudo systemctl start serial-getty@ttyS0\n"
    vm.mon.cmd("sendkey ctrl-alt-f2", 3.0)
    try:
        vm.shot(f"{tag}-tty2.png")
    except Err as exc:
        print(f"{tag}: tty2 screendump failed: {exc}", flush=True)
    send_text(vm, "refurb\n")
    time.sleep(1.5)
    send_text(vm, "\n")
    time.sleep(2.5)
    try:
        vm.shot(f"{tag}-tty2-shell.png")
    except Err:
        pass
    send_text(vm, cmd)
    if vm.ser.wait(r"login:\s*", 30):
        return True
    print(f"{tag}: tty2 did not start the serial getty; trying the desktop terminal", flush=True)
    vm.mon.cmd("sendkey ctrl-alt-f1", 3.0)
    vm.mon.cmd("sendkey meta_l-ret", 4.0)
    try:
        vm.shot(f"{tag}-terminal.png")
    except Err:
        pass
    send_text(vm, cmd)
    ok = vm.ser.wait(r"login:\s*", 30)
    try:
        vm.shot(f"{tag}-terminal-after.png")
    except Err:
        pass
    return ok


def login(vm, tag, timeout=900):
    ser = vm.ser
    if not ser.wait(r"login:\s*", 2):
        end = time.time() + timeout
        n = 0
        got = False
        booted_at = None
        while time.time() < end:
            if vm.p.poll() is not None:
                try:
                    vm.shot(f"{tag}-exit.png")
                except Err:
                    pass
                raise Err(f"QEMU exited with code {vm.p.returncode} before the desktop")
            n += 1
            try:
                st = vm.shot(f"{tag}-wait-{n}.png")
            except Err as exc:
                print(f"{tag}: screendump failed: {exc}", flush=True)
                time.sleep(10)
                continue
            print(f"{tag}: waiting, screen={st}", flush=True)
            if booted_at is None and "reawakening: kernel and initrd read" in ser.text():
                booted_at = time.time()
            # The GRUB menu is also a bright, coloured screen. Only call the
            # screen a desktop after the kernel has started and the image is
            # clearly different from the menu (a full wallpaper and many
            # colours).
            started = time.time() - (end - timeout)
            booted = started >= 25 and (booted_at is None or time.time() - booted_at >= 5)
            if booted and st["nonblack"] >= 0.55 and st["colors"] >= 50:
                print(f"{tag}: desktop is on screen; starting a serial getty", flush=True)
                if start_serial(vm, tag):
                    got = True
                    break
                try:
                    vm.shot(f"{tag}-serial-fail.png")
                except Err:
                    pass
                raise Err("desktop is up but the serial getty did not start")
            if ser.wait(r"login:\s*", 1):
                got = True
                break
            time.sleep(9)
        if not got:
            raise Err("no desktop or serial login prompt")
    time.sleep(0.5)
    ser.send("refurb\n")
    time.sleep(1.5)
    if "assword" in ser.text()[-1500:]:
        ser.send("\n")
    end = time.time() + 60
    while time.time() < end:
        ser.send("echo __READY__\n")
        if ser.wait(r"__READY__", 4):
            break
        time.sleep(1)
    else:
        raise Err("serial login did not reach a shell")
    ser.send("stty -echo 2>/dev/null\n")
    time.sleep(0.5)
    # The serial getty was started from tty2; return the display to the
    # graphical desktop on tty1 so the screenshot shows the desktop.
    vm.mon.cmd("sendkey ctrl-alt-f1", 2.0)


def guest(ser, cmd, timeout=90):
    tok = f"{os.getpid() % 1000}{int(time.time() * 1000) % 1000000}"
    beg, end = f"__RB{tok}__", f"__RE{tok}__"
    ser.send(f"printf '\\n{beg}\\n'; {{ {cmd} ; }} 2>&1; printf '\\n{end}\\n'\n")
    if not ser.wait(end, timeout):
        raise Err(f"serial timeout: {cmd}")
    text = ser.text()
    i, j = text.rfind(beg), text.rfind(end)
    return text[i + len(beg):j].strip() if i >= 0 and j > i else ""


def wait_desktop(vm, name, timeout=600):
    end = time.time() + timeout
    while time.time() < end:
        if vm.p.poll() is not None:
            raise Err("QEMU exited before the desktop")
        try:
            lw = guest(vm.ser, "pgrep -x labwc | head -1", 15).strip()
            sh = guest(vm.ser, "pgrep -x refurb-shell | head -1", 15).strip()
        except Err:
            lw = sh = ""
        if lw and sh:
            time.sleep(4)
            stats = vm.shot(name)
            if stats["nonblack"] >= 0.20 and stats["colors"] >= 12:
                return stats
        time.sleep(5)
    raise Err("desktop did not start")


def check_live(iso, outdir, firmware, safe=False):
    name = "live-bios" if firmware == "bios" else ("safe-uefi" if safe else "live-uefi")
    vm = VM(outdir, iso=iso, firmware=firmware)
    d = {"mode": name}
    try:
        if safe:
            if not vm.ser.wait(r"reawakening: live=", 180):
                raise Err("GRUB console did not appear on serial")
            time.sleep(0.7)
            vm.mon.cmd("sendkey down", 0.2)
            time.sleep(0.3)
            vm.mon.cmd("sendkey ret", 0.2)
        login(vm, name)
        d["screenshot"] = wait_desktop(vm, f"{name}.png")
        d["cmdline"] = guest(vm.ser, "cat /proc/cmdline")
        d["labwc"] = guest(vm.ser, "pgrep -a labwc")
        d["shell"] = guest(vm.ser, "pgrep -a refurb-shell")
        d["renderer_env"] = guest(
            vm.ser, "p=$(pgrep -x labwc | head -1); tr '\\0' '\\n' </proc/$p/environ | "
                    "grep -E '^(WLR_RENDERER|WLR_RENDERER_ALLOW_SOFTWARE)='")
        d["session_log"] = guest(vm.ser, "tail -n 40 ~/.local/state/refurb/session.log 2>&1")
        d["run_refurb"] = guest(vm.ser, "ls -ld /run/refurb 2>&1")
        d["markers"] = guest(vm.ser, "ls -l /run/refurb/session-failed-* 2>/dev/null || true")
        d["versions"] = guest(
            vm.ser, "labwc --version | head -1; "
                    "grep -aq wlr_pixman_renderer_create /usr/lib/x86_64-linux-gnu/libwlroots-*.so* "
                    "&& echo pixman-symbol-present || echo pixman-symbol-missing")
        cm = d["cmdline"]
        if safe:
            if "module_blacklist=nouveau" not in cm or "nomodeset" in cm:
                raise Err(f"safe-graphics cmdline wrong: {cm}")
        elif "boot=live" not in cm or "module_blacklist=nouveau" in cm \
                or "nomodeset" in cm:
            raise Err(f"normal cmdline wrong: {cm}")
        if "WLR_RENDERER=pixman" in d["renderer_env"]:
            raise Err("normal boot used pixman")
        if "attempt 1/2 starting (renderer: hardware)" not in d["session_log"]:
            raise Err("session.log lacks first hardware attempt")
        if "retrying once" in d["session_log"]:
            raise Err("unexpected pixman retry on QEMU desktop")
        if "drwxrwxrwt" not in d["run_refurb"]:
            raise Err(f"/run/refurb mode wrong: {d['run_refurb']!r}")
        if d["markers"].strip():
            raise Err(f"recovery marker left: {d['markers']!r}")
        (Path(outdir) / "result.json").write_text(json.dumps(d, indent=2) + "\n")
        return d
    finally:
        vm.save(f"serial-{name}.log")
        vm.stop()


def run_install(iso, outdir):
    outdir = Path(outdir)
    disk = outdir / "disk.raw"
    with open(disk, "wb") as f:
        f.truncate(12 * 1024**3)
    inst = outdir / "install"
    inst.mkdir(parents=True, exist_ok=True)
    d = {"mode": "install-uefi"}
    vm = VM(inst, iso=iso, firmware="uefi", disk=disk)
    try:
        login(vm, "install")
        # Use the live account name (refurb) for the installed account, so the
        # installer updates that account instead of deleting it.
        ans = "erase vda\\nrefurb\\nTest User\\nrewak-test\\nrefurb1234\\nrefurb1234\\nn\\nn\\nn\\n"
        out = guest(vm.ser, f"printf '{ans}' | sudo refurb-install --uefi /dev/vda; echo INSTALL_RC=$?",
                    2400)
        d["installer_tail"] = out[-3000:]
        if "INSTALL_RC=0" not in out or "Reawakening OS is installed" not in out:
            print(f"install-uefi: installer output tail:\n{out[-1500:]}", flush=True)
            raise Err("refurb-install failed")
        d["installed_files"] = guest(
            vm.ser, "sudo mount /dev/vda2 /mnt && ls -l /mnt/usr/lib/refurb/session-compositor "
                    "/mnt/usr/lib/tmpfiles.d/refurb-session.conf /mnt/usr/lib/refurb/refurb-install 2>&1; "
                    "grep GRUB_CMDLINE_LINUX_DEFAULT /mnt/etc/default/grub; "
                    "grep -c '^refurb:' /mnt/etc/shadow; sudo umount /mnt")
        saved = inst / "ovmf-vars.fd"
        shutil.copyfile(vm.vars_copy, saved)
        try:
            guest(vm.ser, "sync; sudo poweroff", 5)
        except Err:
            pass
        end = time.time() + 60
        while time.time() < end and vm.p.poll() is None:
            time.sleep(0.5)
        if vm.p.poll() is None:
            raise Err("guest did not power off")
    finally:
        vm.save("serial-install.log")
        vm.stop()

    boot = outdir / "installed"
    boot.mkdir(parents=True, exist_ok=True)
    vm2 = VM(boot, firmware="uefi", disk=disk, vars_file=saved)
    try:
        end = time.time() + 600
        last, stable = None, 0
        while time.time() < end:
            if vm2.p.poll() is not None:
                raise Err("installed QEMU exited before the desktop")
            st = vm2.shot("installed-desktop.png")
            if st["nonblack"] >= 0.55 and st["colors"] >= 50:
                stable = stable + 1 if last and abs(st["nonblack"] - last["nonblack"]) < 0.05 else 0
                last = st
                if stable >= 1:
                    break
            time.sleep(8)
        if last is None:
            raise Err("installed system did not draw a desktop")
        d["installed_screenshot"] = last
        (outdir / "result.json").write_text(json.dumps(d, indent=2) + "\n")
        return d
    finally:
        vm2.save("serial-installed-boot.log")
        vm2.stop()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--iso", required=True, type=Path)
    ap.add_argument("--outdir", required=True, type=Path)
    ap.add_argument("--mode", required=True,
                    choices=["live-uefi", "live-bios", "safe-uefi", "install-uefi"])
    a = ap.parse_args()
    outdir = a.outdir / a.mode
    outdir.mkdir(parents=True, exist_ok=True)
    try:
        if a.mode == "live-uefi":
            res = check_live(a.iso, outdir, "uefi")
        elif a.mode == "live-bios":
            res = check_live(a.iso, outdir, "bios")
        elif a.mode == "safe-uefi":
            res = check_live(a.iso, outdir, "uefi", safe=True)
        else:
            res = run_install(a.iso, outdir)
    except Err as exc:
        (outdir / "result.json").write_text(json.dumps({"mode": a.mode, "ok": False, "error": str(exc)}, indent=2) + "\n")
        print(f"{a.mode}: FAIL: {exc}", file=sys.stderr)
        return 1
    print(f"{a.mode}: PASS")
    print(json.dumps(res, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
