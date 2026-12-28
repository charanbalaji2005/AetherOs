# Architecture

```text
 BlackBox Welcome · BlackBox Settings · Installer · GNOME apps        user session, no privileges
        │ D-Bus (every change checked with polkit)      │ pkexec, settings on stdin
 blackboxd: profiles · packages · snapshots         blackbox-install (live drive only)
        │                    │
 power-profiles-daemon    blackbox-pkg library ── SQLite · signed repositories
 zram · cgroups · PSI        │
 systemd · D-Bus · NetworkManager · PipeWire · UPower · UDisks
 Linux kernel · Btrfs or ext4
```

Installing, first-run setup, stored settings and live monitoring are separate programs. No interface runs as root.

## Performance engine

`blackboxd` picks the highest profile the hardware can sustain. It looks at memory, CPU threads, disk type, graphics driver and whether it runs in a virtual machine. The rules are in `blackbox/core/src/profile.rs`, with tests.

| | Lite | Balanced | Performance |
|---|---|---|---|
| Intended for | 4-8 GB | 8-16 GB | 16 GB and up |
| Power profile | power-saver | balanced | performance |
| Compressed swap (zram) | 100% of RAM | 50% | 25%, at most 8 GB |
| Animations | on | on | on |
| Background work | low priority | medium | normal |

In automatic mode it steps down on battery, at low charge, and when the CPU reaches 90 °C, and returns once the CPU has cooled to 75 °C. Choosing a profile yourself overrides everything except overheating. The Power Mode switch in GNOME's Quick Settings and the profile follow each other.

It does not poll. It wakes on UPower signals and on a kernel pressure trigger (PSI). One 30-second temperature check runs only in the Performance profile or while cooling down. Values are in `/usr/share/blackbox/profiles/`; copies in `/etc/blackbox/profiles.d/` replace them.

Animations are a per-user setting, so a small agent, `blackbox-session`, applies them. It never turns animations back on if the user turned them off. Without 3D graphics the desktop measures how many pictures a second it draws while the overview opens, and turns them off after three stuttering ones.

A virtual machine always gets Balanced (Lite below 2.5 GiB of memory): the computer outside looks after power and heat.

## Files

| Path | Contents |
|---|---|
| `/etc/blackbox/blackbox.toml`, `performance.toml` | Administrator settings. Absent until changed; defaults are in `/usr/share/blackbox/defaults` |
| `/etc/blackbox/repositories.d/`, `profiles.d/` | Overrides |
| `/var/lib/blackbox/packages.db` | Installed packages, file ownership, transaction history |
| `/var/lib/blackbox/journal.json` | Exists only during a transaction; used to undo it after a power cut |
| `/var/lib/blackbox/hardware.json` | Hardware summary, rewritten at each start |
| `/var/cache/blackbox/packages/`, `metadata/` | Downloads; safe to delete |
| `/run/blackbox/` | Runtime state |
| `~/.config/blackbox/onboarding.json`, `ai.toml` | Per-user state, no secrets |

Differences from the original proposal, and why:

- **One database, not two.** Packages and transactions are in one SQLite file so that both change in a single commit.
- **No `security.toml`.** The firewall, AppArmor and polkit already have configuration files. A second copy could disagree with them.
- **No log files.** Everything goes to the journal: `journalctl -u blackboxd`.
- **No `engine.sock`.** D-Bus already provides access control and activation.
- **No `@var` subvolume.** See below.

## Disk layout

A new installation has an EFI partition (1 GB) and one Btrfs partition, with a separate `/boot` only when encryption is on.

| Subvolume | Mounted at | Rolled back? |
|---|---|---|
| `@` | `/` | yes |
| `@home` | `/home` | no |
| `@snapshots` | `/.snapshots` | - |
| `@log`, `@cache` | `/var/log`, `/var/cache` | no |

The package database describes the files in `@`, so it must be inside `@`. With a separate `@var`, going back would restore old programs next to a list of new ones.

A rollback copies the chosen snapshot to a new `@` and renames the current one out of the way. It takes effect at the next start, and the replaced system is also kept as a snapshot.

## D-Bus

Service `org.blackbox.Engine1`, on the system bus.

| Object | Methods | polkit |
|---|---|---|
| `/org/blackbox/Engine1` | `SetMode` | active user |
| | `SetOption`, `SetFirewall` | administrator |
| | `GetHardware`, `GetOptions`, `GetFirewall` | - |
| `/org/blackbox/Packages1` | `Search`, `Info`, `Preview`, `ListUpdates`, `History` | - |
| | `Refresh` | active user |
| | `Install`, `Remove`, `Upgrade`, `Undo` | administrator |
| `/org/blackbox/Snapshots1` | `List` | - |
| | `Create`, `Delete`, `Rollback` | administrator |

Package calls return a job number and report through `Progress` and `Finished`. They accept names only, never file paths, so nobody can use the service to install an unsigned file.
