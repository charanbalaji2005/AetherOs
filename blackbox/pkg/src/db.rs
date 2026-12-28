//! `/var/lib/blackbox/packages.db`: installed packages, file ownership and history.
use crate::format::{Entry, Info, Kind, Manifest};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub struct Db { pub conn: Connection, path: PathBuf }

/// Ordered migrations; `user_version` records how many have run.
const MIGRATIONS: &[&str] = &["
CREATE TABLE packages (name TEXT PRIMARY KEY, version TEXT NOT NULL, explicit INTEGER NOT NULL, installed_at INTEGER NOT NULL, info TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE files (path TEXT PRIMARY KEY, package TEXT NOT NULL REFERENCES packages(name) ON DELETE CASCADE, kind TEXT NOT NULL, mode INTEGER NOT NULL,
  sha256 TEXT, target TEXT, config INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
CREATE INDEX files_package ON files(package);
CREATE TABLE dirs (path TEXT NOT NULL, package TEXT NOT NULL REFERENCES packages(name) ON DELETE CASCADE, PRIMARY KEY (path, package)) WITHOUT ROWID;
CREATE TABLE transactions (id INTEGER PRIMARY KEY AUTOINCREMENT, started INTEGER NOT NULL, finished INTEGER, summary TEXT NOT NULL, status TEXT NOT NULL, snapshot INTEGER);
CREATE TABLE changes (transaction_id INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE, name TEXT NOT NULL, old_version TEXT, new_version TEXT,
  old_file TEXT, PRIMARY KEY (transaction_id, name)) WITHOUT ROWID;
"];

#[derive(Clone, Debug)]
pub struct Installed { pub info: Info, pub explicit: bool }

#[derive(Clone, Debug, serde::Serialize)]
pub struct Change { pub name: String, pub old: Option<String>, pub new: Option<String> }

#[derive(Clone, Debug, serde::Serialize)]
pub struct History { pub id: i64, pub started: i64, pub summary: String, pub status: String, pub snapshot: Option<u32>, pub changes: Vec<Change> }

pub fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }

impl Db {
    pub fn open(root: &Path, write: bool) -> Result<Db> {
        let path = root.join("var/lib/blackbox/packages.db");
        if write { std::fs::create_dir_all(path.parent().unwrap())?; } else if !path.exists() {
            return Ok(Db { conn: Self::migrate(Connection::open_in_memory()?)?, path });
        }
        let conn = if write { Connection::open(&path)? } else { Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)? };
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        let ok: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0)).unwrap_or_else(|e| e.to_string());
        if ok != "ok" {
            bail!("the package database is damaged ({ok}). A copy from before the last transaction is at {}.bak; run \"blackbox-pkg repair\" to restore it", path.display());
        }
        let conn = if write { conn.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;")?; Self::migrate(conn)? } else { conn };
        Ok(Db { conn, path })
    }
    fn migrate(mut c: Connection) -> Result<Connection> {
        let have: usize = c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
        ensure!(have <= MIGRATIONS.len(), "the package database was written by a newer blackbox-pkg");
        for (i, m) in MIGRATIONS.iter().enumerate().skip(have) {
            let t = c.transaction()?;
            t.execute_batch(m)?;
            t.pragma_update(None, "user_version", (i + 1) as i64)?;
            t.commit()?;
        }
        Ok(c)
    }
    pub fn backup(&self) -> Result<()> {
        let bak = self.path.with_extension("db.bak");
        let tmp = self.path.with_extension("db.bak.tmp");
        let _ = std::fs::remove_file(&tmp);
        self.conn.execute("VACUUM INTO ?1", [tmp.to_string_lossy()])?;
        std::fs::rename(tmp, bak)?;
        Ok(())
    }
    pub fn restore_backup(root: &Path) -> Result<()> {
        let p = root.join("var/lib/blackbox/packages.db");
        let bak = p.with_extension("db.bak");
        ensure!(bak.exists(), "no backup exists at {}", bak.display());
        let c = Connection::open_with_flags(&bak, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        ensure!(ok == "ok", "the backup is damaged too");
        if p.exists() { std::fs::rename(&p, p.with_extension("db.damaged"))?; }
        std::fs::copy(bak, p)?;
        Ok(())
    }

    pub fn installed(&self) -> Result<BTreeMap<String, Installed>> {
        let mut st = self.conn.prepare("SELECT name, info, explicit FROM packages")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))?;
        rows.map(|r| { let (n, i, e) = r?; Ok((n, Installed { info: serde_json::from_str(&i)?, explicit: e })) }).collect()
    }
    pub fn owner(&self, path: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT package FROM files WHERE path = ?1", [path], |r| r.get(0)).optional()?)
    }
    /// path -> (sha256, is_config) for one package.
    pub fn files(&self, name: &str) -> Result<HashMap<String, (Option<String>, bool)>> {
        let mut st = self.conn.prepare_cached("SELECT path, sha256, config FROM files WHERE package = ?1")?;
        let r = st.query_map([name], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
        Ok(r.collect::<rusqlite::Result<_>>()?)
    }
    pub fn dirs(&self, name: &str) -> Result<Vec<String>> {
        let mut st = self.conn.prepare_cached("SELECT path FROM dirs WHERE package = ?1")?;
        let r = st.query_map([name], |r| r.get(0))?;
        Ok(r.collect::<rusqlite::Result<_>>()?)
    }
    pub fn all_files(&self) -> Result<Vec<(String, String, String, Option<String>, Option<String>, bool)>> {
        let mut st = self.conn.prepare("SELECT path, package, kind, sha256, target, config FROM files ORDER BY package, path")?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
        Ok(r.collect::<rusqlite::Result<_>>()?)
    }
    pub fn dir_used(&self, dir: &str) -> Result<bool> {
        Ok(self.conn.query_row("SELECT EXISTS(SELECT 1 FROM dirs WHERE path = ?1) OR EXISTS(SELECT 1 FROM files WHERE path >= ?1 || '/' AND path < ?1 || '0')", [dir], |r| r.get(0))?)
    }

    pub fn begin(&self, summary: &str) -> Result<i64> {
        self.conn.execute("INSERT INTO transactions (started, summary, status) VALUES (?1, ?2, 'running')", params![now(), summary])?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn finish(&self, id: i64, status: &str) -> Result<()> {
        self.conn.execute("UPDATE transactions SET finished = ?2, status = ?3 WHERE id = ?1", params![id, now(), status])?;
        Ok(())
    }
    pub fn set_snapshot(&self, id: i64, snap: u32) -> Result<()> {
        self.conn.execute("UPDATE transactions SET snapshot = ?2 WHERE id = ?1", params![id, snap])?;
        Ok(())
    }
    /// Record new state atomically: every change, or none.
    pub fn apply(&mut self, tx: i64, remove: &BTreeSet<String>, install: &[(Manifest, bool, String)]) -> Result<()> {
        let old = self.installed()?;
        let t = self.conn.transaction()?;
        {
            let mut change = t.prepare("INSERT INTO changes (transaction_id, name, old_version, new_version, old_file) VALUES (?1, ?2, ?3, ?4, ?5)")?;
            for n in remove {
                if !install.iter().any(|(m, ..)| m.info.name == *n) { change.execute(params![tx, n, old.get(n).map(|o| &o.info.version), None::<String>, None::<String>])?; }
                t.execute("DELETE FROM packages WHERE name = ?1", [n])?;
            }
            // Drop every old version first so files can move between packages.
            for (m, ..) in install { t.execute("DELETE FROM packages WHERE name = ?1", [&m.info.name])?; }
            let mut pkg = t.prepare("INSERT INTO packages (name, version, explicit, installed_at, info) VALUES (?1, ?2, ?3, ?4, ?5)")?;
            let mut file = t.prepare("INSERT INTO files (path, package, kind, mode, sha256, target, config) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?;
            let mut dir = t.prepare("INSERT OR IGNORE INTO dirs (path, package) VALUES (?1, ?2)")?;
            for (m, explicit, fname) in install {
                let n = &m.info.name;
                change.execute(params![tx, n, old.get(n).map(|o| &o.info.version), m.info.version, fname])?;
                pkg.execute(params![n, m.info.version, explicit, now(), serde_json::to_string(&m.info)?])?;
                for Entry { path, kind, mode, sha256, target, .. } in &m.files {
                    if *kind == Kind::Dir { dir.execute(params![path, n])?; continue; }
                    file.execute(params![path, n, if *kind == Kind::Link { "link" } else { "file" }, mode, sha256, target, m.config.contains(path)])
                        .with_context(|| format!("recording {path} from {n}"))?;
                }
            }
            t.execute("UPDATE transactions SET finished = ?2, status = 'done' WHERE id = ?1", params![tx, now()])?;
        }
        t.commit()?;
        Ok(())
    }
    pub fn set_explicit(&self, names: &[String], explicit: bool) -> Result<()> {
        for n in names { self.conn.execute("UPDATE packages SET explicit = ?2 WHERE name = ?1", params![n, explicit])?; }
        Ok(())
    }
    pub fn history(&self, limit: u32) -> Result<Vec<History>> {
        let mut st = self.conn.prepare("SELECT id, started, summary, status, snapshot FROM transactions ORDER BY id DESC LIMIT ?1")?;
        let rows = st.query_map([limit], |r| Ok(History { id: r.get(0)?, started: r.get(1)?, summary: r.get(2)?, status: r.get(3)?, snapshot: r.get(4)?, changes: vec![] }))?;
        let mut out = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut st = self.conn.prepare("SELECT name, old_version, new_version FROM changes WHERE transaction_id = ?1 ORDER BY name")?;
        for h in &mut out {
            h.changes = st.query_map([h.id], |r| Ok(Change { name: r.get(0)?, old: r.get(1)?, new: r.get(2)? }))?.collect::<rusqlite::Result<_>>()?;
        }
        Ok(out)
    }
}
