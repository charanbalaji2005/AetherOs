---
title: BlackBox OS Documentation
nav: Introduction
summary: What BlackBox OS is and where to begin
group: Getting started
order: 1
---
BlackBox OS is an independent Linux distribution with the GNOME desktop. It is compiled from upstream source, has its own package manager and repository format, and tunes itself to the computer it runs on.

It is not based on Fedora, Ubuntu, Debian or Arch. No package from another distribution is in the image.

> **About the name.** BlackBox OS was called AetherOS until December 2026. Its tools are now `blackbox` and `bpm`. On an old AetherOS image, type `aether` instead.

## What you get

| Part | Version or choice |
|---|---|
| Desktop | GNOME 50 on Wayland, with XWayland for older apps |
| Core | Linux 6.18 LTS, glibc 2.43, GCC 15.2, systemd 259 |
| Packages | `blackbox-pkg`, with signed repositories, undo and snapshots |
| Applications | GNOME apps and the Floorp browser built in, Flathub through BlackBox Store |
| Adaptive engine | Lite, Balanced and Performance profiles, chosen automatically |
| Security | Firewall and AppArmor on, optional LUKS2 encryption |

## Before you install

BlackBox OS 1.0 starts, installs, updates and recovers in a virtual machine. **It has not been run on a physical computer yet.** Try the live session first, and keep a backup of anything that matters.

## Update your system

```bash
blackbox upgrade
```

The online package repository is not published yet, so this command has nothing to download today. See [System updates](/docs/system-updates).

## Choose a performance profile

```bash
blackbox profile balanced    # or auto, lite, performance
```

Automatic is the default. [Performance profiles](/docs/performance-profiles) explains what each one changes.
