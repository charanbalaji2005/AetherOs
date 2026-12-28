//! blackbox-session - applies the per-user side of a profile and announces updates.
//!
//! System services cannot change a user's desktop settings, so this small agent
//! runs in the session. It never turns animations back on unless it was the one
//! that turned them off, so an accessibility choice is respected.
use blackbox_core::{config, profile::{Level, Tuning}};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn state() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("blackbox/animations-off")
}
fn gsettings(a: &[&str]) -> Option<String> { let o = Command::new("gsettings").args(a).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()) }
const KEY: [&str; 2] = ["org.gnome.desktop.interface", "enable-animations"];

fn apply(profile: &str) {
    let level = match profile { "lite" => Level::Lite, "balanced" => Level::Balanced, "performance" => Level::Performance, _ => return };
    let Ok(t) = Tuning::load(Path::new("/"), level) else { return };
    let mark = state();
    let on = gsettings(&["get", KEY[0], KEY[1]]).as_deref() == Some("true");
    if !t.animations && on {
        if config::write_atomic(&mark, b"", 0o600).is_ok() { gsettings(&["set", KEY[0], KEY[1], "false"]); }
    } else if t.animations && mark.exists() {
        gsettings(&["set", KEY[0], KEY[1], "true"]);
        let _ = std::fs::remove_file(mark);
    }
    let _ = Command::new("systemctl").args(["--user", "set-property", "--runtime", "background.slice", &format!("CPUWeight={}", t.background_cpu_weight), &format!("IOWeight={}", t.background_io_weight)]).status();
}

async fn announce_updates(session: &zbus::Connection, last: &mut u64) {
    let Ok(raw) = std::fs::read("/run/blackbox/updates.json") else { return };
    let n = serde_json::from_slice::<serde_json::Value>(&raw).ok().and_then(|v| v["count"].as_u64()).unwrap_or(0);
    if n > 0 && n != *last {
        let body = if n == 1 { "One update is ready to install.".to_string() } else { format!("{n} updates are ready to install.") };
        let hints = std::collections::HashMap::<&str, zbus::zvariant::Value>::from([("desktop-entry", "org.blackbox.Control".into())]);
        let _ = session.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "Notify",
            &("BlackBox Settings", 0u32, "software-update-available-symbolic", "Updates available", body, Vec::<&str>::new(), hints, -1i32)).await;
    }
    *last = n;
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let sys = zbus::Connection::system().await?;
    let session = zbus::Connection::session().await?;
    let p = zbus::Proxy::new(&sys, "org.blackbox.Engine1", "/org/blackbox/Engine1", "org.blackbox.Engine1").await?;
    let mut changes = p.receive_property_changed::<String>("Profile").await;
    if let Ok(v) = p.get_property::<String>("Profile").await { apply(&v); }
    let mut last = 0;
    tokio::time::sleep(std::time::Duration::from_secs(60)).await; // let the desktop settle
    announce_updates(&session, &mut last).await;
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(3 * 3600));
    tick.tick().await;
    loop {
        tokio::select! {
            Some(c) = changes.next() => if let Ok(v) = c.get().await { apply(&v) },
            _ = tick.tick() => announce_updates(&session, &mut last).await,
        }
    }
}
