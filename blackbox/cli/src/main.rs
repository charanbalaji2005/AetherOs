//! `blackbox` - one command for looking after an BlackBox OS computer.
mod ai;
use blackbox_core::hardware::{self, Hardware};
use blackbox_core::{config, devprofiles, drivers, os_name, profile, snapshot};
use anyhow::{bail, ensure, Context, Result};
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::Command;

const HELP: &str = "blackbox - look after your BlackBox OS computer

  status                 profile, temperature, memory, battery and updates
  hardware [--json]      what is in this computer
  drivers                driver state and suggestions
  profile [auto|lite|balanced|performance]
                         show or choose the performance profile
  setup [name] [-y]      list or install a developer environment
  snapshot [list|create <text>|delete <id>|rollback <id>]
  snapshot home [list|create <text>|delete <id>]
                         keep older versions of the files in home folders
  secureboot [status|setup|off]
                         sign the start-up files with keys made on this computer
  doctor                 check for common problems
  ai <question>          ask an AI model you have chosen (see: blackbox ai --help)

  install, remove, upgrade, search, info, history, undo ...
                         packages; see \"blackbox-pkg --help\"";

const PKG: &[&str] = &["install", "remove", "upgrade", "update", "refresh", "search", "info", "list", "files", "owner", "history", "undo", "verify", "clean", "autoremove", "repair"];

fn main() {
    if std::env::args().len() == 1 { blackbox_core::end_with_pipe(); }
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = real(&a) { eprintln!("blackbox: {e:#}"); std::process::exit(1); }
}

fn root() -> bool { rustix::process::geteuid().is_root() }
fn gib(b: u64) -> String { let g = b as f64 / 1e9; if g >= 1000.0 { format!("{:.1} TB", g / 1000.0) } else { format!("{g:.0} GB") } }
fn ask(q: &str) -> Result<bool> {
    ensure!(std::io::stdin().is_terminal(), "confirmation needed: run in a terminal or pass -y");
    print!("{q} [y/N] ");
    std::io::stdout().flush()?;
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    Ok(matches!(s.trim(), "y" | "Y" | "yes"))
}
fn sudo(prog: &str, args: &[String]) -> Result<()> {
    let mut c = if root() { Command::new(prog) } else { let mut c = Command::new("sudo"); c.arg(prog); c };
    let s = c.args(args).status().with_context(|| format!("starting {prog}"))?;
    if !s.success() { std::process::exit(s.code().unwrap_or(1)); }
    Ok(())
}
fn prop(name: &str) -> Option<String> {
    let o = Command::new("busctl").args(["--system", "--json=short", "get-property", "org.blackbox.Engine1", "/org/blackbox/Engine1", "org.blackbox.Engine1", name]).output().ok()?;
    if !o.status.success() { return None; }
    serde_json::from_slice::<serde_json::Value>(&o.stdout).ok()?.get("data")?.as_str().map(Into::into)
}
fn row(k: &str, v: impl std::fmt::Display) { println!("  {k:<14} {v}"); }

fn real(a: &[String]) -> Result<()> {
    let (cmd, rest) = match a.split_first() { Some((c, r)) => (c.as_str(), r), None => ("status", &[][..]) };
    match cmd {
        "-h" | "--help" | "help" => println!("{HELP}"),
        "--version" => println!("blackbox {}", blackbox_core::VERSION),
        "status" => status(),
        "hardware" => hardware_cmd(rest.iter().any(|x| x == "--json"))?,
        "drivers" => for d in drivers::advise(&Hardware::detect()) {
            println!("{} {}\n    {}", if d.ok { "ok " } else { " ! " }, d.device, d.status);
            if let Some(p) = d.package { println!("    Suggested package: {p}   (blackbox install {p})"); }
        },
        "profile" => match rest.first() {
            None => { row("Choice", prop("Mode").context("the BlackBox OS engine is not running")?); row("In force", prop("Profile").unwrap_or_default()); row("Because", prop("Reason").unwrap_or_default()); row("Best fit", prop("Recommended").unwrap_or_default()); }
            Some(m) => {
                m.parse::<config::Mode>()?;
                let o = Command::new("busctl").args(["--system", "--allow-interactive-authorization=yes", "call", "org.blackbox.Engine1", "/org/blackbox/Engine1", "org.blackbox.Engine1", "SetMode", "s", m]).output()?;
                ensure!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr).trim().trim_start_matches("Call failed: "));
                println!("Profile set to {m}.");
            }
        },
        "setup" => setup(rest)?,
        "snapshot" => snapshots(rest)?,
        "secureboot" => {
            let s = Command::new("/usr/lib/blackbox/secureboot").args(rest).status().context("starting the Secure Boot tool")?;
            if !s.success() { std::process::exit(1); }
        }
        "doctor" => doctor()?,
        "ai" => ai::run(rest)?,
        "update" => sudo("blackbox-pkg", &[vec!["upgrade".to_string()], rest.to_vec()].concat())?,
        c if PKG.contains(&c) => {
            if matches!(c, "search" | "info" | "list" | "files" | "owner" | "history" | "verify") {
                let s = Command::new("blackbox-pkg").args(a).status()?;
                if !s.success() { std::process::exit(s.code().unwrap_or(1)); }
            } else { sudo("blackbox-pkg", a)?; }
        }
        x => bail!("unknown command \"{x}\" (see blackbox --help)"),
    }
    Ok(())
}

fn status() {
    let r = Path::new("/");
    println!("{}", os_name(r).unwrap_or_else(|| "Unknown system".into()));
    match prop("Profile") { Some(p) => row("Profile", format!("{p} - {}", prop("Reason").unwrap_or_default())), None => row("Profile", "engine not running") }
    row("CPU heat", hardware::cpu_temperature(r).map_or("no sensor".into(), |t| format!("{t:.0} °C")));
    let m = hardware::meminfo(r);
    let g = |k: &str| m.get(k).copied().unwrap_or(0) as f64 / 1048576.0;
    row("Memory", format!("{:.1} of {:.1} GiB in use", g("MemTotal") - g("MemAvailable"), g("MemTotal")));
    if g("SwapTotal") > 0.0 { row("Swap", format!("{:.1} of {:.1} GiB in use", g("SwapTotal") - g("SwapFree"), g("SwapTotal"))); }
    if let Some(p) = hardware::pressure(r, "memory") { row("Memory wait", format!("{p:.1}% of the last 10 s")); }
    for b in hardware::batteries(r) {
        row("Battery", format!("{} {}{}", b.percent.map_or("?".into(), |p| format!("{p}%")), b.status.unwrap_or_default().to_lowercase(), b.health_percent.map_or(String::new(), |h| format!(", {h}% of its original capacity"))));
    }
    if let Some(n) = std::fs::read("/run/blackbox/updates.json").ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v["count"].as_u64()) { row("Updates", if n == 0 { "none".into() } else { format!("{n} ready (blackbox upgrade)") }); }
}

fn hardware_cmd(json: bool) -> Result<()> {
    let h = Hardware::detect();
    if json { println!("{}", serde_json::to_string_pretty(&h)?); return Ok(()); }
    let na = || "not reported".to_string();
    row("Computer", h.product.clone().unwrap_or_else(na));
    row("Processor", format!("{} ({} cores, {} threads)", h.cpu.model.clone().unwrap_or_else(na), h.cpu.cores, h.cpu.threads));
    row("Virtualisation", h.cpu.virtualization.clone().unwrap_or_else(|| "not available".into()));
    row("Memory", format!("{:.1} GiB", h.memory_gib()));
    for g in &h.gpus { row("Graphics", format!("{} {} [{}]", g.vendor, g.name.as_deref().unwrap_or("(unknown model)"), g.driver.as_deref().unwrap_or("no driver"))); }
    for d in &h.disks { row("Storage", format!("{} {} {}", d.kind, gib(d.bytes), d.model.as_deref().unwrap_or(&d.name))); }
    for n in &h.networks { row("Network", format!("{} {} [{}]", n.kind, n.name, n.driver.as_deref().unwrap_or("no driver"))); }
    row("Bluetooth", if h.bluetooth { "yes" } else { "no" });
    row("Firmware", format!("{}{}", if h.uefi { "UEFI" } else { "legacy BIOS" }, match h.secure_boot { Some(true) => ", Secure Boot on", Some(false) => ", Secure Boot off", None => "" }));
    let (l, why) = profile::recommend(&h);
    row("Best profile", format!("{} ({})", l.title(), why.join(", ")));
    Ok(())
}

fn setup(a: &[String]) -> Result<()> {
    let all = devprofiles::all(Path::new("/"))?;
    let yes = a.iter().any(|x| x == "-y");
    let Some(name) = a.iter().find(|x| !x.starts_with('-')) else {
        for d in &all { println!("  {:<16} {}\n  {:<16} {}", d.id, d.title, "", d.summary); }
        println!("\nInstall one with: blackbox setup <name>");
        return Ok(());
    };
    let d = all.iter().find(|d| d.id == *name).with_context(|| format!("there is no developer environment called \"{name}\""))?;
    ensure!(!root(), "run this as your own user; it asks for a password when needed");
    println!("{}\n{}\n", d.title, d.summary);
    if !d.packages.is_empty() { println!("Packages:  {}", d.packages.join(", ")); }
    if !d.flatpaks.is_empty() { println!("Flathub:   {}", d.flatpaks.join(", ")); }
    if !d.user_commands.is_empty() { println!("Then, as you:"); for c in &d.user_commands { println!("  {}", c.join(" ")); } }
    if d.extra_download_mib > 0 { println!("Extra download: about {} MB", d.extra_download_mib); }
    if !yes && !ask("\nContinue?")? { return Ok(()); }
    if !d.packages.is_empty() { sudo("blackbox-pkg", &[vec!["-y".into(), "install".into()], d.packages.clone()].concat())?; }
    for f in &d.flatpaks { ensure!(Command::new("flatpak").args(["install", "-y", "flathub", f]).status()?.success(), "{f} could not be installed"); }
    let home = std::env::var("HOME")?;
    for c in &d.user_commands {
        let c: Vec<String> = c.iter().map(|x| x.strip_prefix("~/").map_or(x.clone(), |r| format!("{home}/{r}"))).collect();
        ensure!(Command::new(&c[0]).args(&c[1..]).status()?.success(), "this step failed: {}", c.join(" "));
    }
    println!("\n{} is ready.", d.title);
    if !d.notes.is_empty() { println!("{}", d.notes); }
    Ok(())
}

fn home_snapshots(a: &[String]) -> Result<()> {
    if !snapshot::supported() { bail!("snapshots need a Btrfs installation made by the BlackBox OS installer"); }
    let id = || -> Result<u32> { a.get(1).context("which home snapshot? give its number")?.parse().context("the snapshot number is not valid") };
    let cmd = a.first().map(String::as_str).unwrap_or("list");
    ensure!(cmd == "list" || root(), "administrator rights are needed: sudo blackbox snapshot home {}", a.join(" "));
    match cmd {
        "list" => for (s, p) in snapshot::home::list()? { println!("  {:>4}  {}  {}", s.id, p.display(), s.description); },
        "create" => { let (s, p) = snapshot::home::create(&if a.len() > 1 { a[1..].join(" ") } else { "Manual snapshot".into() })?; println!("Home snapshot {} created. Older versions of your files are in {}.", s.id, p.display()); }
        "delete" => { snapshot::home::delete(id()?)?; println!("Deleted."); }
        x => bail!("unknown command \"{x}\""),
    }
    Ok(())
}

fn snapshots(a: &[String]) -> Result<()> {
    if a.first().is_some_and(|x| x == "home") { return home_snapshots(&a[1..]); }
    let id = || -> Result<u32> { a.get(1).context("which snapshot? give its number")?.parse().context("the snapshot number is not valid") };
    match a.first().map_or("list", String::as_str) {
        "list" => {
            if !snapshot::supported() { bail!("snapshots need a Btrfs installation made by the BlackBox OS installer"); }
            for s in snapshot::list()? {
                let when = Command::new("date").args(["-d", &format!("@{}", s.created), "+%Y-%m-%d %H:%M"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                println!("{:>4}  {when}  {}{}", s.id, s.description, if s.automatic { "" } else { "  (kept)" });
            }
        }
        x => {
            ensure!(root(), "administrator rights are needed: sudo blackbox snapshot {}", a.join(" "));
            match x {
                "create" => println!("Snapshot {} created.", snapshot::create(&if a.len() > 1 { a[1..].join(" ") } else { "Manual snapshot".into() }, false)?.id),
                "delete" => { snapshot::delete(id()?)?; println!("Deleted."); }
                "rollback" => { let i = id()?; snapshot::rollback(i)?; println!("Snapshot {i} will be used from the next restart. Your home folder is not affected."); }
                x => bail!("unknown snapshot command \"{x}\""),
            }
        }
    }
    Ok(())
}

fn doctor() -> Result<()> {
    let mut bad = 0;
    let mut check = |ok: bool, good: &str, fix: &str| { println!("{} {}", if ok { "ok " } else { " ! " }, if ok { good } else { fix }); if !ok { bad += 1; } };
    let sys = |a: &[&str]| Command::new("systemctl").args(a).output().map(|o| (o.status.success(), String::from_utf8_lossy(&o.stdout).trim().to_string())).unwrap_or((false, String::new()));
    let failed = sys(&["--failed", "--plain", "--no-legend"]).1;
    let names: Vec<_> = failed.lines().filter_map(|l| l.split_whitespace().next()).collect();
    check(names.is_empty(), "No services have failed", &format!("Failed services: {}  (journalctl -b -u NAME)", names.join(", ")));
    for (u, n) in [("blackboxd", "BlackBox OS engine"), ("NetworkManager", "Network manager"), ("gdm", "Login screen")] { check(sys(&["is-active", "--quiet", u]).0, &format!("{n} is running"), &format!("{n} is not running  (systemctl status {u})")); }
    check(sys(&["is-active", "--quiet", "nftables"]).0, "Firewall is on", "Firewall is off  (sudo systemctl enable --now nftables)");
    check(std::fs::read_to_string("/sys/module/apparmor/parameters/enabled").is_ok_and(|s| s.trim() == "Y"), "AppArmor is on", "AppArmor is off");
    if let Ok(v) = rustix::fs::statvfs("/") { let p = 100 - v.f_bavail * 100 / v.f_blocks.max(1); check(p < 90, &format!("System disk is {p}% full"), &format!("System disk is {p}% full: free some space  (sudo blackbox clean)")); }
    let hw = Hardware::detect();
    let no = drivers::advise(&hw).into_iter().filter(|d| !d.ok).map(|d| d.device).collect::<Vec<_>>();
    check(no.is_empty(), "Every device has a driver", &format!("No driver for: {}  (blackbox drivers)", no.join("; ")));
    for r in ["etc/shadow"] { check(std::fs::metadata(Path::new("/").join(r)).is_ok_and(|m| std::os::unix::fs::MetadataExt::mode(&m) & 0o077 == 0), "Password file is private", "Password file can be read by others  (sudo chmod 600 /etc/shadow)"); }
    println!("\n{}", if bad == 0 { "No problems found.".into() } else { format!("{bad} thing(s) need attention.") });
    if bad > 0 { std::process::exit(1); }
    Ok(())
}
