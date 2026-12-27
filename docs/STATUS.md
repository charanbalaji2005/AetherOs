# What works, and how it was checked

AetherOS 2.1 is a complete system that starts, installs, updates and recovers **in a virtual machine**. It has not been run on a physical computer. Treat it as a preview until it has.

All checks below were made on 27 December 2026 in QEMU without hardware acceleration. Raw results are in [testing/results](../testing/results).

- **On the 2.1 release image:** features, encryption and the live session, 44 of 44 passed. A 2.0 installation was also updated to 2.1, including the kernel, and started cleanly.
- **On an earlier 2.1 build of the same day:** Secure Boot, 9 of 9 passed. The kernel, firewall and printing packages changed afterwards.
- **On 2.0 only:** package undo, snapshots, power loss, ext4, BIOS and dual boot, and the walk through the graphical installer, Welcome and Aether Control. Run `testing/test_image.py` to repeat the automated ones.

## Checked in a virtual machine

| Area | What was done |
|---|---|
| Start-up | The ISO as a USB drive in UEFI and BIOS mode, and installed disks in both. No failed services in any of them |
| Desktop | GNOME Shell on Wayland, login screen, Files, Settings, Software, Console, sound output, firewall and AppArmor active |
| Graphical installer | A full installation by mouse and keyboard, restart, login |
| Installation types | Btrfs, ext4 with a swap file, LUKS2 encryption, BIOS, and into free space beside another system, whose partition stayed identical bit for bit |
| Packages | Install, install a chosen version, update, undo, check files against checksums |
| Recovery | A deliberately damaged system restored from a snapshot with the home folder untouched. Power cut in the middle of a 6,000-file change, undone afterwards |
| Administrator prompts | Turning the firewall off in Aether Control asked for the password first, then took effect |
| Secure Boot | Keys made and accepted, start-up with enforcement on, new kernels signed, rollback, and a changed kernel refused |
| Containers | Podman without administrator rights, containers finding each other by name, a Go program compiled and run |
| Networks | An OpenVPN tunnel carried traffic, an OpenVPN file imported into Settings, a shared connection (hotspot) started |
| Printing | A network printer found by itself, and a PDF printed on it |
| NVIDIA driver | Installs, its modules match the kernel, and its libraries are complete. There was no card to drive |
| Permissions | A second account without administrator rights cannot install packages, change settings, run the installer or use sudo |
| Welcome | All pages, on an installed system without internet access |

## Checked by automated tests

Dependency resolution, forged and damaged packages, outdated package lists, file conflicts, paths that try to escape, journal recovery, profile choice, overheating and battery rules, and installer input. Run them with `cargo test` in `aether/`, and `testing/check-files.sh`.

## Not checked

| Area | Why it matters |
|---|---|
| **Any physical computer** | Wi-Fi, Bluetooth, touchpads, brightness, suspend, cameras, fingerprint readers and battery life are untested. The kernel and firmware for common hardware are included, but that is not proof |
| Real graphics cards | Intel, AMD and NVIDIA drivers are included or packaged. Only software rendering has been seen working |
| Flathub and online updates | The build machine could not reach them. The download code was tested with local repositories |
| Wi-Fi setup in Welcome | There was no adapter to test with |
| Speed and battery compared with other systems | Not measured, so no claim is made |
| Building everything again from an empty folder in one run | The packages were built over many runs, with recipes corrected along the way |

## Known limits

- **The online repository does not exist yet.** Until the maintainer runs `build/publish-github.sh`, `aether install` and `aether upgrade` have nothing to download. That includes the NVIDIA driver, Podman, kubectl, Go and the manual pages, which are packages and not on the image.
- **Secure Boot** must be off to start the USB drive, because Microsoft has not signed it. After installing, `aether secureboot setup` turns it on with your own keys. The initramfs is not covered.
- **NVIDIA's own driver** needs an RTX, GTX 16 or newer card. Its modules load on our kernel, but nobody has seen it draw a picture yet. ROCm for AMD cards is not packaged.
- No web browser is on the image. Welcome offers several from Flathub.
- Helm, GNOME Help and fingerprint login are not packaged. Windows shared folders do not appear in Files.
- Older printers that need a special driver from their maker may not work. Printers that support AirPrint or IPP Everywhere should.
- In dual boot, only systems with a UEFI start-up entry appear in the menu. The installer never resizes partitions.
- Software app descriptions for the built-in apps are in English only.
- AppArmor's user-space tools are 5.0 beta 1.
- In VMware the virtual disk must be NVMe or SATA. The older LSI Logic type has no driver yet. VMware and VirtualBox themselves have not been tested, only their kind of hardware in QEMU.
- 64-bit Intel and AMD only.
- NetworkManager asks `nmcheck.gnome.org` whether internet access works. Turn it off in Settings → Privacy → Connectivity. The clock is set from `time.cloudflare.com`. These, update checks and the one-time Flathub setup are the only automatic requests.
- Device firmware, processor microcode and NVIDIA's driver come ready-made from their makers. Everything else is compiled from source.
- QEMU's own emulation of AVX draws the desktop incorrectly. The tests use a CPU model without it. With KVM, or on a real processor, that code is not involved.
