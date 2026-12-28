//! End-to-end tests with real archives, signatures and a real root tree.
use blackbox_pkg::{repo, Manager};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

struct World { _d: tempfile::TempDir, root: PathBuf, repo: PathBuf, key: PathBuf }
fn quiet(_: &str, _: &str, _: u32) {}

/// (path, contents, mode); contents starting with "->" make a symlink.
type F<'a> = (&'a str, &'a str, u32);

fn pkg(dir: &Path, name: &str, ver: &str, deps: &[&str], prov: &[&str], config: &[&str], files: &[F]) -> PathBuf { build(dir, name, ver, deps, prov, config, files, false) }
fn build(dir: &Path, name: &str, ver: &str, deps: &[&str], prov: &[&str], config: &[&str], files: &[F], corrupt: bool) -> PathBuf {
    let ent: Vec<_> = files.iter().map(|(p, c, m)| match c.strip_prefix("->") {
        Some(t) => serde_json::json!({"path": p, "type": "link", "mode": 511, "target": t}),
        None => serde_json::json!({"path": p, "type": "file", "mode": m, "size": c.len(), "sha256": hex::encode(Sha256::digest(c.as_bytes()))}) }).collect();
    let man = serde_json::json!({"format": 1, "name": name, "version": ver, "arch": "x86_64", "summary": name, "depends": deps, "provides": prov, "config": config, "files": ent, "installed_size": 10}).to_string();
    let out = dir.join(format!("{name}-{ver}.x86_64.apkg"));
    let mut t = tar::Builder::new(zstd::Encoder::new(fs::File::create(&out).unwrap(), 1).unwrap());
    let mut add = |p: &str, d: &[u8], mode: u32| { let mut h = tar::Header::new_gnu(); h.set_size(d.len() as u64); h.set_mode(mode); t.append_data(&mut h, p, d).unwrap(); };
    add(".AETHER/manifest.json", man.as_bytes(), 0o644);
    for (p, c, m) in files { if !c.starts_with("->") { let d = if corrupt { c.replace('a', "b") } else { c.to_string() }; add(p, d.as_bytes(), *m); } }
    for (p, c, _) in files { if let Some(tgt) = c.strip_prefix("->") { let mut h = tar::Header::new_gnu(); h.set_entry_type(tar::EntryType::Symlink); h.set_size(0); t.append_link(&mut h, p, tgt).unwrap(); } }
    t.into_inner().unwrap().finish().unwrap().flush().unwrap();
    out
}
fn world() -> World {
    let d = tempfile::tempdir().unwrap();
    let (root, rp) = (d.path().join("root"), d.path().join("repo"));
    fs::create_dir_all(root.join("etc/blackbox/repositories.d")).unwrap();
    fs::create_dir_all(root.join("usr/share/blackbox/keys")).unwrap();
    fs::create_dir_all(&rp).unwrap();
    repo::keygen(d.path(), "k").unwrap();
    fs::copy(d.path().join("k.pub"), root.join("usr/share/blackbox/keys/k.pub")).unwrap();
    fs::write(root.join("etc/blackbox/repositories.d/main.toml"), format!("name = \"main\"\nurl = \"file://{}\"\nkey = \"/usr/share/blackbox/keys/k.pub\"\n", rp.display())).unwrap();
    World { root, repo: rp, key: d.path().join("k.key"), _d: d }
}
impl World {
    fn publish(&self) { repo::publish(&self.repo, &self.key).unwrap(); }
    fn open(&self) -> Manager { let mut m = Manager::open(&self.root, true).unwrap(); m.triggers = false; m }
    fn install(&self, n: &[&str]) -> anyhow::Result<()> { let mut m = self.open(); m.refresh(&mut quiet)?; let p = m.plan_install(&n.iter().map(|s| s.to_string()).collect::<Vec<_>>())?; m.commit(&p, "install", &mut quiet)?; Ok(()) }
    fn upgrade(&self) -> anyhow::Result<()> { let mut m = self.open(); m.refresh(&mut quiet)?; let p = m.plan_upgrade()?; m.commit(&p, "upgrade", &mut quiet)?; Ok(()) }
    fn read(&self, p: &str) -> Option<String> { fs::read_to_string(self.root.join(p)).ok() }
    fn leftovers(&self) -> Vec<String> {
        fn walk(d: &Path, o: &mut Vec<String>) { for e in fs::read_dir(d).unwrap().flatten() { let n = e.file_name().to_string_lossy().into_owned(); if n.contains(".blackbox-new-") || n.contains(".blackbox-old-") || n == "journal.json" { o.push(n) } if e.file_type().unwrap().is_dir() { walk(&e.path(), o) } } }
        let mut v = vec![]; walk(&self.root, &mut v); v
    }
}

#[test]
fn install_upgrade_undo_remove() {
    let w = world();
    pkg(&w.repo, "lib", "1.0-1", &[], &["so:l.1"], &[], &[("usr/lib/l.so.1", "v1", 0o755)]);
    pkg(&w.repo, "app", "1.0-1", &["so:l.1"], &[], &["etc/app.conf"], &[("usr/bin/app", "app1", 0o755), ("etc/app.conf", "a=1", 0o644), ("usr/bin/alias", "->app", 0), ("usr/share/app/old", "gone later", 0o644)]);
    w.publish();
    w.install(&["app"]).unwrap();
    assert_eq!(w.read("usr/lib/l.so.1").as_deref(), Some("v1"), "dependency installed");
    assert_eq!(fs::metadata(w.root.join("usr/bin/app")).unwrap().permissions().mode() & 0o777, 0o755);
    assert_eq!(fs::read_link(w.root.join("usr/bin/alias")).unwrap(), Path::new("app"));
    assert!(w.open().verify().unwrap().is_empty());
    assert_eq!(w.open().owner("/usr/bin/app").unwrap().as_deref(), Some("app"));

    fs::write(w.root.join("etc/app.conf"), "a=mine").unwrap();
    pkg(&w.repo, "app", "1.1-1", &["so:l.1"], &[], &["etc/app.conf"], &[("usr/bin/app", "app2", 0o755), ("etc/app.conf", "a=2", 0o644), ("usr/bin/alias", "->app", 0)]);
    w.publish();
    w.upgrade().unwrap();
    assert_eq!(w.read("usr/bin/app").as_deref(), Some("app2"));
    assert_eq!(w.read("etc/app.conf").as_deref(), Some("a=mine"), "edited settings are kept");
    assert_eq!(w.read("etc/app.conf.blackboxnew").as_deref(), Some("a=2"));
    assert!(!w.root.join("usr/share/app").exists(), "files and folders dropped by the new version are removed");
    assert_eq!(w.leftovers(), Vec::<String>::new());

    let mut m = w.open();
    let (_, p) = m.plan_undo(None).unwrap();
    m.commit(&p, "undo", &mut quiet).unwrap();
    drop(m);
    assert_eq!(w.read("usr/bin/app").as_deref(), Some("app1"));
    assert_eq!(w.read("usr/share/app/old").as_deref(), Some("gone later"));
    assert_eq!(w.read("etc/app.conf").as_deref(), Some("a=mine"));

    let mut m = w.open();
    assert!(m.plan_remove(&["lib".into()], false).unwrap_err().to_string().contains("still needed by app"));
    let p = m.plan_remove(&["app".into()], false).unwrap();
    assert_eq!(p.remove.len(), 2, "the unused library goes too");
    m.commit(&p, "remove", &mut quiet).unwrap();
    drop(m);
    assert!(w.read("usr/bin/app").is_none() && w.read("usr/lib/l.so.1").is_none());
    assert_eq!(w.read("etc/app.conf.blackboxsave").as_deref(), Some("a=mine"));
}

#[test]
fn damaged_or_forged_packages_change_nothing() {
    let w = world();
    build(&w.repo, "bad", "1-1", &[], &[], &[], &[("usr/bin/one", "fine", 0o755), ("usr/bin/two", "aaaa", 0o755)], true);
    w.publish();
    assert!(format!("{:#}", w.install(&["bad"]).unwrap_err()).contains("damaged"));
    assert!(w.read("usr/bin/one").is_none() && w.leftovers().is_empty());

    // Altered after signing.
    let f = pkg(&w.repo, "good", "1-1", &[], &[], &[], &[("usr/bin/good", "x", 0o755)]);
    w.publish();
    let mut b = fs::read(&f).unwrap(); let n = b.len(); b[n / 2] ^= 1; fs::write(&f, b).unwrap();
    assert!(format!("{:#}", w.install(&["good"]).unwrap_err()).contains("checksum does not match"));

    // Package list altered.
    let ix = w.repo.join("index.json");
    fs::write(&ix, fs::read_to_string(&ix).unwrap().replace("good", "evil")).unwrap();
    assert!(format!("{:#}", w.install(&["good"]).unwrap_err()).contains("signature does not match"));

    // Signed by someone else.
    repo::keygen(&w.repo, "other").unwrap();
    repo::publish(&w.repo, &w.repo.join("other.key")).unwrap();
    assert!(format!("{:#}", w.install(&["good"]).unwrap_err()).contains("signature does not match"));
}

#[test]
fn old_index_is_refused() {
    let w = world();
    pkg(&w.repo, "a", "1-1", &[], &[], &[], &[("usr/bin/a", "1", 0o755)]);
    w.publish();
    let old: Vec<_> = ["index.json", "index.json.sig"].iter().map(|f| fs::read(w.repo.join(f)).unwrap()).collect();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    w.publish();
    w.open().refresh(&mut quiet).unwrap();
    for (f, d) in ["index.json", "index.json.sig"].iter().zip(old) { fs::write(w.repo.join(f), d).unwrap(); }
    assert!(format!("{:#}", w.open().refresh(&mut quiet).unwrap_err()).contains("older package list"));
}

#[test]
fn file_conflicts_and_path_tricks_are_refused() {
    let w = world();
    pkg(&w.repo, "a", "1-1", &[], &[], &[], &[("usr/bin/x", "a", 0o755)]);
    pkg(&w.repo, "b", "1-1", &[], &[], &[], &[("usr/bin/x", "b", 0o755)]);
    w.publish();
    w.install(&["a"]).unwrap();
    assert!(w.install(&["b"]).unwrap_err().to_string().contains("belongs to a"));
    assert_eq!(w.read("usr/bin/x").as_deref(), Some("a"));
    // A symlink inside the root that points outside must not be written through.
    let outside = w.root.parent().unwrap().join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, w.root.join("opt")).unwrap();
    pkg(&w.repo, "c", "1-1", &[], &[], &[], &[("opt/evil", "e", 0o644)]);
    w.publish();
    assert!(format!("{:#}", w.install(&["c"]).unwrap_err()).contains("outside the system root"));
    assert!(!outside.join("evil").exists());
}

#[test]
fn power_loss_mid_transaction_is_undone() {
    let w = world();
    pkg(&w.repo, "a", "1-1", &[], &[], &[], &[("usr/bin/a", "old", 0o755), ("usr/bin/b", "old", 0o755)]);
    w.publish();
    w.install(&["a"]).unwrap();
    // Recreate the disk as it would be if power failed after the first of two swaps.
    let b = w.root.join("usr/bin");
    fs::rename(b.join("a"), b.join(".a.blackbox-old-9")).unwrap();
    fs::write(b.join("a"), "new").unwrap();
    fs::write(b.join(".b.blackbox-new-9"), "new").unwrap();
    fs::write(b.join("added"), "new").unwrap();
    fs::write(w.root.join("var/lib/blackbox/journal.json"), r#"{"id":9,"swaps":[["usr/bin/.a.blackbox-new-9","usr/bin/a","usr/bin/.a.blackbox-old-9"],["usr/bin/.added.blackbox-new-9","usr/bin/added",null],["usr/bin/.b.blackbox-new-9","usr/bin/b","usr/bin/.b.blackbox-old-9"]],"new_dirs":[]}"#).unwrap();
    let m = w.open();
    assert!(m.verify().unwrap().is_empty(), "{:?}", m.verify());
    assert_eq!((w.read("usr/bin/a").as_deref(), w.read("usr/bin/b").as_deref(), w.read("usr/bin/added")), (Some("old"), Some("old"), None));
    assert_eq!(w.leftovers(), Vec::<String>::new());
}

#[test]
fn damaged_database_is_detected_and_restored() {
    let w = world();
    pkg(&w.repo, "a", "1-1", &[], &[], &[], &[("usr/bin/a", "1", 0o755)]);
    pkg(&w.repo, "b", "1-1", &[], &[], &[], &[("usr/bin/b", "1", 0o755)]);
    w.publish();
    w.install(&["a"]).unwrap();
    w.install(&["b"]).unwrap();
    let db = w.root.join("var/lib/blackbox/packages.db");
    let mut raw = fs::read(&db).unwrap();
    for x in raw.iter_mut().skip(4096).take(8192) { *x = 0xAA; }
    fs::write(&db, raw).unwrap();
    assert!(Manager::open(&w.root, true).err().unwrap().to_string().contains("damaged"));
    blackbox_pkg::db::Db::restore_backup(&w.root).unwrap();
    assert!(w.open().owner("/usr/bin/a").unwrap().is_some());
}

#[test]
fn only_one_writer() {
    let w = world();
    let _a = w.open();
    assert!(Manager::open(&w.root, true).err().unwrap().to_string().contains("already running"));
    assert!(Manager::open(&w.root, false).is_ok(), "reading is still possible");
}
