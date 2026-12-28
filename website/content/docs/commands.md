---
title: Command reference
summary: Everything the aether command does
group: System
order: 10
---
Run `aether --help` for the same list on your computer. Commands that change the system ask for your password.

## System

| Command | What it does |
|---|---|
| `aether` | Profile, temperature, memory, battery and updates |
| `aether hardware` | What is in this computer. Add `--json` for scripts |
| `aether drivers` | Driver state and suggestions |
| `aether doctor` | Checks for common problems |
| `aether profile` | Shows or chooses the profile: `auto`, `lite`, `balanced`, `performance` |
| `aether secureboot` | Shows the state. Add `setup` or `off` to change it |

## Packages

| Command | What it does |
|---|---|
| `aether install NAME` | Installs a package |
| `aether remove NAME` | Removes a package |
| `aether upgrade` | Installs updates |
| `aether search WORD` | Looks for a package |
| `aether info NAME` | Shows details of a package |
| `aether list` | Lists installed packages |
| `aether files NAME` | Lists the files in a package |
| `aether owner PATH` | Says which package a file belongs to |
| `aether history` | Lists past changes |
| `aether undo` | Reverses the last change |
| `aether verify` | Checks files against their checksums |
| `aether autoremove` | Removes packages nothing needs |
| `aether clean` | Deletes cached downloads that are no longer needed |
| `aether repair` | Restores the package database from its backup |

## Snapshots

| Command | What it does |
|---|---|
| `aether snapshot list` | Lists saved system states |
| `aether snapshot create TEXT` | Saves one now |
| `aether snapshot rollback ID` | Uses that state from the next restart |
| `aether snapshot delete ID` | Deletes one |
| `aether snapshot home create` | Keeps the current versions of the files in home folders |

Snapshots need a Btrfs installation.

## Developer environments

| Name | What it sets up |
|---|---|
| `aether setup aiml` | Python with PyTorch and JupyterLab, using the CPU build |
| `aether setup devops` | Podman, kubectl, Git, Go and Python |
| `aether setup systems` | GCC, Make, CMake, Meson, Ninja and headers |
| `aether setup virtualization` | GNOME Boxes with KVM |
| `aether setup web` | Git, SQLite, Python and VS Code |
