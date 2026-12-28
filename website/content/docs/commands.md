---
title: Command reference
summary: Everything the blackbox command does
group: System
order: 10
---
Run `blackbox --help` for the same list on your computer. Commands that change the system ask for your password.

## System

| Command | What it does |
|---|---|
| `blackbox` | Profile, temperature, memory, battery and updates |
| `blackbox hardware` | What is in this computer. Add `--json` for scripts |
| `blackbox drivers` | Driver state and suggestions |
| `blackbox doctor` | Checks for common problems |
| `blackbox profile` | Shows or chooses the profile: `auto`, `lite`, `balanced`, `performance` |
| `blackbox secureboot` | Shows the state. Add `setup` or `off` to change it |

## Packages

| Command | What it does |
|---|---|
| `blackbox install NAME` | Installs a package |
| `blackbox remove NAME` | Removes a package |
| `blackbox upgrade` | Installs updates |
| `blackbox search WORD` | Looks for a package |
| `blackbox info NAME` | Shows details of a package |
| `blackbox list` | Lists installed packages |
| `blackbox files NAME` | Lists the files in a package |
| `blackbox owner PATH` | Says which package a file belongs to |
| `blackbox history` | Lists past changes |
| `blackbox undo` | Reverses the last change |
| `blackbox verify` | Checks files against their checksums |
| `blackbox autoremove` | Removes packages nothing needs |
| `blackbox clean` | Deletes cached downloads that are no longer needed |
| `blackbox repair` | Restores the package database from its backup |

## Snapshots

| Command | What it does |
|---|---|
| `blackbox snapshot list` | Lists saved system states |
| `blackbox snapshot create TEXT` | Saves one now |
| `blackbox snapshot rollback ID` | Uses that state from the next restart |
| `blackbox snapshot delete ID` | Deletes one |
| `blackbox snapshot home create` | Keeps the current versions of the files in home folders |

Snapshots need a Btrfs installation.

## Developer environments

| Name | What it sets up |
|---|---|
| `blackbox setup aiml` | Python with PyTorch and JupyterLab, using the CPU build |
| `blackbox setup devops` | Podman, kubectl, Git, Go and Python |
| `blackbox setup systems` | GCC, Make, CMake, Meson, Ninja and headers |
| `blackbox setup virtualization` | GNOME Boxes with KVM |
| `blackbox setup web` | Git, SQLite, Python and VS Code |
