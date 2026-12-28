//! Btrfs system snapshots and rollback.
//!
//! Layout: `@` is `/`, `@snapshots` is `/.snapshots`, `@home`, `@log` and `@cache`
//! are separate. The package database lives in `@` with the files it describes, so
//! a rollback always restores both together. `/home` is never touched.
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const DIR: &str = "/.snapshots";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub id: u32,
    pub created: u64,
    pub description: String,
    /// Made by a package transaction, so it may be removed automatically.
    pub automatic: bool,
}

pub fn run(cmd: &mut Command) -> Result<String> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let o = cmd.output().with_context(|| format!("starting {name}"))?;
    if !o.status.success() { bail!("{name} failed: {}", String::from_utf8_lossy(&o.stderr).trim()); }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// True when `/` is the `@` subvolume and `/.snapshots` is mounted.
pub fn supported() -> bool {
    let Ok(m) = std::fs::read_to_string("/proc/self/mountinfo") else { return false };
    let find = |at: &str| m.lines().any(|l| {
        let f: Vec<_> = l.split(' ').collect();
        f.len() > 9 && f[4] == at && l.contains(" - btrfs ") && if at == "/" { f[3] == "/@" } else { f[3] == "/@snapshots" }
    });
    find("/") && find(DIR)
}

fn need() -> Result<()> { ensure!(supported(), "snapshots need a Btrfs installation made by the BlackBox OS installer"); Ok(()) }

pub fn list() -> Result<Vec<Snapshot>> {
    if !supported() { return Ok(vec![]); }
    let mut v: Vec<Snapshot> = std::fs::read_dir(DIR)?.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
        .filter(|s: &Snapshot| path(s.id).is_dir()).collect();
    v.sort_by_key(|s| s.id);
    Ok(v)
}

fn path(id: u32) -> PathBuf { Path::new(DIR).join(id.to_string()) }
fn meta(id: u32) -> PathBuf { Path::new(DIR).join(format!("{id}.json")) }

pub fn create(description: &str, automatic: bool) -> Result<Snapshot> {
    need()?;
    let id = std::fs::read_dir(DIR)?.flatten().filter_map(|e| e.path().file_stem()?.to_str()?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
    run(Command::new("btrfs").args(["subvolume", "snapshot", "-r", "/"]).arg(path(id)))?;
    let s = Snapshot { id, created: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(), description: description.chars().take(200).collect(), automatic };
    crate::config::write_atomic(&meta(id), &serde_json::to_vec_pretty(&s)?, 0o644)?;
    refresh_boot_menu();
    Ok(s)
}

pub fn delete(id: u32) -> Result<()> {
    need()?;
    ensure!(path(id).is_dir(), "there is no snapshot {id}");
    run(Command::new("btrfs").args(["subvolume", "delete"]).arg(path(id)))?;
    let _ = std::fs::remove_file(meta(id));
    refresh_boot_menu();
    Ok(())
}

/// Remove the oldest automatic snapshots beyond `keep`. Ones the user made stay.
pub fn prune(keep: usize) -> Result<()> {
    let auto: Vec<_> = list()?.into_iter().filter(|s| s.automatic).collect();
    for s in auto.iter().take(auto.len().saturating_sub(keep)) { delete(s.id)?; }
    Ok(())
}

/// Make snapshot `id` the system that starts on the next boot. The running system
/// is unaffected and is kept as a snapshot so that the rollback can be undone.
pub fn rollback(id: u32) -> Result<()> {
    need()?;
    ensure!(path(id).is_dir(), "there is no snapshot {id}");
    let undo = create(&format!("Before rolling back to snapshot {id}"), false)?;
    let dev = run(Command::new("findmnt").args(["-nvo", "SOURCE", "/"]))?.trim().to_string();
    let top = Path::new("/run/blackbox/btrfs");
    std::fs::create_dir_all(top)?;
    run(Command::new("mount").args(["-t", "btrfs", "-o", "subvolid=5", &dev]).arg(top))?;
    let swap = || -> Result<()> {
        ensure!(top.join("@").is_dir(), "the root subvolume @ was not found");
        let new = top.join("@new");
        if new.exists() { run(Command::new("btrfs").args(["subvolume", "delete"]).arg(&new))?; }
        run(Command::new("btrfs").args(["subvolume", "snapshot"]).arg(top.join("@snapshots").join(id.to_string())).arg(&new))?;
        // An older system may hold kernels that were never signed for Secure Boot.
        if Path::new("/usr/lib/blackbox/secureboot").exists() { run(Command::new("/usr/lib/blackbox/secureboot").arg("adopt").arg(&new))?; }
        let old = top.join(format!("@replaced-{}", undo.id));
        std::fs::rename(top.join("@"), &old)?;
        if let Err(e) = std::fs::rename(&new, top.join("@")) {
            std::fs::rename(&old, top.join("@")).context("restoring the original root")?;
            return Err(e.into());
        }
        run(Command::new("btrfs").args(["filesystem", "sync"]).arg(top))?;
        Ok(())
    };
    let r = swap();
    let _ = run(Command::new("umount").arg(top));
    r
}

/// Snapshots of everyone's home folders. They sit on the same disk, so they help
/// with a deleted or overwritten file and are not a backup.
pub mod home {
    use super::*;
    fn at(id: u32) -> PathBuf { Path::new(DIR).join(format!("home-{id}")) }
    fn note(id: u32) -> PathBuf { Path::new(DIR).join(format!("home-{id}.note")) }
    pub fn list() -> Result<Vec<(Snapshot, PathBuf)>> {
        if !supported() { return Ok(vec![]); }
        let mut v: Vec<_> = std::fs::read_dir(DIR)?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "note"))
            .filter_map(|e| serde_json::from_slice::<Snapshot>(&std::fs::read(e.path()).ok()?).ok())
            .filter(|s| at(s.id).is_dir()).map(|s| { let p = at(s.id); (s, p) }).collect();
        v.sort_by_key(|s| s.0.id);
        Ok(v)
    }
    pub fn create(description: &str) -> Result<(Snapshot, PathBuf)> {
        need()?;
        let id = list()?.last().map_or(0, |s| s.0.id) + 1;
        run(Command::new("btrfs").args(["subvolume", "snapshot", "-r", "/home"]).arg(at(id)))?;
        let s = Snapshot { id, created: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(), description: description.chars().take(200).collect(), automatic: false };
        crate::config::write_atomic(&note(id), &serde_json::to_vec_pretty(&s)?, 0o644)?;
        Ok((s, at(id)))
    }
    pub fn delete(id: u32) -> Result<()> {
        need()?;
        ensure!(at(id).is_dir(), "there is no home snapshot {id}");
        run(Command::new("btrfs").args(["subvolume", "delete"]).arg(at(id)))?;
        let _ = std::fs::remove_file(note(id));
        Ok(())
    }
}

/// Delete roots left behind by earlier rollbacks. Called at boot, when they are unused.
pub fn clean_replaced() -> Result<()> {
    need()?;
    let dev = run(Command::new("findmnt").args(["-nvo", "SOURCE", "/"]))?.trim().to_string();
    let top = Path::new("/run/blackbox/btrfs");
    std::fs::create_dir_all(top)?;
    run(Command::new("mount").args(["-t", "btrfs", "-o", "subvolid=5", &dev]).arg(top))?;
    let mut restored = false;
    for e in std::fs::read_dir(top)?.flatten() {
        if e.file_name().to_string_lossy().starts_with("@replaced-") {
            let _ = run(Command::new("btrfs").args(["subvolume", "delete", "-R"]).arg(e.path()));
            restored = true;
        }
    }
    let r = run(Command::new("umount").arg(top)).map(|_| ());
    // The restored system brought back its old boot menu, without the newer snapshots.
    if restored { refresh_boot_menu(); }
    r
}

fn refresh_boot_menu() {
    // The boot menu lists recent snapshots. A failure here must not fail the snapshot.
    if Path::new("/boot/grub/grub.cfg").exists() {
        if let Err(e) = run(Command::new("grub-mkconfig").args(["-o", "/boot/grub/grub.cfg"])) { eprintln!("warning: boot menu not updated: {e:#}"); }
    }
}
