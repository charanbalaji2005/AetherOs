//! BlackBox Settings - performance, drivers, updates, security and recovery.
mod common;
use adw::prelude::*;
use blackbox_core::{drivers, hardware, hardware::Hardware};
use common::*;
use gtk::{gio, glib, glib::clone, glib::variant::ToVariant};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

struct Ui { win: adw::ApplicationWindow, toasts: adw::ToastOverlay }
type U = Rc<Ui>;
type Page = (&'static str, &'static str, &'static str, fn(&U) -> gtk::Widget);
const PAGES: [Page; 11] = [
    ("overview", "Overview", "power-profile-performance-symbolic", overview), ("hardware", "Hardware and Drivers", "computer-symbolic", hardware_page), ("updates", "Updates", "software-update-available-symbolic", updates),
    ("packages", "System Packages", "package-x-generic-symbolic", packages), ("storage", "Storage", "drive-harddisk-symbolic", storage), ("security", "Security and Privacy", "security-high-symbolic", security), ("recovery", "Recovery", "document-revert-symbolic", recovery),
    ("backup", "Backup", "folder-download-symbolic", backup), ("power", "Power", "battery-symbolic", power), ("appearance", "Appearance", "preferences-desktop-wallpaper-symbolic", appearance), ("diagnostics", "Diagnostics", "utilities-system-monitor-symbolic", diagnostics)];

fn main() -> glib::ExitCode {
    let app = init("org.blackbox.Control");
    let want = std::env::args().skip_while(|a| a != "--page").nth(1);
    app.connect_activate(move |a| if let Some(w) = a.active_window() { w.present() } else { build(a, want.as_deref()) });
    app.run_with_args::<&str>(&[])
}

fn build(app: &adw::Application, want: Option<&str>) {
    let toasts = adw::ToastOverlay::new();
    let win = adw::ApplicationWindow::builder().application(app).title("BlackBox Settings").default_width(980).default_height(680).width_request(360).height_request(480).content(&toasts).build();
    let u: U = Rc::new(Ui { win, toasts });
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
    list.add_css_class("navigation-sidebar");
    for (_, t, i, _) in PAGES {
        let b = gtk::Box::builder().spacing(12).margin_top(9).margin_bottom(9).margin_start(3).build();
        b.append(&gtk::Image::from_icon_name(if gtk::IconTheme::for_display(&gtk::gdk::Display::default().unwrap()).has_icon(i) { i } else { "preferences-system-symbolic" }));
        b.append(&gtk::Label::builder().label(t).ellipsize(gtk::pango::EllipsizeMode::End).build());
        list.append(&b);
    }
    let sv = adw::ToolbarView::new();
    let sh = adw::HeaderBar::new();
    let menu = gio::Menu::new();
    menu.append(Some("Run Welcome Again"), Some("app.welcome"));
    menu.append(Some("About BlackBox Settings"), Some("app.about"));
    sh.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).primary(true).tooltip_text("Main Menu").build());
    sv.add_top_bar(&sh);
    sv.set_content(Some(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&list).build()));
    let split = adw::NavigationSplitView::builder().sidebar(&adw::NavigationPage::new(&sv, "BlackBox Settings")).min_sidebar_width(230.0).build();
    list.connect_row_selected(clone!(#[strong] u, #[weak] split, move |_, r| if let Some(r) = r {
        let (_, t, _, f) = PAGES[r.index() as usize];
        let v = adw::ToolbarView::new();
        v.add_top_bar(&adw::HeaderBar::new());
        // Pages are built when opened and dropped when left, so nothing runs unseen.
        v.set_content(Some(&f(&u)));
        split.set_content(Some(&adw::NavigationPage::new(&v, t)));
        split.set_show_content(true);
    }));
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 700sp").unwrap());
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    u.win.add_breakpoint(bp);
    u.toasts.set_child(Some(&split));
    let a = gio::SimpleAction::new("welcome", None);
    a.connect_activate(|_, _| { let _ = gio::Subprocess::newv(&["blackbox-welcome".as_ref()], gio::SubprocessFlags::NONE); });
    app.add_action(&a);
    let a = gio::SimpleAction::new("about", None);
    a.connect_activate(clone!(#[strong] u, move |_, _| adw::AboutDialog::builder().application_name("BlackBox Settings").application_icon("org.blackbox.Control").version(blackbox_core::VERSION).developer_name("The BlackBox OS Project").license_type(gtk::License::Gpl30).website("https://github.com/charanbalaji2005/BlackBox-Os").build().present(Some(&u.win))));
    app.add_action(&a);
    let i = want.and_then(|w| PAGES.iter().position(|p| p.0 == w)).unwrap_or(0);
    list.select_row(list.row_at_index(i as i32).as_ref());
    u.win.present();
}

fn page(groups: &[&adw::PreferencesGroup]) -> gtk::Widget { let p = adw::PreferencesPage::new(); for g in groups { p.add(*g); } p.upcast() }
fn clear(g: &adw::PreferencesGroup, rows: &RefCell<Vec<gtk::Widget>>) { for r in rows.borrow_mut().drain(..) { g.remove(&r); } }
fn put(g: &adw::PreferencesGroup, rows: &RefCell<Vec<gtk::Widget>>, w: &impl IsA<gtk::Widget>) { g.add(w); rows.borrow_mut().push(w.clone().upcast()); }

// --- overview ------------------------------------------------------------------
fn overview(u: &U) -> gtk::Widget {
    let live = group("Right now", "");
    let meter = |t: &str, icon: &str| { let r = icon_row(icon, t, ""); let b = gtk::LevelBar::builder().min_value(0.0).max_value(1.0).width_request(160).valign(gtk::Align::Center).build(); for o in ["low", "high", "full"] { b.remove_offset_value(Some(o)); } r.add_suffix(&b); live.add(&r); (r, b) };
    let cpu = meter("Processor", "power-profile-performance-symbolic");
    let mem = meter("Memory", "media-flash-symbolic");
    let gpu = meter("Graphics", "video-display-symbolic");
    let bat = meter("Battery", "battery-symbolic");
    let last = Cell::new(hardware::cpu_jiffies(Path::new("/")));
    let set = |(r, b): &(adw::ActionRow, gtk::LevelBar), text: String, v: Option<f64>| { r.set_subtitle(&glib::markup_escape_text(&text)); b.set_visible(v.is_some()); b.set_value(v.unwrap_or(0.0).clamp(0.0, 1.0)); };
    let tick = clone!(#[strong] cpu, #[strong] mem, #[strong] gpu, #[strong] bat, move || {
        let r = Path::new("/");
        let now = hardware::cpu_jiffies(r);
        let use_ = last.replace(now).zip(now).and_then(|(a, b)| (b.1 > a.1).then(|| (b.0 - a.0) as f64 / (b.1 - a.1) as f64));
        let heat = hardware::cpu_temperature(r).map_or("no temperature sensor".into(), |t| format!("{t:.0} °C"));
        set(&cpu, format!("{} · {heat}", use_.map_or("Measuring".into(), |x| format!("{:.0}% busy", x * 100.0))), use_);
        let m = hardware::meminfo(r);
        let g = |k: &str| m.get(k).copied().unwrap_or(0);
        if g("MemTotal") > 0 { let used = g("MemTotal") - g("MemAvailable"); set(&mem, format!("{} of {} in use{}", size(used * 1024), size(g("MemTotal") * 1024), if g("SwapTotal") > g("SwapFree") { format!(" · {} compressed or swapped", size((g("SwapTotal") - g("SwapFree")) * 1024)) } else { String::new() }), Some(used as f64 / g("MemTotal") as f64)); }
        // Only some drivers report how busy the graphics processor is.
        let busy = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().find_map(|e| std::fs::read_to_string(e.path().join("device/gpu_busy_percent")).ok()?.trim().parse::<f64>().ok());
        set(&gpu, busy.map_or("This driver does not report activity".into(), |b| format!("{b:.0}% busy")), busy.map(|b| b / 100.0));
        match hardware::batteries(r).first() { Some(b) => set(&bat, format!("{} · {}", b.percent.map_or("Charge not reported".into(), |p| format!("{p}%")), b.status.as_deref().unwrap_or("state not reported")), b.percent.map(|p| p as f64 / 100.0)), None => bat.0.set_visible(false) }
    });
    tick();
    let w = live.downgrade();
    // Stops as soon as the page is closed or the window is hidden behind the lock screen.
    glib::timeout_add_seconds_local(2, move || match w.upgrade() { Some(g) if g.root().is_some() => { if g.is_mapped() { tick(); } glib::ControlFlow::Continue } Some(_) | None => glib::ControlFlow::Break });

    page(&[&live, &profile_group(u)])
}
fn profile_group(u: &U) -> adw::PreferencesGroup {
    let prof = group("Performance profile", "");
    let u = u.clone();
    glib::spawn_future_local(clone!(#[strong] prof, async move {
        match engine_prop("Mode").await {
            Err(e) => prof.add(&icon_row("dialog-warning-symbolic", "Profiles are not available", &e)),
            Ok(m) => {
                let t = u.toasts.clone();
                let set = Rc::new(Cell::new(false));
                let s2 = set.clone();
                let g2 = prof.clone();
                let radios = profile_rows(&prof, &m, move |id| {
                    if s2.get() { return; }
                    let (t, g) = (t.clone(), g2.clone());
                    glib::spawn_future_local(async move { if let Err(e) = blackbox("Engine1", "SetMode", Some((id,).to_variant())).await { toast(&t, &e); } glib::timeout_future(std::time::Duration::from_millis(400)).await; describe(&g).await; });
                });
                describe(&prof).await;
                // Follow changes made elsewhere, such as Quick Settings.
                if let Ok(p) = gio::DBusProxy::for_bus_future(gio::BusType::System, gio::DBusProxyFlags::NONE, None, ENGINE, "/org/blackbox/Engine1", ENGINE).await {
                    let keep = p.clone();
                    let g = prof.downgrade();
                    p.connect_local("g-properties-changed", false, move |_| {
                        let _ = &keep;
                        let g = g.upgrade()?;
                        if let Some(m) = keep.cached_property("Mode").and_then(|v| v.get::<String>()) { set.set(true); for (id, c) in &radios { c.set_active(*id == m); } set.set(false); }
                        glib::spawn_future_local(async move { describe(&g).await });
                        None
                    });
                }
            }
        }
    }));
    prof
}
async fn describe(g: &adw::PreferencesGroup) {
    if let (Ok(p), Ok(r)) = (engine_prop("Profile").await, engine_prop("Reason").await) { g.set_description(Some(&format!("{} is active. {r}.", level_title(&p)))); }
}

// --- hardware --------------------------------------------------------------------
fn hardware_page(u: &U) -> gtk::Widget {
    let g = group("This computer", "");
    let d = group("Drivers", "");
    let wait = spinner_row("Looking at the hardware");
    g.add(&wait);
    let u = u.clone();
    glib::spawn_future_local(clone!(#[strong] g, #[strong] d, async move {
        let h = off_thread(Hardware::detect).await;
        g.remove(&wait);
        let na = || "Not reported".to_string();
        g.add(&fact("Model", &h.product.clone().unwrap_or_else(na)));
        g.add(&fact("Processor", &h.cpu.model.clone().map_or_else(na, |m| format!("{m} · {} cores, {} threads{}", h.cpu.cores, h.cpu.threads, h.cpu.max_mhz.map_or(String::new(), |f| format!(", up to {:.1} GHz", f as f64 / 1000.0))))));
        g.add(&fact("Memory", &format!("{:.1} GiB", h.memory_gib())));
        for x in &h.disks { g.add(&fact("Storage", &format!("{} {}{}", size(x.bytes), x.kind, x.model.as_ref().map_or(String::new(), |m| format!(" · {m}"))))); }
        for x in &h.networks { g.add(&fact(&x.kind, &format!("{} · {}", x.name, x.driver.as_deref().unwrap_or("no driver")))); }
        for b in &h.batteries { if let Some(p) = b.health_percent { g.add(&fact("Battery health", &format!("Holds {p}% of its original capacity"))); } }
        g.add(&fact("Firmware", match (h.uefi, h.secure_boot) { (true, Some(true)) => "UEFI, Secure Boot on", (true, Some(false)) => "UEFI, Secure Boot off", (true, None) => "UEFI", _ => "Legacy BIOS" }));
        for a in drivers::advise(&h) {
            let r = icon_row(if a.ok { "object-select-symbolic" } else { "dialog-warning-symbolic" }, &a.device, &a.status);
            d.add(&r);
            let Some(p) = a.package else { continue };
            match query("Packages1", "Info", Some((p.as_str(),).to_variant())).await {
                Ok(i) if i["installed"].is_null() => { let b = button("Install…", ""); b.connect_clicked(clone!(#[strong] u, move |b| { let (u, p, b) = (u.clone(), p.clone(), b.clone()); glib::spawn_future_local(async move { if install(&u, vec![p]).await { b.set_visible(false); } }); })); r.add_suffix(&b); }
                Ok(_) => {}
                Err(_) => r.set_subtitle(&format!("{} The package {p} is not in your repositories.", a.status)),
            }
        }
    }));
    page(&[&g, &d])
}

/// Show what will change, ask, then install with progress. True when done.
async fn install(u: &U, names: Vec<String>) -> bool {
    let p = match query("Packages1", "Preview", Some((names.clone(),).to_variant())).await { Ok(p) => p, Err(e) => { toast(&u.toasts, &e); return false; } };
    let all: Vec<_> = ["install", "upgrade"].iter().flat_map(|k| p[*k].as_array().into_iter().flatten()).filter_map(|s| s["name"].as_str()).collect();
    if all.is_empty() { toast(&u.toasts, "Already installed"); return true; }
    let d = adw::AlertDialog::builder().heading(format!("Install {}?", names.join(", "))).body(format!("{} package{} will be installed.\nDownload {}, disk space {}.", all.len(), if all.len() == 1 { "" } else { "s" }, size(p["download_bytes"].as_u64().unwrap_or(0)), size(p["size_change"].as_i64().unwrap_or(0).max(0) as u64))).default_response("ok").close_response("no").build();
    d.add_responses(&[("no", "Cancel"), ("ok", "Install")]);
    d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    d.choose_future(Some(&u.win)).await == "ok" && job(u, "Install", Some((names,).to_variant()), "Installing").await
}
/// Run a package job behind a progress dialog.
async fn job(u: &U, method: &str, args: Option<glib::Variant>, title: &str) -> bool {
    let bar = gtk::ProgressBar::builder().show_text(true).text("Starting").ellipsize(gtk::pango::EllipsizeMode::Middle).build();
    let d = adw::AlertDialog::builder().heading(title).extra_child(&bar).can_close(false).build();
    d.present(Some(&u.win));
    let r = package_job(method, args, clone!(#[strong] bar, move |m: &str, f: f64| { bar.set_text(Some(m)); bar.set_fraction(f); })).await;
    d.set_can_close(true);
    d.force_close();
    match r { Ok(m) => { toast(&u.toasts, if m == "Nothing to do" { "Nothing to do" } else { "Done" }); true } Err(e) => { let d = adw::AlertDialog::new(Some("That did not work"), Some(&format!("{e}\n\nYour system was left as it was."))); d.add_response("ok", "Close"); d.present(Some(&u.win)); false } }
}

// --- updates ---------------------------------------------------------------------
fn updates(u: &U) -> gtk::Widget {
    let g = group("System updates", "");
    let rows = Rc::new(RefCell::new(Vec::new()));
    let hist = group("History", "");
    let hrows = Rc::new(RefCell::new(Vec::new()));
    let o = group("Options", "");
    show_updates(u.clone(), g.clone(), rows.clone(), hist.clone(), hrows.clone(), false);
    let check = button("Check Now", "");
    check.connect_clicked(clone!(#[strong] u, #[strong] g, #[strong] rows, #[strong] hist, #[strong] hrows, move |_| show_updates(u.clone(), g.clone(), rows.clone(), hist.clone(), hrows.clone(), true)));
    g.set_header_suffix(Some(&check));
    options(u, &o, &[("check_updates", "Check daily", "On mains power. Updates are never installed without you.")]);
    page(&[&g, &hist, &o])
}
type Rows = Rc<RefCell<Vec<gtk::Widget>>>;
fn show_updates(u: U, g: adw::PreferencesGroup, rows: Rows, hist: adw::PreferencesGroup, hrows: Rows, refresh: bool) {
    glib::spawn_future_local(async move {
        clear(&g, &rows);
        put(&g, &rows, &spinner_row(if refresh { "Checking for updates" } else { "Reading package lists" }));
        let r = if refresh { blackbox("Packages1", "Refresh", None).await.map(|_| ()) } else { Ok(()) };
        let p = match r { Ok(()) => query("Packages1", "ListUpdates", None).await, Err(e) => Err(e) };
        clear(&g, &rows);
        match p {
            Err(e) => put(&g, &rows, &icon_row("dialog-warning-symbolic", "Updates could not be checked", &e)),
            Ok(p) => {
                let list: Vec<_> = ["upgrade", "install"].iter().flat_map(|k| p[*k].as_array().cloned().unwrap_or_default()).collect();
                if list.is_empty() { put(&g, &rows, &icon_row("object-select-symbolic", "The system is up to date", "")); } else {
                    let top = row(&format!("{} update{} ready", list.len(), if list.len() == 1 { "" } else { "s" }), &format!("Download {}. A snapshot is saved first.", size(p["download_bytes"].as_u64().unwrap_or(0))));
                    let b = button("Install All", "suggested-action");
                    b.connect_clicked(clone!(#[strong] u, #[strong] g, #[strong] rows, #[strong] hist, #[strong] hrows, move |_| { let (u, g, rows, hist, hrows) = (u.clone(), g.clone(), rows.clone(), hist.clone(), hrows.clone()); glib::spawn_future_local(async move { if job(&u, "Upgrade", None, "Updating BlackBox OS").await { show_updates(u, g, rows, hist, hrows, false); } }); }));
                    top.add_suffix(&b);
                    put(&g, &rows, &top);
                    let x = adw::ExpanderRow::builder().title("Details").build();
                    for s in &list { x.add_row(&row(s["name"].as_str().unwrap_or(""), &format!("{} → {}", s["from"].as_str().unwrap_or("new"), s["to"].as_str().unwrap_or("")))); }
                    put(&g, &rows, &x);
                }
            }
        }
        clear(&hist, &hrows);
        match query("Packages1", "History", Some((8u32,).to_variant())).await {
            Ok(h) => for t in h.as_array().into_iter().flatten() {
                let n = t["changes"].as_array().map_or(0, Vec::len);
                let when = glib::DateTime::from_unix_local(t["started"].as_i64().unwrap_or(0)).and_then(|d| d.format("%x %R")).map(|s| s.to_string()).unwrap_or_default();
                let done = t["status"] == "done";
                let r = row(t["summary"].as_str().unwrap_or(""), &format!("{when} · {}", if done { format!("{n} package{}", if n == 1 { "" } else { "s" }) } else { "did not finish; nothing was changed".into() }));
                if done && n > 0 { let b = button("Undo…", "flat"); let id = t["id"].as_i64().unwrap_or(0); b.connect_clicked(clone!(#[strong] u, #[strong] g, #[strong] rows, #[strong] hist, #[strong] hrows, move |_| { let (u, g, rows, hist, hrows) = (u.clone(), g.clone(), rows.clone(), hist.clone(), hrows.clone()); glib::spawn_future_local(async move { if confirm(&u, "Undo this change?", "The previous versions will be put back.", "Undo", false).await && job(&u, "Undo", Some((id,).to_variant()), "Going back").await { show_updates(u, g, rows, hist, hrows, false); } }); })); r.add_suffix(&b); }
                put(&hist, &hrows, &r);
            },
            Err(_) => put(&hist, &hrows, &row("Not available", "")),
        }
        if hrows.borrow().is_empty() { put(&hist, &hrows, &row("No changes yet", "")); }
    });
}
async fn confirm(u: &U, head: &str, body: &str, yes: &str, danger: bool) -> bool {
    let d = adw::AlertDialog::builder().heading(head).body(body).close_response("no").default_response("no").build();
    d.add_responses(&[("no", "Cancel"), ("ok", yes)]);
    d.set_response_appearance("ok", if danger { adw::ResponseAppearance::Destructive } else { adw::ResponseAppearance::Suggested });
    d.choose_future(Some(&u.win)).await == "ok"
}
/// Switches backed by /etc/blackbox/blackbox.toml.
fn options(u: &U, g: &adw::PreferencesGroup, keys: &'static [(&'static str, &'static str, &'static str)]) {
    let (u, g) = (u.clone(), g.clone());
    glib::spawn_future_local(async move {
        match query("Engine1", "GetOptions", None).await {
            Err(e) => g.add(&icon_row("dialog-warning-symbolic", "Options are not available", &e)),
            Ok(o) => for (k, t, d) in keys {
                let r = switch_row(t, d, o[*k].as_bool().unwrap_or(false));
                let guard = Rc::new(Cell::new(false));
                r.connect_active_notify(clone!(#[strong] u, move |r| { if guard.get() { return; } let (u, r, guard, on) = (u.clone(), r.clone(), guard.clone(), r.is_active()); glib::spawn_future_local(async move { if let Err(e) = blackbox("Engine1", "SetOption", Some((*k, on.to_variant()).to_variant())).await { toast(&u.toasts, &e); guard.set(true); r.set_active(!on); guard.set(false); } }); }));
                g.add(&r);
            },
        }
    });
}

// --- packages ----------------------------------------------------------------------
fn packages(u: &U) -> gtk::Widget {
    let g = group("System packages", "Tools and libraries from the BlackBox OS repository. Everyday applications are in BlackBox Store. In a terminal, use “bpm”.");
    let e = gtk::SearchEntry::builder().placeholder_text("Search packages").build();
    let r = group("", "");
    let rows: Rows = Default::default();
    g.add(&e);
    let find = clone!(#[strong] u, #[strong] r, #[strong] rows, move |t: String| { let (u, r, rows) = (u.clone(), r.clone(), rows.clone()); glib::spawn_future_local(async move {
        let v = query("Packages1", "Search", Some((t.as_str(),).to_variant())).await;
        clear(&r, &rows);
        match v {
            Err(e) => put(&r, &rows, &icon_row("dialog-warning-symbolic", "Search is not available", &e)),
            Ok(v) => {
                let v = v.as_array().cloned().unwrap_or_default();
                if v.is_empty() { put(&r, &rows, &row("Nothing found", "")); }
                for p in v.iter().take(40) {
                    let n = p["name"].as_str().unwrap_or("").to_string();
                    let have = p["installed"].is_string();
                    let w = row(&n, &format!("{} · {}", p["summary"].as_str().unwrap_or(""), p["installed"].as_str().or(p["available"].as_str()).unwrap_or("")));
                    let b = button(if have { "Remove…" } else { "Install…" }, "flat");
                    b.connect_clicked(clone!(#[strong] u, move |b| { let (u, n, b) = (u.clone(), n.clone(), b.clone()); glib::spawn_future_local(async move {
                        let ok = if have { confirm(&u, &format!("Remove {n}?"), "Packages that were only needed by it are removed too.", "Remove", true).await && job(&u, "Remove", Some((vec![n],).to_variant()), "Removing").await } else { install(&u, vec![n]).await };
                        if ok { b.set_sensitive(false); b.set_label("Done"); }
                    }); }));
                    w.add_suffix(&b);
                    put(&r, &rows, &w);
                }
            }
        }
    }); });
    find(String::new());
    e.connect_search_changed(move |e| find(e.text().into()));
    page(&[&g, &r])
}

// --- storage -------------------------------------------------------------------------
fn storage(u: &U) -> gtk::Widget {
    let g = group("Disks", "");
    glib::spawn_future_local(clone!(#[strong] g, async move {
        match output(&["df", "-B1", "--output=source,fstype,size,used,avail,target", "-x", "tmpfs", "-x", "devtmpfs", "-x", "efivarfs", "-x", "overlay", "-x", "squashfs", "-x", "fuse.portal"]).await {
            Err(e) => g.add(&row("Disk use is not available", &e)),
            Ok(t) => { let mut seen = std::collections::HashSet::new(); for l in t.lines().skip(1) {
                let f: Vec<_> = l.split_whitespace().collect();
                if f.len() < 6 || !seen.insert(f[0].to_string()) { continue; } // Btrfs subvolumes share one pool
                let n = |i: usize| f[i].parse::<u64>().unwrap_or(0);
                let r = icon_row("drive-harddisk-symbolic", if f[5] == "/" { "System" } else { f[5] }, &format!("{} free of {} · {}", size(n(4)), size(n(2)), f[1]));
                let b = gtk::LevelBar::builder().width_request(160).valign(gtk::Align::Center).value(n(3) as f64 / n(2).max(1) as f64).build();
                for o in ["low", "high", "full"] { b.remove_offset_value(Some(o)); }
                r.add_suffix(&b);
                g.add(&r);
            } }
        }
    }));
    let c = group("Tools", "");
    for (t, d, i, cmd) in [("Disk Usage Analyser", "See what takes up space", "org.gnome.baobab", "baobab"), ("Disks", "Partitions, formatting and drive health", "org.gnome.DiskUtility", "gnome-disks")] {
        if glib::find_program_in_path(cmd).is_none() { continue; }
        let r = icon_row(i, t, d);
        r.set_activatable(true);
        r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
        r.connect_activated(clone!(#[strong] u, move |_| if let Err(e) = gio::Subprocess::newv(&[cmd.as_ref()], gio::SubprocessFlags::NONE) { toast(&u.toasts, e.message()); }));
        c.add(&r);
    }
    let trim = icon_row("emblem-synchronizing-symbolic", "SSD maintenance", "Checking…");
    c.add(&trim);
    glib::spawn_future_local(async move { trim.set_subtitle(if output(&["systemctl", "is-enabled", "fstrim.timer"]).await.is_ok() { "TRIM runs automatically once a week" } else { "Weekly TRIM is off" }); });
    page(&[&g, &c])
}

// --- security ------------------------------------------------------------------------
fn security(u: &U) -> gtk::Widget {
    let g = group("Protection", "");
    let fw = switch_row("Firewall", "Blocks incoming connections you did not ask for", false);
    fw.set_sensitive(false);
    g.add(&fw);
    glib::spawn_future_local(clone!(#[strong] u, #[strong] fw, async move {
        match blackbox("Engine1", "GetFirewall", None).await {
            Err(e) => fw.set_subtitle(&e),
            Ok(v) => {
                fw.set_active(v.child_get::<bool>(0));
                fw.set_sensitive(true);
                let guard = Rc::new(Cell::new(false));
                fw.connect_active_notify(move |r| { if guard.get() { return; } let (u, r, guard, on) = (u.clone(), r.clone(), guard.clone(), r.is_active()); glib::spawn_future_local(async move {
                    let ok = on || confirm(&u, "Turn the firewall off?", "Other devices on your network will be able to reach services on this computer.", "Turn Off", true).await;
                    let res = if ok { blackbox("Engine1", "SetFirewall", Some((on,).to_variant())).await.map(|_| ()) } else { Err(String::new()) };
                    if let Err(e) = res { if !e.is_empty() { toast(&u.toasts, &e); } guard.set(true); r.set_active(!on); guard.set(false); }
                }); });
            }
        }
    }));
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let on = read("/sys/module/apparmor/parameters/enabled").trim() == "Y";
    g.add(&icon_row(if on { "object-select-symbolic" } else { "dialog-warning-symbolic" }, "Application confinement (AppArmor)", if on { "On" } else { "Off in this kernel" }));
    let sb = Hardware::detect().secure_boot;
    g.add(&icon_row(if sb == Some(true) { "object-select-symbolic" } else { "dialog-information-symbolic" }, "Secure Boot", match sb { Some(true) => "On", Some(false) => "Off. To use it with your own keys, run \"sudo blackbox secureboot setup\" in Console.", None => "Not reported by this computer" }));
    let luks = read("/etc/crypttab").lines().any(|l| l.starts_with("blackbox-root"));
    g.add(&icon_row(if luks { "object-select-symbolic" } else { "dialog-information-symbolic" }, "Disk encryption", if luks { "On (LUKS2)" } else { "Off. It can only be chosen during installation." }));
    let bad: Vec<String> = std::fs::read_dir("/sys/devices/system/cpu/vulnerabilities").into_iter().flatten().flatten().filter(|e| read(&e.path().to_string_lossy()).starts_with("Vulnerable")).map(|e| e.file_name().to_string_lossy().replace('_', " ")).collect();
    g.add(&icon_row(if bad.is_empty() { "object-select-symbolic" } else { "dialog-warning-symbolic" }, "Processor vulnerabilities", &if bad.is_empty() { "None unprotected, according to the kernel".into() } else { format!("Unprotected: {}. A firmware update may help.", bad.join(", ")) }));
    let p = group("Privacy", "");
    options(u, &p, &[("share_diagnostics", "Share diagnostics", "No collection server exists yet, so nothing is sent either way.")]);
    page(&[&g, &p])
}

// --- recovery ------------------------------------------------------------------------
fn recovery(u: &U) -> gtk::Widget {
    let g = group("Snapshots", "Copies of the system, not of your files. Going back takes effect after a restart.");
    let rows: Rows = Default::default();
    let b = button("New Snapshot", "");
    b.connect_clicked(clone!(#[strong] u, #[strong] g, #[strong] rows, move |_| { let (u, g, rows) = (u.clone(), g.clone(), rows.clone()); glib::spawn_future_local(async move { match blackbox("Snapshots1", "Create", Some(("Made in BlackBox Settings",).to_variant())).await { Ok(_) => show_snapshots(u, g, rows).await, Err(e) => toast(&u.toasts, &e) } }); }));
    g.set_header_suffix(Some(&b));
    glib::spawn_future_local(show_snapshots(u.clone(), g.clone(), rows));
    let o = group("Options", "");
    options(u, &o, &[("snapshot_before_transactions", "Snapshot before every update", "Recommended. Old automatic snapshots are removed by themselves.")]);
    page(&[&g, &o])
}
async fn show_snapshots(u: U, g: adw::PreferencesGroup, rows: Rows) {
    let l = query("Snapshots1", "List", None).await;
    let ok = get(ENGINE, "/org/blackbox/Snapshots1", "org.blackbox.Snapshots1", "Supported").await.ok().and_then(|v| v.get::<bool>()).unwrap_or(false);
    clear(&g, &rows);
    if let Some(b) = g.header_suffix() { b.set_sensitive(ok); }
    let v = match l { Err(e) => { put(&g, &rows, &icon_row("dialog-warning-symbolic", "Snapshots are not available", &e)); return; } Ok(v) => v.as_array().cloned().unwrap_or_default() };
    if !ok { put(&g, &rows, &icon_row("dialog-information-symbolic", "Snapshots are not available", "They need an installation on Btrfs")); return; }
    if v.is_empty() { put(&g, &rows, &row("No snapshots yet", "")); }
    for s in v.into_iter().rev() {
        let id = s["id"].as_u64().unwrap_or(0) as u32;
        let when = glib::DateTime::from_unix_local(s["created"].as_i64().unwrap_or(0)).and_then(|d| d.format("%x %R")).map(|x| x.to_string()).unwrap_or_default();
        let r = row(s["description"].as_str().unwrap_or(""), &format!("{when} · number {id}"));
        for (t, icon) in [("Go Back…", ""), ("Delete", "user-trash-symbolic")] {
            let del = !icon.is_empty();
            let b = if del { gtk::Button::builder().icon_name(icon).tooltip_text(t).valign(gtk::Align::Center).css_classes(["flat"]).build() } else { button(t, "") };
            b.connect_clicked(clone!(#[strong] u, #[strong] g, #[strong] rows, move |_| { let (u, g, rows) = (u.clone(), g.clone(), rows.clone()); glib::spawn_future_local(async move {
                let yes = if del { confirm(&u, "Delete this snapshot?", "It cannot be brought back.", "Delete", true).await } else { confirm(&u, "Go back to this snapshot?", "Programs and system settings return to how they were. Your files stay as they are. The current system is kept as a snapshot too.", "Go Back", false).await };
                if !yes { return; }
                match blackbox("Snapshots1", if del { "Delete" } else { "Rollback" }, Some((id,).to_variant())).await {
                    Err(e) => toast(&u.toasts, &e),
                    Ok(_) if del => show_snapshots(u, g, rows).await,
                    Ok(_) => if confirm(&u, "Restart now?", "The snapshot is used from the next start.", "Restart", false).await { if let Err(e) = output(&["systemctl", "reboot"]).await { toast(&u.toasts, &e); } } else { show_snapshots(u, g, rows).await },
                }
            }); }));
            r.add_suffix(&b);
        }
        put(&g, &rows, &r);
    }
}

/// A row that opens another program.
fn opens(u: &U, icon: &str, t: &str, d: &str, cmd: &'static [&'static str]) -> Option<adw::ActionRow> {
    glib::find_program_in_path(cmd[0])?;
    let r = icon_row(icon, t, d);
    r.set_activatable(true);
    r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    r.connect_activated(clone!(#[strong] u, move |_| if let Err(e) = gio::Subprocess::newv(&cmd.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>(), gio::SubprocessFlags::NONE) { toast(&u.toasts, e.message()); }));
    Some(r)
}

// --- diagnostics ---------------------------------------------------------------------
fn diagnostics(u: &U) -> gtk::Widget {
    let d = group("Diagnostics", "");
    let r = icon_row("utilities-terminal-symbolic", "Health check", "Runs “blackbox doctor”");
    let run = button("Run", "");
    run.connect_clicked(clone!(#[strong] u, move |b| { b.set_sensitive(false); let (u, b) = (u.clone(), b.clone()); glib::spawn_future_local(async move {
        let t = match gio::Subprocess::newv(&["blackbox".as_ref(), "doctor".as_ref()], gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_MERGE) { Ok(p) => p.communicate_utf8_future(None).await.ok().and_then(|x| x.0).map(String::from).unwrap_or_default(), Err(e) => e.message().to_string() };
        let l = gtk::Label::builder().label(&t).selectable(true).xalign(0.0).wrap(true).build();
        let a = adw::AlertDialog::builder().heading("Health Check").extra_child(&gtk::ScrolledWindow::builder().child(&l).min_content_height(260).hscrollbar_policy(gtk::PolicyType::Never).build()).build();
        a.add_response("ok", "Close");
        a.present(Some(&u.win));
        b.set_sensitive(true);
    }); }));
    r.add_suffix(&run);
    d.add(&r);
    let l = group("Look closer", "");
    for r in [opens(u, "utilities-system-monitor-symbolic", "System Monitor", "Programs that are running, and what they use", &["gnome-system-monitor"]), opens(u, "text-x-generic-symbolic", "Logs", "Messages from the system and its services", &["gnome-logs"]), opens(u, "drive-harddisk-symbolic", "Disks", "Drive health and self-tests", &["gnome-disks"])].into_iter().flatten() { l.add(&r); }
    let f = group("Services that failed", "");
    glib::spawn_future_local(clone!(#[strong] f, async move {
        match output(&["systemctl", "--failed", "--plain", "--no-legend"]).await {
            Err(e) => f.add(&icon_row("dialog-warning-symbolic", "Could not ask the service manager", &e)),
            Ok(t) if t.trim().is_empty() => f.add(&icon_row("object-select-symbolic", "None", "Every service that should be running is running")),
            Ok(t) => for l in t.lines() { let mut w = l.split_whitespace(); f.add(&icon_row("dialog-warning-symbolic", w.next().unwrap_or(""), &w.skip(3).collect::<Vec<_>>().join(" "))); },
        }
    }));
    page(&[&d, &f, &l])
}

// --- power ---------------------------------------------------------------------------
fn power(u: &U) -> gtk::Widget {
    let b = group("Battery", "");
    let l = hardware::batteries(Path::new("/"));
    if l.is_empty() { b.add(&icon_row("ac-adapter-symbolic", "No battery", "This computer runs on mains power")); }
    for x in &l { b.add(&icon_row("battery-symbolic", &x.percent.map_or("Charge not reported".into(), |p| format!("{p}% charged")), x.status.as_deref().unwrap_or("State not reported"))); }
    let m = group("More", "");
    if let Some(r) = opens(u, "preferences-system-symbolic", "Screen, sleep and the power button", "Opens the power settings", &["gnome-control-center", "power"]) { m.add(&r); }
    page(&[&profile_group(u), &b, &m])
}

// --- appearance ----------------------------------------------------------------------
fn appearance(u: &U) -> gtk::Widget {
    let g = group("Style", "");
    if let Some(s) = settings("org.gnome.desktop.interface") {
        let r = switch_row("Dark style", "Applications use dark windows", s.string("color-scheme") == "prefer-dark");
        r.connect_active_notify(clone!(#[strong] s, move |r| { let _ = s.set_string("color-scheme", if r.is_active() { "prefer-dark" } else { "default" }); }));
        g.add(&r);
        if has_key(&s, "accent-color") {
            const C: [(&str, &str); 9] = [("blue", "Blue"), ("teal", "Teal"), ("green", "Green"), ("yellow", "Yellow"), ("orange", "Orange"), ("red", "Red"), ("pink", "Pink"), ("purple", "Purple"), ("slate", "Slate")];
            let c = adw::ComboRow::builder().title("Accent colour").model(&gtk::StringList::new(&C.map(|x| x.1))).selected(C.iter().position(|x| x.0 == s.string("accent-color")).unwrap_or(8) as u32).build();
            c.connect_selected_notify(clone!(#[strong] s, move |c| { let _ = s.set_string("accent-color", C[c.selected() as usize % C.len()].0); }));
            g.add(&c);
        }
        let r = switch_row("Animations", "Turn off for the quickest response on slow computers", s.boolean("enable-animations"));
        r.connect_active_notify(move |r| { let _ = s.set_boolean("enable-animations", r.is_active()); });
        g.add(&r);
    }
    let w = group("Wallpaper", "");
    let grid = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(12).row_spacing(12).max_children_per_line(3).min_children_per_line(2).homogeneous(true).build();
    let mut names: Vec<_> = std::fs::read_dir("/usr/share/backgrounds/blackbox").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix("-dark.jpg").map(String::from)).collect();
    names.sort_by_key(|n| (n != "obsidian", n.clone()));
    for n in names {
        let f = |v: &str| format!("/usr/share/backgrounds/blackbox/{n}-{v}.jpg");
        let pic = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).height_request(110).build();
        // Decoded small, so that the page opens quickly.
        if let Ok(p) = gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(Some(f("dark").replace("/blackbox/", "/blackbox/2k/")).filter(|p| Path::new(p).exists()).unwrap_or(f("dark")), 320, -1, true) { pic.set_paintable(Some(&gtk::gdk::Texture::for_pixbuf(&p))); }
        let b = gtk::Button::builder().child(&pic).tooltip_text(&n).css_classes(["flat", "card"]).build();
        // The .xml lists the picture in several sizes, up to 8K. GNOME takes the one that fits the screen.
        let uri = |v: &str| { let x = f(v).replace(".jpg", ".xml"); format!("file://{}", if Path::new(&x).exists() { x } else { f(v) }) };
        let (l, d) = (uri("light"), uri("dark"));
        b.connect_clicked(clone!(#[strong] u, move |_| {
            if let Some(s) = settings("org.gnome.desktop.background") { let _ = s.set_string("picture-uri", &l); let _ = s.set_string("picture-uri-dark", &d); }
            if let Some(s) = settings("org.gnome.desktop.screensaver") { let _ = s.set_string("picture-uri", &d); }
            toast(&u.toasts, "Wallpaper changed");
        }));
        grid.append(&b);
    }
    w.add(&grid);
    let m = group("More", "");
    for r in [opens(u, "preferences-desktop-wallpaper-symbolic", "Your own pictures", "Opens the appearance settings", &["gnome-control-center", "background"]), opens(u, "applications-graphics-symbolic", "Tweaks", "Fonts, title bars and start-up programs", &["gnome-tweaks"])].into_iter().flatten() { m.add(&r); }
    page(&[&g, &w, &m])
}

// --- backup --------------------------------------------------------------------------
/// Drives that this user has open and can write to: (folder, free bytes, keeps versions).
fn backup_drives() -> Vec<(String, u64, bool)> {
    let base = format!("/run/media/{}/", glib::user_name().to_string_lossy());
    std::fs::read_to_string("/proc/self/mounts").unwrap_or_default().lines().filter_map(|l| {
        let f: Vec<_> = l.split(' ').collect();
        let t = f.get(1)?.replace("\\040", " ");
        if !t.starts_with(&base) || f.get(3)?.split(',').any(|o| o == "ro") { return None; }
        let i = gio::File::for_path(&t).query_filesystem_info("filesystem::free", gio::Cancellable::NONE).ok()?;
        Some((t, i.attribute_uint64("filesystem::free"), matches!(f[2], "ext4" | "btrfs" | "xfs" | "f2fs")))
    }).collect()
}
fn backup(u: &U) -> gtk::Widget {
    let g = group("Back up your files", "Copies your home folder to another drive. Caches and the wastebasket are left out.");
    let rows: Rows = Default::default();
    let b = button("Look Again", "");
    b.connect_clicked(clone!(#[strong] u, #[strong] g, #[strong] rows, move |_| show_drives(&u, &g, &rows)));
    g.set_header_suffix(Some(&b));
    show_drives(u, &g, &rows);
    let r = group("Getting files back", "");
    r.add(&icon_row("folder-symbolic", "Open the backup drive in Files", "Each backup is an ordinary folder named by its date. Copy back what you need."));
    r.add(&icon_row("document-revert-symbolic", "Copies on this computer", "On Btrfs, “blackbox snapshot home create” keeps a copy of your files on the same disk. It does not help if the disk fails."));
    page(&[&g, &r])
}
fn show_drives(u: &U, g: &adw::PreferencesGroup, rows: &Rows) {
    clear(g, rows);
    let l = backup_drives();
    if l.is_empty() { put(g, rows, &icon_row("drive-removable-media-symbolic", "No drive to back up to", "Connect a USB drive, open it once in Files, then press Look Again")); }
    for (path, free, versions) in l {
        let name = path.rsplit('/').next().unwrap_or("").to_string();
        let r = icon_row("drive-removable-media-symbolic", &name, &format!("{} free · {}", size(free), if versions { "keeps earlier versions" } else { "keeps the latest version only, because of how this drive is formatted" }));
        let b = button("Back Up Now", "suggested-action");
        let bar = gtk::ProgressBar::builder().valign(gtk::Align::Center).width_request(120).visible(false).build();
        b.connect_clicked(clone!(#[strong] u, #[strong] r, #[strong] bar, move |b| {
            b.set_sensitive(false); bar.set_visible(true); bar.set_fraction(0.0);
            let (u, r, bar, b, path) = (u.clone(), r.clone(), bar.clone(), b.clone(), path.clone());
            glib::spawn_future_local(async move {
                let res = run_backup(&path, versions, |f, t| { bar.set_fraction(f); r.set_subtitle(&glib::markup_escape_text(t)); }).await;
                bar.set_visible(false); b.set_sensitive(true);
                match res { Ok(t) => { r.set_subtitle(&glib::markup_escape_text(&t)); toast(&u.toasts, "Backup finished"); } Err(e) => { r.set_subtitle(&glib::markup_escape_text(&e)); toast(&u.toasts, "The backup did not finish"); } }
            });
        }));
        r.add_suffix(&bar); r.add_suffix(&b);
        put(g, rows, &r);
    }
}
/// Copy the home folder with rsync. Unchanged files are shared between versions as hard links.
async fn run_backup(drive: &str, versions: bool, on: impl Fn(f64, &str)) -> Res<String> {
    let now = glib::DateTime::now_local().map_err(|e| e.to_string())?;
    let base = format!("{drive}/BlackBox Backup/{}/{}", glib::host_name(), glib::user_name().to_string_lossy());
    std::fs::create_dir_all(&base).map_err(|e| format!("Could not write to the drive: {e}"))?;
    let part = format!("{base}/unfinished"); // renamed only when complete
    let name = if versions { now.format("%Y-%m-%d %H.%M.%S").map_err(|e| e.to_string())?.to_string() } else { "latest".into() };
    let last = std::fs::read_dir(&base).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("20"))).max();
    let mut a: Vec<String> = ["rsync", "--delete", "--info=progress2", "--no-inc-recursive", "--outbuf=L", "--exclude=/.cache/", "--exclude=/.local/share/Trash/", "--exclude=/.local/share/containers/", "--exclude=.gvfs"].map(String::from).to_vec();
    if versions { a.push("-aHAX".into()); if let Some(l) = &last { a.push(format!("--link-dest={}", l.display())); } } else { a.extend(["-rt", "--modify-window=2", "--no-links"].map(String::from)); }
    let to = if versions { part.clone() } else { format!("{base}/{name}") };
    a.push(format!("{}/", glib::home_dir().display())); a.push(format!("{to}/"));
    let p = gio::Subprocess::newv(&a.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>(), gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE).map_err(|e| e.message().to_string())?;
    let (out, err) = (p.stdout_pipe().ok_or("no output")?, p.stderr_pipe().ok_or("no output")?);
    let errs = glib::spawn_future_local(async move { let mut t = Vec::new(); while let Ok(b) = err.read_bytes_future(4096, glib::Priority::DEFAULT).await { if b.is_empty() { break; } if t.len() < 65536 { t.extend_from_slice(&b); } } String::from_utf8_lossy(&t).into_owned() });
    while let Ok(b) = out.read_bytes_future(4096, glib::Priority::DEFAULT).await {
        if b.is_empty() { break; }
        // "  1,234,567  45%   12.3MB/s    0:00:10"
        let t = String::from_utf8_lossy(&b).into_owned();
        if let Some(n) = t.split_whitespace().rev().find_map(|w| w.strip_suffix('%')?.parse::<f64>().ok()) { on(n / 100.0, &format!("Copying: {n:.0}%")); }
    }
    p.wait_future().await.map_err(|e| e.message().to_string())?;
    let e = errs.await.unwrap_or_default();
    // 24: files vanished while copying, which is normal in a home folder that is in use.
    let code = if p.has_exited() { p.exit_status() } else { -1 };
    if code != 0 && code != 24 { return Err(e.lines().next().filter(|l| !l.is_empty()).unwrap_or("The copy was stopped").to_string()); }
    if versions { std::fs::rename(&part, format!("{base}/{name}")).map_err(|e| e.to_string())?; }
    let _ = output(&["sync", "-f", &base]).await; // on the drive before we say so
    Ok(format!("Backed up {}", now.format("%x %R").map_err(|e| e.to_string())?))
}
