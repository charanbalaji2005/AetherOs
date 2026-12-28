//! The installation itself.
use crate::disks::{self, MIN_BYTES};
use crate::{Config, Filesystem, Target};
use blackbox_core::config::write_atomic;
use blackbox_core::snapshot::run;
use anyhow::{bail, ensure, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub type Report<'a> = &'a mut dyn FnMut(u32, &str);
const MNT: &str = "/run/blackbox/target";
const ESP: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
const LINUX: &str = "0fc63daf-8483-4772-8e79-3d69d8477de4";
const BIOS: &str = "21686148-6449-6e6f-744e-656564454649";

fn feed(cmd: &mut Command, input: &str) -> Result<()> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let mut c = cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().with_context(|| format!("starting {name}"))?;
    c.stdin.take().unwrap().write_all(input.as_bytes())?;
    let o = c.wait_with_output()?;
    ensure!(o.status.success(), "{name} failed: {}", String::from_utf8_lossy(&o.stderr).trim());
    Ok(())
}
fn part(disk: &str, n: u32) -> String { if disk.ends_with(|c: char| c.is_ascii_digit()) { format!("{disk}p{n}") } else { format!("{disk}{n}") } }
fn uuid(dev: &str) -> Result<String> { let u = run(Command::new("blkid").args(["-c", "/dev/null", "-s", "UUID", "-o", "value", dev]))?.trim().to_string(); ensure!(!u.is_empty(), "{dev} has no UUID"); Ok(u) }
fn chroot(args: &[&str]) -> Command { let mut c = Command::new("chroot"); c.arg(MNT).args(args).env("PATH", "/usr/bin").env("LC_ALL", "C.UTF-8"); c }

/// Unmounts and closes everything, on success and on every error path.
struct Mounts { points: Vec<PathBuf>, luks: bool }
impl Mounts {
    fn mount(&mut self, opts: &[&str], src: &str, at: &str) -> Result<()> {
        let p = Path::new(MNT).join(at);
        std::fs::create_dir_all(&p)?;
        run(Command::new("mount").args(opts).arg(src).arg(&p))?;
        self.points.push(p);
        Ok(())
    }
    fn close(&mut self) -> Result<()> {
        let mut err = None;
        while let Some(p) = self.points.pop() {
            if let Err(e) = run(Command::new("umount").arg("-R").arg(&p)) { let _ = run(Command::new("umount").arg("-Rl").arg(&p)); err.get_or_insert(e); }
        }
        if std::mem::take(&mut self.luks) { if let Err(e) = run(Command::new("cryptsetup").args(["close", "blackbox-root"])) { err.get_or_insert(e); } }
        err.map_or(Ok(()), Err)
    }
}
impl Drop for Mounts { fn drop(&mut self) { let _ = self.close(); } }

/// Mount the new system where only this process and its children can see it.
/// Otherwise every sandboxed service that starts during the installation takes a
/// copy of the mounts and keeps the disk busy after they are unmounted here.
fn private_mounts() -> Result<()> {
    use rustix::{mount::{mount_change, MountPropagationFlags as P}, thread::{unshare_unsafe, UnshareFlags}};
    // SAFETY: only the mount namespace changes; no file descriptors or memory are unshared.
    unsafe { unshare_unsafe(UnshareFlags::NEWNS)? };
    mount_change("/", P::DOWNSTREAM | P::REC)?;
    Ok(())
}

struct Parts { esp: Option<String>, format_esp: bool, boot: Option<String>, root: String }

pub fn install(c: &Config, source: &Path, report: Report) -> Result<()> {
    c.check()?;
    ensure!(rustix::process::geteuid().is_root(), "administrator rights are needed");
    private_mounts().context("preparing a private view of the disks")?;
    ensure!(source.join("usr/lib/os-release").exists(), "the system image was not found at {}", source.display());
    let uefi = Path::new("/sys/firmware/efi").is_dir();
    report(1, "Checking the disk");
    let mut disk = disks::find(c.target.path())?;
    if let Some(b) = &disk.blocked { bail!("{} cannot be used: {b}", disk.path); }
    if let Target::Shrink { partition, bytes, .. } = &c.target {
        ensure!(uefi, "installing beside another system needs UEFI");
        report(2, "Making room beside Windows");
        crate::shrink::shrink(&disk.path, partition, *bytes, disk.sector)?;
        disk = disks::find(c.target.path())?;
    }

    report(3, "Partitioning");
    // A separate, unencrypted /boot is needed only when the root is encrypted.
    let p = partition(c, &disk, uefi)?;
    let mut m = Mounts { points: vec![], luks: false };
    let (mut root, mut crypt) = (p.root.clone(), None);
    if let Some(pass) = &c.encryption_passphrase {
        report(5, "Encrypting the disk");
        feed(Command::new("cryptsetup").args(["luksFormat", "--type", "luks2", "--batch-mode", "--key-file", "-", &p.root]), pass)?;
        feed(Command::new("cryptsetup").args(["open", "--allow-discards", "--key-file", "-", &p.root, "blackbox-root"]), pass)?;
        m.luks = true;
        crypt = Some(uuid(&p.root)?);
        root = "/dev/mapper/blackbox-root".into();
    }

    report(8, "Creating filesystems");
    let mut fstab = String::from("# Created by the BlackBox OS installer. See fstab(5).\n");
    match c.filesystem {
        Filesystem::Btrfs => {
            run(Command::new("mkfs.btrfs").args(["-f", "-q", "-L", "BLACKBOX", &root]))?;
            let id = uuid(&root)?;
            m.mount(&["-o", "subvolid=5"], &root, "")?;
            let subs = [("@", "/"), ("@home", "/home"), ("@snapshots", "/.snapshots"), ("@log", "/var/log"), ("@cache", "/var/cache")];
            for (s, _) in subs { run(Command::new("btrfs").args(["subvolume", "create"]).arg(Path::new(MNT).join(s)))?; }
            m.close_one()?;
            for (s, at) in subs {
                m.mount(&["-o", &format!("subvol={s},compress=zstd:1,noatime")], &root, at.trim_start_matches('/'))?;
                fstab += &format!("UUID={id} {at} btrfs subvol=/{s},compress=zstd:1,noatime 0 0\n");
            }
        }
        Filesystem::Ext4 => {
            run(Command::new("mkfs.ext4").args(["-F", "-q", "-L", "BLACKBOX", &root]))?;
            m.mount(&["-o", "noatime"], &root, "")?;
            fstab += &format!("UUID={} / ext4 noatime 0 1\n", uuid(&root)?);
        }
    }
    if let Some(b) = &p.boot {
        run(Command::new("mkfs.ext4").args(["-F", "-q", "-L", "blackbox-boot", b]))?;
        m.mount(&[], b, "boot")?;
        fstab += &format!("UUID={} /boot ext4 noatime 0 2\n", uuid(b)?);
    }
    if let Some(e) = &p.esp {
        if p.format_esp { run(Command::new("mkfs.fat").args(["-F", "32", "-n", "BLACKBOXEFI", e]))?; }
        m.mount(&["-o", "umask=0077"], e, "boot/efi")?;
        fstab += &format!("UUID={} /boot/efi vfat umask=0077 0 2\n", uuid(e)?);
    }

    copy(source, report)?;

    report(80, "Configuring");
    let t = Path::new(MNT);
    if c.swap_mib > 0 {
        let f = match c.filesystem { Filesystem::Btrfs => { run(Command::new("btrfs").args(["subvolume", "create"]).arg(t.join("swap")))?; run(Command::new("btrfs").args(["filesystem", "mkswapfile", "--size", &format!("{}m", c.swap_mib)]).arg(t.join("swap/swapfile")))?; "/swap/swapfile" }
            Filesystem::Ext4 => { run(Command::new("fallocate").args(["-l", &format!("{}MiB", c.swap_mib)]).arg(t.join("swapfile")))?; run(Command::new("chmod").arg("600").arg(t.join("swapfile")))?; run(Command::new("mkswap").arg(t.join("swapfile")))?; "/swapfile" } };
        fstab += &format!("{f} none swap defaults,pri=10 0 0\n");
    }
    write_atomic(&t.join("etc/fstab"), fstab.as_bytes(), 0o644)?;
    if let Some(u) = &crypt { write_atomic(&t.join("etc/crypttab"), format!("blackbox-root UUID={u} none luks,discard\n").as_bytes(), 0o600)?; }
    configure(c, t, crypt.as_deref())?;

    for (o, s, at) in [("--rbind", "/dev", "dev"), ("--rbind", "/sys", "sys")] { m.mount(&[o, "--make-rslave"], s, at)?; }
    m.mount(&["-t", "proc"], "proc", "proc")?;
    m.mount(&["-t", "tmpfs"], "tmpfs", "run")?;

    report(84, "Creating your account");
    accounts(c, t)?;
    report(87, "Building the startup image");
    run(&mut chroot(&["/usr/lib/blackbox/kernel-hook", "--no-grub"]))?;
    report(94, "Installing the boot loader");
    bootloader(&disk.path, uefi, &c.target)?;

    report(97, "Checking the result");
    verify(c, t, uefi)?;
    rustix::fs::sync();
    m.close().context("the system was installed, but the disk could not be released cleanly")?;
    report(100, "BlackBox OS is installed");
    Ok(())
}

impl Mounts { fn close_one(&mut self) -> Result<()> { if let Some(p) = self.points.pop() { run(Command::new("umount").arg(p))?; } Ok(()) } }

fn partition(c: &Config, d: &disks::Disk, uefi: bool) -> Result<Parts> {
    let encrypted = c.encryption_passphrase.is_some();
    let mib = (1 << 20) / d.sector;
    match &c.target {
        Target::Disk { .. } => {
            let mut s = String::from("label: gpt\n");
            let mut n = 0;
            let mut add = |l: String| { s += &l; n += 1; part(&d.path, n) };
            let esp = if uefi { Some(add(format!("size=1GiB, type={ESP}, name=\"EFI System\"\n"))) } else { add(format!("size=1MiB, type={BIOS}, name=\"BIOS boot\"\n")); None };
            let boot = encrypted.then(|| add(format!("size=1GiB, type={LINUX}, name=\"BlackBox OS boot\"\n")));
            let root = add(format!("type={LINUX}, name=\"BlackBox OS\"\n"));
            run(Command::new("wipefs").args(["-a", "-f", &d.path]))?;
            feed(Command::new("sfdisk").args(["--wipe", "always", "--wipe-partitions", "always", &d.path]), &s)?;
            settle(&root)?;
            Ok(Parts { esp, format_esp: true, boot, root })
        }
        Target::Free { .. } | Target::Shrink { .. } => {
            ensure!(uefi, "installing beside another system needs UEFI");
            let (mut at, len) = d.gap.context("there is no free space on this disk")?;
            ensure!(len * d.sector >= MIN_BYTES, "the free space is smaller than the 20 GB needed");
            let end = at + len;
            let before: Vec<_> = d.partitions.iter().map(|p| p.path.clone()).collect();
            let old = d.partitions.iter().find(|p| p.esp && p.fstype.as_deref() == Some("vfat")).map(|p| p.path.clone());
            let mut s = String::new();
            let mut want = 0;
            for (on, ty, name) in [(old.is_none(), ESP, "EFI System"), (encrypted, LINUX, "BlackBox OS boot")] {
                if on { s += &format!("start={at}, size={}, type={ty}, name=\"{name}\"\n", 1024 * mib); at += 1024 * mib; want += 1; }
            }
            s += &format!("start={at}, size={}, type={LINUX}, name=\"BlackBox OS\"\n", end - at);
            want += 1;
            // --append never alters existing entries; the kernel is told about new ones only.
            feed(Command::new("sfdisk").args(["--append", "--no-reread", "--wipe-partitions", "always", &d.path]), &s)?;
            let _ = run(Command::new("partx").args(["-a", &d.path]));
            let _ = run(Command::new("udevadm").args(["settle", "--timeout=15"]));
            let after = disks::find(&d.path)?;
            let mut new: Vec<_> = after.partitions.into_iter().map(|p| p.path).filter(|p| !before.contains(p)).collect();
            ensure!(new.len() == want && before.iter().all(|b| disks::find(&d.path).is_ok_and(|x| x.partitions.iter().any(|p| p.path == *b))), "the partition table did not end up as expected");
            let root = new.pop().unwrap();
            let boot = if encrypted { new.pop() } else { None };
            let made = new.pop();
            Ok(Parts { format_esp: old.is_none(), esp: old.or(made), boot, root })
        }
    }
}

fn settle(dev: &str) -> Result<()> {
    let _ = run(Command::new("udevadm").args(["settle", "--timeout=15"]));
    for _ in 0..50 { if Path::new(dev).exists() { return Ok(()); } std::thread::sleep(std::time::Duration::from_millis(200)); }
    bail!("{dev} did not appear after partitioning")
}

fn copy(source: &Path, report: Report) -> Result<()> {
    report(10, "Copying BlackBox OS");
    let mut c = Command::new("rsync").args(["-aHAXx", "--numeric-ids", "--info=progress2", "--no-inc-recursive", "--exclude=/etc/fstab", "--exclude=/etc/machine-id", "--exclude=/home/live", "--exclude=/etc/gdm/custom.conf",
        "--exclude=/proc/*", "--exclude=/sys/*", "--exclude=/dev/*", "--exclude=/run/*", "--exclude=/tmp/*"]).arg(format!("{}/", source.display())).arg(format!("{MNT}/")).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("starting rsync")?;
    let mut out = std::io::BufReader::new(c.stdout.take().unwrap());
    let mut buf = Vec::new();
    // rsync redraws one line with carriage returns.
    while std::io::BufRead::read_until(&mut out, b'\r', &mut buf)? > 0 {
        if let Some(p) = String::from_utf8_lossy(&buf).split_whitespace().find_map(|w| w.strip_suffix('%')?.parse::<u32>().ok()) { report(10 + p * 69 / 100, "Copying BlackBox OS"); }
        buf.clear();
    }
    let o = c.wait_with_output()?;
    ensure!(o.status.success(), "copying failed: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("unknown error"));
    for (d, m) in [("proc", 0o555), ("sys", 0o555), ("dev", 0o755), ("run", 0o755), ("tmp", 0o1777)] {
        let p = Path::new(MNT).join(d);
        std::fs::create_dir_all(&p)?;
        std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(m))?;
    }
    Ok(())
}

fn configure(c: &Config, t: &Path, crypt: Option<&str>) -> Result<()> {
    write_atomic(&t.join("etc/hostname"), format!("{}\n", c.hostname).as_bytes(), 0o644)?;
    write_atomic(&t.join("etc/hosts"), format!("127.0.0.1 localhost\n::1 localhost\n127.0.1.1 {}\n", c.hostname).as_bytes(), 0o644)?;
    write_atomic(&t.join("etc/locale.conf"), format!("LANG={}\n", c.locale).as_bytes(), 0o644)?;
    write_atomic(&t.join("etc/vconsole.conf"), format!("XKBLAYOUT={}\nXKBVARIANT={}\nKEYMAP={}\n", c.keyboard, c.keyboard_variant, console_keymap(t, &c.keyboard)).as_bytes(), 0o644)?;
    let zone = Path::new("/usr/share/zoneinfo").join(&c.timezone);
    ensure!(t.join(zone.strip_prefix("/")?).exists(), "unknown time zone {}", c.timezone);
    let lt = t.join("etc/localtime");
    let _ = std::fs::remove_file(&lt);
    std::os::unix::fs::symlink(Path::new("..").join(zone.strip_prefix("/")?), lt)?;
    // An empty machine-id is filled in on first boot, so every install is unique.
    write_atomic(&t.join("etc/machine-id"), b"", 0o444)?;
    // Desktop default for new accounts; each user can change it.
    let src = if c.keyboard_variant.is_empty() { c.keyboard.clone() } else { format!("{}+{}", c.keyboard, c.keyboard_variant) };
    write_atomic(&t.join("etc/dconf/db/local.d/10-installer"), format!("[org/gnome/desktop/input-sources]\nsources=[('xkb', '{src}')]\n").as_bytes(), 0o644)?;
    let mut cmd = String::from("quiet splash");
    if let Some(u) = crypt { cmd += &format!(" rd.luks.name={u}=blackbox-root rd.luks.options=discard"); }
    write_atomic(&t.join("etc/default/grub.d/10-installer.cfg"), format!("GRUB_CMDLINE_LINUX_DEFAULT=\"{cmd}\"\n").as_bytes(), 0o644)?;
    if c.autologin { write_atomic(&t.join("etc/gdm/custom.conf"), format!("[daemon]\nAutomaticLoginEnable=true\nAutomaticLogin={}\n", c.username).as_bytes(), 0o644)?; }
    else { write_atomic(&t.join("etc/gdm/custom.conf"), b"[daemon]\n", 0o644)?; }
    for live in ["etc/blackbox/live", "etc/polkit-1/rules.d/10-blackbox-live.rules", "etc/xdg/autostart/org.blackbox.Installer.desktop", "usr/share/applications/org.blackbox.Installer.desktop", "etc/sudoers.d/live"] { let _ = std::fs::remove_file(t.join(live)); }
    Ok(())
}

fn console_keymap(t: &Path, xkb: &str) -> String {
    let have = |n: &str| ["qwerty", "qwertz", "azerty", "."].iter().any(|d| t.join(format!("usr/share/kbd/keymaps/i386/{d}/{n}.map.gz")).exists());
    let guess = match xkb { "gb" => "uk", "de" => "de-latin1", x => x };
    if have(guess) { guess.into() } else { "us".into() }
}

fn accounts(c: &Config, t: &Path) -> Result<()> {
    // The live user must not exist on the installed system.
    if std::fs::read_to_string(t.join("etc/passwd"))?.lines().any(|l| l.starts_with("live:")) { run(&mut chroot(&["userdel", "live"]))?; }
    let _ = std::fs::remove_dir_all(t.join("home/live"));
    run(&mut chroot(&["useradd", "-m", "-c", &c.full_name, "-s", "/bin/bash", "-G", "wheel", &c.username]))?;
    // Password on stdin, hashed by PAM with the system's algorithm (yescrypt).
    feed(&mut chroot(&["chpasswd"]), &format!("{}:{}\n", c.username, c.password))?;
    run(&mut chroot(&["passwd", "-l", "root"]))?;
    // Absent on the text-mode image.
    if t.join("usr/bin/dconf").exists() { run(&mut chroot(&["dconf", "update"]))?; }
    Ok(())
}

fn bootloader(disk: &str, uefi: bool, target: &Target) -> Result<()> {
    if uefi {
        run(&mut chroot(&["grub-install", "--target=x86_64-efi", "--efi-directory=/boot/efi", "--bootloader-id=BlackBox", "--recheck"]))?;
        // The fallback path keeps machines that forget boot entries working, but it
        // must not replace another system's loader.
        if matches!(target, Target::Disk { .. }) || !Path::new(MNT).join("boot/efi/EFI/BOOT/BOOTX64.EFI").exists() {
            run(&mut chroot(&["grub-install", "--target=x86_64-efi", "--efi-directory=/boot/efi", "--removable", "--no-nvram"]))?;
        }
    } else { run(&mut chroot(&["grub-install", "--target=i386-pc", "--recheck", disk]))?; }
    run(&mut chroot(&["grub-mkconfig", "-o", "/boot/grub/grub.cfg"])).map(|_| ())
}

/// Refuse to report success unless the pieces needed to boot and log in exist.
fn verify(c: &Config, t: &Path, uefi: bool) -> Result<()> {
    let cfg = std::fs::read_to_string(t.join("boot/grub/grub.cfg")).context("the boot menu is missing")?;
    ensure!(cfg.contains("vmlinuz") && cfg.contains("initramfs"), "the boot menu has no BlackBox OS entry");
    // Without this the computer would never ask for the passphrase, and could not start.
    if c.encryption_passphrase.is_some() { ensure!(cfg.lines().filter(|l| l.trim_start().starts_with("linux ")).all(|l| l.contains("rd.luks.name=")), "the boot menu does not unlock the encrypted disk"); }
    let boot: Vec<_> = std::fs::read_dir(t.join("boot"))?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    ensure!(boot.iter().any(|f| f.starts_with("vmlinuz-")) && boot.iter().any(|f| f.starts_with("initramfs-")), "the kernel was not installed");
    if uefi { ensure!(t.join("boot/efi/EFI/BlackBox/grubx64.efi").exists(), "the boot loader was not installed"); }
    let shadow = std::fs::read_to_string(t.join("etc/shadow"))?;
    ensure!(shadow.lines().any(|l| l.starts_with(&format!("{}:$", c.username))), "your account has no password");
    ensure!(shadow.lines().any(|l| l.starts_with("root:!") || l.starts_with("root:*")), "the root account is not locked");
    ensure!(t.join("home").join(&c.username).is_dir(), "your home folder is missing");
    Ok(())
}
