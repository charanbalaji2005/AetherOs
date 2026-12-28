//! Shared foundations: hardware facts, configuration files and profile policy.
pub mod config;
pub mod devprofiles;
pub mod drivers;
pub mod hardware;
pub mod profile;
pub mod snapshot;
pub mod version;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The pretty OS name from os-release, or `None` when it cannot be read.
pub fn os_name(root: &std::path::Path) -> Option<String> {
    ["etc/os-release", "usr/lib/os-release"].iter().find_map(|p| {
        let text = std::fs::read_to_string(root.join(p)).ok()?;
        text.lines()
            .find_map(|l| l.strip_prefix("PRETTY_NAME="))
            .map(|v| v.trim_matches('"').to_string())
    })
}

/// Let a closed output pipe end this program quietly, as it does for other command-line tools.
pub fn end_with_pipe() {
    extern "C" { fn signal(number: i32, handler: usize) -> usize; }
    const SIGPIPE: i32 = 13;
    const SIG_DFL: usize = 0;
    unsafe { signal(SIGPIPE, SIG_DFL); }
}
