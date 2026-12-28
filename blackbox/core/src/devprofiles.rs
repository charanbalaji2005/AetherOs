//! Optional developer environments (`blackbox setup <name>`).
use serde::Deserialize;
use std::path::Path;

/// `/usr/share/blackbox/developer/<id>.toml`
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DevProfile {
    #[serde(skip)]
    pub id: String,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub packages: Vec<String>,
    #[serde(default)]
    pub flatpaks: Vec<String>,
    /// Rough extra download done by the setup itself, shown before the user agrees.
    #[serde(default)]
    pub extra_download_mib: u64,
    /// Commands run as the user, never as root. Shown before the user agrees.
    #[serde(default)]
    pub user_commands: Vec<Vec<String>>,
    #[serde(default)]
    pub notes: String,
}

pub fn all(root: &Path) -> anyhow::Result<Vec<DevProfile>> {
    let dir = root.join("usr/share/blackbox/developer");
    let mut out = Vec::new();
    if !dir.is_dir() { return Ok(out); }
    for e in std::fs::read_dir(dir)?.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "toml") {
            let mut d: DevProfile = crate::config::read_toml(&p)?;
            d.id = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            out.push(d);
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}
