//! Making room beside Windows by shrinking its NTFS partition.
//!
//! Nothing is written until `ntfsresize` has rehearsed the whole operation, and the
//! partition table is put back if any later step does not end up as planned.
use crate::disks::MIN_BYTES;
use blackbox_core::snapshot::run;
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const MIB: u64 = 1 << 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Shrink {
    pub partition: String,
    pub now: u64,
    /// The most that can be given away while leaving Windows room to work.
    pub max_free: u64,
    /// Why it is not possible, if it is not.
    pub blocked: Option<String>,
}

/// What Windows keeps: what it uses now plus a tenth of the partition, 10 GiB at least.
fn give_away(now: u64, smallest: u64) -> u64 { now.saturating_sub(smallest + (now / 10).max(10 << 30)) / MIB * MIB }

fn smallest(info: &str) -> Option<u64> {
    info.lines().find_map(|l| l.strip_prefix("You might resize at ")).and_then(|r| r.split(' ').next()?.parse().ok())
}

/// Look at an unmounted NTFS partition. Reads only.
pub fn probe(partition: &str, bytes: u64) -> Shrink {
    let mut s = Shrink { partition: partition.into(), now: bytes, max_free: 0, blocked: None };
    if hibernated(partition) {
        s.blocked = Some("Windows is hibernated or uses Fast Startup. In Windows, turn Fast Startup off and choose Shut down, then try again.".into());
        return s;
    }
    match run(Command::new("ntfsresize").args(["--info", "--force", "--no-progress-bar", partition])) {
        Ok(o) => match smallest(&o) {
            Some(m) => s.max_free = give_away(bytes, m),
            None => s.blocked = Some("The space Windows uses could not be measured.".into()),
        },
        Err(_) => s.blocked = Some("Windows needs to check this disk first. In Windows, run \"chkdsk /f\", restart twice and shut down.".into()),
    }
    if s.blocked.is_none() && s.max_free < MIN_BYTES { s.blocked = Some("Windows does not have 20 GB to spare. Free some space in Windows first.".into()); }
    s
}

/// A hibernation file that starts with anything but zeros holds a suspended Windows.
fn hibernated(partition: &str) -> bool {
    let dir = Path::new("/run/blackbox/probe");
    if std::fs::create_dir_all(dir).is_err() || run(Command::new("mount").args(["-t", "ntfs3", "-o", "ro", partition]).arg(dir)).is_err() { return false; }
    let mut b = [0u8; 4];
    let r = std::fs::File::open(dir.join("hiberfil.sys")).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).is_ok() && !matches!(&b, [0, 0, 0, 0] | b"wake" | b"WAKE");
    let _ = run(Command::new("umount").arg(dir));
    r
}

fn feed(cmd: &mut Command, input: &str) -> Result<()> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let mut c = cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().with_context(|| format!("starting {name}"))?;
    c.stdin.take().unwrap().write_all(input.as_bytes())?;
    let o = c.wait_with_output()?;
    ensure!(o.status.success(), "{name} failed: {}", String::from_utf8_lossy(&o.stderr).trim());
    Ok(())
}

#[derive(Debug, PartialEq)]
struct Entry { node: String, start: u64, size: u64, rest: (String, String, String) }
fn table(disk: &str) -> Result<Vec<Entry>> { Ok(entries(&serde_json::from_str(&run(Command::new("sfdisk").args(["-J", disk]))?)?)) }
fn entries(t: &serde_json::Value) -> Vec<Entry> {
    let s = |p: &serde_json::Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    t["partitiontable"]["partitions"].as_array().into_iter().flatten().map(|p| Entry { node: s(p, "node"), start: p["start"].as_u64().unwrap_or(0), size: p["size"].as_u64().unwrap_or(0), rest: (s(p, "type"), s(p, "uuid"), s(p, "attrs")) }).collect()
}

/// Give `free` bytes at the end of `partition` back to the disk.
pub fn shrink(disk: &str, partition: &str, free: u64, sector: u64) -> Result<()> {
    let before = table(disk)?;
    let at = before.iter().position(|e| e.node == partition).with_context(|| format!("{partition} is not on {disk}"))?;
    let now = before[at].size * sector;
    let p = probe(partition, now);
    if let Some(b) = p.blocked { bail!("{b}"); }
    ensure!(free >= MIN_BYTES && free <= p.max_free, "Windows cannot give away that much space");
    let left = (now - free) / MIB * MIB;
    let size = left.to_string();
    let backup = run(Command::new("sfdisk").args(["-d", disk]))?;
    crate::disks::keep_table(disk, &backup);

    let resize = |extra: &[&str]| feed(Command::new("ntfsresize").args(["--force", "--force", "--no-progress-bar", "--size", &size]).args(extra).arg(partition), "y\n");
    resize(&["--no-action"]).context("the rehearsal failed, so Windows was not changed")?;
    resize(&[]).context("shrinking Windows did not finish. Start Windows and let it check the disk")?;

    let number = partition.trim_start_matches(disk).trim_start_matches('p');
    let cut = || -> Result<()> {
        feed(Command::new("sfdisk").args(["--no-reread", "--force", "-N", number, disk]), &format!(",{}\n", left / sector))?;
        let after = table(disk)?;
        ensure!(after.len() == before.len(), "a partition disappeared");
        for (i, (a, b)) in after.iter().zip(&before).enumerate() {
            let want = if i == at { left / sector } else { b.size };
            ensure!(a.node == b.node && a.start == b.start && a.rest == b.rest && a.size == want, "{} did not end up as planned", b.node);
        }
        Ok(())
    };
    if let Err(e) = cut() {
        // The smaller file system still fits in the old, larger partition.
        feed(Command::new("sfdisk").args(["--no-reread", "--force", disk]), &backup).context("the old partition table could not be put back")?;
        return Err(e.context("the partition table was put back as it was"));
    }
    let _ = run(Command::new("partx").args(["-u", disk]));
    let _ = run(Command::new("udevadm").args(["settle", "--timeout=15"]));
    run(Command::new("ntfsresize").args(["--info", "--force", "--no-progress-bar", partition])).context("Windows' file system could not be read after shrinking")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const G: u64 = 1 << 30;
    #[test]
    fn windows_keeps_room() {
        assert_eq!(give_away(500 * G, 100 * G), 350 * G);
        assert_eq!(give_away(60 * G, 30 * G), 20 * G, "never less than 10 GiB is left spare");
        assert_eq!(give_away(40 * G, 39 * G), 0);
    }
    #[test]
    fn reads_ntfsresize() {
        assert_eq!(smallest("Cluster size : 4096 bytes\nYou might resize at 22716997632 bytes or 22717 MB (freeing 9 MB).\nPlease make"), Some(22716997632));
        assert_eq!(smallest("ERROR: Volume is full"), None);
    }
    #[test]
    fn reads_table() {
        let t = serde_json::json!({"partitiontable": {"partitions": [{"node": "/dev/sda1", "start": 2048, "size": 100, "type": "T", "uuid": "U"}]}});
        assert_eq!(entries(&t), vec![Entry { node: "/dev/sda1".into(), start: 2048, size: 100, rest: ("T".into(), "U".into(), String::new()) }]);
    }
}
