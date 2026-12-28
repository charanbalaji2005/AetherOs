//! High-level operations used by the command line and the system service.
use crate::db::{Db, History};
use crate::format::{read_manifest, sha256_file, Info};
use crate::repo::{self, Repo};
use crate::resolver::{orphans, resolve, Candidate, Request, Selection, Source, Universe};
use crate::transaction::{self, Install};
use crate::Progress;
use blackbox_core::version::{compare, Dep};
use blackbox_core::{config, snapshot};
use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Manager { root: PathBuf, db: Db, repos: Vec<Repo>, _lock: Option<File>, pub triggers: bool }

#[derive(Clone, Debug, Default, Serialize)]
pub struct Plan {
    pub install: Vec<Step>,
    pub upgrade: Vec<Step>,
    pub remove: Vec<Step>,
    pub download_bytes: u64,
    pub size_change: i64,
    #[serde(skip)]
    chosen: Vec<(Source, bool)>,
    #[serde(skip)]
    gone: BTreeSet<String>,
    #[serde(skip)]
    locals: Vec<PathBuf>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Step { pub name: String, pub from: Option<String>, pub to: Option<String>, pub summary: String }

impl Plan { pub fn is_empty(&self) -> bool { self.install.is_empty() && self.upgrade.is_empty() && self.remove.is_empty() } }

#[derive(Clone, Debug, Serialize)]
pub struct Listing { #[serde(flatten)] pub info: Info, pub installed: Option<String>, pub available: Option<String>, pub download: u64 }

impl Manager {
    /// `write` takes the system-wide lock and repairs any interrupted transaction.
    pub fn open(root: &Path, write: bool) -> Result<Manager> {
        let lock = if write {
            ensure!(rustix::process::geteuid().is_root() || root != Path::new("/"), "administrator rights are needed (use sudo)");
            Some(config::lock(&root.join("var/lib/blackbox/lock"))?)
        } else { None };
        let db = Db::open(root, write)?;
        if write && transaction::recover(root, &db)? { eprintln!("An interrupted transaction was found and undone."); }
        Ok(Manager { root: root.into(), db, repos: repo::load_all(root)?, _lock: lock, triggers: true })
    }

    pub fn refresh(&mut self, progress: Progress) -> Result<()> {
        let cfgs = repo::configs(&self.root)?;
        ensure!(!cfgs.is_empty(), "no package repositories are configured");
        for (i, c) in cfgs.iter().enumerate() {
            progress("refresh", &c.name, (i * 100 / cfgs.len()) as u32);
            repo::refresh(&self.root, c)?;
        }
        self.repos = repo::load_all(&self.root)?;
        config::write_atomic(&self.root.join("var/lib/blackbox/last-refresh"), crate::db::now().to_string().as_bytes(), 0o644)
    }

    fn universe(&self, locals: &[PathBuf]) -> Result<(Universe, BTreeSet<String>, BTreeSet<String>)> {
        let mut u = Universe::default();
        let inst = self.db.installed()?;
        for i in inst.values() { u.add(Candidate { info: i.info.clone(), priority: 0, source: Source::Installed }); }
        for (r, repo) in self.repos.iter().enumerate() {
            for (n, p) in repo.index.packages.iter().enumerate() { u.add(Candidate { info: p.info.clone(), priority: repo.config.priority, source: Source::Repo(r, n) }); }
        }
        for (n, l) in locals.iter().enumerate() { u.add(Candidate { info: read_manifest(l)?.info, priority: i32::MAX, source: Source::Local(n) }); }
        Ok((u, inst.keys().cloned().collect(), inst.values().filter(|i| i.explicit).map(|i| i.info.name.clone()).collect()))
    }

    fn plan(&self, u: &Universe, sel: &Selection, explicit: &BTreeSet<String>, locals: Vec<PathBuf>) -> Result<Plan> {
        let inst = self.db.installed()?;
        let mut p = Plan { locals, ..Default::default() };
        for (name, i) in sel {
            let c = u.get(*i);
            if c.source == Source::Installed { continue; }
            let old = inst.get(name);
            let s = Step { name: name.clone(), from: old.map(|o| o.info.version.clone()), to: Some(c.info.version.clone()), summary: c.info.summary.clone() };
            if old.is_some() { p.upgrade.push(s) } else { p.install.push(s) }
            p.size_change += c.info.installed_size as i64 - old.map_or(0, |o| o.info.installed_size as i64);
            if let Source::Repo(r, n) = c.source {
                let pk = &self.repos[r].index.packages[n];
                if !self.root.join("var/cache/blackbox/packages").join(&pk.filename).exists() { p.download_bytes += pk.size; }
            }
            p.chosen.push((c.source, explicit.contains(name)));
        }
        for (name, o) in &inst {
            if !sel.contains_key(name) {
                p.remove.push(Step { name: name.clone(), from: Some(o.info.version.clone()), to: None, summary: o.info.summary.clone() });
                p.size_change -= o.info.installed_size as i64;
                p.gone.insert(name.clone());
            }
        }
        Ok(p)
    }

    /// `items` are package names, `name >= version` expressions or `.apkg` paths.
    pub fn plan_install(&self, items: &[String]) -> Result<Plan> {
        let locals: Vec<PathBuf> = items.iter().filter(|i| i.ends_with(".apkg")).map(PathBuf::from).collect();
        let (u, inst, mut exp) = self.universe(&locals)?;
        let mut rq = Request { want: vec![], pinned: vec![], remove: BTreeSet::new() };
        let nrepo: usize = self.repos.iter().map(|r| r.index.packages.len()).sum();
        for i in items {
            if i.ends_with(".apkg") {
                let k = inst.len() + nrepo + locals.iter().position(|l| l.as_os_str() == i.as_str()).unwrap();
                exp.insert(u.get(k).info.name.clone());
                rq.pinned.push(k);
            } else { let d = Dep::parse(i); exp.insert(d.name.clone()); rq.want.push(d); }
        }
        let sel = resolve(&u, &inst, &rq).map_err(|e| if self.repos.is_empty() { anyhow::anyhow!("{e}. The list of available packages has not been downloaded yet: connect to the internet and check for updates") } else { anyhow::anyhow!(e) })?;
        let have: Vec<String> = exp.iter().filter(|n| inst.contains(*n)).cloned().collect();
        if self._lock.is_some() { self.db.set_explicit(&have, true)?; }
        self.plan(&u, &sel, &exp, locals)
    }

    pub fn plan_remove(&self, names: &[String], cascade: bool) -> Result<Plan> {
        let (u, inst, exp) = self.universe(&[])?;
        for n in names { ensure!(inst.contains(n), "{n} is not installed"); }
        let mut rq = Request { want: vec![], pinned: vec![], remove: names.iter().cloned().collect() };
        let protected: BTreeSet<String> = self.protected();
        let before = orphans(&u, &resolve(&u, &inst, &Request { want: vec![], pinned: vec![], remove: BTreeSet::new() }).unwrap_or_default(), &exp);
        loop {
            match resolve(&u, &inst, &rq) {
                Ok(sel) => {
                    // Take newly orphaned dependencies along, never ones that were idle before.
                    let extra: BTreeSet<String> = orphans(&u, &sel, &exp).difference(&before).cloned().collect();
                    let mut sel = sel;
                    sel.retain(|n, _| !extra.contains(n));
                    let p = self.plan(&u, &sel, &exp, vec![])?;
                    if let Some(x) = p.remove.iter().find(|s| protected.contains(&s.name)) { bail!("{} is essential to BlackBox OS and cannot be removed", x.name); }
                    ensure!(p.install.is_empty() && p.upgrade.is_empty(), "removing this would need other packages to be installed");
                    return Ok(p);
                }
                Err(e) => {
                    let by = e.rsplit_once(" by ").map(|x| x.1.to_string());
                    match by { Some(b) if cascade && inst.contains(&b) && rq.remove.insert(b.clone()) => {} _ => bail!(e) }
                }
            }
        }
    }

    fn protected(&self) -> BTreeSet<String> {
        std::fs::read_to_string(self.root.join("usr/share/blackbox/protected")).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(Into::into).collect()
    }

    pub fn plan_upgrade(&self) -> Result<Plan> {
        let (u, inst, exp) = self.universe(&[])?;
        let versions = self.db.installed()?;
        let mut pinned = Vec::new();
        for n in &inst {
            if let Some(i) = u.best_upgrade(n) {
                let c = &u.get(i).info;
                if (c.name != *n || compare(&c.version, &versions[n].info.version).is_gt()) && !pinned.contains(&i) { pinned.push(i); }
            }
        }
        // If one package blocks the rest, hold it back and say so rather than give up.
        loop {
            match resolve(&u, &inst, &Request { want: vec![], pinned: pinned.clone(), remove: BTreeSet::new() }) {
                Ok(sel) => return self.plan(&u, &sel, &exp, vec![]),
                Err(e) => {
                    let who = e.rsplit([' ', ',']).find(|w| pinned.iter().any(|i| u.get(*i).info.name == *w)).map(str::to_string);
                    let Some(w) = who else { bail!("updates cannot be installed: {e}") };
                    eprintln!("Holding back {w}: {e}");
                    pinned.retain(|i| u.get(*i).info.name != w);
                }
            }
        }
    }

    pub fn plan_autoremove(&self) -> Result<Plan> {
        let (u, inst, exp) = self.universe(&[])?;
        let mut sel = resolve(&u, &inst, &Request { want: vec![], pinned: vec![], remove: BTreeSet::new() }).map_err(anyhow::Error::msg)?;
        let gone = orphans(&u, &sel, &exp.union(&self.protected()).cloned().collect());
        sel.retain(|n, _| !gone.contains(n));
        self.plan(&u, &sel, &exp, vec![])
    }

    /// Undo a finished transaction by going back to the versions it replaced.
    pub fn plan_undo(&self, id: Option<i64>) -> Result<(i64, Plan)> {
        let h = self.db.history(10_000)?;
        let t = match id { Some(i) => h.iter().find(|t| t.id == i), None => h.iter().find(|t| t.status == "done") }.context("there is no such transaction")?;
        ensure!(t.status == "done", "transaction {} did not complete, so there is nothing to undo", t.id);
        let inst = self.db.installed()?;
        let cache = self.root.join("var/cache/blackbox/packages");
        let (mut locals, mut remove) = (Vec::new(), BTreeSet::new());
        for c in &t.changes {
            ensure!(inst.get(&c.name).map(|i| &i.info.version) == c.new.as_ref(), "{} has changed since then; undo later transactions first", c.name);
            match &c.old {
                None => { remove.insert(c.name.clone()); }
                Some(v) => {
                    let file = cache.join(format!("{}-{v}.x86_64.apkg", c.name));
                    ensure!(file.exists(), "{} {v} is no longer in the package cache; roll back to snapshot {} instead", c.name, t.snapshot.map_or("(none)".into(), |s| s.to_string()));
                    locals.push(file);
                }
            }
        }
        let (u, names, exp) = self.universe(&locals)?;
        let first = names.len() + self.repos.iter().map(|r| r.index.packages.len()).sum::<usize>();
        let sel = resolve(&u, &names, &Request { want: vec![], pinned: (first..first + locals.len()).collect(), remove }).map_err(anyhow::Error::msg)?;
        Ok((t.id, self.plan(&u, &sel, &exp, locals)?))
    }

    pub fn commit(&mut self, plan: &Plan, summary: &str, progress: Progress) -> Result<i64> {
        ensure!(self._lock.is_some(), "the package system was opened read-only");
        if plan.is_empty() { return Ok(0); }
        // Fetch and verify everything before touching the system.
        let mut jobs = Vec::new();
        let n = plan.chosen.len().max(1);
        for (k, (src, explicit)) in plan.chosen.iter().enumerate() {
            let archive = match src {
                Source::Repo(r, i) => {
                    let p = &self.repos[*r].index.packages[*i];
                    progress("download", &format!("{} {}", p.info.name, p.info.version), (k * 100 / n) as u32);
                    repo::obtain(&self.root, &self.repos, p)?
                }
                Source::Local(i) => plan.locals[*i].clone(),
                Source::Installed => continue,
            };
            jobs.push(Install { manifest: read_manifest(&archive)?, archive, explicit: *explicit });
        }
        let sys: config::System = config::load(&self.root, "blackbox.toml")?;
        self.db.backup()?;
        let id = self.db.begin(summary)?;
        if self.root == Path::new("/") && sys.snapshot_before_transactions && snapshot::supported() {
            progress("snapshot", "Saving a restore point", 0);
            let s = snapshot::create(&format!("Before: {summary}"), true).context("could not save a restore point, so nothing was changed")?;
            self.db.set_snapshot(id, s.id)?;
        }
        let units = unit_files(&self.root);
        let touched = transaction::run(&self.root, &mut self.db, id, &plan.gone, jobs, progress)?;
        if self.triggers {
            progress("triggers", "Finishing up", 95);
            for w in run_triggers(&self.root, &touched) { eprintln!("warning: {w}"); }
            if self.root == Path::new("/") { preset_new(&units); }
        }
        if self.root == Path::new("/") && snapshot::supported() { if let Err(e) = snapshot::prune(sys.keep_snapshots) { eprintln!("warning: old snapshots not removed: {e:#}"); } }
        progress("done", summary, 100);
        Ok(id)
    }

    pub fn search(&self, text: &str) -> Result<Vec<Listing>> {
        let t = text.to_lowercase();
        let mut v: Vec<_> = self.listing()?.into_iter().filter(|l| t.is_empty() || l.info.name.contains(&t) || l.info.summary.to_lowercase().contains(&t))
            .filter(|l| !l.info.name.ends_with("-dev") && !l.info.name.ends_with("-doc") || t.ends_with("-dev") || t.ends_with("-doc")).collect();
        v.sort_by_key(|l| (l.info.name != t, !l.info.name.starts_with(&t), l.info.name.clone()));
        Ok(v)
    }
    pub fn listing(&self) -> Result<Vec<Listing>> {
        let mut m: BTreeMap<String, Listing> = self.db.installed()?.into_iter().map(|(n, i)| (n, Listing { installed: Some(i.info.version.clone()), info: i.info, available: None, download: 0 })).collect();
        for p in self.repos.iter().flat_map(|r| &r.index.packages) {
            let l = m.entry(p.info.name.clone()).or_insert_with(|| Listing { info: p.info.clone(), installed: None, available: None, download: 0 });
            if l.available.as_ref().is_none_or(|a| compare(&p.info.version, a).is_gt()) { l.available = Some(p.info.version.clone()); l.download = p.size; }
        }
        Ok(m.into_values().collect())
    }
    pub fn info(&self, name: &str) -> Result<Listing> { self.listing()?.into_iter().find(|l| l.info.name == name).with_context(|| format!("there is no package called {name}")) }
    pub fn owner(&self, path: &str) -> Result<Option<String>> { self.db.owner(path.trim_start_matches('/')) }
    pub fn files(&self, name: &str) -> Result<Vec<String>> { let mut v: Vec<_> = self.db.files(name)?.into_keys().collect(); v.sort(); Ok(v) }
    pub fn history(&self, n: u32) -> Result<Vec<History>> { self.db.history(n) }

    /// Compare installed files with what the packages shipped.
    pub fn verify(&self) -> Result<Vec<String>> {
        let mut bad = Vec::new();
        for (path, pkg, kind, sha, target, config) in self.db.all_files()? {
            let p = self.root.join(&path);
            let state = match std::fs::symlink_metadata(&p) {
                Err(_) => Some("missing"),
                Ok(m) if kind == "link" => (!m.is_symlink() || std::fs::read_link(&p)?.to_str() != target.as_deref()).then_some("changed"),
                Ok(_) if config => None,
                Ok(_) => (Some(sha256_file(&p)?) != sha).then_some("changed"),
            };
            if let Some(s) = state { bad.push(format!("{s}: /{path} ({pkg})")); }
        }
        Ok(bad)
    }
    pub fn clean_cache(&self) -> Result<u64> {
        // Versions named in the last ten transactions stay, so they can be undone.
        let keep: BTreeSet<String> = self.db.history(10)?.iter().flat_map(|h| &h.changes).flat_map(|c| [&c.old, &c.new].into_iter().flatten().map(|v| format!("{}-{v}.x86_64.apkg", c.name)).collect::<Vec<_>>()).collect();
        let mut n = 0;
        for e in std::fs::read_dir(self.root.join("var/cache/blackbox/packages")).into_iter().flatten().flatten() {
            if !keep.contains(&*e.file_name().to_string_lossy()) { n += e.metadata()?.len(); std::fs::remove_file(e.path())?; }
        }
        Ok(n)
    }
    pub fn root(&self) -> &Path { &self.root }
}

/// System caches to rebuild when certain paths change. (prefix, suffix, command)
const TRIGGERS: &[(&str, &str, &[&str])] = &[
    ("usr/lib/", ".so", &["ldconfig"]),
    ("usr/lib/sysusers.d/", ".conf", &["systemd-sysusers"]),
    ("usr/lib/tmpfiles.d/", ".conf", &["systemd-tmpfiles", "--create", "--exclude-prefix=/dev", "--exclude-prefix=/run", "--exclude-prefix=/proc", "--exclude-prefix=/sys"]),
    ("usr/lib/udev/hwdb.d/", "", &["systemd-hwdb", "update", "--usr"]),
    ("usr/lib/systemd/catalog/", "", &["journalctl", "--update-catalog"]),
    ("usr/share/glib-2.0/schemas/", "", &["glib-compile-schemas", "/usr/share/glib-2.0/schemas"]),
    ("usr/lib/gio/modules/", "", &["gio-querymodules", "/usr/lib/gio/modules"]),
    ("usr/lib/gdk-pixbuf-2.0/", "", &["gdk-pixbuf-query-loaders", "--update-cache"]),
    ("usr/share/mime/packages/", "", &["update-mime-database", "/usr/share/mime"]),
    ("usr/share/applications/", ".desktop", &["update-desktop-database", "-q", "/usr/share/applications"]),
    ("usr/share/icons/hicolor/", "", &["gtk4-update-icon-cache", "-q", "-t", "-f", "/usr/share/icons/hicolor"]),
    ("usr/share/icons/Adwaita/", "", &["gtk4-update-icon-cache", "-q", "-t", "-f", "/usr/share/icons/Adwaita"]),
    ("usr/share/fonts/", "", &["fc-cache", "-s"]),
    ("etc/dconf/db/", "", &["dconf", "update"]),
    // Also for driver packages, whose modules have to be indexed.
    ("usr/lib/modules/", "", &["/usr/lib/blackbox/kernel-hook"]),
    // Both do nothing until the user has set up Secure Boot.
    ("usr/lib/grub/x86_64-efi/", "", &["/usr/lib/blackbox/secureboot", "refresh"]),
    ("usr/lib/blackbox/efi/", "", &["/usr/lib/blackbox/secureboot", "refresh"]),
];

const UNIT_DIRS: [(&str, &str); 2] = [("usr/lib/systemd/system", "--system"), ("usr/lib/systemd/user", "--global")];
fn unit_files(root: &Path) -> std::collections::HashSet<(usize, String)> {
    UNIT_DIRS.iter().enumerate().flat_map(|(i, (d, _))| std::fs::read_dir(root.join(d)).into_iter().flatten().flatten().filter_map(move |e| {
        let n = e.file_name().into_string().ok()?;
        ([".service", ".socket", ".timer", ".path"].iter().any(|x| n.ends_with(x)) && !n.contains('@')).then_some((i, n))
    })).collect()
}
/// Services that were not here before follow the system's defaults, so that an update
/// can bring new ones. Services the user already has, on or off, are left alone.
fn preset_new(before: &std::collections::HashSet<(usize, String)>) {
    let now = unit_files(Path::new("/"));
    for (i, (_, scope)) in UNIT_DIRS.iter().enumerate() {
        let new: Vec<_> = now.difference(before).filter(|u| u.0 == i).map(|u| u.1.as_str()).collect();
        if !new.is_empty() { let _ = Command::new("systemctl").args([*scope, "-q", "preset"]).args(&new).output(); }
    }
}

pub fn run_triggers(root: &Path, touched: &[String]) -> Vec<String> {
    let mut warn = Vec::new();
    for (prefix, suffix, cmd) in TRIGGERS {
        if !touched.iter().any(|t| t.starts_with(prefix) && (t.ends_with(suffix) || *suffix == ".so" && t.contains(".so"))) { continue; }
        let exists = |c: &str| if c.starts_with('/') { root.join(&c[1..]).exists() } else { root.join("usr/bin").join(c).exists() };
        if !exists(cmd[0]) { continue; }
        let mut c = if root == Path::new("/") { Command::new(cmd[0]) } else { let mut c = Command::new("chroot"); c.arg(root).arg(if cmd[0].starts_with('/') { cmd[0].into() } else { format!("/usr/bin/{}", cmd[0]) }); c };
        if root != Path::new("/") { c.env("SYSTEMD_OFFLINE", "1").env("BLACKBOX_IMAGE_BUILD", "1"); }
        match c.args(&cmd[1..]).output() {
            Ok(o) if o.status.success() => {}
            Ok(o) => warn.push(format!("{} failed: {}", cmd[0], String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or(""))),
            Err(e) => warn.push(format!("{} could not start: {e}", cmd[0])),
        }
    }
    if root == Path::new("/") && touched.iter().any(|t| t.starts_with("usr/lib/systemd/system/")) { let _ = Command::new("systemctl").arg("daemon-reload").status(); }
    warn
}
