
<img width="3000" height="1624" alt="blackbox os" src="https://github.com/user-attachments/assets/0808b59a-9009-4676-a466-e10219c6934f" />

## BlackBox OS
An independent Linux distribution with the GNOME desktop. It is compiled from upstream source, has its own package manager and repository format, and tunes itself to the computer it runs on.

AetherOS is not based on Fedora, Ubuntu, Debian or Arch. No package from another distribution is in the image.

| | |
|---|---|
| Desktop | GNOME 50 on Wayland, with XWayland for older apps |
| Core | Linux 6.18 LTS, glibc 2.43, GCC 15.2, systemd 259 |
| Packages | `aether-pkg`: signed repositories, undoable transactions, snapshots |
| Applications | GNOME apps built in, Flathub through GNOME Software |
| Adaptive engine | Lite, Balanced and Performance profiles, chosen automatically |
| Security | Firewall and AppArmor on, optional LUKS2 encryption, no passwordless administration |

**Before you install, read [docs/STATUS.md](docs/STATUS.md).** It lists what was tested, and how. So far that means virtual machines, not physical laptops.

![The AetherOS desktop](docs/screenshots/desktop.png)

## Try it

Write the ISO to a USB drive (this erases the drive), start the computer from it, and choose *Try or install AetherOS*. Turn Secure Boot off first; you can turn it on again after installing.

```bash
sudo dd if=AetherOS-2.1-beta1-x86_64.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

Or in a virtual machine: `testing/run.sh AetherOS-2.1-beta1-x86_64.iso`. Details are in [docs/INSTALL.md](docs/INSTALL.md).

## Everyday commands

```bash
aether                     # status: profile, heat, memory, battery, updates
aether profile balanced    # or auto, lite, performance
aether upgrade             # install updates
aether install gcc         # install a package
aether undo                # go back to the versions before the last change
aether snapshot list       # saved system states
aether setup systems       # developer environments
aether doctor              # look for problems
```

Aether Control does the same with a graphical interface.

## Build it

```bash
sudo build/build-all.sh                         # compile everything (many hours)
sudo build/mkrepo.sh ~/keys/aetheros.key        # sign the repository
sudo build/mkiso.sh                             # make the ISO
```

See [docs/BUILDING.md](docs/BUILDING.md).

## Where things are

| Path | Contents |
|---|---|
| `aether/` | Rust workspace: `core`, `pkg`, `engine`, `cli`, `installer`, `apps` |
| `packages/recipes/` | How each package is built, one TOML file each |
| `packages/sets/` | What goes into the image |
| `configs/root/` | System files, laid out as installed |
| `configs/live/` | Extra files for the live drive only |
| `branding/` | Logo, artwork and the script that draws it |
| `build/` | Package builder, repository and ISO tools |
| `testing/` | Static checks and virtual machine tests |
| `docs/` | [Architecture](docs/ARCHITECTURE.md), [building](docs/BUILDING.md), [installing](docs/INSTALL.md), [packages](docs/PACKAGES.md), [status](docs/STATUS.md), [moving from 1.0](docs/MIGRATION.md) |

[ISSUE_REPORT.md](ISSUE_REPORT.md) lists what was wrong with version 1.0 and how each problem was solved.

## Licence

AetherOS code is GPL-3.0-or-later. Artwork is CC BY-SA 4.0. Each package keeps its own licence, recorded in its recipe.
