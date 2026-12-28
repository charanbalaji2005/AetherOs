# AetherOS 1.0 audit

> BlackBox OS was called AetherOS until December 2026. This document describes the earlier versions under their old name. BlackBox OS 1.0 follows AetherOS 2.1.

Every file in `AetherOs-main` was inventoried (714 files, of which 180 are `.gitkeep` placeholders for features that did not exist). Code, configuration, build scripts and CI were read. File names below refer to that original tree.

**Verification** says how the replacement was checked. *VM* means it was exercised in a QEMU virtual machine running the finished image, *Test* means an automated test in this repository covers it, *Build* means it was compiled and packaged. Nothing here was checked on a physical computer. See [docs/STATUS.md](docs/STATUS.md) for what has not been tested.

## Critical

| # | Problem | Where | Cause | Fix | Verification |
|---|---|---|---|---|---|
| 1 | **Any local user could become administrator without a password** | `configs/polkit/42-aether-firstboot.rules`, `aether/bin/aether-setup-core` | The rule returned `YES` for `aether-setup-core` with no user or group check, and that tool creates accounts in `wheel` and sets passwords | Tool and rule removed. Accounts are made by the installer only. Every service call is checked against a named polkit action | VM |
| 2 | **Administrators' programs could install or change anything silently** | `configs/polkit/49-aether-core.rules`, `99-aetheros.rules` | `pkexec dnf`, `mokutil`, all of `login1`, `NetworkManager`, `hostname1` and `packagekit` were passwordless for `wheel` | No passwordless rules. Changing profile and checking for updates are allowed for the active user; everything else asks | VM |
| 3 | **Unsigned packages overrode Fedora's** | `configs/yum.repos.d/aether.repo` | `gpgcheck=0` with `priority=1` | Ed25519-signed package list, SHA-256 per package, refusal of older lists. Signatures cannot be disabled | Test |
| 4 | **No package manager existed** | `aether/package-manager/` | Only a placeholder | `aether-pkg` in Rust: resolver, transactions, undo, verification, publishing | Test, VM |
| 5 | **The project was a Fedora 40 remix** | `build/*.ks`, `build/build-iso.sh`, 63 files in all | `livemedia-creator` with Fedora and RPM Fusion mirrors. Fedora 40 was already end-of-life | Replaced by source recipes for the complete system and an ISO builder that uses only AetherOS packages | Build, VM |
| 6 | **Releases succeeded when the build failed** | `.github/workflows/release-build.yml`, `release.yml`, `build/build-iso.sh` | `build-iso.sh ... \|\| true` on an Ubuntu runner that has no `livemedia-creator`; 315 uses of `\|\| true` overall | Scripts stop on the first error, `aether-build` lists every failed package, and CI has no error suppression | Build |

## High

| # | Problem | Where | Cause | Fix | Verification |
|---|---|---|---|---|---|
| 7 | Default account `aether` / `aether` | `aether/setup/aether-firstboot`, `aether/setup/src-tauri/src/main.rs` line 345 | Used when the user pressed Enter, or when setup was skipped | No default account. Passwords need 8 characters and common ones are refused | Test, VM |
| 8 | Password hash written to a file on other drives, including Windows partitions | `aether/setup/aether-firstboot` (`save_profile_to_storage`) | A private "credentials" store that FAT and NTFS cannot protect | Removed. Accounts exist only in `/etc/shadow` | VM |
| 9 | Every partition was mounted read-write and filled with folders | `aether/bin/aether` (`storage mount`) | Scanned all disks, wrote to `/mnt/c_drive` | Removed. Disks are mounted by Files on request | VM |
| 10 | Wi-Fi and Secure Boot passwords visible to all users | `aether-setup-core connect-wifi`, `driver-manager/src-tauri/src/main.rs`, `aether wifi connect` | Passed as command-line arguments | Sent to NetworkManager over D-Bus. Installer secrets travel on stdin | Built. The Wi-Fi path could not be exercised without a Wi-Fi adapter; the installer path passed in the VM |
| 11 | SELinux did not enforce anything | `configs/selinux/config` | `SELINUX=permissive` | AppArmor enabled in the kernel and at boot | VM |
| 12 | Security Center could not work | `aether/security-center/src-tauri/src/main.rs`, `aether/bin/aether-firewall-core` | The app parsed `A\|B\|C` and sent `toggle`, `preset`, `port`; the tool printed JSON and knew none of them. Failures were reported as success | Rewritten as pages in Aether Control over one typed D-Bus interface | VM |
| 13 | Invented sensor readings | `aether/telemetry/src/main.rs` (42 °C), `aether/battery/src/main.rs` (100 %, plugged in) | Made-up fallbacks when a sensor was missing | Missing readings are `None` and shown as "not reported" | Test |
| 14 | Updates reported as successful when they failed | `aether/update-engine/src/main.rs` | Checked only that `dnf` started, not its exit code | Errors reach the user, and a failed transaction leaves the system unchanged | Test |
| 15 | No first-party program was runnable after checkout | `aether/bin/*`, `iso-overlay/usr/local/bin/*` | All 26 scripts were mode 0644 | Installed with explicit modes by package recipes | Build |
| 16 | Rollback could leave a computer unbootable | `aether-snapshot-core restore`, `aether-snapper-rollback` | Moved `@` away before the replacement existed, errors hidden | The new root is created first, then two renames, with restoration on failure. The replaced system is kept | VM |
| 17 | Snapshots and package database could disagree | Proposed layout with a separate `@var` | Rolling back `@` alone would leave a newer package list | The database lives in `@` with the files it describes | VM |
| 18 | Live image assembled by hand | `build/create-live-iso.sh`, `tools/build-bootable-iso.sh` | Three divergent builders, `losetup -D` and lazy unmounts affecting the whole host | One builder, `build/mkiso.sh`, which touches only its own mounts | VM |
| 19 | File manager web server with no authentication | `desktop/files/aether_files_server.py` | Any web page could send requests to `localhost:5998` that delete or open files | Removed. GNOME Files is used | VM |
| 20 | `shell=True` on user text | `aether/ai/aether-ai`, `aether/software-center/aether-software`, `aether/setup/aether-welcome` | "open X" ran X in a shell | No shell is used anywhere in the new code. The assistant prints answers and never runs them | Test |
| 21 | Copyrighted wallpapers | `branding/wallpapers/` (Hatsune Miku, Gojo, Reze, Pain and others) | Third-party character art in a GPL repository | Removed. Three original pairs are generated by `branding/generate.py` | Build |

## Medium

| # | Problem | Where | Fix | Verification |
|---|---|---|---|---|
| 22 | Conflicting desktops: Hyprland, Waybar, Wofi, Rofi, Dunst, SwayNC, SDDM and GNOME configured together (122 files) | `configs/`, `desktop/`, `iso-overlay/` | GNOME only. Others were removed, not disabled | VM |
| 23 | Seven Tauri apps, each a full web engine, and none could be built reproducibly (no lock files) | `aether/*/src-tauri`, `package.json` | Two native GTK 4 apps plus the installer, sharing code, with a committed `Cargo.lock` | VM |
| 24 | Power daemon polled every 5 s forever and forced "performance" when plugged in | `aether/battery/src/main.rs` | Event driven: UPower signals and a kernel pressure trigger. A 30 s temperature check runs only in the Performance profile | Test for the decisions, VM for the service running. Not yet measured on battery power |
| 25 | CPU governor fixed to `performance` | `build/aetheros.ks` step 9 | power-profiles-daemon chosen by profile, stepped down when hot | Test for the decisions. A virtual CPU has no power states, so not exercised in the VM |
| 26 | Service names in Rust, polkit and D-Bus did not match (`com.aetheros.*`, `org.aetheros.*`) and no D-Bus policy was shipped, so services could not own their names | `aether/*/src/main.rs`, `configs/polkit/` | One name, `org.aetheros.Engine1`, with policy, activation file and actions | VM |
| 27 | Unverified kernel tweaks (`vm.swappiness=10` against zram, dirty ratios) | `configs/kernel/99-aether-performance.conf` | Only documented security settings and per-profile swappiness remain | VM |
| 28 | `aether` CLI used undefined `c_blue` and `c_purple`, which abort under `set -u` | `aether/bin/aether` | Rewritten in Rust | VM |
| 29 | Same files kept in two places (`aether/bin` and `iso-overlay`, two identical kickstarts, wallpapers twice) | whole tree | One source for each file | Build |
| 30 | "Software Center" was a fixed list with fixed "installed" flags | `aether/software-center/src-tauri/src/main.rs` | GNOME Software for applications; live package data in Aether Control | VM |
| 31 | `sudo` echoed the length of passwords | `configs/sudoers.d/01-pwfeedback` | Removed | VM |
| 32 | Setup finished by rebooting without warning | `aether/bin/aether-finalize-setup` | Welcome never restarts the computer | VM |
| 33 | No documentation or tests | `docs/`, `testing/` (placeholders only) | Written, along with unit, integration and VM tests | Test |

## Found and fixed while testing 2.0

These were faults in the new system, caught by the virtual machine tests before release.

| Problem | Fix |
|---|---|
| An encrypted installation never asked for its passphrase and could not start | GRUB ignored `/etc/default/grub.d`. It is now read, and the installer refuses to finish if the boot menu cannot unlock the disk |
| Installing with encryption reported an error at the last step | Background services kept a copy of the mounted disk. The installer now mounts it where only it can see it |
| Console showed empty boxes instead of text | The font files were readable by the administrator only. `aether-build verify --deep` now checks for this |
| No splash screen at start-up, and no AMD processor microcode | Both are now in the start-up image, and tested |
| The screen turned off during installation | The installer keeps the computer awake |
| GNOME Shell did not start | A missing introspection package was added |
| Network printers were never found, and PDF files could not be printed (2.0) | CUPS now uses Avahi, with PDF filters and Ghostscript. Tested with a simulated printer |
| Wi-Fi hotspots and containers were blocked by the firewall (2.0) | Rules for both, and the missing dnsmasq package |
| No PDF viewer (2.0) | GNOME's Papers is included |
| Keys on Samsung, LG, Sony and Surface laptops, rotation sensors, several Wi-Fi cards and game controllers had no driver (2.0) | About 90 kernel options added. Not tested on that hardware |
| Under Secure Boot the start-up menu was unreadable (found before 2.1) | The font is inside the signed loader |
