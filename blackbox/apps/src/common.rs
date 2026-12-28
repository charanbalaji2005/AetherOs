//! Pieces shared by the BlackBox OS desktop applications.
#![allow(dead_code)]
use adw::prelude::*;
use gtk::{gio, glib, glib::variant::ToVariant, glib::Variant};
use std::cell::RefCell;
use std::rc::Rc;

pub type Res<T> = Result<T, String>;

pub fn init(id: &str) -> adw::Application {
    glib::set_application_name(match id { "org.blackbox.Welcome" => "Welcome", "org.blackbox.Control" => "BlackBox Settings", _ => "BlackBox Installer" });
    adw::Application::builder().application_id(id).build()
}

// --- D-Bus -------------------------------------------------------------------
pub const ENGINE: &str = "org.blackbox.Engine1";

/// Call a method on the system bus. Long timeouts leave time for a password prompt.
pub async fn call(name: &str, path: &str, iface: &str, method: &str, args: Option<Variant>) -> Res<Variant> {
    let bus = gio::bus_get_future(gio::BusType::System).await.map_err(plain)?;
    bus.call_future(Some(name), path, iface, method, args.as_ref(), None, gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION, 300_000).await.map_err(plain)
}
/// Call one of the BlackBox OS service's interfaces: "Engine1", "Packages1", "Snapshots1".
pub async fn blackbox(iface: &str, method: &str, args: Option<Variant>) -> Res<Variant> {
    call(ENGINE, &format!("/org/blackbox/{iface}"), &format!("org.blackbox.{iface}"), method, args).await
}
/// Same, decoding the JSON string that most queries return.
pub async fn query(iface: &str, method: &str, args: Option<Variant>) -> Res<serde_json::Value> {
    let v = blackbox(iface, method, args).await?;
    serde_json::from_str(&v.child_get::<String>(0)).map_err(|e| e.to_string())
}
pub async fn get(name: &str, path: &str, iface: &str, prop: &str) -> Res<Variant> {
    let r = call(name, path, "org.freedesktop.DBus.Properties", "Get", Some((iface, prop).to_variant())).await?;
    r.child_value(0).as_variant().ok_or_else(|| "unexpected reply".into())
}
pub async fn engine_prop(prop: &str) -> Res<String> { get(ENGINE, "/org/blackbox/Engine1", ENGINE, prop).await?.get().ok_or_else(|| "unexpected reply".into()) }

/// Strip the machinery from error messages before showing them.
pub fn plain(e: glib::Error) -> String {
    let m = e.message();
    let m = m.strip_prefix("GDBus.Error:").and_then(|m| m.split_once(": ")).map_or(m, |x| x.1);
    if e.matches(gio::DBusError::ServiceUnknown) || e.matches(gio::DBusError::NameHasNoOwner) { return "The BlackBox OS service is not running.".into(); }
    m.trim().to_string()
}

/// Start a package job and follow it. `on` receives (what is happening, 0.0-1.0).
pub async fn package_job(method: &str, args: Option<Variant>, on: impl Fn(&str, f64) + 'static) -> Res<String> {
    let bus = gio::bus_get_future(gio::BusType::System).await.map_err(plain)?;
    let (tx, rx) = async_channel();
    let job = Rc::new(RefCell::new(None::<u32>));
    let j = job.clone();
    // Subscribe before starting so that no signal is missed.
    let sub = bus.subscribe_to_signal(Some(ENGINE), Some("org.blackbox.Packages1"), None, Some("/org/blackbox/Packages1"), None, gio::DBusSignalFlags::NONE, move |s| {
        let (sig, v) = (s.signal_name, s.parameters);
        if j.borrow().is_some_and(|id| id != v.child_get::<u32>(0)) { return; }
        match sig {
            "Progress" => on(&stage(&v.child_get::<String>(1), &v.child_get::<String>(2)), f64::from(v.child_get::<u32>(3)) / 100.0),
            "Finished" => tx(if v.child_get::<bool>(1) { Ok(v.child_get::<String>(2)) } else { Err(v.child_get::<String>(2)) }),
            _ => {}
        }
    });
    let started = blackbox("Packages1", method, args).await;
    let r = match started { Ok(v) => { *job.borrow_mut() = Some(v.child_get::<u32>(0)); rx.await } Err(e) => Err(e) };
    drop(sub);
    r
}
fn stage(s: &str, d: &str) -> String {
    match s { "refresh" => "Checking for updates".into(), "download" => format!("Downloading {d}"), "install" => format!("Installing {d}"), "snapshot" => d.into(), "triggers" | "done" => "Finishing up".into(), _ => d.into() }
}
/// One-shot channel for the main loop.
fn async_channel() -> (impl Fn(Res<String>) + 'static, impl std::future::Future<Output = Res<String>>) {
    let slot = Rc::new(RefCell::new((None::<Res<String>>, None::<std::task::Waker>)));
    let s = slot.clone();
    (move |r| { let mut b = s.borrow_mut(); if b.0.is_none() { b.0 = Some(r); } if let Some(w) = b.1.take() { w.wake(); } },
     std::future::poll_fn(move |cx| { let mut b = slot.borrow_mut(); match b.0.take() { Some(r) => std::task::Poll::Ready(r), None => { b.1 = Some(cx.waker().clone()); std::task::Poll::Pending } } }))
}

// --- running programs --------------------------------------------------------
pub async fn output(argv: &[&str]) -> Res<String> {
    let p = gio::Subprocess::newv(&argv.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>(), gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE).map_err(|e| e.message().to_string())?;
    let (out, err) = p.communicate_utf8_future(None).await.map_err(|e| e.message().to_string())?;
    if p.is_successful() { Ok(out.map(Into::into).unwrap_or_default()) } else { Err(err.map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).unwrap_or_else(|| format!("{} failed", argv[0]))) }
}
/// Install Flathub applications for this user only, which needs no password.
pub async fn install_flatpak(id: &str) -> Res<()> {
    output(&["flatpak", "remote-add", "--user", "--if-not-exists", "flathub", "https://dl.flathub.org/repo/flathub.flatpakrepo"]).await?;
    output(&["flatpak", "install", "--user", "--noninteractive", "--or-update", "flathub", id]).await.map(|_| ())
}
/// Run blocking work away from the interface.
pub async fn off_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T { gio::spawn_blocking(f).await.expect("worker thread panicked") }

// --- settings ----------------------------------------------------------------
/// A GSettings object, or None if the schema is not installed (`Settings::new` would abort).
pub fn settings(schema: &str) -> Option<gio::Settings> {
    gio::SettingsSchemaSource::default()?.lookup(schema, true).map(|_| gio::Settings::new(schema))
}
pub fn has_key(s: &gio::Settings, key: &str) -> bool { s.settings_schema().is_some_and(|x| x.has_key(key)) }

// --- widgets -----------------------------------------------------------------
pub fn group(title: &str, desc: &str) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(glib::markup_escape_text(title)).build();
    if !desc.is_empty() { g.set_description(Some(&glib::markup_escape_text(desc))); }
    g
}
pub fn row(title: &str, sub: &str) -> adw::ActionRow { adw::ActionRow::builder().title(glib::markup_escape_text(title)).subtitle(glib::markup_escape_text(sub)).title_lines(2).build() }
/// A read-only fact: small label above, value below.
pub fn fact(title: &str, value: &str) -> adw::ActionRow { let r = row(title, value); r.add_css_class("property"); r.set_subtitle_selectable(true); r }
pub fn icon_row(icon: &str, title: &str, sub: &str) -> adw::ActionRow { let r = row(title, sub); r.add_prefix(&gtk::Image::from_icon_name(icon)); r }
pub fn button(label: &str, class: &str) -> gtk::Button { let b = gtk::Button::builder().label(label).valign(gtk::Align::Center).build(); if !class.is_empty() { b.add_css_class(class); } b }
pub fn spinner_row(text: &str) -> adw::ActionRow { let r = row(text, ""); let s = gtk::Spinner::new(); s.start(); r.add_suffix(&s); r }
pub fn switch_row(title: &str, sub: &str, on: bool) -> adw::SwitchRow { adw::SwitchRow::builder().title(title).subtitle(sub).active(on).build() }

pub fn toast(o: &adw::ToastOverlay, text: &str) { let t = adw::Toast::new(&glib::markup_escape_text(text)); t.set_timeout(5); o.dismiss_all(); o.add_toast(t); }

pub fn size(b: u64) -> String { glib::format_size(b).to_string() }
pub fn level_title(l: &str) -> &'static str { match l { "lite" => "Lite", "balanced" => "Balanced", "performance" => "Performance", "auto" => "Automatic", _ => "Unknown" } }

/// Rows for choosing a profile, shared by Welcome and Control.
pub fn profile_rows(g: &adw::PreferencesGroup, current: &str, pick: impl Fn(&'static str) + Clone + 'static) -> Vec<(&'static str, gtk::CheckButton)> {
    let all = [("auto", "Automatic", "Adapts to this computer, its temperature and whether it is plugged in"),
        ("lite", "Lite", "Longest battery life and least heat"),
        ("balanced", "Balanced", "Smooth everyday use with moderate battery drain"),
        ("performance", "Performance", "Fastest. Uses more battery, and the fan may run more often.")];
    let mut out: Vec<(&'static str, gtk::CheckButton)> = Vec::new();
    for (id, t, d) in all {
        let c = gtk::CheckButton::builder().valign(gtk::Align::Center).active(id == current).build();
        if let Some((_, first)) = out.first() { c.set_group(Some(first)); }
        let r = row(t, d);
        r.add_prefix(&c);
        r.set_activatable_widget(Some(&c));
        g.add(&r);
        let p = pick.clone();
        c.connect_toggled(move |c| if c.is_active() { p(id) });
        out.push((id, c));
    }
    out
}
