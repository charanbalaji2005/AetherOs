//! Installing BlackBox OS to a disk.
//!
//! The graphical installer collects a `Config` and hands it to `blackbox-install`
//! as JSON on stdin; passwords never appear on a command line. Every destructive
//! step is refused unless `Config::confirm` names the exact target.
pub mod disks;
pub mod install;
pub mod shrink;

use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Target {
    /// Erase a whole disk.
    Disk { path: String },
    /// Use the largest free gap on a disk, leaving every partition alone.
    Free { path: String },
    /// Shrink an NTFS partition by `bytes`, then use the space.
    Shrink { path: String, partition: String, bytes: u64 },
}
impl Target { pub fn path(&self) -> &str { match self { Target::Disk { path } | Target::Free { path } | Target::Shrink { path, .. } => path } } }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Filesystem { #[default] Btrfs, Ext4 }

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub target: Target,
    /// Must equal the target path. Proves that the user saw the summary.
    pub confirm: String,
    #[serde(default)]
    pub filesystem: Filesystem,
    #[serde(default)]
    pub encryption_passphrase: Option<String>,
    /// Disk-backed swap file in MiB, needed only for hibernation. 0 for none.
    #[serde(default)]
    pub swap_mib: u64,
    pub hostname: String,
    pub locale: String,
    pub keyboard: String,
    #[serde(default)]
    pub keyboard_variant: String,
    pub timezone: String,
    pub full_name: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub autologin: bool,
}

// Passwords must not leak through logs or panic messages.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config").field("target", &self.target).field("filesystem", &self.filesystem).field("encrypted", &self.encryption_passphrase.is_some()).field("username", &self.username).finish_non_exhaustive()
    }
}

pub fn check_username(n: &str) -> Result<()> {
    ensure!(!n.is_empty(), "Choose a user name");
    ensure!(n.len() <= 32, "The user name is too long");
    ensure!(n.starts_with(|c: char| c.is_ascii_lowercase()) && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'), "Use lower-case letters, digits, - and _, starting with a letter");
    ensure!(!["root", "bin", "daemon", "adm", "mail", "nobody", "wheel", "users", "gdm", "polkitd", "dbus", "live"].contains(&n) && !n.starts_with("systemd-"), "This name is reserved");
    Ok(())
}
pub fn check_hostname(n: &str) -> Result<()> {
    ensure!(!n.is_empty() && n.len() <= 63 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !n.starts_with('-') && !n.ends_with('-'), "Use letters, digits and - for the computer name");
    Ok(())
}
pub fn check_password(p: &str) -> Result<()> {
    ensure!(p.chars().count() >= 8, "Use at least 8 characters");
    ensure!(!p.contains(['\n', '\0', ':']), "The password cannot contain a colon or line break");
    ensure!(!["password", "12345678", "123456789", "qwertyui", "blackbox", "11111111"].contains(&p.to_lowercase().as_str()), "This password is too easy to guess");
    Ok(())
}
/// "Asha Rao" -> "asha"
pub fn suggest_username(full: &str) -> String {
    full.split_whitespace().next().unwrap_or("").chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase().trim_start_matches(|c: char| c.is_ascii_digit()).into()
}

impl Config {
    pub fn check(&self) -> Result<()> {
        ensure!(self.confirm == self.target.path(), "the target disk was not confirmed");
        ensure!(self.target.path().starts_with("/dev/") && !self.target.path().contains(".."), "invalid disk");
        if let Target::Shrink { path, partition, .. } = &self.target { ensure!(partition.starts_with(path.as_str()) && partition.len() > path.len() && !partition.contains(".."), "invalid partition"); }
        check_username(&self.username)?;
        check_hostname(&self.hostname)?;
        check_password(&self.password)?;
        if let Some(p) = &self.encryption_passphrase { ensure!(p.chars().count() >= 8 && !p.contains('\n'), "Use at least 8 characters for the encryption passphrase"); }
        ensure!(!self.full_name.contains([':', '\n', ',']), "The full name cannot contain a colon, comma or line break");
        let word = |s: &str, extra: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
        ensure!(!self.locale.is_empty() && word(&self.locale, "_.@-"), "invalid language");
        ensure!(!self.keyboard.is_empty() && word(&self.keyboard, "_-") && word(&self.keyboard_variant, "_-"), "invalid keyboard layout");
        ensure!(!self.timezone.is_empty() && word(&self.timezone, "_-+/") && !self.timezone.starts_with('/'), "invalid time zone");
        ensure!(self.swap_mib <= 256 * 1024, "the swap file is too large");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg() -> Config {
        Config { target: Target::Disk { path: "/dev/vda".into() }, confirm: "/dev/vda".into(), filesystem: Filesystem::Btrfs, encryption_passphrase: None, swap_mib: 0, hostname: "laptop".into(), locale: "en_IN.UTF-8".into(),
            keyboard: "us".into(), keyboard_variant: String::new(), timezone: "Asia/Kolkata".into(), full_name: "Asha Rao".into(), username: "asha".into(), password: "correct horse".into(), autologin: false }
    }
    #[test]
    fn validation() {
        cfg().check().unwrap();
        assert!(Config { confirm: "/dev/vdb".into(), ..cfg() }.check().is_err(), "unconfirmed disk");
        for u in ["", "Root", "root", "1a", "a b", "a;rm", "systemd-x"] { assert!(Config { username: u.into(), ..cfg() }.check().is_err(), "{u:?}"); }
        for h in ["", "-a", "a b", "a.b"] { assert!(Config { hostname: h.into(), ..cfg() }.check().is_err(), "{h:?}"); }
        for t in ["/etc/passwd", "a b", ""] { assert!(Config { timezone: t.into(), ..cfg() }.check().is_err(), "{t:?}"); }
        assert!(Config { password: "short".into(), ..cfg() }.check().is_err());
        assert!(Config { encryption_passphrase: Some("x".into()), ..cfg() }.check().is_err());
        assert_eq!(suggest_username("Asha Rao"), "asha");
        assert!(!format!("{:?}", cfg()).contains("correct horse"), "passwords stay out of debug output");
    }
}
