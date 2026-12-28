//! Graphical installer. Runs without privileges; the disk work is done by
//! `blackbox-install` through polkit, with settings passed on standard input.
mod common;
use adw::prelude::*;
use blackbox_core::{hardware::Hardware, profile};
use blackbox_installer::{check_hostname, check_password, check_username, disks::Disk, suggest_username, Config, Filesystem, Target};
use common::*;
use gtk::{gio, glib, glib::clone, glib::variant::ToVariant};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

const STEPS: [&str; 10] = ["welcome", "keyboard", "timezone", "network", "hardware", "disk", "encryption", "account", "summary", "progress"];

#[derive(Clone, Default)]
struct Choice { locale: String, keyboard: String, variant: String, timezone: String, disk: Option<Disk>, free: bool, shrink: Option<(String, u64)>, ext4: bool, encrypt: bool, passphrase: String, swap: bool, full_name: String, username: String, hostname: String, password: String, again: String, autologin: bool, ram: u64 }
struct Ui { win: adw::ApplicationWindow, toasts: adw::ToastOverlay, stack: gtk::Stack, back: gtk::Button, next: gtk::Button, bar: gtk::ProgressBar, c: RefCell<Choice>, step: Cell<usize>, summary: gtk::Box, progress: gtk::Box, running: Cell<bool>, done: Cell<bool> }
type U = Rc<Ui>;

fn main() -> glib::ExitCode {
    let app = init("org.blackbox.Installer");
    app.connect_activate(|a| if let Some(w) = a.active_window() { w.present() } else { build(a) });
    app.run()
}

fn build(app: &adw::Application) {
    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::SlideLeftRight).vexpand(true).hhomogeneous(false).build();
    let back = gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text("Back").build();
    let next = button("Continue", "suggested-action");
    next.add_css_class("pill");
    next.set_halign(gtk::Align::Center);
    next.set_margin_top(12);
    next.set_margin_bottom(24);
    let bar = gtk::ProgressBar::new();
    bar.add_css_class("osd");
    let h = adw::HeaderBar::builder().show_title(false).build();
    h.pack_start(&back);
    let v = adw::ToolbarView::new();
    v.add_top_bar(&h);
    v.add_top_bar(&bar);
    v.set_content(Some(&stack));
    v.add_bottom_bar(&next);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&v));
    let win = adw::ApplicationWindow::builder().application(app).title("BlackBox Installer").default_width(760).default_height(680).width_request(360).height_request(480).content(&toasts).build();
    let bx = || gtk::Box::new(gtk::Orientation::Vertical, 18);
    let c = Choice { locale: std::env::var("LANG").ok().filter(|l| l.contains('_')).unwrap_or("en_US.UTF-8".into()), keyboard: "us".into(), timezone: local_zone(), hostname: "blackbox".into(), ..Default::default() };
    let u: U = Rc::new(Ui { win, toasts, stack, back, next, bar, c: RefCell::new(c), step: Cell::new(0), summary: bx(), progress: bx(), running: Cell::new(false), done: Cell::new(false) });
    let pages: [fn(&U) -> gtk::Widget; 10] = [welcome, keyboard, timezone, network, hardware, disk, encryption, account, summary_page, progress_page];
    for (n, f) in STEPS.iter().zip(pages) { u.stack.add_named(&f(&u), Some(n)); }
    u.back.connect_clicked(clone!(#[strong] u, move |_| go(&u, u.step.get() - 1)));
    u.next.connect_clicked(clone!(#[strong] u, move |_| match STEPS[u.step.get()] {
        "summary" => { glib::spawn_future_local(confirm_and_run(u.clone())); }
        "progress" if u.done.get() => { glib::spawn_future_local(clone!(#[strong] u, async move { if let Err(e) = output(&["systemctl", "reboot"]).await { toast(&u.toasts, &e); } })); }
        "progress" => go(&u, 8),
        _ => go(&u, u.step.get() + 1),
    }));
    u.win.connect_close_request(clone!(#[strong] u, move |_| if u.running.get() { toast(&u.toasts, "Please wait for the installation to finish"); glib::Propagation::Stop } else { glib::Propagation::Proceed }));
    go(&u, 0);
    u.win.present();
}

fn go(u: &U, i: usize) {
    if u.running.get() { return; }
    u.step.set(i);
    u.stack.set_visible_child_name(STEPS[i]);
    u.back.set_visible(i > 0 && i < 9);
    u.bar.set_fraction(i as f64 / 9.0);
    u.bar.set_visible(i > 0);
    u.next.set_visible(true);
    u.next.set_label(if i == 8 { "Install…" } else { "Continue" });
    if STEPS[i] == "summary" { fill_summary(u); }
    refresh(u);
}
/// The Continue button is available only when the page is complete.
fn refresh(u: &U) {
    let c = u.c.borrow();
    u.next.set_sensitive(match STEPS[u.step.get()] {
        "disk" => c.disk.is_some(),
        "encryption" => !c.encrypt || c.passphrase.chars().count() >= 8,
        "account" => check_username(&c.username).is_ok() && check_hostname(&c.hostname).is_ok() && check_password(&c.password).is_ok() && c.password == c.again,
        _ => true,
    });
}
fn set(u: &U, f: impl FnOnce(&mut Choice)) { f(&mut u.c.borrow_mut()); refresh(u); }

fn page(icon: &str, title: &str, text: &str, kids: &[&gtk::Widget]) -> gtk::Widget {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).margin_top(24).margin_bottom(12).margin_start(18).margin_end(18).build();
    if !icon.is_empty() { let i = gtk::Image::builder().icon_name(icon).pixel_size(64).build(); i.add_css_class("dim-label"); b.append(&i); }
    let t = gtk::Label::builder().label(title).wrap(true).justify(gtk::Justification::Center).accessible_role(gtk::AccessibleRole::Heading).build();
    t.add_css_class("title-1");
    b.append(&t);
    if !text.is_empty() { b.append(&gtk::Label::builder().label(text).wrap(true).justify(gtk::Justification::Center).build()); }
    for k in kids { b.append(*k); }
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&adw::Clamp::builder().maximum_size(560).child(&b).build()).build().upcast()
}
fn combo(title: &str, items: &[&str], at: usize) -> adw::ComboRow { adw::ComboRow::builder().title(title).model(&gtk::StringList::new(items)).selected(at as u32).enable_search(true).expression(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")).build() }

fn welcome(u: &U) -> gtk::Widget {
    let mut v: Vec<(String, String)> = std::fs::read_dir("/usr/lib/locale").into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.contains('_') && n.to_lowercase().replace('-', "").ends_with(".utf8"))
        .map(|n| { let b = n.split('.').next().unwrap().to_string(); (format!("{b}.UTF-8"), locale_name(&b)) }).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1));
    if v.is_empty() { v.push(("en_US.UTF-8".into(), "English (US)".into())); }
    let at = v.iter().position(|x| x.0 == u.c.borrow().locale).or_else(|| v.iter().position(|x| x.0.starts_with("en_US"))).unwrap_or(0);
    u.c.borrow_mut().locale = v[at].0.clone();
    let r = combo("Language", &v.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), at);
    r.connect_selected_notify(clone!(#[strong] u, move |r| if let Some(l) = v.get(r.selected() as usize) { set(&u, |c| c.locale = l.0.clone()); }));
    let g = group("", "");
    g.add(&r);
    page(if Path::new("/usr/share/icons/hicolor/scalable/apps/blackbox.svg").exists() { "blackbox" } else { "computer-symbolic" }, "Install BlackBox OS", "You can keep trying BlackBox OS and install later. Nothing on this computer changes until you confirm on the last page.", &[g.upcast_ref()])
}
/// Readable name from the locale's own definition.
fn locale_name(b: &str) -> String {
    let f = std::fs::read_to_string(format!("/usr/share/i18n/locales/{b}")).unwrap_or_default();
    let get = |k: &str| f.lines().find_map(|l| l.trim().strip_prefix(k)?.split('"').nth(1).map(String::from)).filter(|s| !s.is_empty());
    match (get("lang_name"), get("country_name")) { (Some(l), Some(c)) => format!("{l} ({c})"), (Some(l), None) => l, _ => b.into() }
}

/// (layout, variant, description) from xkeyboard-config's list.
fn layouts() -> Vec<(String, String, String)> {
    let t = std::fs::read_to_string("/usr/share/X11/xkb/rules/evdev.lst").unwrap_or_default();
    let (mut sec, mut v) = ("", Vec::new());
    for l in t.lines() {
        if let Some(s) = l.strip_prefix("! ") { sec = s.trim(); continue; }
        let Some((id, d)) = l.trim().split_once(char::is_whitespace) else { continue };
        match sec { "layout" => v.push((id.to_string(), String::new(), d.trim().to_string())), "variant" => if let Some((l, d)) = d.trim().split_once(": ") { v.push((l.to_string(), id.to_string(), d.to_string())) }, _ => {} }
    }
    v.retain(|x| x.0 != "custom");
    v.sort_by(|a, b| a.2.cmp(&b.2));
    if v.is_empty() { v.push(("us".into(), String::new(), "English (US)".into())); }
    v
}
fn keyboard(u: &U) -> gtk::Widget {
    let v = layouts();
    let at = v.iter().position(|x| x.0 == "us" && x.1.is_empty()).unwrap_or(0);
    let r = combo("Keyboard layout", &v.iter().map(|x| x.2.as_str()).collect::<Vec<_>>(), at);
    r.connect_selected_notify(clone!(#[strong] u, move |r| if let Some((l, x, _)) = v.get(r.selected() as usize) {
        set(&u, |c| { c.keyboard = l.clone(); c.variant = x.clone(); });
        // Use it straight away, so the test box and passwords match.
        if let Some(s) = settings("org.gnome.desktop.input-sources") { let id = if x.is_empty() { l.clone() } else { format!("{l}+{x}") }; let _ = s.set_value("sources", &vec![("xkb", id.as_str())].to_variant()); }
    }));
    let e = adw::EntryRow::builder().title("Type here to test").build();
    let g = group("", "");
    g.add(&r);
    g.add(&e);
    page("input-keyboard-symbolic", "Keyboard", "", &[g.upcast_ref()])
}

fn local_zone() -> String { std::fs::read_link("/etc/localtime").ok().and_then(|p| p.to_string_lossy().split_once("zoneinfo/").map(|x| x.1.to_string())).unwrap_or("UTC".into()) }
fn timezone(u: &U) -> gtk::Widget {
    let mut z: Vec<String> = std::fs::read_to_string("/usr/share/zoneinfo/zone1970.tab").unwrap_or_default().lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split('\t').nth(2).map(String::from)).collect();
    z.push("UTC".into());
    z.sort();
    z.dedup();
    let names: Vec<_> = z.iter().map(|x| x.replace('_', " ")).collect();
    let at = z.iter().position(|x| *x == u.c.borrow().timezone).unwrap_or_else(|| z.iter().position(|x| x == "UTC").unwrap());
    let r = combo("Time zone", &names.iter().map(String::as_str).collect::<Vec<_>>(), at);
    let now = fact("Time there", "");
    let show = clone!(#[weak] now, move |z: &str| { let t = glib::DateTime::now(&glib::TimeZone::new(Some(z))).ok().and_then(|d| d.format("%A %H:%M").ok()); now.set_subtitle(&t.map(|x| x.to_string()).unwrap_or_default()); });
    show(&z[at]);
    glib::timeout_add_seconds_local(5, clone!(#[strong] u, #[strong] show, #[weak] now, #[upgrade_or] glib::ControlFlow::Break, move || { if now.is_mapped() { show(&u.c.borrow().timezone); } glib::ControlFlow::Continue }));
    r.connect_selected_notify(clone!(#[strong] u, move |r| if let Some(x) = z.get(r.selected() as usize) { show(x); set(&u, |c| c.timezone = x.clone()); }));
    let g = group("", "");
    g.add(&r);
    g.add(&now);
    page("preferences-system-time-symbolic", "Time Zone", "", &[g.upcast_ref()])
}

fn network(u: &U) -> gtk::Widget {
    let g = group("", "");
    let r = icon_row("network-wired-symbolic", "Connection", "Checking…");
    g.add(&r);
    let b = button("Wi-Fi Settings", "");
    r.add_suffix(&b);
    b.connect_clicked(clone!(#[strong] u, move |_| if let Err(e) = gio::Subprocess::newv(&["gnome-control-center".as_ref(), "wifi".as_ref()], gio::SubprocessFlags::NONE) { toast(&u.toasts, e.message()); }));
    let w = r.downgrade();
    glib::spawn_future_local(async move {
        while let Some(r) = w.upgrade() {
            let c = get("org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager", "Connectivity").await.ok().and_then(|v| v.get::<u32>());
            r.set_subtitle(match c { Some(4) => "Connected to the internet", Some(3) => "Connected, without internet access", Some(2) => "This network needs you to sign in", Some(_) => "Not connected", None => "Network settings are not available" });
            drop(r);
            glib::timeout_future_seconds(4).await;
        }
    });
    page("network-wireless-symbolic", "Network", "Not needed for installing: everything is on this drive. You can also connect later.", &[g.upcast_ref()])
}

fn hardware(u: &U) -> gtk::Widget {
    let g = group("", "");
    let u = u.clone();
    glib::spawn_future_local(clone!(#[strong] g, async move {
        let h = off_thread(Hardware::detect).await;
        u.c.borrow_mut().ram = h.memory_bytes;
        let line = |ok: bool, t: &str, s: String| g.add(&icon_row(if ok { "object-select-symbolic" } else { "dialog-warning-symbolic" }, t, &s));
        let gib = h.memory_gib();
        line(gib >= 3.5, "Memory", if gib >= 3.5 { format!("{gib:.1} GiB") } else { format!("{gib:.1} GiB. GNOME needs about 4 GiB to run well.") });
        line(h.cpu.threads >= 2, "Processor", h.cpu.model.clone().unwrap_or("Not reported".into()));
        let nogpu = h.gpus.iter().find(|g| g.driver.is_none());
        line(nogpu.is_none(), "Graphics", match nogpu { Some(g) => format!("{} {}: no driver on this drive. The desktop will be slow until one is installed.", g.vendor, g.name.as_deref().unwrap_or("graphics")), None => h.gpus.iter().map(|g| format!("{} {}", g.vendor, g.name.as_deref().unwrap_or("graphics"))).collect::<Vec<_>>().join(", ") });
        line(h.networks.iter().any(|n| n.driver.is_some()), "Network", if h.networks.is_empty() { "No working network adapter".into() } else { h.networks.iter().map(|n| n.kind.clone()).collect::<Vec<_>>().join(", ") });
        line(h.uefi, "Firmware", if h.uefi { "UEFI".into() } else { "Legacy BIOS. Installing beside another system is not possible.".into() });
        if h.secure_boot == Some(true) { line(false, "Secure Boot is on", "Turn it off in the firmware settings, or the installed system will not start.".into()); }
        let (l, _) = profile::recommend(&h);
        line(true, "Performance profile", format!("{} suits this computer. It adapts automatically.", l.title()));
    }));
    page("computer-symbolic", "Hardware Check", "", &[g.upcast_ref()])
}

fn disk(u: &U) -> gtk::Widget {
    let g = group("Where to install", "");
    let wait = spinner_row("Looking for disks");
    g.add(&wait);
    let fs = group("File system", "");
    let r = adw::ComboRow::builder().title("Format").subtitle("Btrfs lets you go back after a bad update").model(&gtk::StringList::new(&["Btrfs (recommended)", "Ext4 (no snapshots)"])).build();
    r.connect_selected_notify(clone!(#[strong] u, move |r| set(&u, |c| c.ext4 = r.selected() == 1)));
    fs.add(&r);
    let u = u.clone();
    glib::spawn_future_local(clone!(#[strong] g, async move {
        let j = output(&["pkexec", "blackbox-install", "--list-disks"]).await.and_then(|t| serde_json::from_str::<Vec<Disk>>(&t).map_err(|e| e.to_string()));
        g.remove(&wait);
        let v = match j { Ok(v) => v, Err(e) => { g.add(&icon_row("dialog-error-symbolic", "The disks could not be read", &e)); return; } };
        let first = gtk::CheckButton::new(); // never shown; makes a single choice look like a choice too
        let uefi = Path::new("/sys/firmware/efi").is_dir();
        for d in v {
            let name = format!("{} · {}", d.model, size(d.bytes));
            let has = if d.systems.is_empty() { if d.partitions.is_empty() { "Empty".into() } else { format!("{} partitions, no system recognised", d.partitions.len()) } } else { format!("Contains {}", d.systems.join(", ")) };
            if let Some(b) = &d.blocked { let r = icon_row("drive-harddisk-symbolic", &name, b); r.set_sensitive(false); g.add(&r); continue; }
            let mut opts = vec![(false, format!("Erase {name}"), format!("{has}. Everything on it will be deleted."))];
            if uefi && d.gap_bytes() >= blackbox_installer::disks::MIN_BYTES && !d.partitions.is_empty() { opts.insert(0, (true, format!("Install beside, on {name}"), format!("Uses {} of free space. {has}, which stays untouched.", size(d.gap_bytes())))); }
            else if uefi && !d.systems.is_empty() && d.shrink.is_none() { opts[0].2 += " To keep it instead, shrink its partition first so that 20 GB or more is unused."; }
            if let Some(sh) = d.shrink.clone().filter(|_| uefi) {
                if let Some(b) = &sh.blocked { g.add(&icon_row("dialog-information-symbolic", "Windows cannot be made smaller yet", b)); }
                else {
                    let gb = |b: u64| (b >> 30) as f64;
                    let c = gtk::CheckButton::builder().valign(gtk::Align::Center).build();
                    c.set_group(Some(&first));
                    let r = row(&format!("Make room beside Windows, on {name}"), &format!("Shrinks {} without deleting files. Back up first.", sh.partition));
                    r.add_prefix(&c);
                    r.set_activatable_widget(Some(&c));
                    g.add(&r);
                    let n = adw::SpinRow::builder().title("Space for BlackBox OS (GB)").subtitle(format!("Between 20 and {:.0}. Windows keeps the rest.", gb(sh.max_free)))
                        .adjustment(&gtk::Adjustment::new((gb(sh.max_free) / 2.0).max(20.0).floor(), 20.0, gb(sh.max_free).floor(), 1.0, 10.0, 0.0)).visible(false).build();
                    g.add(&n);
                    let save = clone!(#[strong] u, #[strong] d, #[strong] sh, #[weak] n, move || { let (d, p, b) = (d.clone(), sh.partition.clone(), (n.value() as u64) << 30); set(&u, |x| { x.disk = Some(d); x.free = true; x.shrink = Some((p, b)); }) });
                    c.connect_toggled(clone!(#[weak] n, #[strong] save, move |c| { n.set_visible(c.is_active()); if c.is_active() { save(); } }));
                    n.connect_value_notify(clone!(#[weak] c, move |_| if c.is_active() { save(); }));
                }
            }
            for (free, t, s) in opts {
                let c = gtk::CheckButton::builder().valign(gtk::Align::Center).build();
                c.set_group(Some(&first));
                let r = row(&t, &s);
                r.add_prefix(&c);
                r.set_activatable_widget(Some(&c));
                g.add(&r);
                let d = d.clone();
                // Nothing is preselected: erasing a disk is always a deliberate choice.
                c.connect_toggled(clone!(#[strong] u, move |c| if c.is_active() { let d = d.clone(); set(&u, |x| { x.disk = Some(d); x.free = free; x.shrink = None; }); }));
            }
        }
    }));
    page("drive-harddisk-symbolic", "Disk", "", &[g.upcast_ref(), fs.upcast_ref()])
}

fn encryption(u: &U) -> gtk::Widget {
    let g = group("", "");
    let on = switch_row("Encrypt this installation", "Protects your files if the computer is lost or stolen", false);
    let p = adw::PasswordEntryRow::builder().title("Passphrase (at least 8 characters)").visible(false).build();
    let note = icon_row("dialog-warning-symbolic", "There is no way to recover a forgotten passphrase", "You type it each time the computer starts.");
    note.set_visible(false);
    on.connect_active_notify(clone!(#[strong] u, #[weak] p, #[weak] note, move |r| { p.set_visible(r.is_active()); note.set_visible(r.is_active()); set(&u, |c| c.encrypt = r.is_active()); }));
    p.connect_changed(clone!(#[strong] u, move |e| set(&u, |c| c.passphrase = e.text().into())));
    for w in [on.upcast_ref::<gtk::Widget>(), p.upcast_ref(), note.upcast_ref()] { g.add(w); }
    let s = group("", "");
    let r = switch_row("Reserve space for hibernation", "Uses as much disk space as you have memory. Compressed memory (zram) is always used.", false);
    r.connect_active_notify(clone!(#[strong] u, move |r| set(&u, |c| c.swap = r.is_active())));
    s.add(&r);
    page("channel-secure-symbolic", "Encryption", "", &[g.upcast_ref(), s.upcast_ref()])
}

fn account(u: &U) -> gtk::Widget {
    let g = group("", "");
    let full = adw::EntryRow::builder().title("Your name").build();
    let user = adw::EntryRow::builder().title("User name").build();
    let pw = adw::PasswordEntryRow::builder().title("Password (at least 8 characters)").build();
    let again = adw::PasswordEntryRow::builder().title("Repeat the password").build();
    let host = adw::EntryRow::builder().title("Computer name").text("blackbox").build();
    let auto = switch_row("Log in automatically", "", false);
    let hint = gtk::Label::builder().wrap(true).build();
    hint.add_css_class("dim-label");
    let edited = Rc::new(Cell::new(false));
    let check = clone!(#[strong] u, #[weak] hint, move || {
        let c = u.c.borrow();
        let e = if c.username.is_empty() { None } else { check_username(&c.username).err() }.or(if c.password.is_empty() { None } else { check_password(&c.password).err() }).or(check_hostname(&c.hostname).err()).map(|e| e.to_string())
            .or((!c.again.is_empty() && c.again != c.password).then(|| "The passwords are different".into()));
        hint.set_label(&e.unwrap_or_default());
    });
    full.connect_changed(clone!(#[strong] u, #[weak] user, #[strong] edited, #[strong] check, move |e| { let t: String = e.text().into(); set(&u, |c| c.full_name = t.clone()); if !edited.get() { user.set_text(&suggest_username(&t)); edited.set(false); } check(); }));
    user.connect_changed(clone!(#[strong] u, #[strong] edited, #[strong] check, move |e| { edited.set(e.has_focus() || e.delegate().is_some_and(|d| d.has_focus())); set(&u, |c| c.username = e.text().into()); check(); }));
    pw.connect_changed(clone!(#[strong] u, #[strong] check, move |e| { set(&u, |c| c.password = e.text().into()); check(); }));
    again.connect_changed(clone!(#[strong] u, #[strong] check, move |e| { set(&u, |c| c.again = e.text().into()); check(); }));
    host.connect_changed(clone!(#[strong] u, #[strong] check, move |e| { set(&u, |c| c.hostname = e.text().into()); check(); }));
    auto.connect_active_notify(clone!(#[strong] u, move |r| set(&u, |c| c.autologin = r.is_active())));
    for w in [full.upcast_ref::<gtk::Widget>(), user.upcast_ref(), pw.upcast_ref(), again.upcast_ref()] { g.add(w); }
    let m = group("", "");
    m.add(&host);
    m.add(&auto);
    page("avatar-default-symbolic", "Your Account", "", &[g.upcast_ref(), hint.upcast_ref(), m.upcast_ref()])
}

fn summary_page(u: &U) -> gtk::Widget { page("view-list-symbolic", "Summary", "Check these before continuing.", &[u.summary.upcast_ref()]) }
fn fill_summary(u: &U) {
    while let Some(c) = u.summary.first_child() { u.summary.remove(&c); }
    let c = u.c.borrow();
    let Some(d) = &c.disk else { return };
    let g = group("Disk", "");
    let w = if let Some((p, b)) = &c.shrink { icon_row("dialog-warning-symbolic", &format!("Windows on {p} becomes {} smaller", size(*b)), "Its files are kept and BlackBox OS uses the space. A backup is strongly recommended. Windows checks its disk the next time it starts.") }
        else if c.free { icon_row("object-select-symbolic", &format!("BlackBox OS goes into {} of free space on {}", size(d.gap_bytes()), d.model), "Existing partitions are not changed.") }
        else { let r = icon_row("dialog-warning-symbolic", &format!("Everything on {} ({}) will be deleted", d.model, d.path), &if d.systems.is_empty() { size(d.bytes) } else { format!("{}, including {}", size(d.bytes), d.systems.join(", ")) }); r.add_css_class("error"); r };
    g.add(&w);
    g.add(&fact("Format", &format!("{}{}", if c.ext4 { "Ext4" } else { "Btrfs with snapshots" }, if c.encrypt { ", encrypted with LUKS2" } else { ", not encrypted" })));
    u.summary.append(&g);
    let g = group("You", "");
    g.add(&fact("Account", &format!("{} ({}){}", c.full_name, c.username, if c.autologin { ", logs in automatically" } else { "" })));
    g.add(&fact("Computer name", &c.hostname));
    g.add(&fact("Language, keyboard and time zone", &format!("{} · {} · {}", locale_name(c.locale.split('.').next().unwrap_or(&c.locale)), layouts().into_iter().find(|x| x.0 == c.keyboard && x.1 == c.variant).map(|x| x.2).unwrap_or_else(|| c.keyboard.clone()), c.timezone.replace('_', " "))));
    u.summary.append(&g);
}

fn progress_page(u: &U) -> gtk::Widget { u.progress.set_valign(gtk::Align::Center); u.progress.set_vexpand(true); u.progress.set_margin_start(36); u.progress.set_margin_end(36); adw::Clamp::builder().maximum_size(480).child(&u.progress).build().upcast() }

async fn confirm_and_run(u: U) {
    let c = u.c.borrow().clone();
    let Some(d) = c.disk.clone() else { return };
    let dlg = adw::AlertDialog::builder().heading(if c.free { "Install BlackBox OS?".into() } else { format!("Erase {}?", d.model) }).body(if let Some((p, b)) = &c.shrink { format!("The Windows partition {p} will be made {} smaller, and BlackBox OS will be installed in that space. Do not switch the computer off while this runs. Continue only if you have a backup.", size(*b)) } else if c.free { format!("BlackBox OS will be installed in the free space on {}.", d.path) } else { format!("All data on {} ({}, {}) will be permanently deleted. This cannot be undone.", d.path, d.model, size(d.bytes)) }).close_response("no").default_response("no").build();
    dlg.add_responses(&[("no", "Cancel"), ("ok", if c.shrink.is_some() { "Shrink Windows and Install" } else if c.free { "Install" } else { "Erase and Install" })]);
    dlg.set_response_appearance("ok", if c.free && c.shrink.is_none() { adw::ResponseAppearance::Suggested } else { adw::ResponseAppearance::Destructive });
    if dlg.choose_future(Some(&u.win)).await != "ok" { return; }
    let cfg = Config { target: if let Some((p, b)) = &c.shrink { Target::Shrink { path: d.path.clone(), partition: p.clone(), bytes: *b } } else if c.free { Target::Free { path: d.path.clone() } } else { Target::Disk { path: d.path.clone() } }, confirm: d.path, filesystem: if c.ext4 { Filesystem::Ext4 } else { Filesystem::Btrfs }, encryption_passphrase: c.encrypt.then_some(c.passphrase),
        swap_mib: if c.swap { (c.ram >> 20) + 512 } else { 0 }, hostname: c.hostname, locale: c.locale, keyboard: c.keyboard, keyboard_variant: c.variant, timezone: c.timezone, full_name: c.full_name, username: c.username, password: c.password, autologin: c.autologin };
    go(&u, 9);
    u.running.set(true);
    u.next.set_visible(false);
    while let Some(k) = u.progress.first_child() { u.progress.remove(&k); }
    let t = gtk::Label::builder().label("Installing BlackBox OS").build();
    t.add_css_class("title-1");
    let bar = gtk::ProgressBar::builder().text("Starting").build();
    let doing = gtk::Label::builder().css_classes(["dimmed"]).build();
    bar.bind_property("text", &doing, "label").sync_create().build();
    let n = gtk::Label::builder().label("Keep the computer plugged in. This takes a few minutes.").wrap(true).justify(gtk::Justification::Center).build();
    for w in [t.upcast_ref::<gtk::Widget>(), doing.upcast_ref(), bar.upcast_ref(), n.upcast_ref()] { u.progress.append(w); }
    // The screen must not blank and the computer must not sleep half way.
    let awake = u.win.application().map(|a| { let c = a.inhibit(Some(&u.win), gtk::ApplicationInhibitFlags::IDLE | gtk::ApplicationInhibitFlags::SUSPEND, Some("Installing BlackBox OS")); (a, c) });
    let r = run(&cfg, &bar).await;
    if let Some((a, c)) = awake { if c != 0 { a.uninhibit(c); } }
    doing.set_visible(false);
    u.running.set(false);
    u.next.set_visible(true);
    match r {
        Ok(()) => { t.set_label("BlackBox OS Is Installed"); bar.set_visible(false); n.set_label("Remove the USB drive when the screen goes dark. Then log in with the account you made."); u.done.set(true); u.next.set_label("Restart Now"); }
        Err(e) => { t.set_label("Installation Stopped"); bar.set_visible(false); n.set_label(&e); u.next.set_label("Back to Summary"); u.next.remove_css_class("suggested-action"); }
    }
}
async fn run(cfg: &Config, bar: &gtk::ProgressBar) -> Res<()> {
    let p = gio::Subprocess::newv(&["pkexec".as_ref(), "blackbox-install".as_ref()], gio::SubprocessFlags::STDIN_PIPE | gio::SubprocessFlags::STDOUT_PIPE).map_err(|e| e.message().to_string())?;
    let i = p.stdin_pipe().ok_or("no input")?;
    i.write_all_future(serde_json::to_vec(cfg).map_err(|e| e.to_string())?, glib::Priority::DEFAULT).await.map_err(|e| e.1.message().to_string())?;
    i.close_future(glib::Priority::DEFAULT).await.map_err(|e| e.message().to_string())?;
    let out = gio::DataInputStream::new(&p.stdout_pipe().ok_or("no output")?);
    let mut err = None;
    let mut done = false;
    while let Some(l) = out.read_line_utf8_future(glib::Priority::DEFAULT).await.map_err(|e| e.message().to_string())? {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
        if let Some(e) = v["error"].as_str() { err = Some(e.to_string()); }
        if v["done"] == true { done = true; }
        if let Some(x) = v["percent"].as_f64() { bar.set_fraction(x / 100.0); bar.set_text(v["message"].as_str()); }
    }
    let _ = p.wait_future().await;
    match err { Some(e) => Err(e), None if done => Ok(()), None => Err("The installer stopped unexpectedly. Nothing more is known; run “blackbox-install” from a terminal for details.".into()) }
}
