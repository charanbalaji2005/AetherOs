//! Usage: blackbox-install [--source DIR] < config.json     (run as root)
//!        blackbox-install --list-disks
//! Progress is printed as one JSON object per line.
use blackbox_installer::{disks, install, Config};
use std::io::{Read, Write};
use std::path::PathBuf;

fn say(v: serde_json::Value) { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{v}"); let _ = o.flush(); }

fn main() {
    let mut source = PathBuf::from("/run/rootfsbase");
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--source" => source = a.next().map(PathBuf::from).unwrap_or(source),
            "--list-disks" => match disks::list() { Ok(d) => { println!("{}", serde_json::to_string(&d).unwrap()); return; } Err(e) => { eprintln!("blackbox-install: {e:#}"); std::process::exit(1) } },
            _ => { eprintln!("usage: blackbox-install [--source DIR] < config.json | --list-disks"); std::process::exit(2) }
        }
    }
    let r = (|| {
        let mut s = String::new();
        std::io::stdin().take(1 << 20).read_to_string(&mut s)?;
        let c: Config = serde_json::from_str(&s).map_err(|e| anyhow::anyhow!("invalid settings: line {} column {}", e.line(), e.column()))?;
        let mut last = (u32::MAX, String::new());
        install::install(&c, &source, &mut |p, m| if (p, m) != (last.0, last.1.as_str()) { last = (p, m.into()); say(serde_json::json!({"percent": p, "message": m})) })
    })();
    if let Err(e) = r { say(serde_json::json!({"error": format!("{e:#}")})); std::process::exit(1); }
    say(serde_json::json!({"done": true}));
}
