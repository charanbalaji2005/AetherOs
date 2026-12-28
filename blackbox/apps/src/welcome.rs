//! BlackBox Welcome - first-run setup for each user.
//!
//! Appearance and performance choices apply at once. Anything that downloads is
//! collected and only runs on the last screen, after the user has seen the list.
mod common;
use adw::prelude::*;
use blackbox_core::{config::write_atomic, devprofiles, drivers, hardware::Hardware, profile};
use common::*;
use gtk::{gio, glib, glib::clone, glib::variant::ToVariant};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

const SCHEMA: u32 = 1;
const STEPS: [&str; 12] = ["welcome", "personal", "hardware", "network", "appearance", "performance", "drivers", "privacy", "apps", "developer", "recovery", "finish"];

/// `~/.config/blackbox/onboarding.json`. Contains no secrets.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    schema: u32,
    step: String,
    completed: bool,
    completed_at: Option<i64>,
    profile: Option<String>,
    color_scheme: Option<String>,
    check_updates: Option<bool>,
    share_diagnostics: bool,
    apps: BTreeSet<String>,
    developer: BTreeSet<String>,
    driver_packages: BTreeSet<String>,
    snapshot: bool,
}
impl Saved {
    fn path() -> PathBuf { glib::user_config_dir().join("blackbox/onboarding.json") }
    fn load() -> Saved {
        let s: Saved = std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // A file from a newer version or a damaged one starts over rather than misbehaving.
        if s.schema > SCHEMA { Saved { completed: s.completed, ..Default::default() } } else { s }
    }
    fn store(&self) -> anyhow::Result<()> { write_atomic(&Self::path(), &serde_json::to_vec_pretty(&Saved { schema: SCHEMA, ..self.clone() })?, 0o600) }
}

const APPS: [(&str, &str, &str); 12] = [
    ("org.mozilla.firefox", "Firefox", "Web browser that keeps itself up to date"), ("org.libreoffice.LibreOffice", "LibreOffice", "Documents, spreadsheets and presentations"),
    ("org.mozilla.Thunderbird", "Thunderbird", "Email and calendar"), ("org.videolan.VLC", "VLC", "Plays almost any video or music file"), ("org.gnome.Rhythmbox3", "Rhythmbox", "Music library"), ("org.gimp.GIMP", "GIMP", "Photo editing"),
    ("com.visualstudio.code", "Visual Studio Code", "Code editor"), ("org.gnome.Boxes", "Boxes", "Virtual machines"), ("org.wireshark.Wireshark", "Wireshark", "Looks inside network traffic"),
    ("org.gnome.Connections", "Connections", "Other computers' desktops"), ("com.obsproject.Studio", "OBS Studio", "Screen recording and streaming"), ("com.valvesoftware.Steam", "Steam", "Games"),
];

struct Ui { win: adw::ApplicationWindow, toasts: adw::ToastOverlay, stack: gtk::Stack, back: gtk::Button, next: gtk::Button, bar: gtk::ProgressBar, saved: RefCell<Saved>, step: Cell<usize>, busy: Cell<bool>, finish: gtk::Box }
type U = Rc<Ui>;

fn main() -> glib::ExitCode {
    // Started at login: leave quietly when there is nothing to do.
    if std::env::args().any(|a| a == "--autostart") && (Saved::load().completed || std::path::Path::new("/etc/blackbox/live").exists()) { return glib::ExitCode::SUCCESS; }
    let app = init("org.blackbox.Welcome");
    app.connect_activate(|a| if let Some(w) = a.active_window() { w.present() } else { build(a) });
    app.run_with_args::<&str>(&[])
}

fn build(app: &adw::Application) {
    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::SlideLeftRight).vexpand(true).hhomogeneous(false).build();
    let back = gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text("Back").build();
    let next = button("Continue", "suggested-action");
    next.add_css_class("pill");
    next.set_halign(gtk::Align::Center);
    next.set_margin_top(12);
    next.set_margin_bottom(24);
    let bar = gtk::ProgressBar::builder().accessible_role(gtk::AccessibleRole::ProgressBar).build();
    bar.add_css_class("osd");
    let header = adw::HeaderBar::builder().show_title(false).build();
    header.pack_start(&back);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.add_top_bar(&bar);
    view.set_content(Some(&stack));
    view.add_bottom_bar(&next);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&view));
    let win = adw::ApplicationWindow::builder().application(app).title("Welcome").default_width(760).default_height(680).width_request(360).height_request(480).content(&toasts).build();
    let u: U = Rc::new(Ui { win, toasts, stack, back, next, bar, saved: RefCell::new(Saved::load()), step: Cell::new(0), busy: Cell::new(false), finish: gtk::Box::new(gtk::Orientation::Vertical, 18) });
    let pages: [fn(&U) -> gtk::Widget; 12] = [welcome, personal, hardware, network, appearance, performance, drivers_page, privacy, apps, developer, recovery, finish];
    for (n, f) in STEPS.iter().zip(pages) { u.stack.add_named(&f(&u), Some(n)); }
    u.back.connect_clicked(clone!(#[strong] u, move |_| go(&u, u.step.get().saturating_sub(1))));
    u.next.connect_clicked(clone!(#[strong] u, move |_| {
        let s = u.step.get();
        if s + 1 < STEPS.len() { go(&u, s + 1); } else if u.saved.borrow().completed { u.win.close(); } else { glib::spawn_future_local(apply(u.clone())); }
    }));
    // Resume where an interrupted run stopped.
    let at = { let s = u.saved.borrow(); if s.completed { 0 } else { STEPS.iter().position(|x| *x == s.step).unwrap_or(0) } };
    u.saved.borrow_mut().completed = false;
    go(&u, at);
    u.win.present();
}

fn go(u: &U, i: usize) {
    if u.busy.get() { return; }
    u.step.set(i);
    u.stack.set_visible_child_name(STEPS[i]);
    u.back.set_visible(i > 0);
    u.bar.set_fraction(i as f64 / (STEPS.len() - 1) as f64);
    u.bar.set_visible(i > 0);
    u.next.set_label(if i == 0 { "Get Started" } else if i + 1 == STEPS.len() { "Finish Setup" } else { "Continue" });
    if STEPS[i] == "finish" { summary(u); }
    save(u, |s| s.step = STEPS[i].into());
    u.next.grab_focus();
}
fn save(u: &U, f: impl FnOnce(&mut Saved)) {
    f(&mut u.saved.borrow_mut());
    if let Err(e) = u.saved.borrow().store() { toast(&u.toasts, &format!("Your progress could not be saved: {e}")); }
}

/// Title, explanation and content in the standard GNOME column.
fn page(icon: &str, title: &str, text: &str, kids: &[&gtk::Widget]) -> gtk::Widget {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).margin_top(24).margin_bottom(12).margin_start(18).margin_end(18).build();
    let i = gtk::Image::builder().icon_name(icon).pixel_size(64).build();
    i.add_css_class("dim-label");
    let t = gtk::Label::builder().label(title).wrap(true).justify(gtk::Justification::Center).accessible_role(gtk::AccessibleRole::Heading).build();
    t.add_css_class("title-1");
    let d = gtk::Label::builder().label(text).wrap(true).justify(gtk::Justification::Center).build();
    b.append(&i);
    b.append(&t);
    b.append(&d);
    for k in kids { b.append(*k); }
    let c = adw::Clamp::builder().maximum_size(560).child(&b).build();
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&c).build().upcast()
}

fn welcome(_: &U) -> gtk::Widget {
    let name = blackbox_core::os_name(std::path::Path::new("/")).unwrap_or_else(|| "BlackBox OS".into());
    let logo = if std::path::Path::new("/usr/share/icons/hicolor/scalable/apps/blackbox.svg").exists() { "blackbox" } else { "computer-symbolic" };
    let p = adw::StatusPage::builder().icon_name(logo).title(format!("Welcome to {name}")).description("A few short steps set up this computer the way you like it. You can skip any of them and change everything later.").vexpand(true).build();
    p.upcast()
}

fn personal(u: &U) -> gtk::Widget {
    let g = group("", "");
    let name = adw::EntryRow::builder().title("Your name").show_apply_button(true).build();
    name.set_text(&glib::real_name().to_string_lossy());
    g.add(&name);
    name.connect_apply(clone!(#[strong] u, move |e| {
        let (e, u) = (e.clone(), u.clone());
        glib::spawn_future_local(async move {
            match account("SetRealName", e.text().as_str()).await { Ok(()) => toast(&u.toasts, "Name changed"), Err(m) => toast(&u.toasts, &m) }
        });
    }));
    let langs = installed_locales();
    let cur = std::env::var("LANG").unwrap_or_default();
    let at = |l: &str| langs.iter().position(|x| x.0.split('.').next() == l.split('.').next()).unwrap_or(0) as u32;
    let model = gtk::StringList::new(&langs.iter().map(|l| l.1.as_str()).collect::<Vec<_>>());
    let lang = adw::ComboRow::builder().title("Language").subtitle("Takes effect the next time you log in").model(&model).enable_search(true).selected(at(&cur)).expression(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")).build();
    let reg = adw::ComboRow::builder().title("Region").subtitle("Dates, numbers and currency").model(&model).enable_search(true).expression(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")).build();
    let region = settings("org.gnome.system.locale");
    reg.set_selected(at(&region.as_ref().map(|s| s.string("region").to_string()).filter(|s| !s.is_empty()).unwrap_or(cur)));
    let ids: Rc<Vec<String>> = Rc::new(langs.into_iter().map(|l| l.0).collect());
    lang.connect_selected_notify(clone!(#[strong] u, #[strong] ids, move |c| if let Some(l) = ids.get(c.selected() as usize).cloned() {
        let u = u.clone();
        glib::spawn_future_local(async move { if let Err(m) = account("SetLanguage", &l).await { toast(&u.toasts, &m); } });
    }));
    if let Some(s) = region { reg.connect_selected_notify(move |c| if let Some(l) = ids.get(c.selected() as usize) { let _ = s.set_string("region", l); }); } else { reg.set_sensitive(false); }
    g.add(&lang);
    g.add(&reg);
    page("avatar-default-symbolic", "About You", "Your existing account is used. These settings only affect you.", &[g.upcast_ref()])
}
async fn account(method: &str, value: &str) -> Res<()> {
    let user = glib::user_name().to_string_lossy().into_owned();
    let p = call("org.freedesktop.Accounts", "/org/freedesktop/Accounts", "org.freedesktop.Accounts", "FindUserByName", Some((user,).to_variant())).await?;
    let path = p.child_value(0).str().unwrap_or_default().to_string();
    call("org.freedesktop.Accounts", &path, "org.freedesktop.Accounts.User", method, Some((value,).to_variant())).await.map(|_| ())
}
/// (id, readable name) of each locale that is really installed.
fn installed_locales() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir("/usr/lib/locale").into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.to_lowercase().replace('-', "").ends_with(".utf8") && !n.starts_with('C'))
        .map(|n| { let b = n.split('.').next().unwrap_or(&n).to_string(); (format!("{b}.UTF-8"), readable_locale(&b)) }).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1));
    if v.is_empty() { v.push(("en_US.UTF-8".into(), readable_locale("en_US"))); }
    v
}
fn readable_locale(b: &str) -> String {
    const L: [(&str, &str); 40] = [("en", "English"), ("hi", "हिन्दी"), ("ta", "தமிழ்"), ("te", "తెలుగు"), ("kn", "ಕನ್ನಡ"), ("ml", "മലയാളം"), ("mr", "मराठी"), ("bn", "বাংলা"), ("gu", "ગુજરાતી"), ("pa", "ਪੰਜਾਬੀ"), ("ur", "اردو"), ("de", "Deutsch"), ("fr", "Français"), ("es", "Español"), ("it", "Italiano"), ("pt", "Português"), ("nl", "Nederlands"), ("pl", "Polski"), ("ru", "Русский"), ("uk", "Українська"),
        ("tr", "Türkçe"), ("sv", "Svenska"), ("da", "Dansk"), ("nb", "Norsk bokmål"), ("fi", "Suomi"), ("cs", "Čeština"), ("el", "Ελληνικά"), ("hu", "Magyar"), ("ro", "Română"), ("ja", "日本語"), ("ko", "한국어"), ("zh", "中文"), ("ar", "العربية"), ("fa", "فارسی"), ("he", "עברית"), ("id", "Bahasa Indonesia"), ("vi", "Tiếng Việt"), ("th", "ไทย"), ("ca", "Català"), ("sk", "Slovenčina")];
    let (l, c) = b.split_once('_').unwrap_or((b, ""));
    let n = L.iter().find(|x| x.0 == l).map_or(l, |x| x.1);
    if c.is_empty() { n.into() } else { format!("{n} ({c})") }
}

fn hardware(u: &U) -> gtk::Widget {
    let g = group("This computer", "");
    let wait = spinner_row("Looking at the hardware");
    g.add(&wait);
    let rec = group("Suggested performance profile", "");
    let u = u.clone();
    glib::spawn_future_local(clone!(#[strong] g, #[strong] rec, async move {
        let h = off_thread(Hardware::detect).await;
        g.remove(&wait);
        let na = "Not reported by this computer";
        g.add(&fact("Processor", &h.cpu.model.as_ref().map_or(na.into(), |m| format!("{m} · {} cores, {} threads", h.cpu.cores, h.cpu.threads))));
        g.add(&fact("Memory", &if h.memory_bytes > 0 { format!("{:.1} GiB", h.memory_gib()) } else { na.into() }));
        for x in &h.gpus { g.add(&fact("Graphics", &format!("{} {}{}", x.vendor, x.name.as_deref().unwrap_or("(model not listed)"), if x.driver.is_none() { " · no driver" } else { "" }))); }
        for d in h.disks.iter().filter(|d| !d.removable) { g.add(&fact("Storage", &format!("{} {}{}", size(d.bytes), d.kind, d.model.as_ref().map_or(String::new(), |m| format!(" · {m}"))))); }
        for b in &h.batteries { g.add(&fact("Battery", &format!("{}{}", b.percent.map_or("Charge not reported".into(), |p| format!("{p}% charged")), b.health_percent.map_or(String::new(), |h| format!(" · holds {h}% of its original capacity"))))); }
        if h.batteries.is_empty() { g.add(&fact("Battery", "None")); }
        g.add(&fact("Virtual machines", h.cpu.virtualization.as_deref().unwrap_or("Not available, or turned off in the firmware settings")));
        let (l, why) = profile::recommend(&h);
        rec.add(&icon_row("power-profile-balanced-symbolic", l.title(), &format!("Because of {}", why.join(", "))));
        let _ = &u;
    }));
    page("computer-symbolic", "Your Hardware", "BlackBox OS reads this directly from the computer. Nothing is sent anywhere.", &[g.upcast_ref(), rec.upcast_ref()])
}

// --- network -----------------------------------------------------------------
const NM: &str = "org.freedesktop.NetworkManager";
fn network(u: &U) -> gtk::Widget {
    let state = group("", "");
    let holder = gtk::Box::new(gtk::Orientation::Vertical, 18);
    let refresh = button("Search Again", "");
    refresh.set_halign(gtk::Align::Center);
    let load = Rc::new(clone!(#[strong] u, #[strong] holder, move || { glib::spawn_future_local(list_wifi(u.clone(), holder.clone())); }));
    load();
    refresh.connect_clicked(move |_| load());
    page("network-wireless-symbolic", "Network", "Connect now to download updates and applications, or continue without a connection.", &[state.upcast_ref(), holder.upcast_ref(), refresh.upcast_ref()])
}
async fn list_wifi(u: U, holder: gtk::Box) {
    while let Some(c) = holder.first_child() { holder.remove(&c); }
    let g = group("", "");
    holder.append(&g);
    let wait = spinner_row("Searching for networks");
    g.add(&wait);
    let online = get(NM, "/org/freedesktop/NetworkManager", NM, "Connectivity").await.map(|v| v.get::<u32>().unwrap_or(0));
    let found = wifi_networks().await;
    g.remove(&wait);
    match online {
        Err(e) => { g.add(&icon_row("network-error-symbolic", "Network settings are not available", &e)); return; }
        Ok(4) => g.add(&icon_row("network-transmit-receive-symbolic", "Connected to the internet", "")),
        Ok(2) => g.add(&icon_row("network-wireless-signal-none-symbolic", "This network needs you to sign in", "Open a web browser to continue")),
        Ok(3) => g.add(&icon_row("network-wired-symbolic", "Connected, without internet access", "")),
        Ok(_) => g.add(&icon_row("network-offline-symbolic", "Not connected", "")),
    }
    match found {
        Err(e) => g.add(&row("Wi-Fi", &e)),
        Ok(v) if v.is_empty() => g.add(&row("No Wi-Fi networks found", "")),
        Ok(v) => for (ap, dev, ssid, strength, secure, active) in v.into_iter().take(12) {
            let r = icon_row(match strength { 0..=24 => "network-wireless-signal-weak-symbolic", 25..=49 => "network-wireless-signal-ok-symbolic", 50..=74 => "network-wireless-signal-good-symbolic", _ => "network-wireless-signal-excellent-symbolic" }, &ssid, if active { "Connected" } else if secure { "Password needed" } else { "Open network: others nearby can see unencrypted traffic" });
            if !active {
                let b = button("Connect", "");
                let (u, h) = (u.clone(), holder.clone());
                b.connect_clicked(move |b| {
                    b.set_sensitive(false);
                    let (u, h, ap, dev, ssid) = (u.clone(), h.clone(), ap.clone(), dev.clone(), ssid.clone());
                    glib::spawn_future_local(async move {
                        match connect(&u, &ap, &dev, &ssid, secure).await { Ok(true) => toast(&u.toasts, &format!("Connecting to {ssid}")), Ok(false) => {} Err(e) => toast(&u.toasts, &e) }
                        glib::timeout_future_seconds(5).await;
                        list_wifi(u, h).await;
                    });
                });
                r.add_suffix(&b);
            }
            g.add(&r);
        },
    }
}
type Ap = (String, String, String, u8, bool, bool);
async fn wifi_networks() -> Res<Vec<Ap>> {
    let devs = call(NM, "/org/freedesktop/NetworkManager", NM, "GetDevices", None).await?.child_value(0);
    let mut best = std::collections::HashMap::<String, Ap>::new();
    let mut any = false;
    for d in devs.iter() {
        let d = d.str().unwrap_or_default().to_string();
        if get(NM, &d, &format!("{NM}.Device"), "DeviceType").await?.get::<u32>() != Some(2) { continue; }
        any = true;
        let w = format!("{NM}.Device.Wireless");
        // Scanning may be refused when one has just finished; the last results still help.
        let _ = call(NM, &d, &w, "RequestScan", Some((std::collections::HashMap::<String, glib::Variant>::new(),).to_variant())).await;
        glib::timeout_future_seconds(3).await;
        let active = get(NM, &d, &w, "ActiveAccessPoint").await?.str().unwrap_or("/").to_string();
        let aps = get(NM, &d, &w, "AccessPoints").await?;
        for a in aps.iter() {
            let a = a.str().unwrap_or_default().to_string();
            let i = format!("{NM}.AccessPoint");
            let Ok(ssid) = get(NM, &a, &i, "Ssid").await else { continue };
            let ssid = String::from_utf8_lossy(&ssid.get::<Vec<u8>>().unwrap_or_default()).into_owned();
            if ssid.is_empty() { continue; }
            let s = get(NM, &a, &i, "Strength").await?.get::<u8>().unwrap_or(0);
            let secure = get(NM, &a, &i, "WpaFlags").await?.get::<u32>().unwrap_or(0) | get(NM, &a, &i, "RsnFlags").await?.get::<u32>().unwrap_or(0) != 0 || get(NM, &a, &i, "Flags").await?.get::<u32>().unwrap_or(0) & 1 != 0;
            let on = a == active;
            if best.get(&ssid).is_none_or(|b| on || (!b.5 && b.3 < s)) { best.insert(ssid.clone(), (a, d.clone(), ssid, s, secure, on)); }
        }
    }
    if !any { return Err("This computer has no working Wi-Fi adapter".into()); }
    let mut v: Vec<_> = best.into_values().collect();
    v.sort_by_key(|a| (!a.5, 255 - a.3));
    Ok(v)
}
/// NetworkManager stores the password itself; it never touches our files or a command line.
async fn connect(u: &U, ap: &str, dev: &str, ssid: &str, secure: bool) -> Res<bool> {
    let mut con = std::collections::HashMap::<String, std::collections::HashMap<String, glib::Variant>>::new();
    if secure {
        let e = adw::PasswordEntryRow::builder().title("Password").activates_default(true).build();
        let g = group("", "");
        g.add(&e);
        let d = adw::AlertDialog::builder().heading(format!("Connect to {ssid}")).extra_child(&g).default_response("ok").close_response("no").build();
        d.add_responses(&[("no", "Cancel"), ("ok", "Connect")]);
        d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
        d.set_response_enabled("ok", false);
        e.connect_changed(clone!(#[weak] d, move |e| d.set_response_enabled("ok", e.text().len() >= 8)));
        if d.choose_future(Some(&u.win)).await != "ok" { return Ok(false); }
        con.insert("802-11-wireless-security".into(), [("key-mgmt".to_string(), "wpa-psk".to_variant()), ("psk".into(), e.text().as_str().to_variant())].into());
    }
    let path = |p: &str| glib::variant::ObjectPath::try_from(p).map_err(|e| e.to_string());
    call(NM, "/org/freedesktop/NetworkManager", NM, "AddAndActivateConnection", Some((con, path(dev)?, path(ap)?).to_variant())).await.map(|_| true)
}

// --- appearance --------------------------------------------------------------
fn appearance(u: &U) -> gtk::Widget {
    let Some(s) = settings("org.gnome.desktop.interface") else { return page("preferences-desktop-appearance-symbolic", "Appearance", "GNOME's settings are not installed, so there is nothing to change here.", &[]) };
    let g = group("Style", "");
    let b = gtk::Box::builder().spacing(12).homogeneous(true).halign(gtk::Align::Center).margin_top(6).margin_bottom(12).build();
    let cur = s.string("color-scheme");
    let mut first: Option<gtk::ToggleButton> = None;
    for (id, label, icon) in [("default", "Light", "weather-clear-symbolic"), ("prefer-dark", "Dark", "weather-clear-night-symbolic")] {
        let t = gtk::ToggleButton::builder().child(&adw::ButtonContent::builder().icon_name(icon).label(label).build()).active(cur == id).width_request(140).height_request(64).build();
        if let Some(f) = &first { t.set_group(Some(f)); } else { first = Some(t.clone()); }
        t.connect_toggled(clone!(#[strong] u, #[strong] s, move |t| if t.is_active() { let _ = s.set_string("color-scheme", id); save(&u, |x| x.color_scheme = Some(id.into())); }));
        b.append(&t);
    }
    g.add(&b);
    if has_key(&s, "accent-color") {
        let r = row("Accent colour", "");
        let c = gtk::Box::builder().spacing(6).valign(gtk::Align::Center).build();
        let css = gtk::CssProvider::new();
        let cols = [("blue", "#3584e4"), ("teal", "#2190a4"), ("green", "#3a944a"), ("yellow", "#c88800"), ("orange", "#ed5b00"), ("red", "#e62d42"), ("pink", "#d56199"), ("purple", "#9141ac"), ("slate", "#6f8396")];
        css.load_from_string(&cols.iter().map(|(n, h)| format!(".accent-{n}{{background:{h};min-width:24px;min-height:24px;border-radius:99px;padding:0;color:white}}")).collect::<String>());
        gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().unwrap(), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        let now = s.string("accent-color");
        let mut first: Option<gtk::ToggleButton> = None;
        for (n, _) in cols {
            let t = gtk::ToggleButton::builder().tooltip_text(n[..1].to_uppercase() + &n[1..]).active(now == n).build();
            t.add_css_class(&format!("accent-{n}"));
            let mark = |t: &gtk::ToggleButton| t.set_icon_name(if t.is_active() { "object-select-symbolic" } else { "" });
            mark(&t);
            if let Some(f) = &first { t.set_group(Some(f)); } else { first = Some(t.clone()); }
            t.connect_toggled(clone!(#[strong] s, move |t| { mark(t); if t.is_active() { let _ = s.set_string("accent-color", n); } }));
            c.append(&t);
        }
        r.add_suffix(&c);
        g.add(&r);
    }
    let w = group("Wallpaper", "");
    let flow = gtk::FlowBox::builder().max_children_per_line(3).min_children_per_line(2).selection_mode(gtk::SelectionMode::None).row_spacing(12).column_spacing(12).homogeneous(true).build();
    let mut pics: Vec<_> = std::fs::read_dir("/usr/share/backgrounds/blackbox").into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with("-light.svg") || p.to_string_lossy().ends_with("-light.jpg")).collect();
    pics.sort_by_key(|p| (!p.to_string_lossy().contains("obsidian"), p.clone()));
    if let Some(bg) = settings("org.gnome.desktop.background").filter(|_| !pics.is_empty()) {
        for p in pics {
            let dark = PathBuf::from(p.to_string_lossy().replace("-light.", "-dark."));
            let name = p.file_stem().unwrap_or_default().to_string_lossy().trim_end_matches("-light").to_string();
            let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).height_request(96).build();
            // Decoded small, from the smallest copy, so that this page opens quickly.
            let small = p.parent().map(|d| d.join("2k").join(p.file_name().unwrap_or_default())).filter(|x| x.exists()).unwrap_or(p.clone());
            if let Ok(x) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(small, 320, -1, true) { pic.set_paintable(Some(&gtk::gdk::Texture::for_pixbuf(&x))); }
            // The .xml lists the picture in several sizes, and GNOME takes the one that fits the screen.
            let listed = |p: PathBuf| Some(p.with_extension("xml")).filter(|x| x.exists()).unwrap_or(p);
            let (p, dark) = (listed(p.clone()), listed(dark));
            let b = gtk::Button::builder().child(&pic).tooltip_text(name).overflow(gtk::Overflow::Hidden).build();
            b.add_css_class("flat");
            b.connect_clicked(clone!(#[strong] bg, move |_| {
                let _ = bg.set_string("picture-uri", &gio::File::for_path(&p).uri());
                let _ = bg.set_string("picture-uri-dark", &gio::File::for_path(if dark.exists() { &dark } else { &p }).uri());
            }));
            flow.append(&b);
        }
        w.add(&flow);
    } else { w.set_visible(false); }
    let a = group("Accessibility", "More is in Settings › Accessibility.");
    let large = switch_row("Large text", "", s.double("text-scaling-factor") > 1.1);
    large.connect_active_notify(clone!(#[strong] s, move |r| { let _ = s.set_double("text-scaling-factor", if r.is_active() { 1.25 } else { 1.0 }); }));
    let motion = switch_row("Reduce motion", "Turns animations off", !s.boolean("enable-animations"));
    motion.connect_active_notify(clone!(#[strong] s, move |r| {
        // A deliberate choice: forget that the engine may have turned them off.
        let _ = std::fs::remove_file(glib::home_dir().join(".local/state").join("blackbox/animations-off"));
        let _ = s.set_boolean("enable-animations", !r.is_active());
    }));
    a.add(&large);
    a.add(&motion);
    if let Some(k) = settings("org.gnome.desktop.a11y.interface").filter(|k| has_key(k, "high-contrast")) { let r = switch_row("High contrast", "", k.boolean("high-contrast")); r.connect_active_notify(move |r| { let _ = k.set_boolean("high-contrast", r.is_active()); }); a.add(&r); }
    if let Some(k) = settings("org.gnome.desktop.a11y.applications") { let r = switch_row("Screen reader", "Speaks what is on the screen, if a reader is installed", k.boolean("screen-reader-enabled")); r.connect_active_notify(move |r| { let _ = k.set_boolean("screen-reader-enabled", r.is_active()); }); a.add(&r); }
    page("preferences-desktop-appearance-symbolic", "Appearance", "Changes show straight away.", &[g.upcast_ref(), w.upcast_ref(), a.upcast_ref()])
}

fn performance(u: &U) -> gtk::Widget {
    let g = group("", "The Power Mode switch in the top-right menu changes this too.");
    let u = u.clone();
    glib::spawn_future_local(clone!(#[strong] g, async move {
        match engine_prop("Mode").await {
            Err(e) => g.add(&icon_row("dialog-warning-symbolic", "Profiles are not available", &e)),
            Ok(m) => { profile_rows(&g, &m, move |id| { let u = u.clone(); glib::spawn_future_local(async move {
                match blackbox("Engine1", "SetMode", Some((id,).to_variant())).await { Ok(_) => save(&u, |s| s.profile = Some(id.into())), Err(e) => toast(&u.toasts, &e) }
            }); }); }
        }
    }));
    page("power-profile-performance-symbolic", "Performance", "Choose how BlackBox OS balances speed, heat and battery life. Automatic suits most people.", &[g.upcast_ref()])
}

fn drivers_page(u: &U) -> gtk::Widget {
    let g = group("", "");
    let wait = spinner_row("Checking drivers");
    g.add(&wait);
    let u = u.clone();
    glib::spawn_future_local(clone!(#[strong] g, async move {
        let v = off_thread(|| drivers::advise(&Hardware::detect())).await;
        g.remove(&wait);
        if v.is_empty() { g.add(&row("No graphics hardware was reported", "")); }
        for d in v {
            let r = icon_row(if d.ok { "object-select-symbolic" } else { "dialog-warning-symbolic" }, &d.device, &d.status);
            g.add(&r);
            let Some(p) = d.package else { continue };
            // Offer only what the signed repositories really contain.
            match query("Packages1", "Info", Some((p.as_str(),).to_variant())).await {
                Ok(i) if i["installed"].is_null() => {
                    let s = switch_row(&format!("Install {p}"), &format!("{} · downloads {}", i["summary"].as_str().unwrap_or(""), size(i["download"].as_u64().unwrap_or(0))), u.saved.borrow().driver_packages.contains(&p));
                    s.connect_active_notify(clone!(#[strong] u, move |s| save(&u, |x| { if s.is_active() { x.driver_packages.insert(p.clone()); } else { x.driver_packages.remove(&p); } })));
                    g.add(&s);
                }
                Ok(_) => r.set_subtitle(&format!("{} ({p} is installed)", d.status)),
                Err(_) => r.set_subtitle(&format!("{} The package {p} is not in your repositories.", d.status)),
            }
        }
    }));
    page("application-x-firmware-symbolic", "Drivers", "Most hardware works without extra drivers. Nothing is installed until you agree on the last screen.", &[g.upcast_ref()])
}

fn privacy(u: &U) -> gtk::Widget {
    let g = group("Updates", "");
    let up = switch_row("Check for updates daily", "You choose when to install them", u.saved.borrow().check_updates.unwrap_or(true));
    up.connect_active_notify(clone!(#[strong] u, move |r| save(&u, |s| s.check_updates = Some(r.is_active()))));
    g.add(&up);
    let p = group("Privacy", "");
    let d = switch_row("Share diagnostics", "Off by default. BlackBox OS has no collection server yet, so nothing is sent either way.", u.saved.borrow().share_diagnostics);
    d.connect_active_notify(clone!(#[strong] u, move |r| save(&u, |s| s.share_diagnostics = r.is_active())));
    p.add(&d);
    if let Some(s) = settings("org.gnome.system.location") { let r = switch_row("Location services", "Applications can ask for your location", s.boolean("enabled")); r.connect_active_notify(move |r| { let _ = s.set_boolean("enabled", r.is_active()); }); p.add(&r); }
    if let Some(s) = settings("org.gnome.desktop.privacy") { let r = switch_row("Remember recent files", "", s.boolean("remember-recent-files")); r.connect_active_notify(move |r| { let _ = s.set_boolean("remember-recent-files", r.is_active()); }); p.add(&r); }
    let s = group("Security", "These protections stay on. BlackBox Settings can change them.");
    let fw = icon_row("network-firewall-symbolic", "Firewall", "Checking…");
    let aa = icon_row("security-high-symbolic", "Application confinement", if std::fs::read_to_string("/sys/module/apparmor/parameters/enabled").is_ok_and(|x| x.trim() == "Y") { "AppArmor is on" } else { "AppArmor is off in this kernel" });
    s.add(&fw);
    s.add(&aa);
    glib::spawn_future_local(async move { fw.set_subtitle(match blackbox("Engine1", "GetFirewall", None).await { Ok(v) if v.child_get::<bool>(0) => "On: incoming connections are blocked", Ok(_) => "Off", Err(_) => "Could not be checked" }); });
    page("preferences-system-privacy-symbolic", "Privacy and Security", "", &[g.upcast_ref(), p.upcast_ref(), s.upcast_ref()])
}

fn pick(u: &U, set: fn(&mut Saved) -> &mut BTreeSet<String>, id: &str, title: &str, sub: &str) -> adw::ActionRow {
    let c = gtk::CheckButton::builder().valign(gtk::Align::Center).active(set(&mut u.saved.borrow_mut()).contains(id)).build();
    let r = row(title, sub);
    r.add_prefix(&c);
    r.set_activatable_widget(Some(&c));
    let id = id.to_string();
    c.connect_toggled(clone!(#[strong] u, move |c| save(&u, |s| { if c.is_active() { set(s).insert(id.clone()); } else { set(s).remove(&id); } })));
    r
}

fn apps(u: &U) -> gtk::Widget {
    let g = group("", "From Flathub, installed just for you.");
    for (id, t, d) in APPS { g.add(&pick(u, |s| &mut s.apps, id, t, d)); }
    page("system-software-install-symbolic", "Applications", "Pick any you would like. Thousands more are in BlackBox Store.", &[g.upcast_ref()])
}

fn developer(u: &U) -> gtk::Widget {
    let g = group("", "");
    match devprofiles::all(std::path::Path::new("/")) {
        Ok(v) if !v.is_empty() => for d in v {
            let r = pick(u, |s| &mut s.developer, &d.id, &d.title, &d.summary);
            let extra = d.extra_download_mib;
            g.add(&r);
            // The real package sizes come from the signed package lists.
            glib::spawn_future_local(async move {
                let p = if d.packages.is_empty() { Ok(serde_json::json!({})) } else { query("Packages1", "Preview", Some((d.packages.clone(),).to_variant())).await };
                r.set_subtitle(&glib::markup_escape_text(&match p {
                    Ok(p) => format!("{}\nDownload: about {}. Disk: {} plus applications.", d.summary, size(p["download_bytes"].as_u64().unwrap_or(0) + extra * 1_000_000), size(p["size_change"].as_i64().unwrap_or(0).max(0) as u64)),
                    Err(e) if e.contains("has not been downloaded yet") => { r.set_sensitive(false); format!("{}\nNeeds an internet connection. You can add it later.", d.summary) }
                    Err(e) => { r.set_sensitive(false); format!("{}\nNot available: {e}", d.summary) }
                }));
            });
        },
        Ok(_) => g.add(&row("No developer environments are installed", "")),
        Err(e) => g.add(&row("Developer environments could not be read", &format!("{e:#}"))),
    }
    page("applications-engineering-symbolic", "Developer Tools", "Skip this unless you write software. You can add one later with “blackbox setup”.", &[g.upcast_ref()])
}

fn recovery(u: &U) -> gtk::Widget {
    let g = group("If something goes wrong", "");
    g.add(&icon_row("document-open-recent-symbolic", "Snapshots", "A copy of the system is saved before every update. Go back from BlackBox Settings, or from the start-up menu if the computer will not start."));
    g.add(&icon_row("user-home-symbolic", "Your files are separate", "Going back changes the system, never your home folder. Keep your own backups of important files."));
    g.add(&icon_row("software-update-available-symbolic", "Interrupted updates", "If power fails during an update, it is undone the next time the package system runs."));
    let s = group("", "");
    let r = switch_row("Save a snapshot now", "A starting point you can always return to", false);
    s.add(&r);
    let u = u.clone();
    glib::spawn_future_local(clone!(#[strong] r, async move {
        let ok = get(ENGINE, "/org/blackbox/Snapshots1", "org.blackbox.Snapshots1", "Supported").await.ok().and_then(|v| v.get::<bool>()).unwrap_or(false);
        if !ok { r.set_sensitive(false); r.set_subtitle("Needs an installation on Btrfs"); save(&u, |s| s.snapshot = false); return; }
        r.set_active(u.saved.borrow().snapshot);
        r.connect_active_notify(move |r| save(&u, |s| s.snapshot = r.is_active()));
    }));
    page("document-revert-symbolic", "Recovery", "", &[g.upcast_ref(), s.upcast_ref()])
}

// --- finish ------------------------------------------------------------------
fn finish(u: &U) -> gtk::Widget { page("object-select-symbolic", "Ready to Finish", "Here is what you chose.", &[u.finish.upcast_ref()]) }

fn summary(u: &U) {
    while let Some(c) = u.finish.first_child() { u.finish.remove(&c); }
    let s = u.saved.borrow();
    let g = group("Already applied", "");
    g.add(&fact("Performance", s.profile.as_deref().map_or("Unchanged (automatic)", level_title)));
    g.add(&fact("Style", match s.color_scheme.as_deref() { Some("prefer-dark") => "Dark", Some(_) => "Light", None => "Unchanged" }));
    u.finish.append(&g);
    let g = group("To do now", "");
    let list = tasks(&s);
    if list.is_empty() { g.add(&row("Nothing left to download or change", "")); }
    for t in &list { g.add(&row(&t.title(), "")); }
    u.finish.append(&g);
}

enum Task { Options(bool, bool), Snapshot, Packages(Vec<String>, String), Flatpak(String, String), Commands(String, Vec<Vec<String>>) }
impl Task { fn title(&self) -> String { match self { Task::Options(..) => "Save update and privacy settings".into(), Task::Snapshot => "Save a system snapshot".into(), Task::Packages(_, t) => format!("Install {t}"), Task::Flatpak(_, n) => format!("Install {n}"), Task::Commands(t, _) => format!("Set up {t}") } } }

fn tasks(s: &Saved) -> Vec<Task> {
    let mut v = Vec::new();
    if s.check_updates.is_some() || s.share_diagnostics { v.push(Task::Options(s.check_updates.unwrap_or(true), s.share_diagnostics)); }
    if s.snapshot { v.push(Task::Snapshot); }
    if !s.driver_packages.is_empty() { v.push(Task::Packages(s.driver_packages.iter().cloned().collect(), "drivers".into())); }
    for d in devprofiles::all(std::path::Path::new("/")).unwrap_or_default().into_iter().filter(|d| s.developer.contains(&d.id)) {
        if !d.packages.is_empty() { v.push(Task::Packages(d.packages, format!("{} packages", d.title))); }
        for f in d.flatpaks { let n = f.rsplit('.').next().unwrap_or(&f).to_string(); v.push(Task::Flatpak(f, n)); }
        if !d.user_commands.is_empty() { v.push(Task::Commands(d.title, d.user_commands)); }
    }
    for a in &s.apps { v.push(Task::Flatpak(a.clone(), APPS.iter().find(|x| x.0 == a).map_or(a.clone(), |x| x.1.into()))); }
    v
}

async fn apply(u: U) {
    if u.busy.replace(true) { return; }
    u.next.set_sensitive(false);
    u.back.set_sensitive(false);
    while let Some(c) = u.finish.first_child() { u.finish.remove(&c); }
    let list = tasks(&u.saved.borrow());
    let g = group("", "");
    u.finish.append(&g);
    let rows: Vec<_> = list.iter().map(|t| { let r = row(&t.title(), "Waiting"); let i = gtk::Image::new(); r.add_suffix(&i); g.add(&r); (r, i) }).collect();
    let mut failed = 0;
    for (t, (r, icon)) in list.into_iter().zip(&rows) {
        r.set_subtitle("Working…");
        let say = { let r = r.clone(); move |m: &str, f: f64| r.set_subtitle(&glib::markup_escape_text(&format!("{m} ({:.0}%)", f * 100.0))) };
        let res = match t {
            Task::Options(c, d) => async { for (k, v) in [("check_updates", c), ("share_diagnostics", d)] { blackbox("Engine1", "SetOption", Some((k, v.to_variant()).to_variant())).await?; } Ok(()) }.await,
            Task::Snapshot => blackbox("Snapshots1", "Create", Some(("First setup",).to_variant())).await.map(|_| ()),
            Task::Packages(p, _) => package_job("Install", Some((p,).to_variant()), say).await.map(|_| ()),
            Task::Flatpak(id, _) => install_flatpak(&id).await,
            Task::Commands(_, c) => async {
                let home = glib::home_dir();
                for a in c { let a: Vec<String> = a.iter().map(|x| x.strip_prefix("~/").map_or(x.clone(), |r| home.join(r).to_string_lossy().into())).collect(); output(&a.iter().map(String::as_str).collect::<Vec<_>>()).await?; }
                Ok(())
            }.await,
        };
        match res { Ok(()) => { r.set_subtitle("Done"); icon.set_icon_name(Some("object-select-symbolic")); } Err(e) => { failed += 1; r.set_subtitle(&glib::markup_escape_text(&e)); icon.set_icon_name(Some("dialog-warning-symbolic")); } }
    }
    let now = glib::DateTime::now_utc().map(|d| d.to_unix()).ok();
    save(&u, |s| { s.completed = true; s.completed_at = now; });
    let l = gtk::Label::builder().label(if failed == 0 { "Everything is ready. Enjoy BlackBox OS!" } else { "Some items did not finish. The details are above, and you can try again from BlackBox Settings or Software." }).wrap(true).justify(gtk::Justification::Center).build();
    l.add_css_class("title-4");
    u.finish.append(&l);
    u.next.set_label("Start Using BlackBox OS");
    u.next.set_sensitive(true);
    u.busy.set(false);
}
