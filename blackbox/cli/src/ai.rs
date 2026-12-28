//! `blackbox ai` - optional, and off until the user sets it up.
//!
//! It talks to any server with an OpenAI-style chat API. The default is Ollama on
//! this computer, so questions stay local. Answers are printed, never executed.
use blackbox_core::config::{read_toml, write_atomic};
use anyhow::{bail, ensure, Context, Result};
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const HELP: &str = "blackbox ai <question>                 ask
blackbox ai --model NAME               choose the model, such as llama3.2
blackbox ai --server URL               use another server (default http://127.0.0.1:11434/v1)
blackbox ai --key                      store an API key in your keyring

For answers that never leave this computer, install Ollama from https://ollama.com
and run \"ollama pull llama3.2\". With any other server, your question is sent there.";
const LOCAL: &str = "http://127.0.0.1:11434/v1";

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Cfg { server: String, model: String }
impl Default for Cfg { fn default() -> Self { Cfg { server: LOCAL.into(), model: String::new() } } }

fn path() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))).context("HOME is not set")?;
    Ok(base.join("blackbox/ai.toml"))
}
fn is_local(u: &str) -> bool { ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"].iter().any(|p| u.starts_with(p)) }
/// Quote a value for curl's config file.
fn q(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r")) }

pub fn run(a: &[String]) -> Result<()> {
    let p = path()?;
    let mut c: Cfg = if p.exists() { read_toml(&p)? } else { Cfg::default() };
    match a.first().map(String::as_str) {
        None | Some("--help" | "-h") => { println!("{HELP}"); return Ok(()); }
        Some("--model") => c.model = a.get(1).context("which model?")?.clone(),
        Some("--server") => {
            let u = a.get(1).context("which server?")?.trim_end_matches('/');
            ensure!(u.starts_with("https://") || is_local(u), "use an https:// address, or http:// for this computer only");
            c.server = u.into();
        }
        Some("--key") => {
            let s = Command::new("secret-tool").args(["store", "--label=BlackBox AI", "service", "blackbox-ai", "server", &c.server]).status().context("starting secret-tool")?;
            ensure!(s.success(), "the key was not stored");
            return Ok(());
        }
        Some(x) if x.starts_with("--") => bail!("unknown option {x} (see blackbox ai --help)"),
        _ => return ask(&c, &a.join(" ")),
    }
    write_atomic(&p, toml_text(&c).as_bytes(), 0o600)?;
    println!("Saved.");
    Ok(())
}
fn toml_text(c: &Cfg) -> String { format!("server = {}\nmodel = {}\n", json!(c.server), json!(c.model)) }

fn ask(c: &Cfg, question: &str) -> Result<()> {
    ensure!(!c.model.is_empty(), "choose a model first, for example: blackbox ai --model llama3.2");
    if !is_local(&c.server) { eprintln!("Asking {} ...", c.server); }
    let key = Command::new("secret-tool").args(["lookup", "service", "blackbox-ai", "server", &c.server]).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|k| !k.is_empty());
    let body = json!({"model": c.model, "messages": [{"role": "user", "content": question}]}).to_string();
    // Everything private goes through stdin, not the command line.
    let mut cfg = format!("url = {}\nheader = \"Content-Type: application/json\"\ndata-binary = {}\n", q(&format!("{}/chat/completions", c.server)), q(&body));
    if let Some(k) = key { cfg += &format!("header = {}\n", q(&format!("Authorization: Bearer {k}"))); }
    let mut p = Command::new("curl").args(["-sS", "--max-time", "300", "-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("starting curl")?;
    p.stdin.take().unwrap().write_all(cfg.as_bytes())?;
    let o = p.wait_with_output()?;
    ensure!(o.status.success(), "{} did not answer: {}{}", c.server, String::from_utf8_lossy(&o.stderr).trim(), if c.server == LOCAL { "\nIs Ollama installed and running?" } else { "" });
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).context("the server sent something that is not a chat reply")?;
    if let Some(e) = v.get("error") { bail!("{}", e["message"].as_str().or(e.as_str()).unwrap_or("the server reported an error")); }
    println!("{}", v["choices"][0]["message"]["content"].as_str().context("the reply was empty")?.trim());
    Ok(())
}
