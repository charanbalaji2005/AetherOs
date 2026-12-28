//! D-Bus front end for packages and snapshots.
use crate::polkit::check;
use blackbox_core::{config, snapshot};
use blackbox_pkg::Manager;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tokio::sync::Semaphore;
use zbus::{fdo, interface, message::Header, object_server::SignalEmitter, Connection};

pub const PATH: &str = "/org/blackbox/Packages1";
pub const SNAP_PATH: &str = "/org/blackbox/Snapshots1";

pub struct Packages { next: AtomicU32, one: Arc<Semaphore> }
impl Default for Packages { fn default() -> Self { Packages { next: AtomicU32::new(1), one: Arc::new(Semaphore::new(1)) } } }

fn fail(e: anyhow::Error) -> fdo::Error { fdo::Error::Failed(format!("{e:#}")) }
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> fdo::Result<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| fdo::Error::Failed(e.to_string()))?.map_err(fail)
}
fn json<T: serde::Serialize>(v: &T) -> anyhow::Result<String> { Ok(serde_json::to_string(v)?) }

enum Job { Install(Vec<String>), Remove(Vec<String>), Upgrade, Undo(i64) }

fn names_ok(v: &[String]) -> fdo::Result<()> {
    // Local files would let a caller install unsigned packages, so only names pass.
    if !v.is_empty() && v.iter().all(|n| !n.is_empty() && !n.ends_with(".apkg") && n.chars().all(|c| c.is_ascii_alphanumeric() || "+-._".contains(c))) { Ok(()) }
    else { Err(fdo::Error::InvalidArgs("invalid package name".into())) }
}

#[interface(name = "org.blackbox.Packages1")]
impl Packages {
    async fn search(&self, text: String) -> fdo::Result<String> { blocking(move || json(&Manager::open(Path::new("/"), false)?.search(&text)?)).await }
    async fn info(&self, name: String) -> fdo::Result<String> { blocking(move || json(&Manager::open(Path::new("/"), false)?.info(&name)?)).await }
    /// Pending updates according to the lists already downloaded.
    async fn list_updates(&self) -> fdo::Result<String> { blocking(|| json(&Manager::open(Path::new("/"), false)?.plan_upgrade()?)).await }
    async fn history(&self, limit: u32) -> fdo::Result<String> { blocking(move || json(&Manager::open(Path::new("/"), false)?.history(limit.min(500))?)).await }
    /// What installing would do, for showing sizes before the user agrees.
    async fn preview(&self, names: Vec<String>) -> fdo::Result<String> { names_ok(&names)?; blocking(move || json(&Manager::open(Path::new("/"), false)?.plan_install(&names)?)).await }

    async fn refresh(&self, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<()> {
        check(c, &h, "org.blackbox.packages.refresh").await?;
        let _g = self.one.clone().acquire_owned().await.map_err(|e| fdo::Error::Failed(e.to_string()))?;
        blocking(|| Manager::open(Path::new("/"), true)?.refresh(&mut |_, _, _| {})).await
    }
    /// Starts a job and returns its number; follow it with Progress and Finished.
    async fn install(&self, names: Vec<String>, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<u32> { names_ok(&names)?; check(c, &h, "org.blackbox.packages.install").await?; self.start(c, Job::Install(names)) }
    async fn remove(&self, names: Vec<String>, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<u32> { names_ok(&names)?; check(c, &h, "org.blackbox.packages.remove").await?; self.start(c, Job::Remove(names)) }
    async fn upgrade(&self, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<u32> { check(c, &h, "org.blackbox.packages.upgrade").await?; self.start(c, Job::Upgrade) }
    async fn undo(&self, id: i64, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<u32> { check(c, &h, "org.blackbox.packages.install").await?; self.start(c, Job::Undo(id)) }

    #[zbus(signal)]
    async fn progress(em: &SignalEmitter<'_>, job: u32, stage: &str, detail: &str, percent: u32) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn finished(em: &SignalEmitter<'_>, job: u32, ok: bool, message: &str) -> zbus::Result<()>;
}

impl Packages {
    fn start(&self, c: &Connection, job: Job) -> fdo::Result<u32> {
        let permit = self.one.clone().try_acquire_owned().map_err(|_| fdo::Error::LimitsExceeded("Another installation is already running.".into()))?;
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let em = SignalEmitter::new(c, PATH)?.to_owned();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, String, u32)>();
        let work = tokio::task::spawn_blocking(move || -> anyhow::Result<String> {
            let mut p = |a: &str, b: &str, n: u32| { let _ = tx.send((a.into(), b.into(), n)); };
            let mut m = Manager::open(Path::new("/"), true)?;
            let (plan, what) = match job {
                Job::Install(n) => (m.plan_install(&n)?, format!("Install {}", n.join(", "))),
                Job::Remove(n) => (m.plan_remove(&n, false)?, format!("Remove {}", n.join(", "))),
                Job::Upgrade => { m.refresh(&mut p)?; (m.plan_upgrade()?, "System update".into()) }
                Job::Undo(i) => (m.plan_undo(Some(i))?.1, format!("Undo transaction {i}")),
            };
            if plan.is_empty() { return Ok("Nothing to do".into()); }
            m.commit(&plan, &what, &mut p)?;
            Ok(what)
        });
        tokio::spawn(async move {
            // Let the reply with the job number leave before the first signal.
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            while let Some((a, b, n)) = rx.recv().await { let _ = Packages::progress(&em, id, &a, &b, n).await; }
            let (ok, msg) = match work.await { Ok(Ok(m)) => (true, m), Ok(Err(e)) => (false, format!("{e:#}")), Err(e) => (false, e.to_string()) };
            drop(permit);
            let _ = Packages::finished(&em, id, ok, &msg).await;
        });
        Ok(id)
    }
}

pub struct Snapshots;
#[interface(name = "org.blackbox.Snapshots1")]
impl Snapshots {
    #[zbus(property)]
    async fn supported(&self) -> bool { snapshot::supported() }
    async fn list(&self) -> fdo::Result<String> { blocking(|| json(&snapshot::list()?)).await }
    async fn create(&self, description: String, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<u32> { check(c, &h, "org.blackbox.snapshots.create").await?; blocking(move || Ok(snapshot::create(&description, false)?.id)).await }
    async fn delete(&self, id: u32, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<()> { check(c, &h, "org.blackbox.snapshots.manage").await?; blocking(move || snapshot::delete(id)).await }
    /// Takes effect at the next restart.
    async fn rollback(&self, id: u32, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<()> { check(c, &h, "org.blackbox.snapshots.manage").await?; blocking(move || snapshot::rollback(id)).await }
}

/// Run daily by blackbox-update-check.timer. Only looks; never installs.
pub fn check_updates() -> anyhow::Result<()> {
    let o: config::System = config::load(Path::new("/"), "blackbox.toml")?;
    if !o.check_updates { return Ok(()); }
    let mut m = Manager::open(Path::new("/"), true)?;
    m.refresh(&mut |_, _, _| {})?;
    let p = m.plan_upgrade()?;
    let n = p.upgrade.len() + p.install.len();
    config::write_atomic(Path::new("/run/blackbox/updates.json"), format!("{{\"count\":{n},\"download_bytes\":{}}}", p.download_bytes).as_bytes(), 0o644)?;
    println!("{n} update(s) available");
    Ok(())
}
