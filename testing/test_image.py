#!/usr/bin/env python3
"""Boot, install and exercise an AetherOS image in virtual machines.

  test_image.py ISO [--repo DIR --key FILE] [--only live,install,...] [--out DIR]

The image under test is not modified. A root shell on the serial port is added
from outside through a systemd credential in the firmware tables.
Results go to OUT/results.json, with screenshots and serial logs beside it.
"""
import argparse, base64, json, os, subprocess, sys, tempfile, time, traceback
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from vm import VM

UNIT = """[Unit]
DefaultDependencies=no
After=local-fs.target dbus.socket
ConditionPathExists=!/etc/initrd-release
IgnoreOnIsolate=yes
[Service]
Environment=TERM=dumb PS1=TESTSHELL#
ExecStart=-/bin/bash --norc --noprofile -i
StandardInput=tty-force
StandardOutput=tty
StandardError=tty
TTYPath=/dev/ttyS0
Restart=always
"""
def creds():
    c = {"systemd.extra-unit.testshell.service": UNIT, "systemd.unit-dropin.sysinit.target": "[Unit]\nWants=testshell.service\n"}
    return sum((["-smbios", f"type=11,value=io.systemd.credential.binary:{k}={base64.b64encode(v.encode()).decode()}"] for k, v in c.items()), [])

RES, OUT = [], Path(".")
def check(name, ok, detail=""):
    RES.append({"test": name, "ok": bool(ok), "detail": str(detail)[-1500:]}); print(f"{'PASS' if ok else 'FAIL'}  {name}" + (f"  ({str(detail).strip()[-160:]})" if detail and not ok else ""), flush=True)
    (OUT / "results.json").write_text(json.dumps(RES, indent=1)); return ok

def shell(vm, timeout=1500):
    vm.expect("TESTSHELL#", timeout); vm.run("stty -echo cols 400 2>/dev/null; export PS1= PAGER=cat SYSTEMD_COLORS=0 LC_ALL=C.UTF-8 PATH=/usr/bin", 90)
def settle(vm, timeout=1500):
    end = time.time() + timeout
    while time.time() < end:
        s = vm.run("systemctl is-system-running; true", 120).split("\n")[-1].strip()
        if s in ("running", "degraded"): return s
        time.sleep(5)
    return s
def failed(vm): return vm.run("systemctl --failed --plain --no-legend; true", 120).strip()
def disk(name, gb=24):
    p = OUT / f"{name}.qcow2"; p.unlink(missing_ok=True); subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", p, f"{gb}G"], check=True); return p
def cfg(**k):
    c = {"target": {"type": "disk", "path": "/dev/vda"}, "confirm": "/dev/vda", "filesystem": "btrfs", "hostname": "testbox", "locale": "en_IN.UTF-8", "keyboard": "us", "timezone": "Asia/Kolkata", "full_name": "Asha Rao", "username": "asha", "password": "monsoon-7-river"}
    c.update(k); return json.dumps(c)
def do_install(vm, c, timeout=3600):
    b = base64.b64encode(c.encode()).decode(); vm.run(f"echo {b} | base64 -d > /run/c.json", 60)
    o = vm.run("aether-install < /run/c.json; echo rc=$?", timeout); return '"done":true' in o, o

def live(a):
    """The live desktop starts and its services work."""
    with VM(iso=a.iso, extra=creds(), mem=4096) as v:
        shell(v); st = settle(v); f = failed(v); check("live: starts from UEFI with no failed services", st == "running" and not f, f or st)
        check("live: identifies as AetherOS", "ID=aetheros" in v.run("cat /etc/os-release"))
        o = v.run("cd /sys/devices/system/cpu/vulnerabilities && grep . *; cat /proc/cmdline; grep -c -w ssbd /proc/cpuinfo; true"); (OUT / "live-mitigations.txt").write_text(o)
        # An emulated processor lacks the microcode some fixes need; the kernel says so. Anything else is a fault.
        check("live: kernel mitigations active", "mitigations=off" not in o and not [l for l in o.split("\n") if "Vulnerable" in l and "no microcode" not in l and not (l.startswith("spec_store_bypass:") and o.strip().endswith("\n0"))], o)
        check("live: AppArmor on", v.run("cat /sys/module/apparmor/parameters/enabled") == "Y"); check("live: firewall loaded", "policy drop" in v.run("nft list table inet aether"))
        check("live: root is locked", v.run("passwd -S root").split()[1] == "L")
        o = v.run("aether", 120); check("live: engine running and profile chosen", "Profile" in o and "engine not running" not in o, o)
        check("live: compressed swap active", "/dev/zram" in v.run("cat /proc/swaps")); check("live: network up", "10.0.2.15" in v.run("ip -4 addr"))
        o = v.run("for i in $(seq 60); do loginctl list-sessions --no-legend | grep -q ' live ' && break; sleep 5; done; pgrep -u live -a gnome-shell; true", 600)
        if check("live: GNOME Shell session running", "gnome-shell" in o, o or v.run("journalctl -b -p err --no-pager | tail -30", 90)):
            v.run("sleep 60", 200); v.shot(OUT / "live-desktop.png")
            u = "systemctl --machine=live@.host --user"; s = lambda n: v.run(f"{u} is-active {n}; true", 90).split("\n")[-1]
            for n in ("pipewire.service", "wireplumber.service", "aether-session.service"): check(f"live: {n} active", s(n) == "active", s(n))
            o = v.run("loginctl show-session $(loginctl list-sessions --no-legend | awk '/ live .*seat0/{print $1; exit}') -p Type"); check("live: Wayland session", "wayland" in o, o)
            o = v.run("runuser -u live -- env XDG_RUNTIME_DIR=/run/user/$(id -u live) wpctl status", 90); check("live: sound card available", "Audio" in o and "Sinks:" in o and "vol:" in o, o)
        o = v.run("systemd-analyze; free -m | sed -n 2p", 90); check("live: boot time and memory recorded", True, o); (OUT / "live-numbers.txt").write_text(o)
        # An unprivileged user must not be able to make changes without a password.
        v.run("useradd -m mallory", 60)
        # The refusals below only mean something if this account can run programs at all.
        check("live: a second account can run programs", v.run("runuser -u mallory -- busctl status org.aetheros.Engine1 >/dev/null 2>&1; echo r=$?", 120).strip() == "r=0")
        for n, c in (("install packages", "busctl call org.aetheros.Engine1 /org/aetheros/Packages1 org.aetheros.Packages1 Install as 1 nano"), ("change settings", "busctl call org.aetheros.Engine1 /org/aetheros/Engine1 org.aetheros.Engine1 SetFirewall b false"), ("run the installer", "pkexec --disable-internal-agent aether-install --list-disks"), ("use sudo", "sudo -n true")):
            check(f"live: another user cannot {n}", v.run(f"runuser -u mallory -- {c} >/dev/null 2>&1; echo r=$?", 120).strip() != "r=0")
        (OUT / "live.log").write_bytes(v.log)

def install_boot(a, name, conf, uefi=True, keep=False, unlock=None, prepare=None, verify=None):
    d = disk(name); nv = OUT / f"{name}.vars"; nv.unlink(missing_ok=True)
    with VM(iso=a.iso, disks=[d], uefi=uefi, vars=nv, extra=creds() + ["-boot", "d"], mem=3072) as v:
        shell(v); v.run("systemctl stop gdm 2>/dev/null; true", 200)
        if prepare: prepare(v)
        ok, o = do_install(v, conf); (OUT / f"{name}-install.log").write_bytes(v.log)
        if not check(f"{name}: installs", ok, o[-900:]): return None
        v.run("sync", 200)
    v = VM(disks=[d], uefi=uefi, vars=nv, extra=creds(), mem=3072)
    try:
        if unlock:
            time.sleep(70 if not os.path.exists("/dev/kvm") else 12)
            for _ in range(8):
                v.shot(OUT / f"{name}-unlock.png"); v.type(unlock + "\n"); v.pump()
                if b"TESTSHELL" in v.log: break
                time.sleep(45)
        shell(v); st = settle(v); f = failed(v); check(f"{name}: starts from its own disk with no failed services", st == "running" and not f, f or st)
        o = v.run("hostname; id asha; ls -d /home/asha; getent passwd live; grep -c '^asha:\\$y\\$' /etc/shadow; readlink /etc/localtime; test ! -e /etc/aether/live && echo notlive; ls /etc/polkit-1/rules.d", 90)
        check(f"{name}: account, name and time zone set; live leftovers gone", all(x in o for x in ("testbox", "(wheel)", "/home/asha", "\n1\n", "Asia/Kolkata", "notlive")) and "live:x" not in o and "10-aether-live" not in o, o)
        if verify: verify(v)
        if keep: return v, d, nv
        v.powerdown(); check(f"{name}: shuts down cleanly", True)
    finally:
        (OUT / f"{name}-boot.log").write_bytes(v.log)
        if not keep: v.close()

def repo_iso(a, extra=None):
    p = OUT / "repo.iso"; t = Path(tempfile.mkdtemp())
    for f in Path(a.repo).glob("*.apkg"):
        if f.name.split("-")[0] in ("bc", "git", "sqlite", "perl", "m4"): os.link(f, t / f.name) if f.stat().st_dev == t.stat().st_dev else subprocess.run(["cp", f, t], check=True)
    if extra: extra(t)
    pkg = os.environ.get("AETHER_PKG", str(Path(__file__).parent.parent / "aether/target/release/aether-pkg")); subprocess.run([pkg, "publish", t, a.key], check=True)
    subprocess.run(["xorriso", "-as", "mkisofs", "-quiet", "-R", "-V", "TESTREPO", "-o", p, t], check=True); return p

def make_pkg(t, name, ver, files):
    import hashlib, io, tarfile
    man = {"format": 1, "name": name, "version": ver, "arch": "x86_64", "summary": "test", "depends": [], "provides": [], "config": [], "installed_size": sum(map(len, files.values())), "files": [{"path": p, "type": "file", "mode": 0o755, "size": len(c), "sha256": hashlib.sha256(c).hexdigest()} for p, c in files.items()]}
    b = io.BytesIO(); tf = tarfile.open(fileobj=b, mode="w", format=tarfile.PAX_FORMAT)
    for n, c, m in [(".AETHER/manifest.json", json.dumps(man).encode(), 0o644)] + [(p, c, 0o755) for p, c in files.items()]: i = tarfile.TarInfo(n); i.size = len(c); i.mode = m; tf.addfile(i, io.BytesIO(c))
    tf.close(); subprocess.run(["zstd", "-q", "-1", "-o", t / f"{name}-{ver}.x86_64.apkg"], input=b.getvalue(), check=True)

def packages(a):
    """On an installed Btrfs system: install, update, undo, snapshots, rollback, power loss."""
    r = install_boot(a, "btrfs", cfg(), keep=True)
    if not r: return
    v, d, nv = r
    big = {f"usr/share/zz/{i:05}": os.urandom(3000) for i in range(6000)}
    iso = repo_iso(a, lambda t: (make_pkg(t, "zz-demo", "1.0-1", {"usr/bin/zz-demo": b"#!/bin/sh\necho one\n"}), make_pkg(t, "zz-demo", "2.0-1", {"usr/bin/zz-demo": b"#!/bin/sh\necho two\n"}), make_pkg(t, "zz-big", "1.0-1", big)))
    boot = lambda: VM(disks=[d], uefi=True, vars=nv, iso=iso, extra=creds(), mem=3072)
    try:
        v.powerdown(); check("btrfs: shuts down cleanly", True); v.close(); v = boot(); shell(v); settle(v)
        v.run("mkdir -p /mnt/r && mount -o ro /dev/sr0 /mnt/r && printf 'name = \"test\"\\nurl = \"file:///mnt/r\"\\nkey = \"/usr/share/aether/keys/aetheros.pub\"\\npriority = 9\\n' > /etc/aether/repositories.d/test.toml && printf 'name = \"aetheros\"\\nurl = \"https://unused.invalid/\"\\nkey = \"/x\"\\nenabled = false\\n' > /etc/aether/repositories.d/aetheros.toml", 90)
        o = v.run("aether-pkg refresh 2>&1 && aether-pkg -y install 'zz-demo = 1.0-1' 2>&1 && zz-demo", 300); check("packages: install a chosen version", o.endswith("one"), o)
        o = v.run("aether-pkg -y install bc 2>&1 && echo '6*7' | bc", 300); check("packages: install with dependencies and run it", o.endswith("42"), o)
        o = v.run("aether-pkg -y upgrade 2>&1 && zz-demo", 300); check("packages: system update", o.endswith("two"), o)
        o = v.run("aether-pkg -y undo 2>&1 && zz-demo", 300); check("packages: undo the update", o.endswith("one"), o)
        o = v.run("aether-pkg verify 2>&1 | grep -v '/etc/'; true", 600); check("packages: installed files match their checksums", "changed" not in o and "missing" not in o, o)
        o = v.run("aether snapshot list", 90); check("snapshots: one saved before each change", o.count("Before:") >= 4, o)
        v.run("echo mine > /home/asha/keep.txt; aether snapshot create before-damage; rm -f /usr/bin/bc; echo broken > /etc/motd-test", 120)
        n = v.run("aether snapshot list | awk '/before-damage/{print $1}'", 90); o = v.run(f"aether snapshot rollback {n} 2>&1; sync", 200); check("snapshots: rollback accepted", "next restart" in o, o)
        v.powerdown(); v.close(); v = boot(); shell(v); st = settle(v)
        o = v.run("echo 2+3 | bc; cat /home/asha/keep.txt; ls /etc/motd-test 2>&1; aether-pkg list | grep '^bc '; findmnt -no OPTIONS /", 120)
        check("snapshots: damaged system restored after restart, home untouched", all(x in o for x in ("5", "mine", "No such file", "bc 1.07", "subvol=/@")) , o); check("snapshots: no failed services after rollback", not failed(v), failed(v)); o = v.run("grep -c 'Snapshot [0-9]*: ' /boot/grub/grub.cfg; true", 60); check("snapshots: still listed in the start-up menu after rollback", o.strip() not in ("0", ""), o)
        # Pull the plug while thousands of files are being switched.
        v.run("mount -o ro /dev/sr0 /mnt/r 2>/dev/null; aether-pkg -y install zz-big 2>&1 | tail -1; aether-pkg -y remove zz-big >/dev/null 2>&1; sync", 600); v.run("sed -i 's/^snapshot.*/snapshot_before_transactions = false/' /etc/aether/aether.toml 2>/dev/null || printf 'snapshot_before_transactions = false\\n' > /etc/aether/aether.toml", 60)
        v.run("(aether-pkg -y install zz-big >/dev/null 2>&1 &) ; for i in $(seq 4000); do [ -e /var/lib/aether/journal.json ] && break; sleep 0.02; done; sync; ls /var/lib/aether/journal.json", 300); v.qmp("quit"); v.p.wait(30); v.close()
        v = boot(); shell(v); settle(v); before = v.run("ls /var/lib/aether/journal.json /usr/share/zz 2>&1 | wc -l", 90)
        o = v.run("aether-pkg -y autoremove 2>&1; ls -A /usr/share/zz 2>/dev/null | wc -l; aether-pkg list | grep -c zz-big; ls /var/lib/aether/journal.json 2>&1; aether-pkg verify 2>&1 | grep -v /etc/ | tail -3; true", 600)
        check("power loss: interrupted transaction undone", ("undone" in o or "\n0\n0\n" in "\n" + o) and "No such file" in o and "changed" not in o and "missing" not in o, f"lines before: {before}\n{o}")
        v.powerdown()
    finally: (OUT / "packages.log").write_bytes(v.log); v.close()

def encrypted(a):
    p = "correct horse battery"
    def ver(v):
        check("encrypted: root is on LUKS2", "crypto_LUKS" in v.run("lsblk -no FSTYPE /dev/vda") and "aether-root" in v.run("findmnt -no SOURCE /"))
        o = v.run("lsinitrd /boot/initramfs-*.img 2>/dev/null | grep -E '^(plymouth|systemd-cryptsetup)$|microcode/.*bin'", 120); check("encrypted: start-up image has the splash, disk unlocking and microcode", all(x in o for x in ("plymouth", "systemd-cryptsetup", "AuthenticAMD", "GenuineIntel")), o)
    install_boot(a, "encrypted", cfg(encryption_passphrase=p), unlock=p, verify=ver)
def ext4(a): install_boot(a, "ext4", cfg(filesystem="ext4", swap_mib=1024), verify=lambda v: check("ext4: root and swap file in use", "ext4" in v.run("findmnt -no FSTYPE /") and "/swapfile" in v.run("cat /proc/swaps"), v.run("cat /proc/swaps")))
def bios(a): install_boot(a, "bios", cfg(), uefi=False)
def dualboot(a):
    """Install into free space and check that the other partitions are bit-for-bit unchanged."""
    keep = {}
    def prep(v):
        v.run("printf 'label: gpt\\nsize=300M,type=c12a7328-f81f-11d2-ba4b-00a0c93ec93b\\nsize=1G,type=ebd0a0a2-b9e5-4433-87c0-68b6b72699c7\\n' | sfdisk -q /dev/vda && udevadm settle; mkfs.fat -F32 /dev/vda1 >/dev/null; mkfs.ext4 -q /dev/vda2; mkdir -p /mnt/o /mnt/e; mount /dev/vda2 /mnt/o; mkdir -p /mnt/o/usr/lib; printf 'PRETTY_NAME=\"Other Linux 1\"\\n' > /mnt/o/usr/lib/os-release; mount /dev/vda1 /mnt/e; mkdir -p /mnt/e/EFI/Microsoft/Boot /mnt/e/EFI/BOOT; echo other > /mnt/e/EFI/Microsoft/Boot/bootmgfw.efi; echo fallback > /mnt/e/EFI/BOOT/BOOTX64.EFI; umount /mnt/o /mnt/e; sync", 300)
        o = v.run("aether-install --list-disks", 200); check("dualboot: other system recognised", "Other Linux 1" in o, o[-600:]); keep["sum"] = v.run("sha256sum /dev/vda2 | cut -c1-64", 300)
    def ver(v):
        check("dualboot: other partition unchanged", v.run("sha256sum /dev/vda2 | cut -c1-64", 600) == keep["sum"]); o = v.run("cat /boot/efi/EFI/Microsoft/Boot/bootmgfw.efi /boot/efi/EFI/BOOT/BOOTX64.EFI", 60); check("dualboot: other boot loaders unchanged", o.split() == ["other", "fallback"], o)
    install_boot(a, "dualboot", cfg(target={"type": "free", "path": "/dev/vda"}), prepare=prep, verify=ver)

def secureboot(a):
    """Own keys: sign, enrol, start with enforcement on, and refuse a kernel that was changed."""
    d = disk("secureboot"); nv = OUT / "secureboot-vars.fd"; nv.unlink(missing_ok=True); v = VM(iso=a.iso, disks=[d], vars=nv, secboot=True, extra=creds(), mem=4096); boot = lambda: VM(disks=[d], vars=nv, secboot=True, extra=creds(), mem=3072)
    on = lambda v: v.run("od -An -tu1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c", 60).strip() == "1"
    try:
        shell(v); settle(v); v.run("systemctl stop gdm; true", 120); ok, o = do_install(v, cfg()); check("secureboot: installs", ok, o)
        if not ok: return
        v.run("sync"); v.close(); v = boot(); shell(v); settle(v); check("secureboot: off before setup", not on(v))
        v.run("aether snapshot create before-keys", 120)
        o = v.run("aether secureboot setup 2>&1; aether secureboot status; efibootmgr | grep -i aetheros", 300); check("secureboot: signs and enrols", "accepted by the firmware" in o and "shimx64" in o, o); (OUT / "secureboot-setup.txt").write_text(o)
        o = v.run("strings -el /sys/firmware/efi/efivars/db-* | head -0; od -An -c -v /sys/firmware/efi/efivars/db-* | tr -d ' \\n' | grep -o 'MicrosoftUEFICA2023\\|MicrosoftWindowsProductionPCA2011' | sort -u; true"); check("secureboot: Microsoft's certificates kept", o.count("Microsoft") == 2, o)
        v.powerdown(); v.close(); v = boot(); shell(v); st = settle(v); check("secureboot: starts with enforcement on, no failed services", on(v) and not failed(v), failed(v) or st)
        o = v.run("aether-pkg --version; touch /tmp/x; rm -f /boot/vmlinuz-*; /usr/lib/aether/kernel-hook 2>&1; sbverify --cert /var/lib/aether/secureboot/db.crt /boot/vmlinuz-* 2>&1; true", 600); check("secureboot: a new kernel is signed by itself", "Signature verification OK" in o, o)
        n = v.run("aether snapshot list | awk '/before-keys/{print $1}'", 90); o = v.run(f"aether snapshot rollback {n} 2>&1; sync", 200); check("secureboot: rollback to a system from before the keys", "next restart" in o, o)
        v.powerdown(); v.close(); v = boot(); shell(v); settle(v); check("secureboot: the restored system starts with enforcement on", on(v) and not failed(v), failed(v))
        v.run("cp /usr/lib/modules/*/vmlinuz $(ls /boot/vmlinuz-* | head -1); sync"); v.powerdown(); v.close(); v = boot()
        try: shell(v, 200); check("secureboot: an unsigned kernel is refused", False, "it started")
        except TimeoutError: v.shot(OUT / "secureboot-refused.png"); check("secureboot: an unsigned kernel is refused", b"Linux version" not in v.log)
    finally: (OUT / "secureboot.log").write_bytes(v.log); v.close()

def features(a):
    """Containers, Kubernetes client, manuals, OpenVPN, home snapshots and the NVIDIA modules."""
    r = install_boot(a, "features", cfg(), keep=True)
    if not r: return
    v, d, nv = r; v.powerdown(); v.close(); iso = OUT / "repo.iso"; subprocess.run(["xorriso", "-as", "mkisofs", "-quiet", "-R", "-V", "TESTREPO", "-o", iso, a.repo], check=True); v = VM(disks=[d], vars=nv, iso=iso, extra=creds(), mem=4096)
    asha = lambda c: "systemd-run -q --user -M asha@ --pipe --wait bash -c " + repr(c)
    # Failures are reported by the checks, with the output, so that one does not hide the rest.
    run = lambda c, t=300: v.run(c, t, check=False)
    try:
        shell(v); settle(v)
        run("mkdir -p /mnt/r && mount -o ro /dev/sr0 /mnt/r && printf 'name = \"test\"\\nurl = \"file:///mnt/r\"\\nkey = \"/usr/share/aether/keys/aetheros.pub\"\\npriority = 9\\n' > /etc/aether/repositories.d/test.toml && printf 'name = \"aetheros\"\\nurl = \"https://unused.invalid/\"\\nkey = \"/x\"\\nenabled = false\\n' > /etc/aether/repositories.d/aetheros.toml; aether-pkg refresh", 200)
        o = run("aether-pkg -y install podman kubectl go manuals 2>&1 | tail -5; podman --version; kubectl version --client; go version", 900); check("features: Podman, kubectl and Go install and run", all(x in o for x in ("podman version", "Client Version", "go1.")), o)
        # An image made from the system's own files: there is no registry to download from here.
        run("mkdir -p /tmp/i/{bin,usr/bin,usr/lib,etc,tmp} && cp /usr/bin/{bash,cat,sleep,id,uname} /tmp/i/usr/bin/ && cp -L $(ldd /usr/bin/{bash,cat,sleep,id,uname} | grep -o '/[^ ]*' | grep '\\.so' | sort -u) /tmp/i/usr/lib/; cd /tmp/i; rmdir bin; ln -s usr/bin bin; ln -s usr/lib lib; ln -s usr/lib lib64; tar -cf /tmp/i.tar .; chmod 644 /tmp/i.tar", 90)
        run("loginctl enable-linger asha; sleep 5", 60); o = run(asha("podman import -q /tmp/i.tar local/mini && podman run --rm local/mini bash -c 'id -u; echo from-container; cat /proc/self/uid_map'") + " 2>&1", 600); check("features: a container runs without administrator rights", "from-container" in o and "\n0\n" in "\n" + o, o)
        o = run("podman import -q /tmp/i.tar local/mini 2>&1; podman network create n1; podman run -d --name srv --network n1 local/mini bash -c 'sleep 600'; podman run --rm --network n1 local/mini bash -c 'cat /etc/resolv.conf; (exec 3<>/dev/tcp/srv/9) 2>&1; echo net-ok'; nft list tables | grep netavark; podman rm -f -t 0 srv", 900); check("features: containers find each other by name", "net-ok" in o and "netavark" in o and "refused" in o, o)
        run("mkdir -p /home/asha/g && printf 'package main\\nimport \"fmt\"\\nfunc main() { fmt.Println(6*7) }\\n' > /home/asha/g/m.go; chown -R asha:asha /home/asha/g"); o = run(asha("cd ~/g && go run m.go") + " 2>&1", 600); check("features: a Go program compiles and runs", o.strip().endswith("42"), o)
        o = run("MANPAGER=cat man ls 2>&1 | head -40; apropos -s 1 'list directory' 2>&1 | head -3", 200); check("features: manual pages", "list directory contents" in o, o)
        run("echo first > /home/asha/note.txt; aether snapshot home create test; echo second > /home/asha/note.txt", 120); o = run("cat /.snapshots/home-1/asha/note.txt; aether snapshot home list; aether snapshot list; aether snapshot home delete 1; ls /.snapshots", 120); check("features: an older version of a file comes back from a home snapshot", o.startswith("first") and "home-1.note" not in o, o)
        run("""mkdir -p /tmp/o && cd /tmp/o && openssl req -x509 -newkey rsa:2048 -nodes -days 9 -subj /CN=ca -keyout ca.key -out ca.crt 2>/dev/null; for n in server client; do openssl req -newkey rsa:2048 -nodes -subj /CN=$n -keyout $n.key -out $n.csr 2>/dev/null; openssl x509 -req -in $n.csr -CA ca.crt -CAkey ca.key -CAcreateserial -days 9 -out $n.crt 2>/dev/null; done; ip netns add c; ip link add va type veth peer name vb netns c; ip addr add 10.9.0.1/24 dev va; ip link set va up; ip -n c addr add 10.9.0.2/24 dev vb; ip -n c link set vb up; ip -n c link set lo up; systemctl stop nftables""", 200)
        run("cd /tmp/o; (openvpn --dev tun7 --tls-server --dh none --ca ca.crt --cert server.crt --key server.key --server 10.77.0.0 255.255.255.0 --topology subnet --proto udp --port 1199 > s.log 2>&1 &); sleep 4; (ip netns exec c openvpn --client --dev tun8 --remote 10.9.0.1 1199 udp --nobind --ca ca.crt --cert client.crt --key client.key > c.log 2>&1 &); sleep 15; true", 120)
        o = run("ip netns exec c ping -c 2 -W 5 10.77.0.1; grep -hi 'ovpn-dco\\|error' /tmp/o/*.log | head -4; tail -3 /tmp/o/c.log; pkill openvpn; systemctl start nftables; true", 90); check("features: an OpenVPN tunnel carries traffic", " 0% packet loss" in o, o)
        o = run("cd /tmp/o; printf 'client\\ndev tun\\nremote vpn.example.org 1194 udp\\nca /tmp/o/ca.crt\\ncert /tmp/o/client.crt\\nkey /tmp/o/client.key\\n' > w.ovpn; nmcli connection import type openvpn file w.ovpn 2>&1; nmcli -t -f NAME,TYPE connection show", 90); check("features: GNOME's network settings accept an OpenVPN file", "w:vpn" in o, o)
        run("mkdir -p /tmp/pr && printf '%%!PS\\n/Helvetica findfont 40 scalefont setfont 72 600 moveto (AetherOS print test) show showpage\\n' > /tmp/t.ps && gs -q -dNOPAUSE -dBATCH -sDEVICE=pdfwrite -sOutputFile=/tmp/t.pdf /tmp/t.ps; chmod 644 /tmp/t.pdf; (ippeveprinter -d /tmp/pr -k -f image/pwg-raster -r _print 'Test Printer' > /tmp/ipp.log 2>&1 &); sleep 12", 120)
        o = run("lpstat -e; P=$(lpstat -e | head -1); runuser -u asha -- lp -d $P /tmp/t.pdf; for i in $(seq 40); do ls /tmp/pr/*.pwg 2>/dev/null && break; sleep 3; done; head -c 4 /tmp/pr/*.pwg; tail -5 /tmp/ipp.log; journalctl -u cups -b -o cat --no-pager | tail -5; pkill ippeveprinter", 300)
        check("features: a network printer is found and prints a PDF", "Test_Printer" in o and "RaS2" in o, o)
        o = run("nmcli con add type bridge ifname br9 con-name share ipv4.method shared ipv6.method disabled 2>&1; nmcli con up share; sleep 5; nft list set inet aether shared; ip -br addr show br9; pgrep -a dnsmasq | cut -c1-90; nmcli con down share >/dev/null; sleep 3; nft list set inet aether shared", 120); check("features: sharing a connection (hotspot) starts and opens the firewall for it", o.count('"br9"') == 1 and "10.42." in o and "dnsmasq" in o, o)
        o = run(asha("pdftotext /tmp/t.pdf - ; papers --version") + " 2>&1", 120); check("features: PDF viewer", "print test" in o and "apers" in o, o)
        o = run("aether-pkg -y install nvidia-driver 2>&1 | tail -3; modinfo -F vermagic nvidia; uname -r; for m in nvidia nvidia-modeset nvidia-drm nvidia-uvm; do modprobe $m 2>&1; done; dmesg | grep -iE 'nvidia|NVRM|unknown symbol|disagrees' | tail -8; true", 1800)
        check("features: NVIDIA modules match this kernel (no card here to drive)", "Unknown symbol" not in o and "disagrees" not in o and "Invalid" not in o and "No such device" in o and "vermagic" not in o, o); (OUT / "nvidia.txt").write_text(o)
        o = run("ldconfig; ldd /usr/lib/libEGL_nvidia.so.0 /usr/lib/libGLX_nvidia.so.0 /usr/lib/libcuda.so.1 /usr/bin/nvidia-smi | grep 'not found'; nvidia-smi 2>&1; true", 90); check("features: NVIDIA libraries have everything they need", "not found" not in o and "NVIDIA-SMI" in o, o)
        v.powerdown(); v.close(); v = VM(disks=[d], vars=nv, extra=creds(), mem=3072); shell(v); settle(v); check("features: still starts cleanly with all of it installed", not failed(v), failed(v))
    finally: (OUT / "features.log").write_bytes(v.log); v.close()

def vmware(a):
    """The devices VMware gives a guest, as far as QEMU can imitate them: NVMe disk, PVSCSI disk, vmxnet3, SVGA."""
    d, e = disk("vmware"), disk("vmware2", 2); nv = OUT / "vmware.vars"; nv.unlink(missing_ok=True)
    hw = lambda: creds() + ["-drive", f"if=none,id=d0,file={d},format=qcow2,cache=unsafe", "-device", "nvme,serial=VM1,drive=d0", "-device", "pvscsi,id=pv", "-drive", f"if=none,id=d1,file={e},format=qcow2,cache=unsafe", "-device", "scsi-hd,bus=pv.0,drive=d1", "-nic", "user,model=vmxnet3"]
    v = VM(iso=a.iso, vars=nv, gpu="vmware-svga", extra=hw() + ["-boot", "d"], mem=4096)
    try:
        shell(v); st = settle(v); check("vmware: live session starts with no failed services", st == "running" and not failed(v), failed(v) or st)
        o = v.run("lsblk -dno NAME,SIZE,HCTL; ls /sys/bus/pci/drivers/nvme /sys/bus/pci/drivers/vmw_pvscsi /sys/bus/pci/drivers/vmxnet3 | grep 0000; for m in vmwgfx e1000 vboxguest; do modinfo -F filename $m; done 2>&1; true", 90)
        check("vmware: disks and network card found, other VMware drivers present", o.count("0000:") == 3 and "24G" in o and "2G" in o and "not found" not in o, o)
        time.sleep(40); v.shot(OUT / "vmware-live.png"); o = v.run("pgrep -c gnome-shell; ls /sys/class/drm; journalctl -b -k -o cat --no-pager | grep -i vmwgfx | tail -5; true", 60); (OUT / "vmware.txt").write_text(o); check("vmware: desktop runs", not o.startswith("0"), o)
        t = v.run("lsblk -dno NAME,SIZE | awk '$2==\"24G\"{print \"/dev/\"$1}'").strip(); v.run("systemctl stop gdm; true", 200)
        ok, o = do_install(v, cfg(target={"type": "disk", "path": t}, confirm=t)); check("vmware: installs on the NVMe disk", ok, o); v.run("sync")
        if not ok: return
        v.close(); v = VM(vars=nv, gpu="vmware-svga", extra=hw(), mem=3072); shell(v); st = settle(v); check("vmware: starts from the NVMe disk with no failed services", st == "running" and not failed(v), failed(v) or st); time.sleep(20); v.shot(OUT / "vmware-installed.png"); v.powerdown()
    finally: (OUT / "vmware.log").write_bytes(v.log); v.close()

def usb(a):
    """The same ISO as a USB drive, on UEFI and on BIOS."""
    for uefi in (True, False):
        n = "UEFI" if uefi else "BIOS"
        with VM(uefi=uefi, mem=3072, extra=creds() + ["-device", "qemu-xhci", "-drive", f"if=none,id=u,format=raw,readonly=on,file={a.iso}", "-device", "usb-storage,drive=u,bootindex=0"]) as v:
            shell(v); st = settle(v); o = v.run("lsblk -no TRAN,LABEL; true"); check(f"usb: starts from a USB drive on {n} with no failed services", st == "running" and not failed(v) and "usb" in o, failed(v) or o)

ALL = {"live": live, "packages": packages, "encrypted": encrypted, "ext4": ext4, "bios": bios, "dualboot": dualboot, "secureboot": secureboot, "features": features, "vmware": vmware, "usb": usb}
def main():
    global OUT
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter); p.add_argument("iso"); p.add_argument("--repo", default="out/repo"); p.add_argument("--key"); p.add_argument("--only"); p.add_argument("--out", default="out/test"); a = p.parse_args(); OUT = Path(a.out); OUT.mkdir(parents=True, exist_ok=True)
    for n in (a.only.split(",") if a.only else ALL):
        if n in ("packages", "features") and not a.key: print(f"SKIP  {n} (needs --key)"); continue
        try: ALL[n](a)
        except Exception as e: traceback.print_exc(); check(f"{n}: completed", False, e)
    bad = sum(not r["ok"] for r in RES); print(f"\n{len(RES) - bad} passed, {bad} failed"); sys.exit(bool(bad))
if __name__ == "__main__": main()
