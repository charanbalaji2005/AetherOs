use blackbox_pkg::manager::{Listing, Plan};
use blackbox_pkg::{db::Db, repo, Manager};
use anyhow::{bail, ensure, Result};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

const HELP: &str = "BlackBox Package Manager (bpm, blackbox-pkg)

Usage: bpm [-y] <command>      (sudo bpm for anything that changes the system)

  refresh                    download current package lists
  install <name|file>...     install packages
  remove [--cascade] <name>  remove packages (and dependencies nothing else uses)
  upgrade, update            install all updates (gets the lists first)
  autoremove                 remove dependencies nothing needs
  search [text]              find packages
  info <name>                show details
  list [--explicit]          list installed packages
  files <name>               list a package's files
  owner <path>               which package a file came from
  history                    past transactions
  undo [id]                  go back to the versions before a transaction
  verify                     check installed files against their checksums
  clean                      delete cached downloads that are no longer needed
  repair                     restore the package database from its backup

Publishing:
  keygen <dir> <name>        create a signing key pair
  publish <dir> <key>        index and sign a folder of packages

  -y           do not ask for confirmation
  --root DIR   work on another system tree
  --no-triggers   do not rebuild system caches (image building)";

fn main() {
    if let Err(e) = real() {
        eprintln!("blackbox-pkg: {e:#}");
        std::process::exit(1);
    }
}

pub fn size(b: u64) -> String {
    match b { 0..=1023 => format!("{b} B"), 1024..=1048575 => format!("{:.0} KiB", b as f64 / 1024.0), 1048576..=1073741823 => format!("{:.1} MiB", b as f64 / 1048576.0), _ => format!("{:.2} GiB", b as f64 / 1073741824.0) }
}

fn confirm(p: &Plan, yes: bool) -> Result<bool> {
    for (t, v) in [("Install", &p.install), ("Upgrade", &p.upgrade), ("Remove", &p.remove)] {
        if v.is_empty() { continue; }
        println!("{t} ({}):", v.len());
        for s in v {
            println!("  {}  {}", s.name, match (&s.from, &s.to) { (Some(a), Some(b)) => format!("{a} -> {b}"), (a, b) => a.as_ref().or(b.as_ref()).cloned().unwrap_or_default() });
        }
    }
    println!("Download: {}   Disk: {}{}", size(p.download_bytes), if p.size_change < 0 { "-" } else { "+" }, size(p.size_change.unsigned_abs()));
    if yes { return Ok(true); }
    ensure!(std::io::stdin().is_terminal(), "confirmation needed: run in a terminal or pass -y");
    print!("Continue? [y/N] ");
    std::io::stdout().flush()?;
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    Ok(matches!(s.trim(), "y" | "Y" | "yes"))
}

fn progress() -> impl FnMut(&str, &str, u32) {
    let tty = std::io::stderr().is_terminal();
    let mut last = String::new();
    move |stage, detail, pct| {
        let line = format!("{stage}: {detail}");
        if tty { eprint!("\r\x1b[K[{pct:3}%] {line}"); if stage == "done" { eprintln!(); } } else if line != last { eprintln!("[{pct:3}%] {line}"); }
        last = line;
    }
}

fn real() -> Result<()> {
    let (mut root, mut yes, mut triggers, mut cascade, mut explicit) = (PathBuf::from("/"), false, true, false, false);
    let mut args: Vec<String> = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--root" => root = it.next().map(PathBuf::from).ok_or_else(|| anyhow::anyhow!("--root needs a folder"))?,
            "-y" | "--yes" => yes = true,
            "--no-triggers" => triggers = false,
            "--cascade" => cascade = true,
            "--explicit" => explicit = true,
            "-h" | "--help" | "help" => { println!("{HELP}"); return Ok(()); }
            "--version" => { println!("blackbox-pkg {}", blackbox_core::VERSION); return Ok(()); }
            x if x.starts_with('-') => bail!("unknown option {x}"),
            _ => args.push(a),
        }
    }
    let root: &Path = &root;
    let Some((cmd, rest)) = args.split_first() else { println!("{HELP}"); return Ok(()) };
    // "bpm search x | head" ends quietly. Commands that change the system must not be ended by a closed pipe.
    if matches!(cmd.as_str(), "search" | "list" | "info" | "files" | "owner" | "history") { blackbox_core::end_with_pipe(); }
    let one = || rest.first().map(String::as_str).ok_or_else(|| anyhow::anyhow!("\"{cmd}\" needs an argument"));
    let run = |m: &mut Manager, p: Plan, what: &str| -> Result<()> {
        if p.is_empty() { println!("Nothing to do."); return Ok(()); }
        if !confirm(&p, yes)? { println!("Cancelled."); return Ok(()); }
        m.triggers = triggers;
        m.commit(&p, what, &mut progress())?;
        Ok(())
    };
    let row = |l: &Listing| println!("{:<32} {:<18} {}{}", l.info.name, l.available.as_ref().or(l.installed.as_ref()).map_or("", |v| v), l.info.summary, if l.installed.is_some() { "  [installed]" } else { "" });
    match cmd.as_str() {
        "refresh" => Manager::open(root, true)?.refresh(&mut progress())?,
        "install" => { ensure!(!rest.is_empty(), "say what to install"); let mut m = Manager::open(root, true)?; let p = m.plan_install(rest)?; run(&mut m, p, &format!("Install {}", rest.iter().take(4).map(|r| r.rsplit('/').next().unwrap_or(r)).collect::<Vec<_>>().join(", ")))? }
        "remove" => { ensure!(!rest.is_empty(), "say what to remove"); let mut m = Manager::open(root, true)?; let p = m.plan_remove(rest, cascade)?; run(&mut m, p, &format!("Remove {}", rest.join(", ")))? }
        "upgrade" | "update" => { let mut m = Manager::open(root, true)?; m.refresh(&mut progress())?; eprintln!(); let p = m.plan_upgrade()?; run(&mut m, p, "System update")? }
        "autoremove" => { let mut m = Manager::open(root, true)?; let p = m.plan_autoremove()?; run(&mut m, p, "Remove unneeded packages")? }
        "undo" => { let mut m = Manager::open(root, true)?; let (id, p) = m.plan_undo(rest.first().map(|s| s.parse()).transpose()?)?; run(&mut m, p, &format!("Undo transaction {id}"))? }
        "search" => { let v = Manager::open(root, false)?.search(&rest.join(" "))?; if v.is_empty() { bail!("nothing found") } v.iter().for_each(row) }
        "list" => for l in Manager::open(root, false)?.listing()?.iter().filter(|l| l.installed.is_some()) { let _ = explicit; println!("{} {}", l.info.name, l.installed.as_deref().unwrap_or("")); },
        "info" => {
            let l = Manager::open(root, false)?.info(one()?)?;
            println!("Name:       {}\nSummary:    {}\nInstalled:  {}\nAvailable:  {}\nLicence:    {}\nHomepage:   {}\nSize:       {}\nNeeds:      {}\nProvides:   {}", l.info.name, l.info.summary, l.installed.as_deref().unwrap_or("no"),
                l.available.as_deref().unwrap_or("not in any repository"), l.info.license, l.info.url, size(l.info.installed_size), l.info.depends.join(", "), l.info.provides.join(", "));
        }
        "files" => for f in Manager::open(root, false)?.files(one()?)? { println!("/{f}"); },
        "owner" => match Manager::open(root, false)?.owner(one()?)? { Some(p) => println!("{p}"), None => bail!("no package owns {}", one()?) },
        "history" => for h in Manager::open(root, false)?.history(30)? {
            println!("{:>4}  {:<11} {}{}", h.id, h.status, h.summary, h.snapshot.map_or(String::new(), |s| format!("  (snapshot {s})")));
            for c in h.changes.iter().take(8) { println!("        {} {} -> {}", c.name, c.old.as_deref().unwrap_or("-"), c.new.as_deref().unwrap_or("-")); }
            if h.changes.len() > 8 { println!("        and {} more", h.changes.len() - 8); }
        },
        "verify" => { let v = Manager::open(root, false)?.verify()?; for l in &v { println!("{l}"); } ensure!(v.is_empty(), "{} problem(s) found", v.len()); println!("All files match."); }
        "clean" => println!("Freed {}.", size(Manager::open(root, true)?.clean_cache()?)),
        "repair" => { Db::restore_backup(root)?; println!("The package database was restored from its backup."); }
        "keygen" => { ensure!(rest.len() == 2, "usage: keygen <dir> <name>"); repo::keygen(Path::new(&rest[0]), &rest[1])?; println!("Keep {}.key secret; ship {}.pub.", rest[1], rest[1]); }
        "publish" => { ensure!(rest.len() == 2, "usage: publish <dir> <key>"); println!("{} packages signed.", repo::publish(Path::new(&rest[0]), Path::new(&rest[1]))?); }
        x => bail!("unknown command \"{x}\" (see --help)"),
    }
    Ok(())
}
