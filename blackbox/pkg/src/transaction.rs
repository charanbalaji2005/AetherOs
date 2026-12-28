//! Applying a set of package changes to the filesystem.
//!
//! 1. Unpack every new file next to its destination under a temporary name.
//! 2. Write a journal, then swap files into place, keeping the old ones.
//! 3. Commit the database, then delete the old files and the journal.
//!
//! If step 1 or 2 fails everything is put back. If the machine loses power, the
//! journal is replayed backwards on the next run (`recover`).
use crate::db::Db;
use crate::format::{open, Entry, Kind, Manifest};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File, Permissions};
use std::io::{Read, Write};
use std::os::unix::fs::{fchown, lchown, symlink, PermissionsExt};
use std::path::{Component, Path, PathBuf};

pub struct Install { pub archive: PathBuf, pub manifest: Manifest, pub explicit: bool }

#[derive(Default, Serialize, Deserialize)]
struct Journal { id: i64, /// (temporary name if a new file arrives, final path, backup name if an old file existed)
    swaps: Vec<(Option<String>, String, Option<String>)>, new_dirs: Vec<String> }

fn journal_path(root: &Path) -> PathBuf { root.join("var/lib/blackbox/journal.json") }
fn side(path: &str, tag: &str, id: i64) -> String {
    let (d, n) = path.rsplit_once('/').unwrap_or(("", path));
    // Long names would exceed NAME_MAX once decorated.
    let n = if n.len() > 180 { format!("{:x}", Sha256::digest(n.as_bytes()))[..40].to_string() } else { n.to_string() };
    if d.is_empty() { format!(".{n}.blackbox-{tag}-{id}") } else { format!("{d}/.{n}.blackbox-{tag}-{id}") }
}

/// Refuse to write through a symlinked directory that leaves the root.
fn check_parents(root: &Path, rel: &str) -> Result<()> {
    let mut p = root.to_path_buf();
    let parent = Path::new(rel).parent().unwrap_or(Path::new(""));
    for c in parent.components() {
        let Component::Normal(c) = c else { bail!("unsafe path {rel}") };
        p.push(c);
        if fs::symlink_metadata(&p).is_ok_and(|m| m.is_symlink()) {
            let real = fs::canonicalize(&p).with_context(|| format!("following {}", p.display()))?;
            ensure!(real.starts_with(fs::canonicalize(root)?), "{} points outside the system root", p.display());
        }
    }
    Ok(())
}

pub fn run(root: &Path, db: &mut Db, id: i64, remove: &BTreeSet<String>, install: Vec<Install>, progress: crate::Progress) -> Result<Vec<String>> {
    let mut j = Journal { id, ..Default::default() };
    let mut touched = Vec::new();
    // Database copies and new files are staged before anything visible changes.
    match stage(root, db, remove, &install, &mut j, &mut touched, progress) {
        Ok(()) => {}
        Err(e) => { undo(root, &j, false); let _ = db.finish(id, "failed"); return Err(e); }
    }
    let commit = (|| -> Result<()> {
        write_journal(root, &j)?;
        progress("install", "Switching to the new files", 90);
        for (new, dst, old) in &j.swaps {
            if let Some(o) = old { fs::rename(root.join(dst), root.join(o)).with_context(|| format!("setting aside {dst}"))?; }
            if let Some(n) = new { fs::rename(root.join(n), root.join(dst)).with_context(|| format!("installing {dst}"))?; }
        }
        rustix::fs::sync();
        let rows: Vec<_> = install.iter().map(|i| (i.manifest.clone(), i.explicit, i.archive.file_name().unwrap_or_default().to_string_lossy().into_owned())).collect();
        db.apply(id, remove, &rows)
    })();
    if let Err(e) = commit {
        undo(root, &j, true);
        let _ = fs::remove_file(journal_path(root));
        let _ = db.finish(id, "failed");
        return Err(e.context("nothing was changed"));
    }
    for (_, _, old) in &j.swaps {
        if let Some(o) = old { let p = root.join(o); if fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) { let _ = fs::remove_dir_all(p); } else { let _ = fs::remove_file(p); } }
    }
    let _ = fs::remove_file(journal_path(root));
    remove_empty_dirs(root, db, &touched)?;
    Ok(touched)
}

fn write_journal(root: &Path, j: &Journal) -> Result<()> {
    blackbox_core::config::write_atomic(&journal_path(root), &serde_json::to_vec(j)?, 0o600)
}

/// Put things back. `swapped` says whether the swap phase may have started.
fn undo(root: &Path, j: &Journal, swapped: bool) {
    for (new, dst, old) in j.swaps.iter().rev() {
        let d = root.join(dst);
        if swapped {
            let new_gone = new.as_ref().is_none_or(|n| fs::symlink_metadata(root.join(n)).is_err());
            if let Some(o) = old {
                let o = root.join(o);
                if fs::symlink_metadata(&o).is_ok() {
                    if new.is_some() && new_gone && fs::symlink_metadata(&d).is_ok_and(|m| !m.is_dir()) { let _ = fs::remove_file(&d); }
                    let _ = fs::rename(&o, &d);
                }
            } else if new.is_some() && new_gone { let _ = fs::remove_file(&d); }
        }
        if let Some(n) = new { let _ = fs::remove_file(root.join(n)); }
    }
    for d in j.new_dirs.iter().rev() { let _ = fs::remove_dir(root.join(d)); }
}

/// Finish off a transaction that was cut short. Returns true if one was found.
pub fn recover(root: &Path, db: &Db) -> Result<bool> {
    let p = journal_path(root);
    let Ok(raw) = fs::read(&p) else {
        db.conn.execute("UPDATE transactions SET status = 'interrupted' WHERE status = 'running'", [])?;
        return Ok(false);
    };
    let j: Journal = serde_json::from_slice(&raw).context("reading the transaction journal")?;
    let status: Option<String> = db.conn.query_row("SELECT status FROM transactions WHERE id = ?1", [j.id], |r| r.get(0)).ok();
    if status.as_deref() == Some("done") {
        // The database had committed: only the clean-up is missing.
        for (_, _, old) in &j.swaps { if let Some(o) = old { let _ = fs::remove_file(root.join(o)); } }
    } else {
        undo(root, &j, true);
        db.finish(j.id, "interrupted")?;
    }
    rustix::fs::sync();
    fs::remove_file(&p)?;
    Ok(true)
}

fn stage(root: &Path, db: &Db, remove: &BTreeSet<String>, install: &[Install], j: &mut Journal, touched: &mut Vec<String>, progress: crate::Progress) -> Result<()> {
    let id = j.id;
    let incoming: HashSet<&str> = install.iter().map(|i| i.manifest.info.name.as_str()).collect();
    // Files of packages that are going away or being replaced.
    let mut leaving: HashMap<String, (Option<String>, bool)> = HashMap::new();
    for n in remove.iter().map(String::as_str).chain(incoming.iter().copied()) { leaving.extend(db.files(n)?); }
    let mut arriving: HashMap<&str, &str> = HashMap::new();
    for i in install {
        for f in i.manifest.files.iter().filter(|f| f.kind != Kind::Dir) {
            if let Some(other) = arriving.insert(&f.path, &i.manifest.info.name) { bail!("{} and {} both contain /{}", other, i.manifest.info.name, f.path); }
            if !leaving.contains_key(&f.path) {
                if let Some(o) = db.owner(&f.path)? { bail!("{} would overwrite /{}, which belongs to {o}", i.manifest.info.name, f.path); }
            }
        }
    }
    let total: u64 = install.iter().map(|i| i.manifest.info.installed_size).sum::<u64>().max(1);
    if let Ok(v) = rustix::fs::statvfs(root) {
        let free = v.f_bavail * v.f_frsize;
        ensure!(free > total + (64 << 20), "not enough disk space: {} MiB needed, {} MiB free", (total >> 20) + 64, free >> 20);
    }
    let mut done = 0u64;
    for i in install {
        let m = &i.manifest;
        progress("install", &format!("{} {}", m.info.name, m.info.version), (done * 90 / total) as u32);
        let by_path: HashMap<&str, &Entry> = m.files.iter().map(|f| (f.path.as_str(), f)).collect();
        let config: HashSet<&str> = m.config.iter().map(String::as_str).collect();
        let mut seen = 0usize;
        let mut ar = open(&i.archive)?;
        for (n, e) in ar.entries()?.enumerate() {
            let mut e = e?;
            if n == 0 { continue; } // the manifest
            let rel = e.path()?.to_str().context("file name is not UTF-8")?.trim_end_matches('/').to_string();
            let f = *by_path.get(rel.as_str()).with_context(|| format!("{}: /{rel} is not listed in its manifest", m.info.name))?;
            check_parents(root, &rel)?;
            seen += 1;
            let dst = root.join(&rel);
            if f.kind == Kind::Dir { make_dirs(root, &rel, Some(f), j)?; touched.push(rel); continue; }
            make_dirs(root, Path::new(&rel).parent().and_then(Path::to_str).unwrap_or(""), None, j)?;
            let tmp = side(&rel, "new", id);
            let old = fs::symlink_metadata(&dst).ok();
            ensure!(!old.as_ref().is_some_and(|o| o.is_dir()) || leaving.keys().any(|k| k == &rel) || is_empty(&dst), "/{rel} is a directory on this system but a file in {}", m.info.name);
            // Settings the user edited are kept; the new version lands beside them.
            let keep = f.kind == Kind::File && config.contains(rel.as_str()) && old.as_ref().is_some_and(|o| o.is_file()) && {
                let here = crate::format::sha256_file(&dst)?;
                match leaving.get(&rel) { Some((Some(was), _)) => here != *was && Some(&here) != f.sha256.as_ref() && Some(was) != f.sha256.as_ref(), _ => Some(&here) != f.sha256.as_ref() }
            };
            let unchanged_config = f.kind == Kind::File && config.contains(rel.as_str()) && old.is_some() && matches!(leaving.get(&rel), Some((Some(was), _)) if Some(was) == f.sha256.as_ref());
            j.swaps.push(if unchanged_config { (None, rel.clone(), None) }
                else if keep { let to = format!("{rel}.blackboxnew"); let o = fs::symlink_metadata(root.join(&to)).is_ok().then(|| side(&to, "old", id)); (Some(tmp.clone()), to, o) }
                else { (Some(tmp.clone()), rel.clone(), old.is_some().then(|| side(&rel, "old", id))) });
            if unchanged_config { continue; }
            let tp = root.join(&tmp);
            match f.kind {
                Kind::Link => { let _ = fs::remove_file(&tp); symlink(f.target.as_deref().unwrap_or_default(), &tp)?; let _ = lchown(&tp, Some(f.uid), Some(f.gid)); }
                _ => {
                    let mut out = File::create(&tp).with_context(|| format!("writing /{rel}"))?;
                    let mut h = Sha256::new();
                    let mut buf = vec![0u8; 1 << 16];
                    loop { let n = e.read(&mut buf)?; if n == 0 { break; } h.update(&buf[..n]); out.write_all(&buf[..n])?; done += n as u64; }
                    ensure!(Some(hex::encode(h.finalize())) == f.sha256, "/{rel} in {} is damaged", m.info.name);
                    // Ownership first: chown clears set-user-ID bits.
                    if rustix::process::geteuid().is_root() { fchown(&out, Some(f.uid), Some(f.gid))?; }
                    out.set_permissions(Permissions::from_mode(f.mode & 0o7777))?;
                }
            }
            touched.push(rel);
        }
        ensure!(seen == m.files.len(), "{}: the package is incomplete ({seen} of {} files)", m.info.name, m.files.len());
    }
    // Remove what no new package brings back. Edited settings are saved beside.
    for (path, (was, is_config)) in &leaving {
        if arriving.contains_key(path.as_str()) { continue; }
        let p = root.join(path);
        if fs::symlink_metadata(&p).is_err() { continue; }
        check_parents(root, path)?;
        if *is_config && was.as_ref().is_some_and(|w| crate::format::sha256_file(&p).is_ok_and(|h| h != *w)) {
            fs::copy(&p, root.join(format!("{path}.blackboxsave")))?;
        }
        j.swaps.push((None, path.clone(), Some(side(path, "old", id))));
        touched.push(path.clone());
    }
    for n in remove { touched.extend(db.dirs(n)?); }
    j.swaps.retain(|(n, _, o)| n.is_some() || o.is_some());
    Ok(())
}

fn is_empty(p: &Path) -> bool { fs::read_dir(p).is_ok_and(|mut d| d.next().is_none()) }

fn make_dirs(root: &Path, rel: &str, leaf: Option<&Entry>, j: &mut Journal) -> Result<()> {
    let mut cur = String::new();
    for c in rel.split('/').filter(|c| !c.is_empty()) {
        if !cur.is_empty() { cur.push('/'); }
        cur.push_str(c);
        let p = root.join(&cur);
        if p.is_dir() { continue; }
        fs::create_dir(&p).with_context(|| format!("creating /{cur}"))?;
        fs::set_permissions(&p, Permissions::from_mode(0o755))?;
        j.new_dirs.push(cur.clone());
    }
    if let Some(f) = leaf {
        let p = root.join(rel);
        if j.new_dirs.last().is_some_and(|d| d == rel) {
            if rustix::process::geteuid().is_root() { lchown(&p, Some(f.uid), Some(f.gid))?; }
            fs::set_permissions(&p, Permissions::from_mode(f.mode & 0o7777))?;
        }
    }
    Ok(())
}

fn remove_empty_dirs(root: &Path, db: &Db, touched: &[String]) -> Result<()> {
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for t in touched {
        let mut p = if root.join(t).is_dir() { Some(Path::new(t)) } else { Path::new(t).parent() };
        while let Some(d) = p { if d.as_os_str().is_empty() { break; } dirs.insert(d.to_string_lossy().into_owned()); p = d.parent(); }
    }
    for d in dirs.iter().rev() {
        let p = root.join(d);
        if fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) && is_empty(&p) && !db.dir_used(d)? && d.contains('/') { let _ = fs::remove_dir(p); }
    }
    Ok(())
}
