//! The `.apkg` format: a zstd tar whose first member is `.AETHER/manifest.json`.
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path};

pub const FORMAT: u32 = 1;
pub const MANIFEST: &str = ".AETHER/manifest.json";

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind { File, Dir, Link }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub path: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub mode: u32,
    #[serde(default)]
    pub uid: u32,
    #[serde(default)]
    pub gid: u32,
    #[serde(default)]
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// What a repository index needs to know about a package.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Info {
    pub name: String,
    pub version: String,
    pub arch: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub depends: Vec<String>,
    #[serde(default)]
    pub provides: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub replaces: Vec<String>,
    #[serde(default)]
    pub installed_size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    #[serde(flatten)]
    pub info: Info,
    #[serde(default)]
    pub config: Vec<String>,
    pub files: Vec<Entry>,
}

/// A path is safe when it is relative and cannot climb out of the root.
pub fn safe_path(p: &str) -> bool {
    !p.is_empty() && !p.contains('\0') && Path::new(p).components().all(|c| matches!(c, Component::Normal(_)))
}

impl Manifest {
    pub fn check(&self) -> Result<()> {
        ensure!(self.format == FORMAT, "package format {} is not supported by this version of blackbox-pkg", self.format);
        let n = &self.info.name;
        ensure!(!n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || "+-._".contains(c)) && !n.starts_with(['.', '-']), "invalid package name \"{n}\"");
        for f in &self.files {
            ensure!(safe_path(&f.path), "{n}: unsafe path \"{}\"", f.path);
            match f.kind {
                Kind::File => ensure!(f.sha256.is_some(), "{n}: {} has no checksum", f.path),
                Kind::Link => ensure!(f.target.is_some(), "{n}: {} has no link target", f.path),
                Kind::Dir => {}
            }
        }
        Ok(())
    }
}

type Reader = tar::Archive<zstd::Decoder<'static, std::io::BufReader<File>>>;

pub fn open(path: &Path) -> Result<Reader> {
    Ok(tar::Archive::new(zstd::Decoder::new(File::open(path).with_context(|| format!("opening {}", path.display()))?)?))
}

pub fn read_manifest(path: &Path) -> Result<Manifest> {
    let mut ar = open(path)?;
    let mut first = ar.entries()?.next().context("empty package")??;
    if first.path()?.to_str() != Some(MANIFEST) { bail!("{} is not an BlackBox OS package", path.display()); }
    let mut s = String::new();
    first.by_ref().take(256 << 20).read_to_string(&mut s)?;
    let m: Manifest = serde_json::from_str(&s).with_context(|| format!("manifest of {}", path.display()))?;
    m.check()?;
    Ok(m)
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut h = Sha256::new();
    let mut b = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 { return Ok(hex::encode(h.finalize())); }
        h.update(&b[..n]);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn paths() {
        for ok in ["usr/bin/ls", "etc/a..b", "a"] { assert!(super::safe_path(ok), "{ok}"); }
        for bad in ["", "/etc/passwd", "../x", "usr/../../x", "./x", "a\0b"] { assert!(!super::safe_path(bad), "{bad:?}"); }
    }
}
