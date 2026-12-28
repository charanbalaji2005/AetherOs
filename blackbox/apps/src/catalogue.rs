//! The applications on Flathub. Flatpak keeps their description as a large AppStream file; it is read once after each
//! change and kept in a small SQLite database, so that the store opens quickly and works without a connection.
use anyhow::{Context, Result};
use quick_xml::{events::Event, Reader};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

pub const LIST: &str = "/var/lib/flatpak/appstream/flathub/x86_64";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub id: String, pub reference: String, pub name: String, pub summary: String, pub description: String, pub developer: String, pub license: String, pub homepage: String,
    pub categories: Vec<String>, pub keywords: Vec<String>, pub icon: String, pub version: String, pub released: i64, pub shots: Vec<String>, pub verified: bool,
}

impl App {
    pub fn icon_file(&self) -> Option<PathBuf> {
        if self.icon.is_empty() { return None; }
        ["128x128", "64x64"].iter().map(|s| Path::new(LIST).join("active/icons").join(s).join(&self.icon)).find(|p| p.exists())
    }
    fn has(&self, c: &str) -> bool { self.categories.iter().any(|x| x == c) }
    fn about(&self, words: &[&str]) -> bool {
        let text = format!(" {} {} {} ", self.name, self.summary, self.keywords.join(" ")).to_lowercase();
        let text: String = text.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
        words.iter().any(|w| text.contains(&format!(" {w} ")))
    }
    pub fn is_in(&self, category: &str) -> bool {
        match category {
            "development" => self.has("Development"), "games" => self.has("Game"), "graphics" => self.has("Graphics") || self.has("Photography"),
            "ai" => self.about(&["ai", "llm", "llms", "machine learning", "neural", "chatgpt", "ollama", "stable diffusion", "deep learning", "transcription", "jupyter"]),
            "devops" => self.about(&["docker", "podman", "kubernetes", "container", "containers", "ssh", "database", "sql", "postgresql", "mysql", "redis", "git", "api", "terraform", "ansible", "ci", "devops", "server"]) && !self.has("Game"),
            "office" => self.has("Office"), "media" => self.has("AudioVideo") || self.has("Audio") || self.has("Video"),
            "internet" => self.has("Network"), "learning" => self.has("Education") || self.has("Science"), "tools" => self.has("Utility") || self.has("System"), _ => false,
        }
    }
    /// How well the application fits what was typed; 0 when it does not.
    fn score(&self, q: &str, words: &[&str]) -> u32 {
        let (name, id) = (self.name.to_lowercase(), self.id.to_lowercase());
        let mut s = if name == q { 200 } else if name.starts_with(q) { 120 } else if name.contains(q) { 80 } else if id.contains(q) { 40 } else { 0 };
        let (sum, desc) = (self.summary.to_lowercase(), self.description.to_lowercase());
        for w in words {
            let k = if name.contains(w) { 30 } else if self.keywords.iter().any(|k| k.to_lowercase() == *w) { 20 } else if sum.contains(w) { 12 } else if desc.contains(w) { 2 } else { 0 };
            if k == 0 && s == 0 { return 0; } // every word has to appear somewhere
            s += k;
        }
        if s > 0 && self.verified { s += 3; }
        s
    }
}

pub fn search<'a>(apps: &'a [App], text: &str) -> Vec<&'a App> {
    let q = text.trim().to_lowercase();
    if q.is_empty() { return Vec::new(); }
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut v: Vec<(u32, &App)> = apps.iter().map(|a| (a.score(&q, &words), a)).filter(|x| x.0 > 0).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase())));
    v.into_iter().map(|x| x.1).collect()
}

/// Read an AppStream catalogue. Only applications in the default language are kept.
pub fn parse(xml: impl std::io::BufRead) -> Result<Vec<App>> {
    let mut r = Reader::from_reader(xml);
    r.config_mut().check_end_names = false;
    let (mut buf, mut out, mut path): (Vec<u8>, Vec<App>, Vec<String>) = (Vec::new(), Vec::new(), Vec::new());
    let (mut a, mut text, mut skip, mut icon_ok, mut verified_key, mut shot_ok, mut best) = (App::default(), String::new(), 0usize, false, false, false, 0u32);
    loop {
        let ev = r.read_event_into(&mut buf).context("the list of applications is damaged")?;
        let empty = matches!(ev, Event::Empty(_));
        match ev {
            Event::Start(e) | Event::Empty(e) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let at = |k: &str| e.try_get_attribute(k).ok().flatten().and_then(|v| v.unescape_value().ok().map(|x| x.into_owned()));
                if skip > 0 || at("xml:lang").is_some() { if !empty { skip += 1; } buf.clear(); continue; }
                match tag.as_str() {
                    "component" => { a = App::default(); best = 0; }
                    "icon" => icon_ok = at("type").as_deref() == Some("cached"),
                    "value" => verified_key = at("key").as_deref() == Some("flathub::verification::verified"),
                    "image" => { let w: u32 = at("width").and_then(|w| w.parse().ok()).unwrap_or(0); shot_ok = w <= 1300 && (w > best || best == 0); if shot_ok { best = w.max(1); } }
                    "screenshot" => { best = 0; a.shots.push(String::new()); }
                    "release" if a.version.is_empty() => { a.version = at("version").unwrap_or_default(); a.released = at("timestamp").and_then(|t| t.parse().ok()).unwrap_or(0); }
                    "li" => a.description.push_str("\n • "), "ul" | "ol" if path.iter().any(|p| p == "description") => {}
                    "p" if path.last().is_some_and(|p| p == "description") && !a.description.is_empty() => a.description.push_str("\n\n"),
                    _ => {}
                }
                if !matches!(tag.as_str(), "em" | "code") { text.clear(); }
                if !empty { path.push(tag); }
            }
            Event::Text(t) if skip == 0 => text.push_str(&t.decode().map(|x| x.into_owned()).unwrap_or_default()),
            Event::CData(t) if skip == 0 => text.push_str(&String::from_utf8_lossy(&t)),
            Event::GeneralRef(g) if skip == 0 => match &g[..] { b"amp" => text.push('&'), b"lt" => text.push('<'), b"gt" => text.push('>'), b"quot" => text.push('"'), b"apos" => text.push('\''), _ => if let Ok(Some(c)) = g.resolve_char_ref() { text.push(c) } },
            Event::End(_) => {
                if skip > 0 { skip -= 1; buf.clear(); continue; }
                let tag = path.pop().unwrap_or_default();
                let parent = path.last().map_or("", String::as_str);
                let raw = std::mem::take(&mut text);
                let t = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                match (parent, tag.as_str()) {
                    ("component", "id") => a.id = t.trim_end_matches(".desktop").into(), ("component", "name") => a.name = t, ("component", "summary") => a.summary = t,
                    ("developer", "name") | ("component", "developer_name") if a.developer.is_empty() => a.developer = t, ("component", "project_license") => a.license = t,
                    ("component", "url") if a.homepage.is_empty() => a.homepage = t, ("categories", "category") => a.categories.push(t), ("keywords", "keyword") => a.keywords.push(t),
                    ("component", "icon") if icon_ok => a.icon = t, ("component", "bundle") => a.reference = t, (_, "value") if verified_key => a.verified = t == "true",
                    ("screenshot", "image") if shot_ok => if let Some(s) = a.shots.last_mut() { *s = t },
                    ("description", "p") | (_, "li") => a.description.push_str(&t),
                    (_, "em" | "code") => { text = raw; } // stays part of the sentence around it
                    ("components", "component") => { a.shots.retain(|s| s.starts_with("https://")); let d = std::mem::take(&mut a); if d.reference.starts_with("app/") && !d.name.is_empty() { out.push(d); } }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

/// Which version of the list is on this computer.
pub fn stamp() -> Option<String> { std::fs::read_link(Path::new(LIST).join("active")).ok().map(|p| p.to_string_lossy().into_owned()) }

pub fn load(cache: &Path) -> Result<Vec<App>> { load_from(cache, &Path::new(LIST).join("active/appstream.xml.gz"), &stamp().context("no list yet")?) }

fn load_from(cache: &Path, list: &Path, stamp: &str) -> Result<Vec<App>> {
    const FORMAT: &str = "1";
    std::fs::create_dir_all(cache)?;
    let file = cache.join("catalogue.db");
    let open = || -> Result<Connection> {
        let c = Connection::open(&file)?;
        c.execute_batch("PRAGMA journal_mode=MEMORY; PRAGMA synchronous=OFF; CREATE TABLE IF NOT EXISTS about(key TEXT PRIMARY KEY, value TEXT); CREATE TABLE IF NOT EXISTS apps(id TEXT, ref TEXT, name TEXT, summary TEXT, description TEXT, developer TEXT, license TEXT, homepage TEXT, categories TEXT, keywords TEXT, icon TEXT, version TEXT, released INTEGER, shots TEXT, verified INTEGER);")?;
        Ok(c)
    };
    let mut c = match open() { Ok(c) => c, Err(_) => { let _ = std::fs::remove_file(&file); open()? } }; // a damaged cache is made again
    let want = format!("{FORMAT} {stamp}");
    let have: Option<String> = c.query_row("SELECT value FROM about WHERE key='list'", [], |r| r.get(0)).ok();
    if have.as_deref() != Some(&want) {
        let apps = parse(std::io::BufReader::new(flate2::read::MultiGzDecoder::new(std::fs::File::open(list)?)))?;
        let t = c.transaction()?;
        t.execute("DELETE FROM apps", [])?;
        { let mut q = t.prepare("INSERT INTO apps VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")?;
          for a in &apps { q.execute(params![a.id, a.reference, a.name, a.summary, a.description, a.developer, a.license, a.homepage, a.categories.join("\n"), a.keywords.join("\n"), a.icon, a.version, a.released, a.shots.join("\n"), a.verified])?; } }
        t.execute("INSERT OR REPLACE INTO about VALUES('list', ?)", [&want])?;
        t.commit()?;
    }
    let list = |s: String| s.split('\n').filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>();
    let mut q = c.prepare("SELECT * FROM apps ORDER BY name COLLATE NOCASE")?;
    let v = q.query_map([], |r| Ok(App { id: r.get(0)?, reference: r.get(1)?, name: r.get(2)?, summary: r.get(3)?, description: r.get(4)?, developer: r.get(5)?, license: r.get(6)?, homepage: r.get(7)?, categories: list(r.get(8)?), keywords: list(r.get(9)?), icon: r.get(10)?, version: r.get(11)?, released: r.get(12)?, shots: list(r.get(13)?), verified: r.get(14)? }))?.collect::<Result<Vec<_>, _>>()?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    const XML: &str = r#"<?xml version="1.0"?><components version="0.8" origin="flathub">
<component type="desktop-application"><id>org.videolan.VLC</id><name>VLC</name><name xml:lang="de">VLC auf Deutsch</name><summary>Play music &amp; films</summary>
<description><p>The <em>free</em> player.</p><p xml:lang="fr">Non</p><ul><li>Plays all</li><li>No spyware</li></ul><p>Enjoy.</p></description><developer id="x"><name>VideoLAN et al.</name></developer>
<project_license>GPL-2.0-or-later</project_license><url type="homepage">https://www.videolan.org</url><categories><category>AudioVideo</category><category>Player</category></categories><keywords><keyword>dvd</keyword></keywords>
<icon type="cached" height="64" width="64">org.videolan.VLC.png</icon><icon type="remote">https://no</icon>
<screenshots><screenshot type="default"><image type="source" width="1920" height="1080">https://a/big.png</image><image type="thumbnail" width="624" height="351">https://a/624.png</image><image type="thumbnail" width="1248" height="702">https://a/1248.png</image></screenshot></screenshots>
<releases><release timestamp="1700000000" version="3.0.20"/><release timestamp="1600000000" version="3.0.1"/></releases><bundle type="flatpak" runtime="org.kde.Platform/x86_64/5.15">app/org.videolan.VLC/x86_64/stable</bundle><custom><value key="flathub::verification::verified">true</value></custom></component>
<component type="addon"><id>org.videolan.VLC.Plugin.x</id><name>Plugin</name><bundle type="flatpak">runtime/org.videolan.VLC.Plugin.x/x86_64/stable</bundle></component>
<component type="desktop-application"><id>org.gimp.GIMP</id><name>GIMP</name><summary>Edit pictures</summary><description><p>Not a film player.</p></description><categories><category>Graphics</category></categories><bundle type="flatpak">app/org.gimp.GIMP/x86_64/stable</bundle></component></components>"#;
    #[test]
    fn reads_the_catalogue() {
        let v = parse(XML.as_bytes()).unwrap();
        assert_eq!(v.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["VLC", "GIMP"]);
        let a = &v[0];
        assert_eq!((a.summary.as_str(), a.developer.as_str(), a.version.as_str(), a.released, a.verified), ("Play music & films", "VideoLAN et al.", "3.0.20", 1_700_000_000, true));
        assert_eq!(a.description, "The free player.\n • Plays all\n • No spyware\n\nEnjoy.");
        assert_eq!((a.icon.as_str(), a.shots.clone()), ("org.videolan.VLC.png", vec!["https://a/1248.png".to_string()]));
        assert!(a.is_in("media") && !a.is_in("graphics") && v[1].is_in("graphics"));
    }
    #[test]
    fn finds_the_best_first() {
        let v = parse(XML.as_bytes()).unwrap();
        let names = |q: &str| search(&v, q).iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("vlc"), ["VLC"]); assert_eq!(names("player"), ["VLC", "GIMP"]); assert_eq!(names("edit pictures"), ["GIMP"]); assert_eq!(names("dvd"), ["VLC"]); assert!(names("qwertz").is_empty() && names("  ").is_empty());
    }
    #[test]
    fn keeps_a_database_and_repairs_it() {
        let d = std::env::temp_dir().join(format!("bbstore-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let f = d.join("l.gz"); { use std::io::Write; let mut g = flate2::write::GzEncoder::new(std::fs::File::create(&f).unwrap(), flate2::Compression::fast()); g.write_all(XML.as_bytes()).unwrap(); g.finish().unwrap(); }
        let first = load_from(&d, &f, "a").unwrap(); assert_eq!(first.len(), 2);
        std::fs::remove_file(&f).unwrap(); assert_eq!(load_from(&d, &f, "a").unwrap(), first, "read from the database alone"); assert!(load_from(&d, &f, "b").is_err(), "a new list has to be read");
        std::fs::write(d.join("catalogue.db"), b"rubbish").unwrap(); assert!(load_from(&d, &f, "a").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
