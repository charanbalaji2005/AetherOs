use std::collections::HashMap;
use zbus::{fdo, message::Header, zvariant::Value, Connection};

/// Ask polkit whether the caller may do `action`, letting it prompt for a password.
pub async fn check(c: &Connection, h: &Header<'_>, action: &str) -> fdo::Result<()> {
    let sender = h.sender().ok_or_else(|| fdo::Error::AccessDenied("unknown caller".into()))?;
    let subject = ("system-bus-name", HashMap::from([("name", Value::from(sender.as_str()))]));
    let flags = if h.primary().flags().contains(zbus::message::Flags::AllowInteractiveAuth) { 1u32 } else { 0 };
    let r = c.call_method(Some("org.freedesktop.PolicyKit1"), "/org/freedesktop/PolicyKit1/Authority", Some("org.freedesktop.PolicyKit1.Authority"),
        "CheckAuthorization", &(subject, action, HashMap::<&str, &str>::new(), flags, "")).await
        .map_err(|e| fdo::Error::AuthFailed(format!("could not reach the authorisation service: {e}")))?;
    let (ok, _challenge, _d): (bool, bool, HashMap<String, String>) = r.body().deserialize()?;
    if ok { Ok(()) } else { Err(fdo::Error::AccessDenied("You are not allowed to do this, or the request was cancelled.".into())) }
}
