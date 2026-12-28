---
title: BlackBox OS Documentation
nav: Introduction
summary: What BlackBox OS is and where to begin
group: Getting started
order: 1
---
BlackBox OS is an independent Linux distribution with the GNOME desktop. It is compiled from upstream source, has its own package manager and repository format, and tunes itself to the computer it runs on.

It is not based on Fedora, Ubuntu, Debian or Arch. No package from another distribution is in the image.

> **About the name.** BlackBox OS was called AetherOS until December 2026. The 2.1 beta still shows the old name on screen and in file names, and its tools are still called `aether`. Every command here is written the way you type it today.

## What you get

| Part | Version or choice |
|---|---|
| Desktop | GNOME 50 on Wayland, with XWayland for older apps |
| Core | Linux 6.18 LTS, glibc 2.43, GCC 15.2, systemd 259 |
| Packages | `aether-pkg`, with signed repositories, undo and snapshots |
| Applications | GNOME apps built in, Flathub through GNOME Software |
| Adaptive engine | Lite, Balanced and Performance profiles, chosen automatically |
| Security | Firewall and AppArmor on, optional LUKS2 encryption |

## Before you install

The 2.1 beta starts, installs, updates and recovers in a virtual machine. **It has not been run on a physical computer yet.** Try the live session first, and keep a backup of anything that matters.

## Update your system

```bash
aether upgrade
```

The online package repository is not published yet, so this command has nothing to download today. See [System updates](/docs/system-updates).

## Choose a performance profile

```bash
aether profile balanced    # or auto, lite, performance
```

Automatic is the default. [Performance profiles](/docs/performance-profiles) explains what each one changes.
