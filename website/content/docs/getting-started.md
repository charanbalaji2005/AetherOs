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
aether             # profile, heat, memory, battery and updates
aether hardware    # what is in this computer
aether drivers     # driver state and suggestions
```

If a device has no driver, `aether drivers` names the package to install.

## Get your applications

Files, Settings, Software, Console, a text editor, a calculator, an image viewer and a PDF viewer are built in. **There is no web browser on the image.** Welcome offers several from Flathub, and GNOME Software has the rest.

## Set up for development

```bash
aether setup               # list the environments
aether setup systems       # GCC, CMake, Meson, Ninja and headers
```

There are five: `aiml`, `devops`, `systems`, `virtualization` and `web`. Each one shows what it will install and asks before it starts.

## Keep a way back

On a Btrfs installation, a snapshot is saved before each package change. You can add your own:

```bash
sudo aether snapshot create "Everything works"
aether snapshot list
```

Snapshots are on the same disk as your system, so they are not a backup.

## Check that all is well

```bash
aether doctor
```

It checks services, the firewall, AppArmor, disk space and drivers, and tells you how to fix what it finds.
