//! Finding disks, the systems already on them, and free space.
use blackbox_core::snapshot::run;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

pub const MIN_BYTES: u64 = 20 << 30;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Partition { pub path: String, pub bytes: u64, pub fstype: Option<String>, pub label: Option<String>, pub mounted: bool, pub esp: bool }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Disk {
    pub path: String, pub model: String, pub bytes: u64, pub removable: bool,
    pub partitions: Vec<Partition>,
    /// Names of operating systems recognised on it.
    pub systems: Vec<String>,
    /// Largest unpartitioned gap: (first sector, sectors).
    pub gap: Option<(u64, u64)>,
    pub sector: u64,
    /// Room that could be made by shrinking Windows, when there is no free space.
    #[serde(default)]
    pub shrink: Option<crate::shrink::Shrink>,
    /// Why it cannot be used, if it cannot.
    pub blocked: Option<String>,
}
impl Disk { pub fn gap_bytes(&self) -> u64 { self.gap.map_or(0, |g| g.1 * self.sector) } }

pub fn list() -> Result<Vec<Disk>> {
    let j = run(Command::new("lsblk").args(["-Jbpo", "NAME,TYPE,SIZE,MODEL,RM,RO,FSTYPE,LABEL,MOUNTPOINTS,PARTTYPE,LOG-SEC"]))?;
    let mut v = parse(&serde_json::from_str(&j)?);
    for d in &mut v {
        if let Ok(t) = run(Command::new("sfdisk").args(["-J", &d.path])) { d.gap = gap(&serde_json::from_str(&t)?, d.bytes / d.sector); }
        d.systems = systems(d);
        // Only a GPT disk that is otherwise usable, and only its largest Windows partition.
        if d.gap.is_some() && d.gap_bytes() < MIN_BYTES || d.gap.is_none() && d.blocked.is_none() && !d.partitions.is_empty() {
            if gpt(&d.path) && d.blocked.is_none() {
                d.shrink = d.partitions.iter().filter(|p| !p.mounted && p.fstype.as_deref() == Some("ntfs") && p.bytes > MIN_BYTES).max_by_key(|p| p.bytes).map(|p| crate::shrink::probe(&p.path, p.bytes));
            }
        }
    }
    Ok(v)
}

fn gpt(disk: &str) -> bool { run(Command::new("sfdisk").args(["-J", disk])).is_ok_and(|t| serde_json::from_str::<serde_json::Value>(&t).is_ok_and(|t| t["partitiontable"]["label"] == "gpt")) }

/// Keep a copy of the partition table where someone could find it if things go wrong.
pub fn keep_table(disk: &str, dump: &str) {
    let _ = std::fs::create_dir_all("/var/log/blackbox");
    let _ = std::fs::write(format!("/var/log/blackbox/partitions-{}.sfdisk", disk.rsplit('/').next().unwrap_or("disk")), dump);
}

fn parse(j: &serde_json::Value) -> Vec<Disk> {
    let s = |v: &serde_json::Value, k: &str| v[k].as_str().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    fn mounted(v: &serde_json::Value) -> bool {
        v["mountpoints"].as_array().is_some_and(|m| m.iter().any(|x| x.is_string())) || v["children"].as_array().is_some_and(|c| c.iter().any(mounted))
    }
    j["blockdevices"].as_array().into_iter().flatten().filter(|d| d["type"] == "disk" && !["/dev/zram", "/dev/fd", "/dev/ram", "/dev/loop"].iter().any(|p| d["name"].as_str().unwrap_or("").starts_with(p))).map(|d| {
        let partitions: Vec<_> = d["children"].as_array().into_iter().flatten().filter(|p| p["type"] == "part").map(|p| Partition {
            path: s(p, "name").unwrap_or_default(), bytes: p["size"].as_u64().unwrap_or(0), fstype: s(p, "fstype"), label: s(p, "label"), mounted: mounted(p),
            esp: p["parttype"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("c12a7328-f81f-11d2-ba4b-00a0c93ec93b")) }).collect();
        let bytes = d["size"].as_u64().unwrap_or(0);
        let blocked = if mounted(d) { Some("In use by the running system".to_string()) } else if d["ro"].as_bool() == Some(true) { Some("Read-only".into()) }
            else if bytes < MIN_BYTES { Some("Smaller than the 20 GB needed".into()) } else { None };
        Disk { path: s(d, "name").unwrap_or_default(), model: s(d, "model").unwrap_or_else(|| "Disk".into()), bytes, removable: d["rm"].as_bool() == Some(true), partitions, systems: vec![], gap: None, shrink: None, sector: d["log-sec"].as_u64().unwrap_or(512), blocked }
    }).collect()
}

/// Largest gap between partitions, aligned to 1 MiB.
fn gap(t: &serde_json::Value, sectors: u64) -> Option<(u64, u64)> {
    let t = &t["partitiontable"];
    if t["label"] != "gpt" { return None; }
    let sector = t["sectorsize"].as_u64().unwrap_or(512);
    let mib = (1 << 20) / sector;
    let last = t["lastlba"].as_u64().unwrap_or(sectors.saturating_sub(34));
    let mut used: Vec<(u64, u64)> = t["partitions"].as_array().into_iter().flatten().filter_map(|p| Some((p["start"].as_u64()?, p["start"].as_u64()? + p["size"].as_u64()?))).collect();
    used.sort_unstable();
    used.push((last + 1, last + 1));
    let (mut at, mut best) = (t["firstlba"].as_u64().unwrap_or(2048), None::<(u64, u64)>);
    for (a, b) in used {
        let start = at.div_ceil(mib) * mib;
        let len = a.saturating_sub(start) / mib * mib;
        if len > best.map_or(0, |x| x.1) { best = Some((start, len)); }
        at = at.max(b);
    }
    best
}

/// Look inside partitions, read-only, for operating systems.
fn systems(d: &Disk) -> Vec<String> {
    let mut out = Vec::new();
    let dir = std::path::Path::new("/run/blackbox/probe");
    if std::fs::create_dir_all(dir).is_err() { return out; }
    for p in d.partitions.iter().filter(|p| !p.mounted) {
        let Some(fs) = p.fstype.as_deref() else { continue };
        if fs == "BitLocker" { out.push("Windows (BitLocker)".into()); continue; }
        if fs == "crypto_LUKS" { out.push("An encrypted volume".into()); continue; }
        let (ty, opt) = match fs { "ntfs" => ("ntfs3", "ro"), "btrfs" => ("btrfs", "ro"), "ext4" | "ext3" | "ext2" => ("ext4", "ro,noload"), "xfs" => ("xfs", "ro,norecovery"), "apfs" => { out.push("macOS".into()); continue } _ => continue };
        if run(Command::new("mount").args(["-t", ty, "-o", opt, &p.path]).arg(dir)).is_err() { continue; }
        let name = if dir.join("Windows/System32").is_dir() { Some("Windows".into()) } else { [dir.to_path_buf(), dir.join("@")].iter().find_map(|r| blackbox_core::os_name(r)) };
        out.extend(name);
        let _ = run(Command::new("umount").arg(dir));
    }
    out.dedup();
    out
}

pub fn find(path: &str) -> Result<Disk> { list()?.into_iter().find(|d| d.path == path).with_context(|| format!("{path} is no longer connected")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_lsblk() {
        let j = serde_json::json!({"blockdevices": [
            {"name": "/dev/nvme0n1", "type": "disk", "size": 512110190592u64, "model": "Samsung SSD ", "rm": false, "ro": false, "log-sec": 512, "mountpoints": [null], "children": [
                {"name": "/dev/nvme0n1p1", "type": "part", "size": 104857600, "fstype": "vfat", "label": null, "mountpoints": [null], "parttype": "c12a7328-f81f-11d2-ba4b-00a0c93ec93b"}]},
            {"name": "/dev/sda", "type": "disk", "size": 32000000000u64, "model": null, "rm": true, "ro": false, "log-sec": 512, "mountpoints": [null], "children": [
                {"name": "/dev/sda1", "type": "part", "size": 100, "fstype": "crypto_LUKS", "mountpoints": [null], "children": [{"name": "/dev/mapper/x", "type": "crypt", "mountpoints": ["/"]}]}]},
            {"name": "/dev/sdb", "type": "disk", "size": 8000000000u64, "rm": false, "ro": false, "mountpoints": [null]},
            {"name": "/dev/loop0", "type": "loop", "size": 1, "mountpoints": ["/x"]}, {"name": "/dev/zram0", "type": "disk", "size": 1, "mountpoints": ["[SWAP]"]}]});
        let v = parse(&j);
        assert_eq!(v.len(), 3);
        assert_eq!((v[0].model.as_str(), &v[0].blocked, v[0].partitions[0].esp), ("Samsung SSD", &None, true));
        assert!(v[1].blocked.as_deref().unwrap().contains("In use"), "a disk whose encrypted volume is mounted is off limits");
        assert!(v[2].blocked.as_deref().unwrap().contains("Smaller"));
    }
    #[test]
    fn finds_largest_gap() {
        let t = serde_json::json!({"partitiontable": {"label": "gpt", "sectorsize": 512, "firstlba": 34, "lastlba": 1000000, "partitions": [{"start": 2048, "size": 100000}, {"start": 700000, "size": 50000}]}});
        assert_eq!(gap(&t, 1000034), Some((102400, 595968)));
        assert_eq!(gap(&serde_json::json!({"partitiontable": {"label": "dos"}}), 1000), None);
    }
}
