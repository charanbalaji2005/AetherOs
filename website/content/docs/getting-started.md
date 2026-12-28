---
title: Make BlackBox Yours
nav: Getting started
summary: Your first hour with the system
group: Getting started
order: 2
---
You have installed BlackBox OS and logged in. This page covers the first hour. If you have not installed it yet, begin with the [installation guide](/install).

## Walk through Welcome

Welcome opens once, after your first login. It offers appearance, performance, applications and developer tools. You can skip any page and open Welcome again from the applications list.

## See what the system found

```bash
blackbox             # profile, heat, memory, battery and updates
blackbox hardware    # what is in this computer
blackbox drivers     # driver state and suggestions
```

If a device has no driver, `blackbox drivers` names the package to install.

## Get your applications

Files, Settings, BlackBox Store, the Floorp browser, a terminal, a text editor, a calculator, an image viewer and a PDF viewer are built in. BlackBox Store offers more apps from Flathub, including other browsers.

## Set up for development

```bash
blackbox setup               # list the environments
blackbox setup systems       # GCC, CMake, Meson, Ninja and headers
```

There are five: `aiml`, `devops`, `systems`, `virtualization` and `web`. Each one shows what it will install and asks before it starts.

## Keep a way back

On a Btrfs installation, a snapshot is saved before each package change. You can add your own:

```bash
sudo blackbox snapshot create "Everything works"
blackbox snapshot list
```

Snapshots are on the same disk as your system, so they are not a backup.

## Check that all is well

```bash
blackbox doctor
```

It checks services, the firewall, AppArmor, disk space and drivers, and tells you how to fix what it finds.
