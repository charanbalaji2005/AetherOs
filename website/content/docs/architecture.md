---
title: Architecture
summary: Services, D-Bus and disk layout
group: Development
order: 11
---
```text
 Welcome · Control · Installer · GNOME apps      user session, no privileges
        │ D-Bus, checked with polkit        │ pkexec, settings on stdin
 blackboxd: profiles · packages · snapshots   blackbox-install (live drive only)
        │                    │
 power-profiles-daemon    blackbox-pkg library ── SQLite · signed repositories
 zram · cgroups · PSI        │
 systemd · D-Bus · NetworkManager · PipeWire · UPower · UDisks
 Linux kernel · Btrfs or ext4
```

Installing, first-run setup, stored settings and live monitoring are separate programs. No interface runs as root.

## Where things are

| Path | Contents |
|---|---|
| `/etc/blackbox/` | Administrator settings. Absent until changed |
| `/usr/share/blackbox/defaults` | Default settings |
| `/var/lib/blackbox/packages.db` | Installed packages, file ownership and history |
| `/var/lib/blackbox/journal.json` | Exists only during a change; used to undo it after a power cut |
| `/var/cache/blackbox/` | Downloads. Safe to delete |

There are no separate log files. Everything goes to the journal:

```bash
journalctl -u blackboxd
```

## Disk layout

A new installation has a 1 GB EFI partition and one Btrfs partition. A separate `/boot` exists only when encryption is on.

| Subvolume | Mounted at | Rolled back? |
|---|---|---|
| `@` | `/` | Yes |
| `@home` | `/home` | No |
| `@snapshots` | `/.snapshots` | Not applicable |
| `@log`, `@cache` | `/var/log`, `/var/cache` | No |

The package database describes the files in `@`, so it lives inside `@`. Going back then restores the programs and their list together.

## D-Bus service

The service is `org.blackbox.Engine1` on the system bus.

| Object | Methods | Who may call them |
|---|---|---|
| `/org/blackbox/Engine1` | `SetMode` | The active user |
| | `SetOption`, `SetFirewall` | Administrators |
| `/org/blackbox/Packages1` | `Search`, `Info`, `Preview`, `ListUpdates`, `History` | Anyone |
| | `Install`, `Remove`, `Upgrade`, `Undo` | Administrators |
| `/org/blackbox/Snapshots1` | `Create`, `Delete`, `Rollback` | Administrators |

Package calls accept names only, never file paths, so nobody can use the service to install an unsigned file.
