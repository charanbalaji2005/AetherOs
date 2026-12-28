"""Drive an BlackBox OS virtual machine: serial console, keyboard and screenshots."""
import json, os, re, shutil, socket, subprocess, tempfile, time
from pathlib import Path

OVMF = [("/usr/share/OVMF/OVMF_CODE_4M.fd", "/usr/share/OVMF/OVMF_VARS_4M.fd"), ("/usr/share/OVMF/OVMF_CODE.fd", "/usr/share/OVMF/OVMF_VARS.fd"), ("/usr/share/edk2/x64/OVMF_CODE.4m.fd", "/usr/share/edk2/x64/OVMF_VARS.4m.fd")]
# Firmware that enforces Secure Boot. It starts without keys, in Setup Mode.
SECBOOT = next((x for x in [("/usr/share/OVMF/OVMF_CODE_4M.secboot.fd", "/usr/share/OVMF/OVMF_VARS_4M.fd"), ("/usr/share/edk2/x64/OVMF_CODE.secboot.4m.fd", "/usr/share/edk2/x64/OVMF_VARS.4m.fd")] if os.path.exists(x[0])), None)
KEYS = {" ": "spc", "\n": "ret", "-": "minus", "/": "slash", ".": "dot", ",": "comma", "=": "equal", ";": "semicolon", "'": "apostrophe", "\\": "backslash", "[": "bracket_left", "]": "bracket_right", "`": "grave_accent", "\t": "tab"}
SHIFT = {"_": "minus", ":": "semicolon", '"': "apostrophe", "|": "backslash", "?": "slash", ">": "dot", "<": "comma", "+": "equal", "!": "1", "@": "2", "#": "3", "$": "4", "%": "5", "^": "6", "&": "7", "*": "8", "(": "9", ")": "0", "{": "bracket_left", "}": "bracket_right", "~": "grave_accent"}

class VM:
    def __init__(s, iso=None, disks=(), uefi=True, mem=3072, cpus=2, vars=None, gpu="virtio-vga", extra=(), secboot=False):
        s.dir = Path(tempfile.mkdtemp(prefix="blackboxvm-")); s.log = b""
        a = ["qemu-system-x86_64", "-m", str(mem), "-smp", str(cpus), "-display", "none", "-device", f"{gpu},xres=1280,yres=800" if gpu == "virtio-vga" else gpu, "-device", "virtio-rng-pci", "-usb", "-device", "usb-tablet", "-nic", "user,model=virtio-net-pci",
             "-audiodev", "none,id=a", "-device", "intel-hda", "-device", "hda-duplex,audiodev=a", "-serial", f"unix:{s.dir}/ser,server=on,wait=off", "-qmp", f"unix:{s.dir}/qmp,server=on,wait=off"]
        a += ["-accel", "kvm", "-cpu", "host"] if os.access("/dev/kvm", os.W_OK) else ["-accel", "tcg,thread=multi,tb-size=1024", "-cpu", os.environ.get("BLACKBOX_VM_CPU", "Westmere,+x2apic")]
        if secboot: a += ["-machine", "q35,smm=on", "-global", "driver=cfi.pflash01,property=secure,value=on", "-global", "ICH9-LPC.disable_s3=1"]
        if uefi:
            code, v = (SECBOOT if secboot else None) or next(x for x in OVMF if os.path.exists(x[0])); s.vars = Path(vars) if vars else s.dir / "vars.fd"
            if not s.vars.exists(): shutil.copy(v, s.vars)
            a += ["-drive", f"if=pflash,format=raw,unit=0,readonly=on,file={code}", "-drive", f"if=pflash,format=raw,unit=1,file={s.vars}"]
        for d in disks: a += ["-drive", f"file={d},if=virtio,format={'qcow2' if str(d).endswith('qcow2') else 'raw'},cache=unsafe,discard=unmap"]
        if iso: a += ["-drive", f"file={iso},media=cdrom,readonly=on"]
        s.p = subprocess.Popen(a + list(extra), stdout=open(s.dir / "qemu.log", "w"), stderr=subprocess.STDOUT)
        s.ser, s.q = s._sock("ser"), s._sock("qmp"); s.ser.setblocking(False); s.qf = s.q.makefile("rw"); s.qf.readline(); s.qmp("qmp_capabilities"); s.t0 = time.time()
    def _sock(s, n):
        for _ in range(100):
            try: c = socket.socket(socket.AF_UNIX); c.connect(str(s.dir / n)); return c
            except OSError: time.sleep(.1)
        raise RuntimeError(open(s.dir / "qemu.log").read())
    def qmp(s, cmd, **kw):
        s.qf.write(json.dumps({"execute": cmd, "arguments": kw}) + "\n"); s.qf.flush()
        while True:
            r = json.loads(s.qf.readline())
            if "return" in r: return r["return"]
            if "error" in r: raise RuntimeError(r["error"]["desc"])
    def pump(s):
        try:
            while b := s.ser.recv(65536): s.log += b
        except BlockingIOError: pass
    def expect(s, pat, timeout=600, start=None):
        """Wait until the serial output after `start` matches; returns the match."""
        at = getattr(s, "at", 0) if start is None else start; end = time.time() + timeout
        while True:
            s.pump(); m = re.search(pat, s.log[at:].decode(errors="replace"))
            if m: s.at = at + len(s.log[at:].decode(errors="replace")[:m.end()].encode()); return m
            if s.p.poll() is not None: raise RuntimeError("the machine stopped")
            if time.time() > end: raise TimeoutError(f"no {pat!r} after {timeout}s; last output:\n" + s.tail())
            time.sleep(.2)
    def tail(s, n=25): return "\n".join(re.sub(r"\x1b\[[0-9;?]*[A-Za-z]|\r", "", s.log.decode(errors="replace")).splitlines()[-n:])
    def send(s, t): s.ser.setblocking(True); s.ser.sendall(t.encode()); s.ser.setblocking(False)
    def run(s, cmd, timeout=300, check=True):
        """Run a command in the root shell on the serial console."""
        n = f"@@{time.time_ns()}"; s.pump(); s.at = len(s.log)
        s.send(f"echo {n[:6]}''{n[6:]}B; {cmd}; echo {n[:6]}''{n[6:]}:$?\n"); m = s.expect(re.escape(n) + r":(\d+)", timeout)
        out = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]|\r|\x1b\][^\x07]*\x07", "", m.string[:m.start()]); out = out.split(n + "B", 1)[-1].lstrip("\n")
        if check and m[1] != "0": raise RuntimeError(f"{cmd!r} failed with {m[1]}:\n{out}")
        return out.strip()
    def shot(s, path):
        t = s.dir / "s.ppm"; s.qmp("screendump", filename=str(t)); time.sleep(.3); subprocess.run(["convert", t, path], check=True)
    def key(s, *k, hold=60): s.qmp("send-key", keys=[{"type": "qcode", "data": x} for x in k], **{"hold-time": hold}); time.sleep(.08)
    def type(s, text):
        for c in text: s.key(*(["shift", c.lower()] if c.isupper() else ["shift", SHIFT[c]] if c in SHIFT else [KEYS.get(c, c)]))
    def click(s, x, y, w=1280, h=800):
        s.qmp("input-send-event", events=[{"type": "abs", "data": {"axis": a, "value": int(v * 32767)}} for a, v in (("x", x / w), ("y", y / h))]); time.sleep(.15)
        for d in (True, False): s.qmp("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": d}}]); time.sleep(.1)
    def powerdown(s, timeout=360):
        """Press the power button, again if it was ignored (as while the login screen loads)."""
        for n in range(3):
            s.qmp("system_powerdown")
            try: return s.p.wait(timeout / 3)
            except subprocess.TimeoutExpired: print(f"note: power button press {n + 1} had no effect within {timeout / 3:.0f} s", flush=True)
        s.shot("/tmp/blackboxvm-powerdown.png"); s.p.kill(); raise TimeoutError("did not shut down")
    def close(s):
        if s.p.poll() is None: s.p.kill(); s.p.wait()
        shutil.rmtree(s.dir, ignore_errors=True)
    def __enter__(s): return s
    def __exit__(s, *a): s.close()
