//! Signed repositories.
//!
//! `index.json` lists every package with its SHA-256; `index.json.sig` is an
//! Ed25519 signature over the exact bytes. Signatures cannot be turned off. An
//! index older than the newest one seen is refused, so a mirror cannot serve
//! outdated packages with known holes.
use crate::format::{read_manifest, sha256_file, Info};
use blackbox_core::config::{read_toml, write_atomic};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub name: String,
    /// `https://...` or `file:///...`
    pub url: String,
    /// Path of the public key, relative to the system root.
    pub key: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Higher wins when two repositories offer the same package.
    #[serde(default)]
    pub priority: i32,
}
fn yes() -> bool { true }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Package {
    #[serde(flatten)]
    pub info: Info,
    pub filename: String,
    pub size: u64,
    pub sha256: String,
    #[serde(skip)]
    pub repo: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Index { pub format: u32, pub generated: u64, pub packages: Vec<Package> }

pub struct Repo { pub config: Config, pub index: Index }

pub fn configs(root: &Path) -> Result<Vec<Config>> {
    let mut files = std::collections::BTreeMap::new();
    for dir in ["usr/share/blackbox/repositories.d", "etc/blackbox/repositories.d"] {
        for e in std::fs::read_dir(root.join(dir)).into_iter().flatten().flatten() {
            if e.path().extension().is_some_and(|x| x == "toml") { files.insert(e.file_name(), e.path()); }
        }
    }
    let mut out = Vec::new();
    for p in files.values() {
        let c: Config = read_toml(p)?;
        ensure!(c.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !c.name.is_empty(), "{}: invalid repository name", p.display());
        ensure!(c.url.starts_with("https://") || c.url.starts_with("file://"), "{}: repository address must use https:// or file://", p.display());
        if c.enabled { out.push(c); }
    }
    Ok(out)
}

fn key(root: &Path, rel: &str) -> Result<VerifyingKey> {
    let p = root.join(rel.trim_start_matches('/'));
    let s = std::fs::read_to_string(&p).with_context(|| format!("reading key {}", p.display()))?;
    let b: [u8; 32] = B64.decode(s.trim())?.try_into().map_err(|_| anyhow::anyhow!("{} is not an Ed25519 public key", p.display()))?;
    Ok(VerifyingKey::from_bytes(&b)?)
}

fn verify(k: &VerifyingKey, data: &[u8], sig: &[u8]) -> Result<()> {
    let s: [u8; 64] = B64.decode(std::str::from_utf8(sig)?.trim())?.try_into().map_err(|_| anyhow::anyhow!("malformed signature"))?;
    k.verify_strict(data, &Signature::from_bytes(&s)).map_err(|_| anyhow::anyhow!("signature does not match: the repository may have been tampered with"))
}

fn cache(root: &Path, c: &Config) -> PathBuf { root.join("var/cache/blackbox/metadata").join(&c.name) }

/// Copy or download `url` to `dst`. Partial downloads resume.
pub fn fetch(url: &str, dst: &Path, max: Option<u64>) -> Result<()> {
    std::fs::create_dir_all(dst.parent().context("no parent")?)?;
    if let Some(p) = url.strip_prefix("file://") {
        std::fs::copy(p, dst).with_context(|| format!("copying {p}"))?;
        return Ok(());
    }
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--retry", "3", "--connect-timeout", "20", "--speed-limit", "500", "--speed-time", "60", "-C", "-"]);
    if let Some(m) = max { c.args(["--max-filesize", &m.to_string()]); }
    let o = c.arg("-o").arg(dst).arg("--").arg(url).output().context("starting curl")?;
    if !o.status.success() { bail!("could not download {url}: {}", String::from_utf8_lossy(&o.stderr).trim().trim_start_matches("curl: ")); }
    Ok(())
}

/// Download and verify one repository's index.
pub fn refresh(root: &Path, c: &Config) -> Result<Index> {
    let dir = cache(root, c);
    let (new, sig) = (dir.join("index.json.new"), dir.join("index.json.sig.new"));
    for f in [&new, &sig] { let _ = std::fs::remove_file(f); }
    let base = c.url.trim_end_matches('/');
    fetch(&format!("{base}/index.json"), &new, Some(256 << 20))?;
    fetch(&format!("{base}/index.json.sig"), &sig, Some(4096))?;
    let data = std::fs::read(&new)?;
    let ok = (|| {
        verify(&key(root, &c.key)?, &data, &std::fs::read(&sig)?)?;
        let ix = parse(&data)?;
        if let Ok(old) = load(root, c) {
            ensure!(ix.generated >= old.generated, "the server sent an older package list than the one already here");
        }
        Ok(ix)
    })();
    if ok.is_ok() {
        std::fs::rename(&sig, dir.join("index.json.sig"))?;
        std::fs::rename(&new, dir.join("index.json"))?;
    } else {
        for f in [&new, &sig] { let _ = std::fs::remove_file(f); }
    }
    ok.with_context(|| format!("repository \"{}\"", c.name))
}

fn parse(data: &[u8]) -> Result<Index> {
    let ix: Index = serde_json::from_slice(data)?;
    ensure!(ix.format == 1, "unsupported repository format {}", ix.format);
    for p in &ix.packages { ensure!(!p.filename.contains('/') && !p.filename.starts_with('.'), "unsafe file name {}", p.filename); }
    Ok(ix)
}

/// The cached index. Verified again on every load: the cache is not trusted.
pub fn load(root: &Path, c: &Config) -> Result<Index> {
    let dir = cache(root, c);
    let data = std::fs::read(dir.join("index.json"))?;
    verify(&key(root, &c.key)?, &data, &std::fs::read(dir.join("index.json.sig"))?)?;
    parse(&data)
}

pub fn load_all(root: &Path) -> Result<Vec<Repo>> {
    let mut out = Vec::new();
    for config in configs(root)? {
        match load(root, &config) {
            Ok(mut index) => {
                let n = out.len();
                for p in &mut index.packages { p.repo = n; }
                out.push(Repo { config, index });
            }
            Err(e) if e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) => {} // never refreshed
            Err(e) => return Err(e.context(format!("package list of \"{}\"", config.name))),
        }
    }
    Ok(out)
}

/// Return a verified local copy of a package, downloading it if needed.
pub fn obtain(root: &Path, repos: &[Repo], p: &Package) -> Result<PathBuf> {
    let dst = root.join("var/cache/blackbox/packages").join(&p.filename);
    let good = |f: &Path| f.metadata().is_ok_and(|m| m.len() == p.size) && sha256_file(f).is_ok_and(|h| h == p.sha256);
    if good(&dst) { return Ok(dst); }
    let _ = std::fs::remove_file(&dst);
    let part = dst.with_extension("part");
    fetch(&format!("{}/{}", repos[p.repo].config.url.trim_end_matches('/'), p.filename.replace('+', "%2B").replace(if repos[p.repo].config.url.starts_with("file:") { "%2B" } else { "\0" }, "+")), &part, Some(p.size))?;
    if !good(&part) {
        let _ = std::fs::remove_file(&part);
        bail!("{} is damaged or was altered: its checksum does not match the signed package list", p.filename);
    }
    std::fs::rename(&part, &dst)?;
    Ok(dst)
}

// --- publishing -------------------------------------------------------------
pub fn keygen(dir: &Path, name: &str) -> Result<()> {
    let k = SigningKey::generate(&mut rand_core::OsRng);
    let sec = dir.join(format!("{name}.key"));
    ensure!(!sec.exists(), "{} already exists", sec.display());
    write_atomic(&sec, format!("{}\n", B64.encode(k.to_bytes())).as_bytes(), 0o600)?;
    write_atomic(&dir.join(format!("{name}.pub")), format!("{}\n", B64.encode(k.verifying_key().to_bytes())).as_bytes(), 0o644)
}

pub fn publish(dir: &Path, secret: &Path) -> Result<usize> {
    let b: [u8; 32] = B64.decode(std::fs::read_to_string(secret)?.trim())?.try_into().map_err(|_| anyhow::anyhow!("not an Ed25519 secret key"))?;
    let k = SigningKey::from_bytes(&b);
    let mut packages = Vec::new();
    for e in std::fs::read_dir(dir)?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "apkg")) {
        let m = read_manifest(&e.path())?;
        packages.push(Package { info: m.info, filename: e.file_name().to_string_lossy().into_owned(), size: e.metadata()?.len(), sha256: sha256_file(&e.path())?, repo: 0 });
    }
    packages.sort_by(|a, b| a.filename.cmp(&b.filename));
    let n = packages.len();
    let data = serde_json::to_vec(&Index { format: 1, generated: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(), packages })?;
    write_atomic(&dir.join("index.json.sig"), format!("{}\n", B64.encode(k.sign(&data).to_bytes())).as_bytes(), 0o644)?;
    write_atomic(&dir.join("index.json"), &data, 0o644)?;
    Ok(n)
}
