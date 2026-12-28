//! Which performance profile fits this machine right now, and what it changes.
use crate::config::{Mode, Performance};
use crate::hardware::Hardware;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level { Lite, Balanced, Performance }

impl Level {
    pub fn as_str(self) -> &'static str { match self { Level::Lite => "lite", Level::Balanced => "balanced", Level::Performance => "performance" } }
    pub fn title(self) -> &'static str { match self { Level::Lite => "BlackBox Lite", Level::Balanced => "BlackBox Balanced", Level::Performance => "BlackBox Performance" } }
    fn down(self) -> Level { if self == Level::Performance { Level::Balanced } else { Level::Lite } }
}

/// `/usr/share/blackbox/profiles/<level>.toml`; a file of the same name in
/// `/etc/blackbox/profiles.d` replaces it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// power-profiles-daemon profile: "power-saver", "balanced" or "performance".
    pub power_profile: String,
    /// Compressed swap size as a percentage of RAM, and its ceiling.
    pub zram_percent: u32,
    pub zram_max_mib: u64,
    pub swappiness: u32,
    pub animations: bool,
    /// cgroup weights (1-10000, default 100) for background services.
    pub background_cpu_weight: u32,
    pub background_io_weight: u32,
}

impl Tuning {
    pub fn load(root: &Path, level: Level) -> Result<Tuning> {
        let f = format!("{}.toml", level.as_str());
        let own = root.join("etc/blackbox/profiles.d").join(&f);
        let p = if own.exists() { own } else { root.join("usr/share/blackbox/profiles").join(&f) };
        let t: Tuning = crate::config::read_toml(&p)?;
        t.check().with_context(|| format!("in {}", p.display()))?;
        Ok(t)
    }
    fn check(&self) -> Result<()> {
        anyhow::ensure!(matches!(self.power_profile.as_str(), "power-saver" | "balanced" | "performance"), "unknown power_profile \"{}\"", self.power_profile);
        anyhow::ensure!(self.zram_percent <= 200, "zram_percent must be at most 200");
        anyhow::ensure!(self.swappiness <= 200, "swappiness must be at most 200");
        anyhow::ensure!((1..=10000).contains(&self.background_cpu_weight) && (1..=10000).contains(&self.background_io_weight), "weights must be 1-10000");
        Ok(())
    }
    pub fn zram_bytes(&self, ram: u64) -> u64 { (ram / 100 * self.zram_percent as u64).min(self.zram_max_mib << 20) }
}

/// The highest profile the hardware can sustain, with the reasons in plain words.
pub fn recommend(hw: &Hardware) -> (Level, Vec<String>) {
    let gib = hw.memory_gib();
    let mut why = Vec::new();
    if hw.hypervisor {
        // The computer outside looks after power and heat; here only the size matters.
        let level = if gib < 2.5 || hw.cpu.threads == 1 { Level::Lite } else { Level::Balanced };
        return (level, vec!["running in a virtual machine".into(), format!("{gib:.1} GiB of memory")]);
    }
    // Firmware and integrated graphics reserve part of the installed RAM.
    let mut level = if gib < 7.0 { Level::Lite } else if gib < 14.5 { Level::Balanced } else { Level::Performance };
    why.push(format!("{gib:.1} GiB of usable memory"));
    let mut cap = |to: Level, reason: String| if level > to { level = to; why.push(reason); };
    if hw.cpu.threads > 0 && hw.cpu.threads <= 2 { cap(Level::Lite, format!("only {} CPU threads", hw.cpu.threads)); }
    else if hw.cpu.threads > 0 && hw.cpu.threads <= 4 { cap(Level::Balanced, format!("{} CPU threads", hw.cpu.threads)); }
    let fixed: Vec<_> = hw.disks.iter().filter(|d| !d.removable && d.kind != "USB").collect();
    if !fixed.is_empty() && fixed.iter().all(|d| d.kind == "HDD") { cap(Level::Balanced, "a mechanical hard disk".into()); }
    if !hw.gpus.is_empty() && hw.gpus.iter().all(|g| g.driver.is_none()) { cap(Level::Lite, "no graphics driver is active".into()); }
    (level, why)
}

/// Changing conditions that auto mode reacts to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conditions { pub on_mains: Option<bool>, pub battery: Option<u8>, pub celsius: Option<f32>, pub was_hot: bool }

#[derive(Clone, Debug, PartialEq)]
pub struct Decision { pub level: Level, pub hot: bool, pub reason: String }

pub fn decide(cfg: &Performance, base: Level, c: Conditions) -> Decision {
    // Hysteresis: once hot, stay stepped down until properly cool.
    let hot = c.celsius.is_some_and(|t| if c.was_hot { t > cfg.cool_celsius } else { t >= cfg.hot_celsius });
    let manual = match cfg.mode { Mode::Auto => None, Mode::Lite => Some(Level::Lite), Mode::Balanced => Some(Level::Balanced), Mode::Performance => Some(Level::Performance) };
    if let Some(l) = manual {
        // The user's choice stands; heat is still handled so the machine is not cooked.
        return if hot && l == Level::Performance { Decision { level: l.down(), hot, reason: "Cooling down".into() } } else { Decision { level: l, hot, reason: "Chosen by you".into() } };
    }
    let mut level = base;
    let mut reason = "Best fit for this computer".to_string();
    if c.on_mains == Some(false) {
        if c.battery.is_some_and(|b| b <= cfg.low_battery_percent) { level = Level::Lite; reason = "Battery is low".into(); }
        else if level == Level::Performance { level = Level::Balanced; reason = "Running on battery".into(); }
    }
    if hot && level > Level::Lite { level = level.down(); reason = "Cooling down".into(); }
    Decision { level, hot, reason }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{Cpu, Disk};
    fn hw(gib: f64, threads: usize, disk: &str) -> Hardware {
        Hardware { memory_bytes: (gib * (1u64 << 30) as f64) as u64, cpu: Cpu { threads, ..Default::default() },
                   disks: vec![Disk { kind: disk.into(), bytes: 1, ..Default::default() }], ..Default::default() }
    }
    #[test]
    fn recommendations() {
        for (g, t, d, want) in [(3.7, 4, "SSD", Level::Lite), (7.6, 8, "NVMe", Level::Balanced), (15.3, 12, "NVMe", Level::Performance),
                                (31.0, 4, "SSD", Level::Balanced), (31.0, 16, "HDD", Level::Balanced), (15.5, 2, "SSD", Level::Lite)] {
            assert_eq!(recommend(&hw(g, t, d)).0, want, "{g} GiB, {t} threads, {d}");
        }
        for (g, t, want) in [(32.0, 16, Level::Balanced), (3.8, 4, Level::Balanced), (1.9, 2, Level::Lite)] {
            assert_eq!(recommend(&Hardware { hypervisor: true, ..hw(g, t, "SSD") }).0, want, "virtual machine with {g} GiB");
        }
    }
    #[test]
    fn auto_reacts() {
        let c = Performance::default();
        let d = |on, b, t, h| decide(&c, Level::Performance, Conditions { on_mains: on, battery: b, celsius: t, was_hot: h }).level;
        assert_eq!(d(None, None, None, false), Level::Performance);
        assert_eq!(d(Some(true), Some(10), Some(60.0), false), Level::Performance);
        assert_eq!(d(Some(false), Some(80), None, false), Level::Balanced);
        assert_eq!(d(Some(false), Some(15), None, false), Level::Lite);
        assert_eq!(d(Some(true), None, Some(95.0), false), Level::Balanced);
        assert_eq!(d(Some(true), None, Some(80.0), true), Level::Balanced, "stays down until cool");
        assert_eq!(d(Some(true), None, Some(80.0), false), Level::Performance);
        assert_eq!(d(Some(true), None, Some(70.0), true), Level::Performance);
    }
    #[test]
    fn manual_choice_wins() {
        let c = Performance { mode: Mode::Performance, ..Default::default() };
        let on_bat = Conditions { on_mains: Some(false), battery: Some(5), ..Default::default() };
        assert_eq!(decide(&c, Level::Lite, on_bat).level, Level::Performance);
        assert_eq!(decide(&c, Level::Lite, Conditions { celsius: Some(97.0), ..on_bat }).level, Level::Balanced);
    }
    #[test]
    fn shipped_profiles_are_valid() {
        let share = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/root");
        for l in [Level::Lite, Level::Balanced, Level::Performance] { Tuning::load(&share, l).unwrap(); }
    }
}
