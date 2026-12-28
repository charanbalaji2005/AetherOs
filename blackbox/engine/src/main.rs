//! blackboxd - the BlackBox OS system service.
//!
//! It sleeps until something changes: a power event, a kernel pressure trigger or
//! a D-Bus call. The one timer checks CPU temperature every 30 seconds, and only
//! runs while the Performance profile is active or the machine is cooling down.
mod packages;
mod polkit;
mod tune;

use blackbox_core::config::{self, Mode, Performance, System};
use blackbox_core::hardware::{self, Hardware};
use blackbox_core::profile::{decide, recommend, Conditions, Level, Tuning};
use blackbox_core::snapshot;
use futures_util::StreamExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Mutex};
use zbus::{fdo, interface, message::Header, object_server::SignalEmitter, zvariant::Value, Connection};

const ROOT: &str = "/";
pub const PATH: &str = "/org/blackbox/Engine1";

#[derive(Debug)]
enum Event { Reconsider, PowerProfile(String), MemoryPressure, PressureOver }

struct State { cfg: Performance, base: Level, why: Vec<String>, level: Option<Level>, reason: String, hot: bool, expected_power: String, vm: bool }

#[derive(Clone)]
struct Engine { s: Arc<Mutex<State>>, tx: mpsc::Sender<Event> }

fn fail(e: impl std::fmt::Display) -> fdo::Error { fdo::Error::Failed(e.to_string()) }

#[interface(name = "org.blackbox.Engine1")]
impl Engine {
    /// The user's choice: auto, lite, balanced or performance.
    #[zbus(property)]
    async fn mode(&self) -> String { self.s.lock().await.cfg.mode.as_str().into() }
    /// The profile in force now.
    #[zbus(property)]
    async fn profile(&self) -> String { self.s.lock().await.level.map_or("", Level::as_str).into() }
    #[zbus(property)]
    async fn reason(&self) -> String { self.s.lock().await.reason.clone() }
    #[zbus(property)]
    async fn recommended(&self) -> String { self.s.lock().await.base.as_str().into() }
    #[zbus(property)]
    async fn recommended_because(&self) -> Vec<String> { self.s.lock().await.why.clone() }

    async fn set_mode(&self, mode: &str, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
        let m: Mode = mode.parse().map_err(|e: anyhow::Error| fdo::Error::InvalidArgs(e.to_string()))?;
        polkit::check(c, &h, "org.blackbox.engine.set-profile").await?;
        self.store_mode(m).await.map_err(fail)?;
        self.mode_changed(&em).await?;
        self.tx.send(Event::Reconsider).await.map_err(fail)
    }

    /// Hardware facts as JSON; see `blackbox_core::hardware::Hardware`.
    async fn get_hardware(&self) -> fdo::Result<String> {
        let hw = tokio::task::spawn_blocking(Hardware::detect).await.map_err(fail)?;
        serde_json::to_string(&hw).map_err(fail)
    }

    /// System options as JSON.
    async fn get_options(&self) -> fdo::Result<String> {
        serde_json::to_string(&config::load::<System>(Path::new(ROOT), "blackbox.toml").map_err(fail)?).map_err(fail)
    }
    async fn set_option(&self, key: &str, value: Value<'_>, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<()> {
        polkit::check(c, &h, "org.blackbox.engine.configure").await?;
        let mut o: System = config::load(Path::new(ROOT), "blackbox.toml").map_err(fail)?;
        let b = || bool::try_from(value.clone()).map_err(|_| fdo::Error::InvalidArgs("expected true or false".into()));
        match key {
            "check_updates" => o.check_updates = b()?,
            "snapshot_before_transactions" => o.snapshot_before_transactions = b()?,
            "share_diagnostics" => o.share_diagnostics = b()?,
            "keep_snapshots" => o.keep_snapshots = u32::try_from(value.clone()).ok().filter(|n| (1..=100).contains(n)).ok_or_else(|| fdo::Error::InvalidArgs("expected 1-100".into()))? as usize,
            _ => return Err(fdo::Error::InvalidArgs(format!("unknown option {key}"))),
        }
        config::save(Path::new(ROOT), "blackbox.toml", &o).map_err(fail)
    }

    async fn get_firewall(&self) -> bool {
        tokio::task::spawn_blocking(|| std::process::Command::new("systemctl").args(["is-active", "--quiet", "nftables.service"]).status().is_ok_and(|s| s.success())).await.unwrap_or(false)
    }
    async fn set_firewall(&self, on: bool, #[zbus(header)] h: Header<'_>, #[zbus(connection)] c: &Connection) -> fdo::Result<()> {
        polkit::check(c, &h, "org.blackbox.engine.configure").await?;
        tokio::task::spawn_blocking(move || snapshot::run(std::process::Command::new("systemctl").args([if on { "enable" } else { "disable" }, "--now", "nftables.service"]))).await.map_err(fail)?.map(|_| ()).map_err(fail)
    }
}

impl Engine {
    async fn store_mode(&self, m: Mode) -> anyhow::Result<()> {
        let mut s = self.s.lock().await;
        let new = Performance { mode: m, ..s.cfg.clone() };
        config::save(Path::new(ROOT), "performance.toml", &new)?;
        s.cfg = new;
        Ok(())
    }

    /// Re-evaluate conditions and apply the profile if it changed.
    async fn reconsider(&self, c: &Connection) {
        let root = Path::new(ROOT);
        let bat = hardware::batteries(root).iter().filter_map(|b| b.percent).min();
        let (level, prev) = {
            let mut s = self.s.lock().await;
            // A virtual machine shows the battery of the computer outside, which saves power by itself.
            let now = if s.vm { Conditions::default() } else { Conditions { on_mains: hardware::on_mains(root), battery: bat, celsius: hardware::cpu_temperature(root), was_hot: s.hot } };
            let d = decide(&s.cfg, s.base, now);
            s.hot = d.hot;
            s.reason = d.reason;
            let prev = s.level.replace(d.level);
            (d.level, prev)
        };
        if prev != Some(level) {
            println!("profile: {} ({})", level.as_str(), self.s.lock().await.reason);
            match Tuning::load(root, level) {
                Ok(t) => self.apply(c, &t).await,
                Err(e) => eprintln!("profile {} not applied: {e:#}", level.as_str()),
            }
        }
        if let Ok(i) = c.object_server().interface::<_, Engine>(PATH).await {
            let em = i.signal_emitter();
            if prev != Some(level) { let _ = self.profile_changed(em).await; }
            let _ = self.reason_changed(em).await;
        }
    }

    async fn apply(&self, c: &Connection, t: &Tuning) {
        let t2 = t.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let steps: [(&str, anyhow::Result<()>); 3] = [("swappiness", tune::swappiness(&t2)), ("background work", tune::background(t2.background_cpu_weight, t2.background_io_weight)),
                ("compressed swap", tune::zram(&t2).map(|z| if let Some(b) = z { println!("compressed swap: {} MiB", b >> 20) }))];
            for (n, r) in steps { if let Err(e) = r { eprintln!("{n}: {e:#}"); } }
        }).await;
        match power_profile(c, &t.power_profile).await {
            Ok(set) => self.s.lock().await.expected_power = set,
            Err(e) => eprintln!("power profile: {e}"),
        }
    }

    /// The Power Mode switch in Quick Settings was used: follow it.
    async fn follow_power(&self, c: &Connection, name: String) {
        if self.s.lock().await.expected_power == name { return; }
        let m = match name.as_str() { "power-saver" => Mode::Lite, "performance" => Mode::Performance, "balanced" => Mode::Balanced, _ => return };
        self.s.lock().await.expected_power = name;
        if let Err(e) = self.store_mode(m).await { eprintln!("saving the profile: {e:#}"); }
        if let Ok(i) = c.object_server().interface::<_, Engine>(PATH).await { let _ = self.mode_changed(i.signal_emitter()).await; }
        self.reconsider(c).await;
    }
}

const PPD: (&str, &str, &str) = ("org.freedesktop.UPower.PowerProfiles", "/org/freedesktop/UPower/PowerProfiles", "org.freedesktop.UPower.PowerProfiles");

async fn power_profile(c: &Connection, want: &str) -> zbus::Result<String> {
    let p = zbus::Proxy::new(c, PPD.0, PPD.1, PPD.2).await?;
    let have: Vec<std::collections::HashMap<String, zbus::zvariant::OwnedValue>> = p.get_property("Profiles").await?;
    let names: Vec<String> = have.iter().filter_map(|h| h.get("Profile").and_then(|v| v.downcast_ref::<String>().ok())).collect();
    // Many laptops have no firmware "performance" mode.
    let set = if names.iter().any(|n| n == want) { want } else { "balanced" };
    p.set_property("ActiveProfile", set).await?;
    Ok(set.into())
}

/// Kernel-side trigger: wake when tasks stall on memory for 150 ms in any second.
fn watch_memory(tx: mpsc::Sender<Event>) {
    std::thread::spawn(move || {
        let Ok(mut f) = std::fs::OpenOptions::new().read(true).write(true).open("/proc/pressure/memory") else { return };
        if std::io::Write::write_all(&mut f, b"some 150000 1000000\0").is_err() { return; }
        loop {
            let mut p = [rustix::event::PollFd::new(&f, rustix::event::PollFlags::PRI)];
            if rustix::event::poll(&mut p, None).is_err() || p[0].revents().contains(rustix::event::PollFlags::ERR) { return; }
            if tx.blocking_send(Event::MemoryPressure).is_err() { return; }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}

async fn watch_power(c: Connection, tx: mpsc::Sender<Event>) -> zbus::Result<()> {
    let up = zbus::Proxy::new(&c, "org.freedesktop.UPower", "/org/freedesktop/UPower", "org.freedesktop.UPower").await?;
    let dev = zbus::Proxy::new(&c, "org.freedesktop.UPower", "/org/freedesktop/UPower/devices/DisplayDevice", "org.freedesktop.UPower.Device").await?;
    let ppd = zbus::Proxy::new(&c, PPD.0, PPD.1, PPD.2).await?;
    let mut a = up.receive_property_changed::<bool>("OnBattery").await;
    let mut b = dev.receive_property_changed::<f64>("Percentage").await;
    let mut p = ppd.receive_property_changed::<String>("ActiveProfile").await;
    loop {
        let e = tokio::select! {
            Some(_) = a.next() => Event::Reconsider,
            Some(_) = b.next() => Event::Reconsider,
            Some(v) = p.next() => match v.get().await { Ok(n) => Event::PowerProfile(n), Err(_) => continue },
            else => return Ok(()),
        };
        if tx.send(e).await.is_err() { return Ok(()); }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("check-updates") => return tokio::task::spawn_blocking(packages::check_updates).await?,
        Some("clean-snapshots") => return if snapshot::supported() { snapshot::clean_replaced() } else { Ok(()) },
        Some(x) => anyhow::bail!("unknown command {x}"),
    }
    let root = Path::new(ROOT);
    let hw = Hardware::detect();
    if let Err(e) = config::write_atomic(Path::new("/var/lib/blackbox/hardware.json"), &serde_json::to_vec_pretty(&hw)?, 0o644) { eprintln!("hardware summary: {e:#}"); }
    let (base, why) = recommend(&hw);
    println!("recommended profile: {} ({})", base.as_str(), why.join(", "));
    let cfg = config::load(root, "performance.toml").unwrap_or_else(|e| { eprintln!("{e:#}; using automatic mode"); Performance::default() });
    let (tx, mut rx) = mpsc::channel(16);
    let engine = Engine { s: Arc::new(Mutex::new(State { cfg, base, why, level: None, reason: String::new(), hot: false, expected_power: String::new(), vm: hw.hypervisor })), tx: tx.clone() };
    let c = zbus::connection::Builder::system()?.serve_at(PATH, engine.clone())?
        .serve_at(packages::PATH, packages::Packages::default())?.serve_at(packages::SNAP_PATH, packages::Snapshots)?
        .name("org.blackbox.Engine1")?.build().await?;
    engine.reconsider(&c).await;
    watch_memory(tx.clone());
    { let c = c.clone(); tokio::spawn(async move { if let Err(e) = watch_power(c, tx).await { eprintln!("power events unavailable: {e}"); } }); }
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        let warm = { let s = engine.s.lock().await; s.hot || s.level == Some(Level::Performance) };
        tokio::select! {
            _ = term.recv() => return Ok(()),
            _ = tokio::time::sleep(Duration::from_secs(30)), if warm => engine.reconsider(&c).await,
            e = rx.recv() => match e {
                Some(Event::Reconsider) => engine.reconsider(&c).await,
                Some(Event::PowerProfile(n)) => engine.follow_power(&c, n).await,
                Some(Event::MemoryPressure) => {
                    let Some(l) = engine.s.lock().await.level else { continue };
                    let _ = tokio::task::spawn_blocking(move || {
                        // Give the foreground everything until the pressure passes.
                        if let Err(e) = tune::background(1, 1) { eprintln!("background work: {e:#}"); }
                        match Tuning::load(Path::new(ROOT), l).and_then(|t| tune::relieve_memory(&t)) { Ok(true) => println!("memory pressure: added compressed swap"), Ok(false) => {} Err(e) => eprintln!("memory pressure: {e:#}") }
                    }).await;
                    let tx = engine.tx.clone();
                    tokio::spawn(async move { tokio::time::sleep(Duration::from_secs(60)).await; let _ = tx.send(Event::PressureOver).await; });
                }
                Some(Event::PressureOver) => {
                    let calm = blackbox_core::hardware::pressure(root, "memory").is_none_or(|p| p < 1.0);
                    let Some(l) = engine.s.lock().await.level.filter(|_| calm) else { continue };
                    let _ = tokio::task::spawn_blocking(move || Tuning::load(Path::new(ROOT), l).and_then(|t| tune::background(t.background_cpu_weight, t.background_io_weight))).await;
                }
                None => return Ok(()),
            },
        }
    }
}
