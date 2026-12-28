//! Applying a profile to the running system. Each step reports its own failure
//! and none of them stops the others.
use blackbox_core::hardware::meminfo;
use blackbox_core::profile::Tuning;
use blackbox_core::snapshot::run;
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;
use std::process::Command;

pub fn swappiness(t: &Tuning) -> Result<()> { fs::write("/proc/sys/vm/swappiness", t.swappiness.to_string()).context("setting swappiness") }

pub fn background(cpu: u32, io: u32) -> Result<()> {
    run(Command::new("systemctl").args(["set-property", "--runtime", "blackbox-background.slice", &format!("CPUWeight={cpu}"), &format!("IOWeight={io}")])).map(|_| ())
}

fn active_zram() -> bool { fs::read_to_string("/proc/swaps").is_ok_and(|s| s.lines().any(|l| l.starts_with("/dev/zram"))) }

/// Create compressed swap once per boot. Resizing a device that is in use would
/// mean pushing its contents back into RAM, so later profile changes leave it alone.
pub fn zram(t: &Tuning) -> Result<Option<u64>> {
    if active_zram() || t.zram_percent == 0 { return Ok(None); }
    let ram = meminfo(Path::new("/")).get("MemTotal").copied().context("reading memory size")? * 1024;
    add_zram(t.zram_bytes(ram)).map(Some)
}

fn add_zram(bytes: u64) -> Result<u64> {
    if !Path::new("/sys/class/zram-control").exists() { run(Command::new("modprobe").args(["zram", "num_devices=0"]))?; }
    let id = fs::read_to_string("/sys/class/zram-control/hot_add").context("adding a zram device")?;
    let id = id.trim();
    let sys = Path::new("/sys/block").join(format!("zram{id}"));
    let dev = format!("/dev/zram{id}");
    let go = || -> Result<()> {
        // zstd compresses best; the kernel's default is kept if it is missing.
        let _ = fs::write(sys.join("comp_algorithm"), "zstd");
        fs::write(sys.join("disksize"), bytes.to_string()).context("sizing zram")?;
        run(Command::new("mkswap").args(["-U", "clear", &dev]))?;
        run(Command::new("swapon").args(["--discard", "-p", "100", &dev]))?;
        Ok(())
    };
    go().inspect_err(|_| { let _ = fs::write("/sys/class/zram-control/hot_remove", id); })?;
    Ok(bytes)
}

/// Under sustained memory pressure with compressed swap nearly full, add a second,
/// smaller device - once.
pub fn relieve_memory(t: &Tuning) -> Result<bool> {
    let m = meminfo(Path::new("/"));
    let (total, free, ram) = (m.get("SwapTotal").copied().unwrap_or(0), m.get("SwapFree").copied().unwrap_or(0), m.get("MemTotal").copied().unwrap_or(0));
    let devices = fs::read_to_string("/proc/swaps").unwrap_or_default().lines().filter(|l| l.starts_with("/dev/zram")).count();
    if devices != 1 || t.zram_percent == 0 || total == 0 || free * 10 > total { return Ok(false); }
    add_zram(ram * 1024 / 4).map(|_| true)
}
