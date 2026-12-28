# Moving from AetherOS 1.0

> BlackBox OS was called AetherOS until December 2026. This document describes the earlier versions under their old name. BlackBox OS 1.0 follows AetherOS 2.1.

Version 1.0 was a Fedora 40 remix. Version 2.0 is a different system built from source, so there is no in-place upgrade. Back up your home folder, install 2.0, and copy your files back. Do not copy `~/.config` as a whole: the Hyprland, Waybar and SDDM settings in it are not used.

## Where each feature went

| Version 1.0 | Version 2.0 |
|---|---|
| `dnf`, RPM Fusion | `aether install`, `aether upgrade`, `aether remove` |
| `aether update` | `aether upgrade`, or Aether Control → Updates |
| Software Center | GNOME Software, with Flathub |
| Settings, Appearance, Theme manager, Wallpaper | GNOME Settings. Welcome for a first choice |
| Security Center, Firewall | Aether Control → Security and Privacy |
| Driver Manager | Aether Control → Hardware and Drivers, `aether drivers` |
| Snapshots, Restore, Recovery | Aether Control → Recovery, `aether snapshot`, and the start-up menu |
| Battery and Telemetry daemons | The adaptive engine, `aether status` |
| Game optimiser | The *Performance* profile, `aether profile performance` |
| VPN app | GNOME Settings → Network. WireGuard and OpenVPN |
| AI assistant | `aether ai`, using a model you choose. It answers and never runs commands |
| Setup assistant, first-boot scripts | The installer creates the account, Welcome does the rest |
| Power menu, lid handler, screenshots, monitor sync | Built into GNOME |
| Containers | `aether setup devops` (Podman, kubectl) |
| Virtualization | `aether setup virtualization` (GNOME Boxes) |
| Files web app | GNOME Files |

## Removed

| What | Why |
|---|---|
| Hyprland, Waybar, Wofi, Rofi, Dunst, SwayNC, SDDM | One desktop, GNOME, is maintained and tested |
| `aether` / `aether` default account | Anyone could log in |
| Settings and password storage on other drives | It wrote to every partition, including Windows |
| Backup and cloud folders | Cloud was an empty folder. Backup made home-folder snapshots on the same disk, which `aether snapshot home` still does; they do not help if the disk fails. Use a backup app from Flathub such as Pika Backup |
| Benchmark, gaming, cloud, API, notifications | Empty folders with only `.gitkeep` |
| Character wallpapers | Copyrighted by others |

[ISSUE_REPORT.md](../ISSUE_REPORT.md) has the details.
