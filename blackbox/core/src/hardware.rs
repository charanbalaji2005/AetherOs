//! Hardware facts read straight from procfs and sysfs.
//!
//! Anything that cannot be read is `None` or absent. Nothing is ever guessed, so
//! a missing sensor shows as "not available" rather than as a made-up number.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Cpu {
    pub model: Option<String>,
    pub vendor: Option<String>,
    pub cores: usize,
    pub threads: usize,
    pub max_mhz: Option<u32>,
    /// "Intel VT-x" / "AMD-V" when the CPU offers hardware virtualisation.
    pub virtualization: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Gpu {
    pub slot: String,
    pub vendor_id: u16,
    pub device_id: u16,
    pub vendor: String,
    pub name: Option<String>,
    pub driver: Option<String>,
    pub boot_display: bool,
    pub discrete: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Disk {
    pub name: String,
    pub model: Option<String>,
    pub bytes: u64,
    pub kind: String, // "NVMe", "SSD", "HDD", "USB", "SD card", "Virtual"
    pub removable: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Battery {
    pub name: String,
    pub percent: Option<u8>,
    pub status: Option<String>,
    /// Full charge as a share of the design capacity.
    pub health_percent: Option<u8>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Net { pub name: String, pub kind: String, pub driver: Option<String> }
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PciDevice { pub slot: String, pub vendor_id: u16, pub device_id: u16, pub class: u32, pub driver: Option<String>, pub name: Option<String> }

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Hardware {
    pub cpu: Cpu,
    pub memory_bytes: u64,
    pub gpus: Vec<Gpu>,
    pub disks: Vec<Disk>,
    pub batteries: Vec<Battery>,
    pub networks: Vec<Net>,
    pub bluetooth: bool,
    pub uefi: bool,
    pub secure_boot: Option<bool>,
    pub hypervisor: bool,
    pub product: Option<String>,
    pub undriven: Vec<PciDevice>,
}

fn text(p: impl AsRef<Path>) -> Option<String> {
    let s = fs::read_to_string(p).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}
fn num<T: std::str::FromStr>(p: impl AsRef<Path>) -> Option<T> { text(p)?.parse().ok() }
fn hex16(p: impl AsRef<Path>) -> Option<u32> { u32::from_str_radix(text(p)?.trim_start_matches("0x"), 16).ok() }
fn ls(p: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(p).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}
fn base(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into_owned() }
fn link(p: impl AsRef<Path>) -> Option<String> { fs::read_link(p).ok().map(|l| base(&l)) }

impl Hardware {
    pub fn detect() -> Hardware { Self::detect_in(Path::new("/")) }

    /// `root` lets tests supply a recorded machine.
    pub fn detect_in(root: &Path) -> Hardware {
        let pci = pci_devices(root);
        let names = PciNames::load(root, &pci);
        let cpuinfo = fs::read_to_string(root.join("proc/cpuinfo")).unwrap_or_default();
        Hardware {
            cpu: cpu(root, &cpuinfo),
            memory_bytes: meminfo(root).get("MemTotal").copied().unwrap_or(0) * 1024,
            gpus: gpus(root, &pci, &names),
            disks: disks(root),
            batteries: batteries(root),
            networks: networks(root),
            bluetooth: !ls(root.join("sys/class/bluetooth")).is_empty(),
            uefi: root.join("sys/firmware/efi").is_dir(),
            secure_boot: secure_boot(root),
            hypervisor: cpuinfo.lines().any(|l| l.starts_with("flags") && l.split_whitespace().any(|f| f == "hypervisor")),
            product: match (text(root.join("sys/class/dmi/id/sys_vendor")), text(root.join("sys/class/dmi/id/product_name"))) {
                (Some(v), Some(p)) if p.starts_with(&v) => Some(p),
                (Some(v), Some(p)) => Some(format!("{v} {p}")),
                (v, p) => v.or(p),
            },
            undriven: pci.into_iter().filter(|d| d.driver.is_none() && matches!(d.class >> 16, 0x02 | 0x03 | 0x04 | 0x01))
                .map(|mut d| { d.name = names.device(d.vendor_id, d.device_id); d }).collect(),
        }
    }
    pub fn memory_gib(&self) -> f64 { self.memory_bytes as f64 / (1u64 << 30) as f64 }
    pub fn hybrid_graphics(&self) -> bool { self.gpus.len() > 1 && self.gpus.iter().any(|g| g.discrete) && self.gpus.iter().any(|g| !g.discrete) }
}

/// `/proc/meminfo` in KiB.
pub fn meminfo(root: &Path) -> HashMap<String, u64> {
    fs::read_to_string(root.join("proc/meminfo")).unwrap_or_default().lines()
        .filter_map(|l| { let (k, v) = l.split_once(':')?; Some((k.to_string(), v.split_whitespace().next()?.parse().ok()?)) }).collect()
}

fn cpu(root: &Path, info: &str) -> Cpu {
    let field = |k: &str| info.lines().find_map(|l| { let (a, b) = l.split_once(':')?; (a.trim() == k).then(|| b.trim().to_string()) });
    let threads = info.lines().filter(|l| l.starts_with("processor")).count();
    let mut cores = std::collections::HashSet::new();
    let mut phys = String::new();
    for l in info.lines() {
        if let Some((k, v)) = l.split_once(':') {
            match k.trim() { "physical id" => phys = v.trim().into(), "core id" => { cores.insert((phys.clone(), v.trim().to_string())); } _ => {} }
        }
    }
    let flags = field("flags").unwrap_or_default();
    let has = |f: &str| flags.split_whitespace().any(|x| x == f);
    Cpu {
        model: field("model name").map(|m| m.replace("(R)", "").replace("(TM)", "").split_whitespace().collect::<Vec<_>>().join(" ")),
        vendor: field("vendor_id").map(|v| match v.as_str() { "GenuineIntel" => "Intel".into(), "AuthenticAMD" => "AMD".into(), _ => v }),
        cores: if cores.is_empty() { threads } else { cores.len() },
        threads,
        max_mhz: ls(root.join("sys/devices/system/cpu")).iter().filter_map(|p| num::<u32>(p.join("cpufreq/cpuinfo_max_freq"))).max().map(|k| k / 1000),
        virtualization: if has("vmx") { Some("Intel VT-x".into()) } else if has("svm") { Some("AMD-V".into()) } else { None },
    }
}

fn pci_devices(root: &Path) -> Vec<PciDevice> {
    ls(root.join("sys/bus/pci/devices")).iter().filter_map(|p| Some(PciDevice {
        slot: base(p),
        vendor_id: hex16(p.join("vendor"))? as u16,
        device_id: hex16(p.join("device"))? as u16,
        class: hex16(p.join("class"))?,
        driver: link(p.join("driver")),
        name: None,
    })).collect()
}

struct PciNames(HashMap<(u16, u16), String>);
impl PciNames {
    fn load(root: &Path, want: &[PciDevice]) -> Self {
        let mut out = HashMap::new();
        let Ok(raw) = fs::read(root.join("usr/share/hwdata/pci.ids")) else { return Self(out) };
        let mut vendor = 0u16;
        for l in String::from_utf8_lossy(&raw).lines() {
            if l.starts_with('#') || l.starts_with("\t\t") { continue; }
            if l.starts_with('C') { break; } // device classes follow
            let (dev, l) = match l.strip_prefix('\t') { Some(r) => (true, r), None => (false, l) };
            let Some((id, name)) = l.split_once("  ") else { continue };
            let Ok(id) = u16::from_str_radix(id, 16) else { continue };
            if !dev { vendor = id } else if want.iter().any(|d| d.vendor_id == vendor && d.device_id == id) { out.insert((vendor, id), name.to_string()); }
        }
        Self(out)
    }
    fn device(&self, v: u16, d: u16) -> Option<String> { self.0.get(&(v, d)).cloned() }
}

fn gpus(root: &Path, pci: &[PciDevice], names: &PciNames) -> Vec<Gpu> {
    pci.iter().filter(|d| d.class >> 16 == 0x03).map(|d| {
        let p = root.join("sys/bus/pci/devices").join(&d.slot);
        let vendor = match d.vendor_id { 0x8086 => "Intel", 0x1002 => "AMD", 0x10de => "NVIDIA", 0x1af4 => "VirtIO", 0x15ad => "VMware", 0x80ee => "VirtualBox", 0x1234 => "QEMU", 0x1b36 => "Red Hat", _ => "Unknown" };
        // Integrated GPUs sit on the root bus; discrete ones are behind a PCIe port.
        // AMD APUs are also behind a port, so use dedicated memory when it is known.
        let vram = num::<u64>(p.join("mem_info_vram_total"));
        let discrete = match d.vendor_id {
            0x10de => true,
            0x8086 => !d.slot.starts_with("0000:00:"),
            0x1002 => vram.is_some_and(|v| v >= 3 << 30) || (vram.is_none() && !d.slot.starts_with("0000:00:") && num::<u8>(p.join("boot_vga")) != Some(1)),
            _ => false,
        };
        Gpu { slot: d.slot.clone(), vendor_id: d.vendor_id, device_id: d.device_id, vendor: vendor.into(), name: names.device(d.vendor_id, d.device_id),
              driver: d.driver.clone(), boot_display: num::<u8>(p.join("boot_vga")) == Some(1), discrete }
    }).collect()
}

fn disks(root: &Path) -> Vec<Disk> {
    ls(root.join("sys/block")).iter().filter_map(|p| {
        let name = base(p);
        if ["loop", "ram", "zram", "dm-", "sr", "md", "fd", "nbd"].iter().any(|x| name.starts_with(x)) { return None; }
        let bytes = num::<u64>(p.join("size"))? * 512;
        if bytes == 0 { return None; }
        let path = fs::read_link(p).unwrap_or_default().to_string_lossy().into_owned();
        let kind = if name.starts_with("nvme") { "NVMe" } else if name.starts_with("mmcblk") { "SD card" } else if path.contains("/usb") { "USB" }
                   else if name.starts_with("vd") { "Virtual" } else if num::<u8>(p.join("queue/rotational")) == Some(1) { "HDD" } else { "SSD" };
        Some(Disk { model: text(p.join("device/model")), bytes, kind: kind.into(), removable: num::<u8>(p.join("removable")) == Some(1), name })
    }).collect()
}

pub fn batteries(root: &Path) -> Vec<Battery> {
    ls(root.join("sys/class/power_supply")).iter()
        // `scope` marks batteries inside mice, headsets and so on.
        .filter(|p| text(p.join("type")).as_deref() == Some("Battery") && text(p.join("scope")).as_deref() != Some("Device"))
        .map(|p| {
            let pick = |a: &str, b: &str| num::<f64>(p.join(a)).or_else(|| num::<f64>(p.join(b)));
            let health = pick("energy_full", "charge_full").zip(pick("energy_full_design", "charge_full_design"))
                .filter(|(_, d)| *d > 0.0).map(|(f, d)| (f / d * 100.0).round().clamp(0.0, 100.0) as u8);
            Battery { name: base(p), percent: num::<u8>(p.join("capacity")).map(|c| c.min(100)), status: text(p.join("status")), health_percent: health }
        }).collect()
}

/// `Some(true)` on mains, `Some(false)` on battery, `None` if the machine has no battery.
pub fn on_mains(root: &Path) -> Option<bool> {
    let bats = batteries(root);
    if bats.is_empty() { return None; }
    let online: Vec<bool> = ls(root.join("sys/class/power_supply")).iter()
        .filter(|p| matches!(text(p.join("type")).as_deref(), Some("Mains" | "USB")))
        .filter_map(|p| num::<u8>(p.join("online")).map(|v| v == 1)).collect();
    if online.is_empty() { return Some(bats.iter().all(|b| b.status.as_deref() != Some("Discharging"))); }
    Some(online.into_iter().any(|x| x))
}

fn networks(root: &Path) -> Vec<Net> {
    ls(root.join("sys/class/net")).iter().filter(|p| p.join("device").exists()).map(|p| Net {
        kind: if p.join("wireless").exists() || p.join("phy80211").exists() { "Wi-Fi" } else { "Ethernet" }.into(),
        driver: link(p.join("device/driver")), name: base(p) }).collect()
}

fn secure_boot(root: &Path) -> Option<bool> {
    let b = fs::read(root.join("sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c")).ok()?;
    b.last().map(|v| *v == 1) // four attribute bytes, then the value
}

/// CPU package temperature in °C, or `None` when no CPU sensor exists.
pub fn cpu_temperature(root: &Path) -> Option<f32> {
    let mut best: Option<f32> = None;
    for h in ls(root.join("sys/class/hwmon")) {
        if !matches!(text(h.join("name")).as_deref(), Some("coretemp" | "k10temp" | "zenpower" | "cpu_thermal")) { continue; }
        for f in ls(&h) {
            let n = base(&f);
            if n.starts_with("temp") && n.ends_with("_input") {
                if let Some(v) = num::<f32>(&f) { best = Some(best.map_or(v, |b| b.max(v))); }
            }
        }
    }
    if best.is_none() {
        for z in ls(root.join("sys/class/thermal")) {
            if text(z.join("type")).as_deref() == Some("x86_pkg_temp") { best = num(z.join("temp")); }
        }
    }
    best.map(|m| m / 1000.0)
}

/// Share of time in the last 10 s that some task was stalled on `what` ("cpu", "memory", "io").
pub fn pressure(root: &Path, what: &str) -> Option<f32> {
    fs::read_to_string(root.join("proc/pressure").join(what)).ok()?.lines().find(|l| l.starts_with("some"))?
        .split_whitespace().find_map(|w| w.strip_prefix("avg10="))?.parse().ok()
}

/// (busy, total) jiffies; sample twice and compare for a usage figure.
pub fn cpu_jiffies(root: &Path) -> Option<(u64, u64)> {
    let s = fs::read_to_string(root.join("proc/stat")).ok()?;
    let v: Vec<u64> = s.lines().next()?.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
    if v.len() < 8 { return None; }
    let total: u64 = v[..8].iter().sum();
    Some((total - v[3] - v[4], total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    fn put(r: &Path, p: &str, s: &str) { let p = r.join(p); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap(); }

    #[test]
    fn empty_machine_reports_nothing() {
        let d = tempfile::tempdir().unwrap();
        let h = Hardware::detect_in(d.path());
        assert_eq!(h, Hardware::default());
        assert_eq!(cpu_temperature(d.path()), None);
        assert_eq!(on_mains(d.path()), None);
        assert_eq!(pressure(d.path(), "memory"), None);
    }
    #[test]
    fn hybrid_laptop() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        put(r, "proc/cpuinfo", "processor : 0\nvendor_id : GenuineIntel\nmodel name : 12th Gen Intel(R) Core(TM) i5-12500H\nphysical id : 0\ncore id : 0\nflags : fpu vmx\n\nprocessor : 1\nphysical id : 0\ncore id : 0\n");
        put(r, "proc/meminfo", "MemTotal:       16166476 kB\nMemAvailable:    9000000 kB\n");
        for (slot, v, dv, drv) in [("0000:00:02.0", "0x8086", "0x46a6", "i915"), ("0000:01:00.0", "0x10de", "0x25a2", "nouveau")] {
            let b = format!("sys/bus/pci/devices/{slot}");
            put(r, &format!("{b}/vendor"), v); put(r, &format!("{b}/device"), dv); put(r, &format!("{b}/class"), "0x030000");
            symlink(format!("/x/{drv}"), r.join(&b).join("driver")).unwrap();
        }
        put(r, "sys/bus/pci/devices/0000:02:00.0/vendor", "0x14c3"); put(r, "sys/bus/pci/devices/0000:02:00.0/device", "0x7961"); put(r, "sys/bus/pci/devices/0000:02:00.0/class", "0x028000");
        put(r, "usr/share/hwdata/pci.ids", "# x\n10de  NVIDIA Corporation\n\t25a2  GA107M [GeForce RTX 3050 Mobile]\n\t\t1043 1234  sub\n14c3  MEDIATEK Corp.\n\t7961  MT7921 802.11ax\nC 00  Unclassified\n\t25a2  wrong\n");
        put(r, "sys/class/power_supply/BAT0/type", "Battery"); put(r, "sys/class/power_supply/BAT0/capacity", "81"); put(r, "sys/class/power_supply/BAT0/status", "Discharging");
        put(r, "sys/class/power_supply/BAT0/energy_full", "45000000"); put(r, "sys/class/power_supply/BAT0/energy_full_design", "50000000");
        put(r, "sys/class/power_supply/mouse/type", "Battery"); put(r, "sys/class/power_supply/mouse/scope", "Device");
        put(r, "sys/class/power_supply/AC/type", "Mains"); put(r, "sys/class/power_supply/AC/online", "0");
        put(r, "sys/class/hwmon/hwmon0/name", "coretemp"); put(r, "sys/class/hwmon/hwmon0/temp1_input", "61000"); put(r, "sys/class/hwmon/hwmon0/temp2_input", "58000");
        let h = Hardware::detect_in(r);
        assert_eq!(h.cpu.model.as_deref(), Some("12th Gen Intel Core i5-12500H"));
        assert_eq!((h.cpu.cores, h.cpu.threads), (1, 2));
        assert_eq!(h.cpu.virtualization.as_deref(), Some("Intel VT-x"));
        assert!(h.hybrid_graphics());
        assert_eq!(h.gpus[1].name.as_deref(), Some("GA107M [GeForce RTX 3050 Mobile]"));
        assert_eq!(h.batteries.len(), 1);
        assert_eq!(h.batteries[0].health_percent, Some(90));
        assert_eq!(on_mains(r), Some(false));
        assert_eq!(cpu_temperature(r), Some(61.0));
        assert_eq!(h.undriven.len(), 1);
        assert_eq!(h.undriven[0].name.as_deref(), Some("MT7921 802.11ax"));
    }
}
