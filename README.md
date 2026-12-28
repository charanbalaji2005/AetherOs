<p align="center"><img src="branding/blackbox-logo.svg" alt="BlackBox OS" width="140"></p>

# BlackBox OS

**Power. Privacy. Performance.**

An independent Linux distribution with the GNOME desktop, for developers, networks, security work and everyday use. It has its own package manager and repository format, and tunes itself to the computer it runs on.

BlackBox OS is not based on Fedora, Ubuntu, Debian or Arch. It does not use RPM or DEB packages. (There is also an unrelated window manager called Blackbox.)

| | |
|---|---|
| Desktop | GNOME 50 on Wayland, with XWayland for older apps |
| Core | Linux 6.18 LTS, glibc 2.43, GCC 15.2, systemd 259 |
| Packages | `bpm` (BlackBox Package Manager): signed repositories, undo, snapshots |
| Applications | More than 30 built in, and Flathub through BlackBox Store |
| Terminals | Ptyxis by default, and [Zephyr](https://github.com/charanbalaji2005/Zephyr) |
| Network and security tools | nmap, tcpdump, iperf3, mtr, dig, socat, strace, lynis |
| DevOps and containers | Podman, Distrobox, kubectl, Git, GCC, Make, CMake |
| AI and machine learning | `blackbox setup aiml` installs PyTorch and JupyterLab |
| Disks | Disks, parted, testdisk, ddrescue, SMART and NVMe tools |
| Protection | Firewall and AppArmor on, optional LUKS2 encryption, no passwordless administration |

**Before you install, read [docs/STATUS.md](docs/STATUS.md).** It lists what was tested, and how. So far that means virtual machines, not physical laptops.

![The BlackBox OS desktop](docs/screenshots/desktop.png)

More pictures: [Welcome](docs/screenshots/welcome.png), [apps](docs/screenshots/apps-1.png), [more apps](docs/screenshots/apps-2.png).

## Try it

Write the ISO to a USB drive (this erases the drive), start the computer from it, and choose *Start BlackBox OS*. Turn Secure Boot off first; you can turn it on again after installing.

```bash
sudo dd if=blackbox-os-1.0-x86_64.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

Or in a virtual machine: `testing/run.sh blackbox-os-1.0-x86_64.iso`. Details are in [docs/INSTALL.md](docs/INSTALL.md).

## Everyday commands

```bash
blackbox                     # status: profile, heat, memory, battery, updates
blackbox profile balanced    # or auto, lite, performance
sudo bpm upgrade             # install updates
sudo bpm install nmap        # install a package
bpm search video             # find packages and applications
sudo dnf install cowsay      # a program from Fedora
blackbox undo                # go back to the versions before the last change
blackbox snapshot list       # saved system states
blackbox setup systems       # developer environments
blackbox doctor              # look for problems
```

BlackBox Settings does the same with a graphical interface.

## Build it

```bash
sudo build/build-all.sh                         # compile everything (many hours)
sudo build/mkrepo.sh ~/keys/blackbox.key        # sign the repository
sudo build/mkiso.sh                             # make the ISO
```

See [docs/BUILDING.md](docs/BUILDING.md).

## Where things are

| Path | Contents |
|---|---|
| `blackbox/` | Rust workspace: `core`, `pkg`, `engine`, `cli`, `installer`, `apps` |
| `packages/recipes/` | How each package is built, one TOML file each |
| `packages/sets/` | What goes into the image |
| `kernel/` | The BlackBox kernel: its settings, changes and build script |
| `configs/root/` | System files, laid out as installed |
| `configs/live/` | Extra files for the live drive only |
| `branding/` | Logo, artwork and the script that draws it |
| `build/` | Package builder, repository and ISO tools |
| `website/` | The website: Next.js, see [website/README.md](website/README.md) |
| `extras/` | A helper for Windows that sets up VirtualBox |
| `testing/` | Static checks and virtual machine tests |
| `docs/` | [Architecture](docs/ARCHITECTURE.md), [building](docs/BUILDING.md), [installing](docs/INSTALL.md), [packages](docs/PACKAGES.md), [software](docs/SOFTWARE.md), [giving updates](docs/UPDATES.md), [status](docs/STATUS.md), [earlier versions](docs/MIGRATION.md) |

[ISSUE_REPORT.md](ISSUE_REPORT.md) lists what was wrong with the first AetherOS and how each problem was solved.

## Licence

BlackBox OS code is GPL-3.0-or-later. Artwork is CC BY-SA 4.0. Each package keeps its own licence, recorded in its recipe.
