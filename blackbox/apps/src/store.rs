//! BlackBox Store - applications from Flathub, packages of BlackBox OS, and all updates in one place.
mod catalogue;
mod common;
use adw::prelude::*;
use catalogue::App;
use common::*;
use gtk::{gdk, gio, glib, glib::clone, glib::variant::ToVariant};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

const HELPER: &str = "/usr/lib/blackbox/store-flatpak";
/// (package, desktop file, title, what it is)
const OURS: [(&str, &str, &str, &str); 8] = [
    ("zephyr-terminal", "org.zephyr_terminal.ZephyrTerminal", "Zephyr Terminal", "Fast, modern terminal with tabs, splits and profiles"),
    ("blackbox-apps", "org.blackbox.Control", "BlackBox Settings", "Performance, drivers, updates and recovery"),
    ("blackbox-apps", "org.blackbox.Security", "BlackBox Security", "Firewall, encryption and protection"),
    ("blackbox-apps", "org.blackbox.Backup", "BlackBox Backup", "Copy your files to another drive"),
    ("blackbox-apps", "org.blackbox.Recovery", "BlackBox Recovery", "Go back to an earlier state of the system"),
    ("blackbox-apps", "org.blackbox.Diagnostics", "BlackBox Diagnostics", "Check the health of the system"),
    ("blackbox-apps", "org.blackbox.Drivers", "BlackBox Drivers", "Graphics, Wi-Fi and firmware"),
    ("floorp", "floorp", "Floorp", "The web browser of BlackBox OS")];
/// Chosen by hand. Those that are not on Flathub at the moment are left out.
const FEATURED: [(&str, &str); 6] = [("org.mozilla.firefox", "a"), ("org.libreoffice.LibreOffice", "b"), ("org.videolan.VLC", "c"), ("com.visualstudio.code", "d"), ("org.blender.Blender", "e"), ("com.valvesoftware.Steam", "f")];
const PICKS: [&str; 18] = ["org.gimp.GIMP", "org.inkscape.Inkscape", "org.kde.krita", "com.obsproject.Studio", "org.kde.kdenlive", "org.audacityteam.Audacity", "org.mozilla.Thunderbird", "md.obsidian.Obsidian", "org.telegram.desktop", "com.discordapp.Discord",
    "io.podman_desktop.PodmanDesktop", "io.dbeaver.DBeaverCommunity", "com.usebottles.bottles", "net.lutris.Lutris", "com.jeffser.Alpaca", "org.gnome.Builder", "com.spotify.Client", "org.gnome.Rhythmbox3"];
const CATEGORIES: [(&str, &str, &str); 11] = [("development", "Development", "applications-engineering-symbolic"), ("games", "Games", "applications-games-symbolic"), ("ai", "AI and Machine Learning", "applications-science-symbolic"), ("devops", "DevOps and Servers", "network-server-symbolic"),
    ("office", "Office", "x-office-document-symbolic"), ("media", "Music and Video", "applications-multimedia-symbolic"), ("graphics", "Graphics and Photos", "applications-graphics-symbolic"), ("internet", "Internet", "network-workgroup-symbolic"),
    ("learning", "Learning and Science", "accessories-dictionary-symbolic"), ("tools", "Tools", "applications-utilities-symbolic"), ("all", "All Applications", "view-app-grid-symbolic")];
const CSS: &str = "
.bb-hero { border-radius: 18px; padding: 30px 36px; color: white; }
.bb-a { background: linear-gradient(120deg, #11131a, #3a2a63 60%, #8a3b1f); } .bb-b { background: linear-gradient(120deg, #0f1720, #135c43); } .bb-c { background: linear-gradient(120deg, #1a1208, #a3560c); }
.bb-d { background: linear-gradient(120deg, #0c1420, #14508a); } .bb-e { background: linear-gradient(120deg, #161118, #7a3a12); } .bb-f { background: linear-gradient(120deg, #0b1118, #24435f); }
.bb-tile { padding: 14px 16px; border-radius: 12px; } .bb-tile image { color: @accent_color; }
.bb-app { padding: 12px; border-radius: 12px; }
.bb-shot { border-radius: 12px; background: alpha(currentColor, .06); }";

#[derive(Clone, Debug, Default)]
struct Installed { reference: String, name: String, version: String, size: u64, update: bool, app: bool }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Verb { Install, Remove, Update }
#[derive(Clone, PartialEq, Debug)]
enum State { Waiting, Running, Done, Stopped, Failed(String) }
/// Something to install, remove or update: an application (its Flatpak ref) or a package of BlackBox OS.
#[derive(Clone, PartialEq, Debug)]
enum What { App(String), Package(String), System, AllApps }
struct Job { what: What, title: String, verb: Verb, state: RefCell<State>, part: Cell<f64>, text: RefCell<String>, process: RefCell<Option<gio::Subprocess>> }

struct Store {
    win: adw::ApplicationWindow, nav: adw::NavigationView, toasts: adw::ToastOverlay, tabs: adw::ViewStack, search: gtk::SearchEntry, bar: gtk::SearchBar, body: gtk::Stack,
    explore: gtk::Box, results: gtk::Box, installed_page: gtk::Box, updates_page: gtk::Box, jobs_box: gtk::Box, jobs_button: gtk::MenuButton,
    apps: RefCell<Rc<Vec<App>>>, stamp: RefCell<Option<String>>, have: RefCell<HashMap<String, Installed>>, jobs: RefCell<Vec<Rc<Job>>>, busy: Cell<bool>,
    /// Widgets that show the state of a job or an application, and how to bring them up to date.
    watch: RefCell<Vec<(glib::WeakRef<gtk::Widget>, Rc<dyn Fn()>)>>, fetching: Cell<bool>, watcher: RefCell<Option<gio::FileMonitor>>, badge: adw::ViewStackPage, turn: Cell<u32>,
}
type S = Rc<Store>;

fn cache() -> PathBuf { glib::user_cache_dir().join("blackbox-store") }
fn go(f: impl std::future::Future<Output = ()> + 'static) { glib::spawn_future_local(f); }
fn text(t: &str, class: &str) -> gtk::Label { let l = gtk::Label::builder().label(t).xalign(0.0).build(); for c in class.split_whitespace() { l.add_css_class(c); } l }
fn short(t: &str, class: &str) -> gtk::Label { let l = text(t, class); l.set_ellipsize(gtk::pango::EllipsizeMode::End); l }
fn empty(b: &gtk::Box) { while let Some(c) = b.first_child() { b.remove(&c); } }
fn heading(t: &str) -> gtk::Label { let l = text(t, "title-4"); l.set_margin_top(18); l.set_margin_bottom(6); l }
fn columns() -> gtk::FlowBox { gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(1).max_children_per_line(3).column_spacing(10).row_spacing(10).build() }
fn scrolled(b: &gtk::Box) -> gtk::ScrolledWindow {
    b.set_margin_top(12); b.set_margin_bottom(30); b.set_margin_start(18); b.set_margin_end(18);
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&adw::Clamp::builder().maximum_size(1020).child(b).build()).build()
}
fn column() -> gtk::Box { gtk::Box::new(gtk::Orientation::Vertical, 0) }

fn main() -> glib::ExitCode {
    glib::set_application_name("BlackBox Store");
    let app = adw::Application::builder().application_id("org.blackbox.Store").flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    let store: Rc<RefCell<Option<S>>> = Default::default();
    app.connect_command_line(move |a, line| {
        let s = store.borrow_mut().get_or_insert_with(|| build(a)).clone();
        s.win.present();
        let args: Vec<String> = line.arguments().iter().skip(1).map(|x| x.to_string_lossy().into_owned()).collect();
        go(async move { open(&s, args).await });
        glib::ExitCode::SUCCESS
    });
    app.run()
}

/// `--updates`, `--search <text>`, `appstream:<id>` or a .flatpakref file.
async fn open(s: &S, args: Vec<String>) {
    if args.first().is_some_and(|a| a.starts_with("--")) { s.nav.pop_to_tag("main"); s.bar.set_search_mode(false); }
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--updates"] => s.tabs.set_visible_child_name("updates"),
        ["--installed"] => s.tabs.set_visible_child_name("installed"),
        ["--search", t @ ..] => { s.bar.set_search_mode(true); s.search.set_text(&t.join(" ")); }
        ["--category", c] => category(s, c),
        [x, ..] => {
            let id = if let Some(i) = x.strip_prefix("appstream:") { i.trim_matches('/').trim_end_matches(".desktop").to_string() }
                else { let f = gio::File::for_commandline_arg(x); match f.load_contents_future().await { Ok((b, _)) => String::from_utf8_lossy(&b).lines().find_map(|l| l.strip_prefix("Name=").map(String::from)).unwrap_or_default(), Err(_) => x.to_string() } };
            for _ in 0..100 { if !s.apps.borrow().is_empty() { break; } glib::timeout_future(std::time::Duration::from_millis(100)).await; }
            let found = s.apps.borrow().iter().find(|a| a.id == id).cloned();
            match found { Some(a) => details(s, &a), None => toast(&s.toasts, &format!("“{id}” was not found on Flathub")) }
        }
        [] => {}
    }
}

fn build(app: &adw::Application) -> S {
    let css = gtk::CssProvider::new(); css.load_from_string(CSS);
    let display = gdk::Display::default().expect("a screen");
    gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let (toasts, nav, tabs) = (adw::ToastOverlay::new(), adw::NavigationView::new(), adw::ViewStack::new());
    let (explore, results, installed_page, updates_page, jobs_box) = (column(), column(), column(), column(), gtk::Box::new(gtk::Orientation::Vertical, 12));
    tabs.add_titled_with_icon(&scrolled(&explore), Some("explore"), "Explore", "starred-symbolic");
    tabs.add_titled_with_icon(&scrolled(&installed_page), Some("installed"), "Installed", "view-list-symbolic");
    let badge = tabs.add_titled_with_icon(&scrolled(&updates_page), Some("updates"), "Updates", "software-update-available-symbolic");
    let body = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(120).build();
    body.add_named(&tabs, Some("tabs")); body.add_named(&scrolled(&results), Some("results"));
    let search = gtk::SearchEntry::builder().placeholder_text("Search applications and packages").hexpand(true).width_request(260).build();
    let bar = gtk::SearchBar::builder().child(&adw::Clamp::builder().maximum_size(520).child(&search).build()).build(); bar.connect_entry(&search);
    let head = adw::HeaderBar::new(); head.set_title_widget(Some(&adw::ViewSwitcher::builder().stack(&tabs).policy(adw::ViewSwitcherPolicy::Wide).build()));
    let look = gtk::ToggleButton::builder().icon_name("system-search-symbolic").tooltip_text("Search").build();
    bar.bind_property("search-mode-enabled", &look, "active").bidirectional().sync_create().build();
    head.pack_start(&look);
    jobs_box.set_margin_top(12); jobs_box.set_margin_bottom(12); jobs_box.set_margin_start(12); jobs_box.set_margin_end(12); jobs_box.set_width_request(340);
    let jobs_button = gtk::MenuButton::builder().icon_name("folder-download-symbolic").tooltip_text("Downloads").visible(false).popover(&gtk::Popover::builder().child(&jobs_box).build()).build();
    let menu = gio::Menu::new(); menu.append(Some("Get the List of Apps Again"), Some("app.again")); menu.append(Some("About BlackBox Store"), Some("app.about"));
    head.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).tooltip_text("Menu").build()); head.pack_end(&jobs_button);
    let view = adw::ToolbarView::new(); view.add_top_bar(&head); view.add_top_bar(&bar); view.set_content(Some(&body));
    nav.add(&adw::NavigationPage::builder().title("BlackBox Store").tag("main").child(&view).build());
    toasts.set_child(Some(&nav));
    let win = adw::ApplicationWindow::builder().application(app).title("BlackBox Store").default_width(1040).default_height(720).width_request(360).height_request(420).content(&toasts).build();
    bar.set_key_capture_widget(Some(&win));
    let s: S = Rc::new(Store { win, nav, toasts, tabs, search, bar, body, explore, results, installed_page, updates_page, jobs_box, jobs_button, apps: Default::default(), stamp: Default::default(), have: Default::default(), jobs: Default::default(), busy: Cell::new(false),
        watch: Default::default(), fetching: Cell::new(false), watcher: Default::default(), badge, turn: Cell::new(0) });
    let again = gio::SimpleAction::new("again", None); again.connect_activate(clone!(#[strong] s, move |_, _| fetch(&s))); app.add_action(&again);
    let about = gio::SimpleAction::new("about", None);
    about.connect_activate(clone!(#[strong] s, move |_, _| adw::AboutDialog::builder().application_name("BlackBox Store").application_icon("org.blackbox.Store").version(env!("CARGO_PKG_VERSION")).developer_name("BlackBox OS").license_type(gtk::License::Gpl30)
        .comments("Applications come from Flathub (flathub.org), packages from the signed repository of BlackBox OS.").build().present(Some(&s.win)))); app.add_action(&about);
    s.search.connect_search_changed(clone!(#[strong] s, move |e| find(&s, e.text().into())));
    s.bar.connect_search_mode_enabled_notify(clone!(#[strong] s, move |b| if !b.is_search_mode() { s.search.set_text(""); s.body.set_visible_child_name("tabs"); }));
    s.tabs.connect_visible_child_name_notify(clone!(#[strong] s, move |t| if t.visible_child_name().is_some_and(|n| n == "updates") { updates(&s, false); }));
    // The list arrives in the background on a fresh system: show it as soon as it is there.
    if let Ok(m) = gio::File::for_path(catalogue::LIST).monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) { m.connect_changed(clone!(#[strong] s, move |_, _, _, _| reload(&s))); s.watcher.replace(Some(m)); }
    show_explore(&s);
    go(clone!(#[strong] s, async move { look_installed(&s).await; }));
    if catalogue::stamp().is_some() { reload(&s); } else { fetch(&s); }
    s
}

// --- the list of applications --------------------------------------------------------
fn reload(s: &S) {
    if catalogue::stamp().is_some() && *s.stamp.borrow() == catalogue::stamp() { return; }
    go(clone!(#[strong] s, async move {
        let now = catalogue::stamp();
        if now.is_none() { return; }
        if *s.stamp.borrow() == now { return; }
        s.stamp.replace(now);
        match off_thread(|| catalogue::load(&cache()).map_err(|e| format!("{e:#}"))).await {
            Ok(v) => { s.apps.replace(Rc::new(v)); show_explore(&s); show_installed(&s); find(&s, s.search.text().into()); }
            Err(e) => { s.stamp.replace(None); toast(&s.toasts, &e); }
        }
    }));
}
/// Download the list now. The first time it takes a few minutes on a slow connection.
fn fetch(s: &S) {
    if s.fetching.replace(true) { return; }
    show_explore(s);
    go(clone!(#[strong] s, async move {
        let r = helper(&["catalogue"], None, clone!(#[strong] s, move |f| if let ["progress", p, ..] = f { if let Some(b) = find_named(s.explore.upcast_ref(), "list-progress").and_downcast::<gtk::ProgressBar>() { b.set_fraction(p.parse::<f64>().unwrap_or(0.0) / 100.0); } })).await;
        s.fetching.set(false);
        if let (Err(e), None) = (r, catalogue::stamp()) { eprintln!("blackbox-store: list of applications: {e}"); toast(&s.toasts, "Flathub could not be reached. Check the internet connection."); }
        show_explore(&s); reload(&s);
    }));
}
fn find_named(w: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if w.widget_name() == name { return Some(w.clone()); }
    let mut c = w.first_child();
    while let Some(x) = c { if let Some(f) = find_named(&x, name) { return Some(f); } c = x.next_sibling(); }
    None
}

/// Run the Flatpak helper and hand over its lines as fields.
async fn helper(args: &[&str], job: Option<&Job>, mut on: impl FnMut(&[&str])) -> Res<()> {
    let argv: Vec<_> = std::iter::once(HELPER).chain(args.iter().copied()).map(std::ffi::OsStr::new).collect();
    let p = gio::Subprocess::newv(&argv, gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE).map_err(|e| e.message().to_string())?;
    if let Some(j) = job { j.process.replace(Some(p.clone())); }
    let lines = gio::DataInputStream::new(&p.stdout_pipe().ok_or("no output")?);
    let mut error = None;
    while let Ok(l) = lines.read_line_utf8_future(glib::Priority::DEFAULT).await {
        let Some(l) = l else { break };
        let f: Vec<&str> = l.split('\t').collect();
        if f[0] == "error" { error = Some(f.get(1).unwrap_or(&"it failed").to_string()); } else { on(&f); }
    }
    p.wait_future().await.map_err(|e| e.message().to_string())?;
    if p.is_successful() { Ok(()) } else { Err(error.unwrap_or_else(|| "it was stopped".into())) }
}

async fn look_installed(s: &S) {
    let found = Rc::new(RefCell::new(HashMap::new()));
    let r = helper(&["list"], None, clone!(#[strong] found, move |f| if let ["installed", r, v, z, u, n, ..] = f {
        let mut p = r.split('/'); let (kind, id) = (p.next().unwrap_or(""), p.next().unwrap_or(""));
        found.borrow_mut().insert(id.to_string(), Installed { reference: r.to_string(), name: n.to_string(), version: v.to_string(), size: z.parse().unwrap_or(0), update: *u == "1", app: kind == "app" });
    })).await;
    if r.is_ok() { s.have.replace(found.take()); }
    show_installed(s); refresh(s);
}

// --- pictures ------------------------------------------------------------------------
fn icon(a: &App, size: i32) -> gtk::Image {
    let i = match a.icon_file() { Some(f) => gtk::Image::from_file(f), None => gtk::Image::from_icon_name("application-x-executable") };
    i.set_pixel_size(size); i
}
fn desktop_icon(id: &str, size: i32) -> gtk::Image {
    let i = gio_unix::DesktopAppInfo::new(&format!("{id}.desktop")).and_then(|d| d.icon()).map_or_else(|| gtk::Image::from_icon_name("application-x-executable"), |g| gtk::Image::from_gicon(&g));
    i.set_pixel_size(size); i
}
/// A picture from the internet, kept for the next time.
async fn picture(url: &str) -> Option<gdk::Texture> {
    let sum = glib::compute_checksum_for_string(glib::ChecksumType::Sha256, url)?;
    let (dir, file) = (cache().join("pictures"), cache().join("pictures").join(sum.as_str()));
    if !file.exists() {
        std::fs::create_dir_all(&dir).ok()?;
        let part = file.with_extension("part");
        output(&["curl", "-fsSL", "--proto", "=https", "--max-time", "40", "--max-filesize", "12000000", "-o", part.to_str()?, "--", url]).await.ok()?;
        std::fs::rename(&part, &file).ok()?;
    }
    off_thread(move || gdk::Texture::from_filename(&file).ok()).await
}

// --- explore ---------------------------------------------------------------------------
fn app_card(s: &S, a: &App) -> gtk::Button {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    b.append(&icon(a, 52));
    let t = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(3).valign(gtk::Align::Center).hexpand(true).build();
    let n = gtk::Box::new(gtk::Orientation::Horizontal, 6); n.append(&short(&a.name, "heading"));
    let tick = gtk::Image::from_icon_name("object-select-symbolic"); tick.add_css_class("success"); tick.set_tooltip_text(Some("Installed")); n.append(&tick);
    t.append(&n); let sum = short(&a.summary, "caption"); sum.set_lines(2); sum.set_wrap(true); sum.set_max_width_chars(30); t.append(&sum); b.append(&t);
    let id = a.id.clone(); keep(s, &tick, clone!(#[strong] s, #[weak] tick, move || tick.set_visible(s.have.borrow().contains_key(&id))));
    let w = gtk::Button::builder().child(&b).build(); w.add_css_class("card"); w.add_css_class("bb-app");
    w.connect_clicked(clone!(#[strong] s, #[strong] a, move |_| details(&s, &a)));
    w
}
fn cards<'a>(s: &S, v: impl Iterator<Item = &'a App>) -> gtk::FlowBox { let f = columns(); for a in v { f.append(&app_card(s, a)); } unfocus(&f); f }
/// The button inside is what gets the keyboard, not the frame around it.
fn unfocus(f: &gtk::FlowBox) { let mut c = f.first_child(); while let Some(x) = c { x.set_focusable(false); c = x.next_sibling(); } }

fn hero(s: &S, a: &App, class: &str) -> gtk::Widget {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 26); b.add_css_class("bb-hero"); b.add_css_class(&format!("bb-{class}")); b.set_hexpand(true);
    b.append(&icon(a, 110));
    let t = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).valign(gtk::Align::Center).hexpand(true).build();
    t.append(&short(&a.name, "title-1")); let d = short(&a.summary, "title-4"); d.set_wrap(true); d.set_lines(2); t.append(&d);
    let g = gtk::Button::builder().label("Show").halign(gtk::Align::Start).margin_top(6).build(); g.add_css_class("pill"); g.connect_clicked(clone!(#[strong] s, #[strong] a, move |_| details(&s, &a)));
    t.append(&g); b.append(&t); b.upcast()
}

fn show_explore(s: &S) {
    let b = &s.explore; empty(b); s.turn.set(s.turn.get() + 1);
    let apps = s.apps.borrow().clone();
    let by = |id: &str| apps.iter().find(|a| a.id == id);
    if apps.is_empty() {
        let p = adw::StatusPage::builder().icon_name("folder-download-symbolic").vexpand(false).build(); p.add_css_class("compact");
        if s.fetching.get() || catalogue::stamp().is_some() {
            p.set_title("Getting the List of Apps"); p.set_description(Some("The first time this takes a few minutes. The applications appear here as soon as it is ready."));
            let c = gtk::ProgressBar::builder().halign(gtk::Align::Center).width_request(280).build(); c.set_widget_name("list-progress"); p.set_child(Some(&c));
        } else {
            p.set_title("No Connection to Flathub"); p.set_description(Some("The list of applications needs the internet once. After that it stays on this computer."));
            let t = gtk::Button::builder().label("Try Again").halign(gtk::Align::Center).build(); t.add_css_class("pill"); t.add_css_class("suggested-action"); t.connect_clicked(clone!(#[strong] s, move |_| fetch(&s))); p.set_child(Some(&t));
        }
        b.append(&p);
    } else {
        let c = adw::Carousel::builder().spacing(12).allow_scroll_wheel(false).build(); let mut n = 0;
        for (id, class) in FEATURED { if let Some(a) = by(id) { c.append(&hero(s, a, class)); n += 1; } }
        if n == 0 { for (a, class) in apps.iter().filter(|a| !a.icon.is_empty()).zip(["a", "b", "c"]) { c.append(&hero(s, a, class)); n += 1; } }
        b.append(&c); let dots = adw::CarouselIndicatorDots::new(); dots.set_carousel(Some(&c)); b.append(&dots);
        let turn = s.turn.get(); let weak = c.downgrade();
        glib::timeout_add_seconds_local(8, clone!(#[strong] s, move || { let Some(c) = weak.upgrade() else { return glib::ControlFlow::Break }; if s.turn.get() != turn { return glib::ControlFlow::Break; }
            if c.is_mapped() && s.win.is_active() { let next = (c.position().round() as u32 + 1) % n.max(1); c.scroll_to(&c.nth_page(next), true); } glib::ControlFlow::Continue }));
        b.append(&heading("Categories"));
        let f = columns(); f.set_max_children_per_line(4);
        for (id, title, ic) in CATEGORIES {
            let x = gtk::Box::new(gtk::Orientation::Horizontal, 12); x.append(&gtk::Image::builder().icon_name(ic).pixel_size(22).build()); x.append(&short(title, "heading"));
            let w = gtk::Button::builder().child(&x).build(); w.add_css_class("card"); w.add_css_class("bb-tile"); w.connect_clicked(clone!(#[strong] s, move |_| category(&s, id))); f.append(&w);
        }
        unfocus(&f); b.append(&f);
    }
    b.append(&heading("Made for BlackBox OS"));
    let f = columns();
    for (pkg, desktop, title, what) in OURS {
        let x = gtk::Box::new(gtk::Orientation::Horizontal, 14); x.append(&desktop_icon(desktop, 52));
        let t = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(3).valign(gtk::Align::Center).hexpand(true).build(); t.append(&short(title, "heading")); let d = short(what, "caption"); d.set_wrap(true); d.set_lines(2); d.set_max_width_chars(28); t.append(&d); x.append(&t);
        let w = gtk::Button::builder().child(&x).build(); w.add_css_class("card"); w.add_css_class("bb-app"); w.connect_clicked(clone!(#[strong] s, move |_| package(&s, pkg, desktop, title))); f.append(&w);
    }
    unfocus(&f); b.append(&f);
    if !apps.is_empty() {
        let picks: Vec<_> = PICKS.iter().filter_map(|i| by(i)).collect();
        if !picks.is_empty() { b.append(&heading("Recommended")); b.append(&cards(s, picks.into_iter())); }
        let mut new: Vec<_> = apps.iter().filter(|a| a.released > 0 && !a.icon.is_empty()).collect(); new.sort_by_key(|a| -a.released);
        if !new.is_empty() { b.append(&heading("New and Updated")); b.append(&cards(s, new.into_iter().take(18))); }
    }
    refresh(s);
}

fn category(s: &S, id: &str) {
    let Some((id, title, _)) = CATEGORIES.iter().find(|c| c.0 == id) else { return };
    let b = column(); let apps = s.apps.borrow().clone();
    let mut v: Vec<App> = apps.iter().filter(|a| *id == "all" || a.is_in(id)).cloned().collect(); v.sort_by_key(|a| (!a.verified, a.name.to_lowercase()));
    let n = text(&if v.is_empty() { "There is nothing here yet.".to_string() } else { format!("{}. Those checked by Flathub to come from their makers are first.", if v.len() == 1 { "One application".to_string() } else { format!("{} applications", v.len()) }) }, "dim-label"); n.set_margin_bottom(12); n.set_wrap(true); b.append(&n);
    page(s, title, &b);
    // Hundreds of cards are added in small steps, so that the page opens at once.
    go(clone!(#[strong] s, async move { let f = columns(); b.append(&f); for (k, a) in v.iter().enumerate() { f.append(&app_card(&s, a)); if k % 15 == 14 { glib::timeout_future(std::time::Duration::from_millis(25)).await; if f.root().is_none() { return; } } } unfocus(&f); refresh(&s); }));
}
fn page(s: &S, title: &str, b: &gtk::Box) {
    let v = adw::ToolbarView::new(); v.add_top_bar(&adw::HeaderBar::new()); v.set_content(Some(&scrolled(b)));
    s.nav.push(&adw::NavigationPage::builder().title(title).child(&v).build());
}

// --- one application --------------------------------------------------------------------
/// What a permission means, and whether it deserves attention.
fn explain(p: &str) -> Option<(&'static str, &'static str, bool)> {
    let (k, v) = p.split_once('=')?;
    let has = |x: &str| v.split(';').any(|y| y == x || y.starts_with(&format!("{x}:")));
    Some(match k {
        "shared" if has("network") => ("network-wireless-symbolic", "Uses the internet", false),
        "devices" if has("all") => ("camera-web-symbolic", "All devices, such as cameras and controllers", true),
        "filesystems" if has("host") || has("host-os") => ("drive-harddisk-symbolic", "All your files", true),
        "filesystems" if has("home") => ("user-home-symbolic", "All files in your home folder", true),
        "filesystems" if v.split(';').any(|x| x.starts_with("xdg-")) => ("folder-symbolic", "Some of your folders, such as Downloads or Pictures", false),
        "sockets" if has("x11") => ("video-display-symbolic", "Older way of showing windows (X11), which can see other windows of its kind", true),
        "sockets" if has("pulseaudio") => ("audio-input-microphone-symbolic", "Plays sound and can use the microphone", false),
        "Session Bus Policy" if v.starts_with("org.freedesktop.Flatpak=talk") => ("dialog-warning-symbolic", "Can start programs outside its sandbox", true),
        _ => return None,
    })
}

fn details(s: &S, a: &App) {
    let b = column();
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 22); top.append(&icon(a, 112));
    let t = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).valign(gtk::Align::Center).hexpand(true).build();
    let n = text(&a.name, "title-1"); n.set_wrap(true); t.append(&n);
    let by = gtk::Box::new(gtk::Orientation::Horizontal, 6); by.append(&short(if a.developer.is_empty() { "Flathub" } else { &a.developer }, "dim-label"));
    if a.verified { let v = gtk::Image::from_icon_name("security-high-symbolic"); v.add_css_class("success"); v.set_tooltip_text(Some("Flathub has checked that this comes from its makers")); by.append(&v); by.append(&text("Verified", "success caption")); }
    t.append(&by); let d = text(&a.summary, ""); d.set_wrap(true); t.append(&d); top.append(&t);
    top.append(&action(s, What::App(a.reference.clone()), &a.name, &a.id)); b.append(&top);

    if !a.shots.is_empty() {
        let c = adw::Carousel::builder().spacing(12).margin_top(24).allow_scroll_wheel(false).build();
        for u in a.shots.iter().take(6) {
            let p = gtk::Picture::builder().height_request(380).width_request(640).hexpand(true).content_fit(gtk::ContentFit::Contain).build(); p.add_css_class("bb-shot"); c.append(&p);
            let u = u.clone(); go(async move { if let Some(x) = picture(&u).await { p.set_paintable(Some(&x)); } });
        }
        b.append(&c); let dots = adw::CarouselIndicatorDots::new(); dots.set_carousel(Some(&c)); b.append(&dots);
    }
    if !a.description.is_empty() { b.append(&heading("About")); let d = text(&a.description, "body"); d.set_wrap(true); d.set_selectable(true); d.set_can_focus(false); b.append(&d); }

    let g = group("Details", ""); g.set_margin_top(24);
    g.add(&fact("Version", if a.version.is_empty() { "Unknown" } else { &a.version }));
    let size = fact("Download", "Asking Flathub…"); g.add(&size);
    if let Ok(d) = glib::DateTime::from_unix_local(a.released) { if a.released > 0 { g.add(&fact("Updated", &d.format("%-d %B %Y").map(|x| x.to_string()).unwrap_or_default())); } }
    g.add(&fact("Licence", if a.license.starts_with("LicenseRef-proprietary") { "Proprietary" } else if a.license.is_empty() { "Unknown" } else { &a.license })); g.add(&fact("Source", &format!("Flathub · {}", a.id))); b.append(&g);
    let p = group("What It Can Do", "Applications run in a sandbox. These are the doors that are open."); p.set_margin_top(24); let wait = spinner_row("Checking…"); p.add(&wait); b.append(&p);
    if a.homepage.starts_with("http") { let l = gtk::LinkButton::builder().uri(&a.homepage).label("Website").halign(gtk::Align::Start).margin_top(12).build(); b.append(&l); }
    page(s, &a.name, &b);

    let r = a.reference.clone();
    go(async move {
        let found = Rc::new(RefCell::new((None::<u64>, None::<u64>, None::<u64>, Vec::<String>::new())));
        let e = helper(&["info", &r], None, clone!(#[strong] found, move |f| if let ["detail", k, v] = f { let mut x = found.borrow_mut(); match *k { "download" => x.0 = v.parse().ok(), "size" => x.1 = v.parse().ok(), "installed" => x.2 = v.parse().ok(), "permission" => x.3.push(v.to_string()), _ => {} } })).await;
        p.remove(&wait); let x = found.borrow();
        match (&e, x.0, x.1, x.2) {
            (Err(m), ..) => { size.set_subtitle("Not known without a connection"); p.add(&icon_row("dialog-information-symbolic", "Could not be checked", m)); return; }
            (_, _, _, Some(i)) => { size.set_title("Size on disk"); size.set_subtitle(&common::size(i)); }
            (_, Some(d), Some(i), _) => size.set_subtitle(&format!("{}, {} when installed. The first applications also bring shared parts.", common::size(d), common::size(i))), _ => size.set_subtitle("Unknown"),
        }
        let mut list: Vec<_> = x.3.iter().filter_map(|q| explain(q)).collect(); list.sort_by_key(|q| !q.2); list.dedup();
        if list.is_empty() { p.add(&icon_row("security-high-symbolic", "Nothing special", "No access to your files or the internet")); }
        for (i, t, care) in list { let w = icon_row(i, t, ""); if care { let m = gtk::Image::from_icon_name("dialog-warning-symbolic"); m.add_css_class("warning"); w.add_suffix(&m); } p.add(&w); }
    });
}

/// A package of BlackBox OS.
fn package(s: &S, name: &'static str, desktop: &'static str, title: &'static str) { package_page(s, name.into(), Some(desktop.into()), title.into()); }
fn package_page(s: &S, name: String, desktop: Option<String>, title: String) {
    go(clone!(#[strong] s, async move {
        let i = match query("Packages1", "Info", Some((name.as_str(),).to_variant())).await { Ok(i) => i, Err(e) => { toast(&s.toasts, &e); return; } };
        let b = column(); let top = gtk::Box::new(gtk::Orientation::Horizontal, 22);
        top.append(&match &desktop { Some(d) => desktop_icon(d, 112), None => gtk::Image::builder().icon_name("package-x-generic").pixel_size(112).build() });
        let t = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).valign(gtk::Align::Center).hexpand(true).build(); t.append(&text(&title, "title-1")); t.append(&text("BlackBox OS", "dim-label"));
        let f = |k: &str| i[k].as_str().unwrap_or("").to_string(); let d = text(&f("summary"), ""); d.set_wrap(true); t.append(&d); top.append(&t);
        if i["installed"].is_string() { if let Some(x) = desktop.as_deref().and_then(|d| gio_unix::DesktopAppInfo::new(&format!("{d}.desktop"))) { let o = button("Open", "suggested-action"); o.add_css_class("pill"); o.connect_clicked(clone!(#[strong] s, move |_| launch(&s, x.upcast_ref()))); top.append(&o); } }
        if desktop.as_deref().is_none_or(|d| d.starts_with("org.zephyr") || d == "floorp") { top.append(&action(&s, What::Package(name.clone()), &title, &name)); }
        b.append(&top);
        let g = group("Details", ""); g.set_margin_top(24); g.add(&fact("Package", &name)); g.add(&fact("Installed version", i["installed"].as_str().unwrap_or("Not installed"))); if let Some(v) = i["available"].as_str() { g.add(&fact("Newest version", v)); }
        g.add(&fact("Licence", &f("license"))); if let Some(z) = i["installed_size"].as_u64() { g.add(&fact("Size on disk", &common::size(z))); } g.add(&fact("Source", "Signed repository of BlackBox OS")); b.append(&g);
        if f("url").starts_with("http") { b.append(&gtk::LinkButton::builder().uri(f("url")).label("Website").halign(gtk::Align::Start).margin_top(12).build()); }
        page(&s, &title, &b); refresh(&s);
    }));
}
fn launch(s: &S, a: &gio::AppInfo) { if let Err(e) = a.launch(&[], Some(&WidgetExt::display(&s.win).app_launch_context())) { toast(&s.toasts, e.message()); } }

// --- installing ------------------------------------------------------------------------
/// Remember how to bring a widget up to date, for as long as it exists.
fn keep(s: &S, w: &impl IsA<gtk::Widget>, f: impl Fn() + 'static) { let f: Rc<dyn Fn()> = Rc::new(f); s.watch.borrow_mut().push((w.upcast_ref::<gtk::Widget>().downgrade(), f)); }
fn refresh(s: &S) {
    s.watch.borrow_mut().retain(|w| w.0.upgrade().is_some());
    let all: Vec<_> = s.watch.borrow().iter().map(|w| w.1.clone()).collect();
    for f in all { f(); }
}
fn job_of(s: &S, w: &What) -> Option<Rc<Job>> { s.jobs.borrow().iter().rev().find(|j| j.what == *w && matches!(*j.state.borrow(), State::Waiting | State::Running)).cloned() }

/// The button of an application: Install, or Open and Remove, or how far it is.
fn action(s: &S, what: What, title: &str, id: &str) -> gtk::Widget {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).valign(gtk::Align::Center).width_request(130).build();
    let shown: Rc<Cell<u8>> = Default::default(); let bar = gtk::ProgressBar::builder().show_text(false).build(); let label = short("", "caption"); label.set_max_width_chars(20);
    let (title, id) = (title.to_string(), id.to_string());
    let f = clone!(#[strong] s, #[weak] b, move || {
        let job = job_of(&s, &what);
        let have = match &what { What::App(_) => s.have.borrow().contains_key(&id), What::Package(_) => gio_installed(&s, &id), _ => false };
        let update = s.have.borrow().get(&id).is_some_and(|i| i.update);
        let now = if job.is_some() { 1 } else if have && update { 4 } else if have { 2 } else { 3 };
        if let Some(j) = &job { bar.set_fraction(j.part.get()); label.set_text(&j.text.borrow()); }
        if shown.replace(now) == now { return; }
        empty(&b);
        let add = |t: &str, class: &str, act: Rc<dyn Fn()>| { let x = button(t, "pill"); if !class.is_empty() { x.add_css_class(class); } x.connect_clicked(move |_| act()); b.append(&x); };
        let start = |v: Verb| -> Rc<dyn Fn()> { let (s, w, t) = (s.clone(), what.clone(), title.clone()); Rc::new(move || queue(&s, w.clone(), &t, v)) };
        match now {
            1 => { b.append(&label); b.append(&bar); let (s, w) = (s.clone(), what.clone()); if matches!(w, What::App(_)) { add("Cancel", "", Rc::new(move || if let Some(j) = job_of(&s, &w) { cancel(&s, &j) })); } }
            3 => add("Install", "suggested-action", start(Verb::Install)),
            _ => {
                if now == 4 { add("Update", "suggested-action", start(Verb::Update)); }
                if matches!(what, What::App(_)) { let (s, id) = (s.clone(), id.clone()); add("Open", if now == 2 { "suggested-action" } else { "" }, Rc::new(move || match gio_unix::DesktopAppInfo::new(&format!("{id}.desktop")) { Some(d) => launch(&s, d.upcast_ref()), None => toast(&s.toasts, "This application has no window to open") })); }
                let (s, w, t) = (s.clone(), what.clone(), title.clone());
                add("Remove…", "", Rc::new(move || { let (s, w, t) = (s.clone(), w.clone(), t.clone()); go(async move {
                    let body = if matches!(w, What::App(_)) { "Its files in your home folder are kept, in case you install it again." } else { "Packages that only it needed are removed too." };
                    let d = adw::AlertDialog::new(Some(&format!("Remove {t}?")), Some(body)); d.add_responses(&[("no", "Cancel"), ("yes", "Remove")]); d.set_response_appearance("yes", adw::ResponseAppearance::Destructive); d.set_default_response(Some("no")); d.set_close_response("no");
                    if d.choose_future(Some(&s.win)).await == "yes" { queue(&s, w, &t, Verb::Remove); }
                }); }));
            }
        }
    });
    f(); keep(s, &b, f);
    b.upcast()
}
thread_local! { static PACKAGES: RefCell<HashMap<String, bool>> = Default::default(); }
/// Whether a package is installed. The answer comes a moment later the first time.
fn gio_installed(s: &S, name: &str) -> bool {
    if let Some(x) = PACKAGES.with_borrow(|p| p.get(name).copied()) { return x; }
    PACKAGES.with_borrow_mut(|p| p.insert(name.into(), false));
    let (s, name) = (s.clone(), name.to_string());
    go(async move { let x = query("Packages1", "Info", Some((name.as_str(),).to_variant())).await.is_ok_and(|i| i["installed"].is_string()); PACKAGES.with_borrow_mut(|p| p.insert(name, x)); if x { refresh(&s); } });
    false
}

/// The usual reasons, in plain words.
fn friendly(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("not allowed for user") || l.contains("not authorized") || l.contains("dismissed") { "this needs the password of an administrator".into() }
    else if l.contains("could not resolve") || l.contains("couldn't resolve") || l.contains("failed to connect") || l.contains("unable to load summary") || l.contains("timed out") || l.contains("no such ref") { "Flathub could not be reached. Check the internet connection.".into() }
    else if l.contains("no space") || l.contains("not enough disk space") || l.contains("min-free-space") { "there is not enough free space. The live system keeps everything in memory: install BlackBox OS first.".into() }
    else { e.into() }
}
fn queue(s: &S, what: What, title: &str, verb: Verb) {
    if job_of(s, &what).is_some() { return; }
    s.jobs.borrow_mut().push(Rc::new(Job { what, title: title.into(), verb, state: RefCell::new(State::Waiting), part: Cell::new(0.0), text: RefCell::new("Waiting…".into()), process: Default::default() }));
    show_jobs(s); refresh(s); next(s);
}
fn cancel(s: &S, j: &Rc<Job>) {
    let was = j.state.replace(State::Stopped);
    if was == State::Running { if let Some(p) = j.process.borrow().as_ref() { p.send_signal(15); } }
    show_jobs(s); refresh(s);
}
/// One thing at a time: Flatpak and the package manager both lock their data.
fn next(s: &S) {
    if s.busy.get() { return; }
    let Some(j) = s.jobs.borrow().iter().find(|j| *j.state.borrow() == State::Waiting).cloned() else { return };
    s.busy.set(true); j.state.replace(State::Running); j.text.replace("Starting…".into()); show_jobs(s); refresh(s);
    go(clone!(#[strong] s, async move {
        let verb = match j.verb { Verb::Install => "install", Verb::Remove => "remove", Verb::Update => "update" };
        let r = match &j.what {
            What::App(_) | What::AllApps => {
                let mut a = vec![verb]; if let What::App(r) = &j.what { a.push(r); }
                helper(&a, Some(&j), clone!(#[strong] s, #[strong] j, move |f| if let ["progress", p, t, ..] = f { tell(&s, &j, p.parse::<f64>().unwrap_or(0.0) / 100.0, t); })).await
            }
            What::Package(n) => package_job(if j.verb == Verb::Remove { "Remove" } else { "Install" }, Some((vec![n.clone()],).to_variant()), clone!(#[strong] s, #[strong] j, move |t: &str, p| tell(&s, &j, p, t))).await.map(|_| ()),
            What::System => package_job("Upgrade", None, clone!(#[strong] s, #[strong] j, move |t: &str, p| tell(&s, &j, p, t))).await.map(|_| ()),
        };
        j.process.replace(None);
        if *j.state.borrow() != State::Stopped {
            match r {
                Ok(()) => { j.state.replace(State::Done); let w = match j.verb { Verb::Install => "is installed", Verb::Remove => "was removed", Verb::Update => "is up to date" }; toast(&s.toasts, &format!("{} {w}", j.title)); }
                Err(e) => { let e = friendly(&e); toast(&s.toasts, &format!("{}: {e}", j.title)); j.state.replace(State::Failed(e)); }
            }
        }
        if matches!(j.what, What::Package(_) | What::System) { PACKAGES.with_borrow_mut(|p| p.clear()); }
        s.busy.set(false); look_installed(&s).await; show_jobs(&s); if matches!(j.what, What::System | What::AllApps) || j.verb == Verb::Update { updates(&s, true); } next(&s);
    }));
}
fn tell(s: &S, j: &Rc<Job>, part: f64, t: &str) { if *j.state.borrow() == State::Running { j.part.set(part); j.text.replace(t.into()); refresh(s); } }

fn show_jobs(s: &S) {
    empty(&s.jobs_box); let jobs = s.jobs.borrow();
    s.jobs_button.set_visible(!jobs.is_empty());
    let active = jobs.iter().filter(|j| matches!(*j.state.borrow(), State::Waiting | State::Running)).count();
    s.jobs_button.set_css_classes(if active > 0 { &["accent"] } else { &[] });
    for j in jobs.iter().rev().take(8) {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 10); let t = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).hexpand(true).build(); t.append(&short(&j.title, "heading"));
        let st = j.state.borrow().clone(); let l = short("", "caption dim-label"); l.set_max_width_chars(34); t.append(&l);
        let act = |icon: &str, tip: &str, f: Box<dyn Fn()>| { let x = gtk::Button::builder().icon_name(icon).tooltip_text(tip).valign(gtk::Align::Center).build(); x.add_css_class("flat"); x.connect_clicked(move |_| f()); x };
        b.append(&t);
        match &st {
            State::Waiting | State::Running => {
                let p = gtk::ProgressBar::new(); t.append(&p); let (jj, ll, pp) = (j.clone(), l.downgrade(), p.downgrade()); let f = move || if let (Some(l), Some(p)) = (ll.upgrade(), pp.upgrade()) { l.set_text(&jj.text.borrow()); p.set_fraction(jj.part.get()); }; f(); keep(s, &p, f);
                if st == State::Waiting || matches!(j.what, What::App(_) | What::AllApps) { b.append(&act("process-stop-symbolic", "Cancel", Box::new(clone!(#[strong] s, #[strong] j, move || cancel(&s, &j))))); }
            }
            State::Done => l.set_text(match j.verb { Verb::Install => "Installed", Verb::Remove => "Removed", Verb::Update => "Updated" }),
            State::Stopped | State::Failed(_) => { l.set_text(&if let State::Failed(e) = &st { e.clone() } else { "Cancelled".into() }); if let State::Failed(e) = &st { l.set_tooltip_text(Some(e)); }
                b.append(&act("view-refresh-symbolic", "Try again", Box::new(clone!(#[strong] s, #[strong] j, move || { s.jobs.borrow_mut().retain(|x| !Rc::ptr_eq(x, &j)); queue(&s, j.what.clone(), &j.title, j.verb); })))); }
        }
        s.jobs_box.append(&b);
    }
}

// --- search ----------------------------------------------------------------------------
fn list() -> gtk::ListBox { let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build(); l.add_css_class("boxed-list"); l }
fn find(s: &S, t: String) {
    let t = t.trim().to_string();
    if t.is_empty() { s.body.set_visible_child_name("tabs"); return; }
    s.body.set_visible_child_name("results"); empty(&s.results);
    let apps = s.apps.borrow().clone(); let v: Vec<App> = catalogue::search(&apps, &t).into_iter().take(40).cloned().collect();
    if !v.is_empty() {
        s.results.append(&heading("Applications")); let l = list(); s.results.append(&l);
        for a in v { let r = row(&a.name, &a.summary); r.set_subtitle_lines(1); r.add_prefix(&icon(&a, 40)); r.set_activatable(true); let k = gtk::Image::from_icon_name("object-select-symbolic"); k.add_css_class("success"); k.set_visible(s.have.borrow().contains_key(&a.id)); r.add_suffix(&k); r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic")); r.connect_activated(clone!(#[strong] s, move |_| details(&s, &a))); l.append(&r); }
    }
    go(clone!(#[strong] s, async move {
        let v = query("Packages1", "Search", Some((t.as_str(),).to_variant())).await.ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        if s.search.text().trim() != t { return; } // something else is being searched by now
        let v: Vec<_> = v.into_iter().filter(|p| !p["name"].as_str().unwrap_or("").ends_with("-dev") && !p["name"].as_str().unwrap_or("").ends_with("-doc")).take(25).collect();
        if !v.is_empty() {
            s.results.append(&heading("Packages of BlackBox OS")); let l = list(); s.results.append(&l);
            for p in v { let n = p["name"].as_str().unwrap_or("").to_string(); let r = row(&n, p["summary"].as_str().unwrap_or("")); r.set_subtitle_lines(1); r.add_prefix(&gtk::Image::builder().icon_name("package-x-generic").pixel_size(32).build()); if p["installed"].is_string() { let k = gtk::Image::from_icon_name("object-select-symbolic"); k.add_css_class("success"); r.add_suffix(&k); }
                r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic")); r.set_activatable(true); r.connect_activated(clone!(#[strong] s, move |_| package_page(&s, n.clone(), None, n.clone()))); l.append(&r); }
        } else if s.results.first_child().is_none() {
            s.results.append(&adw::StatusPage::builder().icon_name("system-search-symbolic").title("Nothing Found").description(if s.apps.borrow().is_empty() { "The list of applications is not on this computer yet." } else { "Try another word. Fedora's programs can be installed in the terminal with dnf." }).build());
        }
    }));
}

// --- installed ---------------------------------------------------------------------------
fn show_installed(s: &S) {
    let b = &s.installed_page; empty(b);
    let mut v: Vec<(String, Installed)> = s.have.borrow().iter().filter(|x| x.1.app).map(|(k, i)| (k.clone(), i.clone())).collect(); v.sort_by_key(|x| x.1.name.to_lowercase());
    let total: u64 = v.iter().map(|x| x.1.size).sum();
    b.append(&heading("Applications"));
    if v.is_empty() { let l = text("Applications that you install from Flathub are listed here.", "dim-label"); l.set_wrap(true); b.append(&l); }
    else {
        let n = text(&format!("{} installed, {}", v.len(), common::size(total)), "dim-label"); n.set_margin_bottom(8); b.append(&n); let l = list(); b.append(&l); let apps = s.apps.borrow().clone();
        for (id, i) in v {
            let r = row(&i.name, &[i.version.clone(), common::size(i.size)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")); r.add_prefix(&desktop_icon(&id, 36));
            if let Some(d) = gio_unix::DesktopAppInfo::new(&format!("{id}.desktop")) { let o = button("Open", "flat"); o.connect_clicked(clone!(#[strong] s, move |_| launch(&s, d.upcast_ref()))); r.add_suffix(&o); }
            let a = apps.iter().find(|a| a.id == id).cloned().unwrap_or(App { id: id.clone(), reference: i.reference.clone(), name: i.name.clone(), version: i.version.clone(), ..Default::default() });
            r.set_activatable(true); r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic")); r.connect_activated(clone!(#[strong] s, move |_| details(&s, &a))); l.append(&r);
        }
    }
    b.append(&heading("Part of BlackBox OS")); let l = list(); b.append(&l);
    let flat = s.have.borrow().keys().cloned().collect::<Vec<_>>();
    let mut sys: Vec<gio::AppInfo> = gio::AppInfo::all().into_iter().filter(|a| a.should_show() && !flat.iter().any(|f| a.id().is_some_and(|i| i.trim_end_matches(".desktop") == f))).collect(); sys.sort_by_key(|a| a.display_name().to_lowercase());
    for a in sys { let r = row(&a.display_name(), &a.description().unwrap_or_default()); r.set_subtitle_lines(1); let i = gtk::Image::builder().pixel_size(36).build(); match a.icon() { Some(g) => i.set_from_gicon(&g), None => i.set_icon_name(Some("application-x-executable")) } r.add_prefix(&i); let o = button("Open", "flat"); o.connect_clicked(clone!(#[strong] s, #[strong] a, move |_| launch(&s, &a))); r.add_suffix(&o); l.append(&r); }
}

// --- updates -----------------------------------------------------------------------------
fn updates(s: &S, again: bool) {
    thread_local! { static LAST: Cell<i64> = const { Cell::new(0) }; }
    let now = glib::monotonic_time(); if !again && LAST.get() != 0 && now - LAST.get() < 60_000_000 { return; } LAST.set(now);
    let b = s.updates_page.clone(); empty(&b);
    let wait = adw::StatusPage::builder().title("Checking for Updates").build(); let sp = gtk::Spinner::builder().width_request(32).height_request(32).halign(gtk::Align::Center).build(); sp.start(); wait.set_child(Some(&sp)); b.append(&wait);
    go(clone!(#[strong] s, async move {
        let online = blackbox("Packages1", "Refresh", None).await;
        let system = query("Packages1", "ListUpdates", None).await;
        look_installed(&s).await;
        let apps: Vec<Installed> = s.have.borrow().values().filter(|i| i.update).cloned().collect();
        let firmware = match output(&["systemd-detect-virt", "--vm", "--quiet"]).await { Ok(_) => Vec::new(), Err(_) => output(&["fwupdmgr", "get-updates", "--json", "--no-unreported-check"]).await.ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["Devices"].as_array().cloned()).unwrap_or_default() };
        empty(&b);
        let sys: Vec<serde_json::Value> = system.as_ref().ok().map(|p| ["upgrade", "install"].iter().flat_map(|k| p[*k].as_array().cloned().unwrap_or_default()).collect()).unwrap_or_default();
        let n = sys.len() + apps.len() + firmware.len(); s.badge.set_badge_number(n as u32);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 12); top.append(&{ let l = text(&match n { 0 => "Everything Is up to Date".to_string(), 1 => "One Update".into(), n => format!("{n} Updates") }, "title-2"); l.set_hexpand(true); l });
        if !sys.is_empty() || !apps.is_empty() { let u = button("Update All", "suggested-action"); u.add_css_class("pill"); let (a, y) = (!apps.is_empty(), !sys.is_empty()); u.connect_clicked(clone!(#[strong] s, move |b| { b.set_sensitive(false); if y { queue(&s, What::System, "BlackBox OS", Verb::Update); } if a { queue(&s, What::AllApps, "Applications", Verb::Update); } })); top.append(&u); }
        let c = button("Check Again", ""); c.add_css_class("pill"); c.connect_clicked(clone!(#[strong] s, move |_| updates(&s, true))); top.append(&c); b.append(&top);
        let bar = gtk::ProgressBar::builder().margin_top(12).visible(false).show_text(true).build(); b.append(&bar);
        keep(&s, &bar, clone!(#[strong] s, #[weak] bar, move || { let j = job_of(&s, &What::System).or_else(|| job_of(&s, &What::AllApps)); bar.set_visible(j.is_some()); if let Some(j) = j { bar.set_fraction(j.part.get()); bar.set_text(Some(&j.text.borrow())); } }));
        let g = group("BlackBox OS", "The system and everything that belongs to it. A snapshot is made first where that is possible."); g.set_margin_top(20);
        if let Err(e) = &online { eprintln!("blackbox-store: repository: {e}"); let (t, d) = if e.contains("404") { ("No updates have been published yet", "The online repository of BlackBox OS is still empty.") } else { ("The repository could not be reached", "Check the internet connection. Nothing on this computer is affected.") }; g.add(&icon_row("network-offline-symbolic", t, d)); } else if sys.is_empty() { g.add(&icon_row("object-select-symbolic", "Up to date", "")); }
        for u in sys.iter().take(60) { g.add(&row(u["name"].as_str().unwrap_or(""), &format!("{} → {}", u["from"].as_str().unwrap_or("new"), u["to"].as_str().unwrap_or("")))); } b.append(&g);
        let g = group("Applications", ""); g.set_margin_top(20); if apps.is_empty() { g.add(&icon_row("object-select-symbolic", "Up to date", "")); }
        for a in &apps { let r = row(&a.name, if a.app { "" } else { "Shared part" }); let id = a.reference.split('/').nth(1).unwrap_or("").to_string(); r.add_prefix(&desktop_icon(&id, 32)); g.add(&r); } b.append(&g);
        if !firmware.is_empty() { let g = group("Firmware", "Software inside the devices of this computer. Keep it plugged in while updating."); g.set_margin_top(20);
            for d in &firmware { let r = icon_row("application-x-firmware-symbolic", d["Name"].as_str().unwrap_or("Device"), &format!("{} → {}", d["Version"].as_str().unwrap_or("?"), d["Releases"][0]["Version"].as_str().unwrap_or("?"))); let u = button("Update…", "flat"); let id = d["DeviceId"].as_str().unwrap_or("").to_string();
                u.connect_clicked(clone!(#[strong] s, move |b| { b.set_sensitive(false); let (s, id) = (s.clone(), id.clone()); go(async move { toast(&s.toasts, &match output(&["fwupdmgr", "update", &id, "-y", "--no-reboot-check"]).await { Ok(_) => "The firmware is updated at the next restart".to_string(), Err(e) => e }); }); })); r.add_suffix(&u); g.add(&r); } b.append(&g); }
        refresh(&s);
    }));
}
