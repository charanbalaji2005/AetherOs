//! Reading and writing BlackBox OS configuration.
//!
//! Lookup order is `/etc/blackbox` (administrator) over `/usr/share/blackbox/defaults`
//! (packaged). Writes are atomic: a crash leaves either the old or the new file.
use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

/// Replace `path` with `data` without ever exposing a partial file.
pub fn write_atomic(path: &Path, data: &[u8], mode: u32) -> Result<()> {
    let dir = path.parent().context("path has no parent")?;
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let name = path.file_name().context("path has no file name")?.to_string_lossy();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let write = || -> Result<()> {
        let mut f = OpenOptions::new().write(true).create(true).truncate(true).mode(mode).open(&tmp)?;
        if let Ok(old) = fs::metadata(path) {
            // Keep ownership when root rewrites someone else's file.
            let _ = std::os::unix::fs::fchown(&f, Some(old.uid()), Some(old.gid()));
        }
        f.write_all(data)?;
        f.sync_all()?;
        fs::rename(&tmp, path)?;
        File::open(dir)?.sync_all()?;
        Ok(())
    };
    write().inspect_err(|_| { let _ = fs::remove_file(&tmp); }).with_context(|| format!("writing {}", path.display()))
}

/// Hold an exclusive lock for as long as the returned file lives.
pub fn lock(path: &Path) -> Result<File> {
    if let Some(d) = path.parent() { fs::create_dir_all(d)?; }
    let f = OpenOptions::new().write(true).create(true).truncate(false).mode(0o644).open(path)
        .with_context(|| format!("opening lock {}", path.display()))?;
    rustix::fs::flock(&f, rustix::fs::FlockOperation::NonBlockingLockExclusive)
        .map_err(|_| anyhow::anyhow!("another BlackBox OS operation is already running"))?;
    Ok(f)
}

pub fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let s = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    toml::from_str(&s).with_context(|| format!("parsing {}", path.display()))
}

/// Load a config file, falling back to the packaged default, then `T::default()`.
/// A file that exists but does not parse is an error rather than silently ignored.
pub fn load<T: DeserializeOwned + Default>(root: &Path, name: &str) -> Result<T> {
    for base in ["etc/blackbox", "usr/share/blackbox/defaults"] {
        let p = root.join(base).join(name);
        if p.exists() { return read_toml(&p); }
    }
    Ok(T::default())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode { #[default] Auto, Lite, Balanced, Performance }

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Auto, Mode::Lite, Mode::Balanced, Mode::Performance];
    pub fn as_str(self) -> &'static str {
        match self { Mode::Auto => "auto", Mode::Lite => "lite", Mode::Balanced => "balanced", Mode::Performance => "performance" }
    }
}
impl std::str::FromStr for Mode {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        Mode::ALL.into_iter().find(|m| m.as_str() == s).with_context(|| format!("unknown profile \"{s}\" (use auto, lite, balanced or performance)"))
    }
}

/// `/etc/blackbox/performance.toml`
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Performance {
    pub schema: u32,
    pub mode: Mode,
    /// Step down when the CPU reaches this temperature (°C)...
    pub hot_celsius: f32,
    /// ...and step back up once it has cooled to this.
    pub cool_celsius: f32,
    /// Auto mode uses Lite at or below this charge.
    pub low_battery_percent: u8,
}
impl Default for Performance {
    fn default() -> Self { Performance { schema: 1, mode: Mode::Auto, hot_celsius: 90.0, cool_celsius: 75.0, low_battery_percent: 20 } }
}

/// `/etc/blackbox/blackbox.toml`
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct System {
    pub schema: u32,
    /// Look for updates once a day while on mains power. Nothing is installed automatically.
    pub check_updates: bool,
    /// Take a Btrfs snapshot before every package transaction.
    pub snapshot_before_transactions: bool,
    /// Automatic snapshots kept before the oldest is removed.
    pub keep_snapshots: usize,
    /// Opt-in only. BlackBox OS currently has no collection server, so nothing is sent either way.
    pub share_diagnostics: bool,
}
impl Default for System {
    fn default() -> Self { System { schema: 1, check_updates: true, snapshot_before_transactions: true, keep_snapshots: 10, share_diagnostics: false } }
}

pub fn save<T: Serialize>(root: &Path, name: &str, value: &T) -> Result<()> {
    write_atomic(&root.join("etc/blackbox").join(name), toml::to_string_pretty(value)?.as_bytes(), 0o644)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_and_errors() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(load::<Performance>(d.path(), "performance.toml").unwrap().mode, Mode::Auto);
        let p = Performance { mode: Mode::Lite, ..Default::default() };
        save(d.path(), "performance.toml", &p).unwrap();
        assert_eq!(load::<Performance>(d.path(), "performance.toml").unwrap().mode, Mode::Lite);
        fs::write(d.path().join("etc/blackbox/performance.toml"), "mode = 7").unwrap();
        assert!(load::<Performance>(d.path(), "performance.toml").is_err());
        assert_eq!(fs::read_dir(d.path().join("etc/blackbox")).unwrap().count(), 1, "no temporary files left");
    }
    #[test]
    fn lock_is_exclusive() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("l");
        let a = lock(&p).unwrap();
        assert!(lock(&p).is_err());
        drop(a);
        assert!(lock(&p).is_ok());
    }
}
