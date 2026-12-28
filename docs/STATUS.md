# What works, and how it was checked

BlackBox OS 1.0 starts, installs, updates and recovers **in a virtual machine**. It has not been run on a physical computer, so it is published as a **beta**. Use it on a spare computer or in a virtual machine first.

All checks were made on 28 December 2026 on the release image, in QEMU without hardware acceleration, unless a line says otherwise. Raw results are in [testing/results](../testing/results).

**Results: 81 of 82 automated checks passed, and all 36 built-in apps opened a window.** The one failure was the NVIDIA driver package, built for the wrong kernel name. It was rebuilt and its version now matches the kernel, but loading it was not tested again. The driver is a separate package and not on the ISO.

**Update 2** (28 December, evening) was tested again in these parts: live session 21 of 21; installing and starting on a BIOS computer 4 of 4; installing on Btrfs 4 of 4; installing, updating, undoing and verifying packages, snapshots and going back to one 9 of 9 (from a local repository; the online one was not filled yet); the desktop followed 6 of 6 size changes with the `vmwgfx` driver of VMware and VirtualBox; the listed kernel details were closed to a normal user, 12 of 12. The driver needed a small change to accept QEMU's older card. The table is from the first build of 1.0.

**Update 4** (29 December): the new BlackBox Store, `bpm` for all sources and DNF. Tried by hand in a virtual machine with a stand-in catalogue of seven applications: the list arriving while the store is open, search, categories, installing with progress, asking before removal, finding and installing updates. `bpm` and `dnf` installed, ran, updated and removed real RPM packages from files. Fedora's servers, Flathub, screenshots, cancelling a download, firmware updates and a graphical program from Fedora could not be tried. Live session 21 of 21; the results of installing on a BIOS computer are in testing/results.

**Update 3** (28 December, night): live session 21 of 21, installing and starting on a BIOS computer 4 of 4, the store with a stand-in catalogue. The speed is measured below.

| Area | Checks | What was done |
|---|---|---|
| Live session | 21 of 21 | Start on UEFI, login, network, sound, firewall, AppArmor, administrator rights |
| USB drive | 2 of 2 | The ISO as a USB drive on UEFI and on BIOS |
| Built-in apps | 36 of 36 | Each app opened and its window was photographed. File Roller was opened by hand from the menu |
| Making room beside Windows | 9 of 9 | A 48 GB NTFS partition was made smaller, BlackBox OS installed beside it, and every file compared: all identical. A hibernated Windows was refused |
| VMware's LSI Logic disk | 4 of 4 | Installed on it. The installed system then started from it by hand, because the test firmware cannot |
| Encryption | 6 of 6 | LUKS2 installation, passphrase at start-up |
| Secure Boot | 8 of 8 | Own keys, start-up with enforcement on, a new kernel signed, going back to a snapshot. Refusing a changed kernel was checked on version 2.1 only |
| Media and access | 15 of 15 | H.264, H.265, AV1, VP9 and MP3 played. Screen reader and speech, a Windows share with a password, Indian, Chinese, Japanese and Korean typing, fingerprint and firmware services |
| Developer and network tools | 16 of 17 | Podman containers, a compiled Go program, OpenVPN, a network printer, connection sharing, home snapshots, manual pages |

Welcome (onboarding) was stepped through by hand, all 12 pages. On an installed system about 500 MB of memory was in use at the login screen. The live desktop used about 930 MB.

The tests ran on several builds of 28 December. Later builds fixed the USB drive's label, File Roller, Fonts, AV1 video and speech, and the affected parts were tested again. Not repeated since version 2.1 or 2.0: package undo, power loss during an update, ext4, BIOS installation and installing into free space.

Run the automated tests with `testing/test_image.py`, `cargo test` in `blackbox/`, `testing/check-image.sh` and `testing/check-files.sh`.

## Not checked

| Area | Why it matters |
|---|---|
| **Any physical computer** | Wi-Fi, Bluetooth, touchpads, brightness, suspend, cameras, fingerprint readers, scanners and battery life are untested. The kernel and firmware for common hardware are included, but that is not proof |
| Your copy of VirtualBox | The kernel, graphics driver and resize service followed the window in VirtualBox 7.2.6 itself, run without processor virtualization (`testing/virtualbox/`). With normal speed, 3D graphics and other versions it is untested |
| VMware and VirtualBox themselves | Their kinds of disk, network and graphics hardware were tested in QEMU, not the programs |
| A real Windows installation | The installer was tested with a Windows-style disk layout and NTFS partition made for the test |
| Real graphics cards | Intel, AMD and NVIDIA drivers are included or packaged. Only software rendering has been seen working |
| Flathub and online updates | The build machine could not reach them. That the store fills when a list arrives was tested with a small stand-in catalogue. This includes Firefox, LibreOffice, VLC, Thunderbird, GIMP and the other apps offered in Welcome and BlackBox Store |
| `blackbox setup aiml` | It downloads PyTorch and JupyterLab, which needs internet access |
| Speed and battery compared with other systems | Not measured, so no claim is made |
| Building everything again from an empty folder in one run | The packages were built over many runs, with recipes corrected along the way |

## Speed without 3D graphics

Measured in QEMU without hardware acceleration, seconds from starting a program to its first picture. The computer is very slow, so only the comparison matters.

| Program | First start, before | First start, update 3 | Next start, before | Next start, update 3 |
|---|---|---|---|---|
| Calculator | 24.2 | 6.6 | 6.7 | 4.6 |
| Text Editor | 9.0 | 5.6 | 6.9 | 4.6 |
| Files | 11.3 | 5.0 | 6.5 | 3.6 |
| BlackBox Settings | 7.6 | 3.7 | 5.3 | 2.6 |
| System Monitor | 15.7 | 8.2 | 12.1 | 6.5 |

## Known limits

- **The online package repository has to be filled first** ([UPDATES.md](UPDATES.md)). Until then `bpm install` and `bpm upgrade` have nothing to download. Everything except the two NVIDIA drivers is already on the image, compilers and development files included.
- **What the kernel hides, it hides from normal users only.** An administrator sees everything, and anyone who has the ISO can unpack it ([kernel/README.md](../kernel/README.md)).
- **Secure Boot** must be off to start the USB drive, because Microsoft has not signed it. After installing, `blackbox secureboot setup` turns it on with your own keys. The initramfs is not covered.
- **The browser** is Floorp, based on Firefox 162, in its makers' ready-made Linux build. It does not update itself: a new version comes only with a new BlackBox OS package. For daily browsing install Firefox from BlackBox Store, which keeps itself updated.
- **Not packaged:** LibreOffice, VLC, Thunderbird, GIMP and Rhythmbox (offered from Flathub instead), GNOME Boxes, Connections and Help, Visual Studio Code, Node.js, Rust, Java, Docker, Helm, database servers, Git LFS, ROCm. Containers with Podman and Distrobox cover most developer tools.
- **No RPM or DEB packages.** BlackBox OS is not Fedora, so SELinux and firewalld are replaced by AppArmor and nftables.
- Attack tools such as exploit kits are not packaged. The system does not stop you from installing what you want.
- The *Open in Terminal* command in Files is under right-click → Scripts, and only for accounts made by the installer.
- In dual boot, only systems with a UEFI start-up entry appear in the menu.
- Older printers that need a special driver from their maker may not work. Printers that support AirPrint or IPP Everywhere should.
- Package files keep a folder named `.AETHER` inside, from the project's earlier name.
- AppArmor's user-space tools are 5.0 beta 1.
- 64-bit Intel and AMD only.
- NetworkManager asks `nmcheck.gnome.org` whether internet access works. Turn it off in Settings → Privacy → Connectivity. The clock is set from `time.cloudflare.com`. These, update checks and the one-time Flathub setup are the only automatic requests.
- Device firmware, processor microcode, NVIDIA's driver and the browser come ready-made from their makers. Everything else is compiled from source.
- QEMU's own emulation of AVX draws the desktop incorrectly. The tests use a CPU model without it. With KVM, or on a real processor, that code is not involved.
