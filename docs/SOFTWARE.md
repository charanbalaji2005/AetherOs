# Software on BlackBox OS

| | What it is for | Where from |
|---|---|---|
| **BlackBox Store** | Applications with a window, all updates | Flathub, the BlackBox OS repository, device firmware |
| **bpm** | Everything, in the terminal | BlackBox OS first, then Flathub, then Fedora |
| **dnf** | Programs from Fedora | Fedora's own repositories |

## BlackBox Store

Written for BlackBox OS in Rust with GTK 4 and libadwaita (`blackbox/apps/src/store.rs`). The list of applications is Flathub's AppStream
file, read once into a SQLite database (`catalogue.rs`) and usable without a connection afterwards. A small helper
(`blackbox/apps/flatpak/helper.c`) does the Flatpak work through libflatpak, so an installation can be cancelled at any time. Packages of
BlackBox OS go through the system service over D-Bus, which asks for the administrator's password with Polkit.

Explore, categories, search, screenshots, permissions, sizes, downloads with cancel and retry, installed applications, and updates of the
system, applications and firmware. "Recommended" is chosen by hand; there are no rankings and nothing is reported to anybody.

## bpm

`sudo bpm install vlc` finds the name in BlackBox OS, on Flathub or in Fedora, in this order. `blackbox:`, `flatpak:` and `dnf:` in front of a
name choose the source. Files ending in `.apkg`, `.rpm` and `.flatpakref` can be installed too. `sudo bpm upgrade` updates all three.

## dnf

This is Fedora's real DNF 5, but BlackBox OS is not Fedora: its packages would overwrite the system's own files. So DNF works in a Fedora
system of its own in `/var/lib/blackbox/fedora`, unpacked on first use from the base that Fedora publishes for containers. Programs
installed there run with your files, screen and sound, and appear in the menu and the terminal. Not possible this way: drivers, kernels,
and services that start with the computer. Those come from bpm.

`sudo dnf install --fedora <name>` installs Fedora's version of something BlackBox OS already has. To start over:
`sudo rm -r /var/lib/blackbox/fedora /var/lib/blackbox/fedora-apps`.
