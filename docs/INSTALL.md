# Installing AetherOS

## What you need

- A 64-bit Intel or AMD computer with 4 GB of memory or more
- A disk, or unused space on one, of at least 20 GB
- A USB drive of 2 GB or more, which will be erased
- A backup of anything you want to keep

Read [STATUS.md](STATUS.md) first. AetherOS has been tested in virtual machines, not on physical computers. Try the live session on your own hardware before installing.

## Make the USB drive

On Linux:

```bash
sha256sum -c AetherOS-2.1-beta1-x86_64.iso.sha256
lsblk                                   # find the USB drive, for example /dev/sdb
sudo dd if=AetherOS-2.1-beta1-x86_64.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

On Windows or macOS use balenaEtcher, or Rufus in *DD image* mode.

## Start from it

1. Turn **Secure Boot off** in the firmware settings. The start-up files are not signed by Microsoft. You can turn it back on after installing; see *Secure Boot* below.
2. Choose the USB drive in the start-up menu (often F12, F9 or Esc).
3. Choose *Try or install AetherOS*. If the screen stays black, use *basic graphics*.

The desktop runs from the USB drive and changes nothing on the computer. Check Wi-Fi, sound, the touchpad, brightness and suspend before you install.

## Install

The installer opens by itself. It asks for language, keyboard, time zone, disk, encryption and your account, then shows a summary. **Nothing is written until you confirm on that last page.**

| Choice | What happens |
|---|---|
| Erase a disk | Everything on that disk is deleted. You confirm it a second time, by name |
| Install beside another system | Offered on UEFI computers when a disk has 20 GB or more of *unpartitioned* space. Existing partitions are not changed |

To keep Windows, first shrink its partition with Windows Disk Management, turn off Fast Startup, and suspend BitLocker. The installer never resizes partitions. Windows then appears in the start-up menu.

**File system.** Btrfs is recommended because it allows snapshots. ext4 works, but without going back after a bad update (`aether undo` still works).

**Encryption** uses LUKS2. You type the passphrase each time the computer starts. If you forget it, the data cannot be recovered. With *Install beside*, only the AetherOS partition is encrypted.

There is no default account or password.

## First login

Welcome opens once and offers appearance, performance, applications and developer tools. Every page can be skipped. Open it again from the applications list.

## Secure Boot

AetherOS can sign its start-up files with keys made on your own computer:

```bash
sudo aether secureboot setup
```

If the firmware already has a manufacturer's keys, the command signs everything and then asks you to do one thing only you can do: restart into the firmware settings, choose *Reset to Setup Mode* (some call it *Clear keys*), start AetherOS and run the command again. Restart, turn Secure Boot on if it is not on by itself, and check with `aether secureboot`.

New kernels are signed automatically. Microsoft's certificates are added beside yours, so Windows and graphics cards keep working. If you use BitLocker, suspend it first: changing keys makes Windows ask for the recovery key.

This protects the boot loader and kernel. It does not cover the initramfs, so use disk encryption as well if someone else can reach the computer.

To go back: turn Secure Boot off in the firmware, then run `sudo aether secureboot off`.

## NVIDIA cards

RTX and GTX 16 series cards or newer can use NVIDIA's own driver, which also runs CUDA programs:

```bash
sudo aether install nvidia-driver
```

Restart afterwards. If the screen stays black, choose a snapshot from before the change in the start-up menu. Older cards use the open nouveau driver.

## Updating from 2.0

`aether upgrade` brings the new kernel and programs, but does not add the new optional parts or turn on new services. Afterwards run:

```bash
sudo aether install papers iio-sensor-proxy switcheroo-control exfatprogs dnsmasq networkmanager-openvpn mandoc shim sbsigntools
sudo systemctl enable --now avahi-daemon iio-sensor-proxy switcheroo-control
sudo usermod --add-subuids 100000-165535 --add-subgids 100000-165535 "$USER"   # for containers
```

## If something goes wrong

| Problem | Try |
|---|---|
| An update broke something | Aether Control → Recovery → go back, or `aether undo` |
| The computer does not reach the login screen | In the start-up menu open *AetherOS snapshots* and pick one from before the problem. It starts read-only. Then run `aether snapshot list` and `aether snapshot rollback <id>` |
| The start-up menu is missing | Start from the USB drive, or choose AetherOS in the firmware's own menu |
| Something else | `aether doctor`, then GNOME Logs |

A rollback replaces the system, not your home folder. For your own files, `sudo aether snapshot home create` keeps the current versions, and you can copy older ones from `/.snapshots`. Snapshots are on the same disk, so they are not a backup.

## Without the graphical installer

`aether-install` reads its settings as JSON on standard input. `aether-install --list-disks` prints the disks it can use, and `testing/test_image.py` has working examples of the settings.

## In a virtual machine

The same ISO works for virtual machines and USB drives. Give the machine 4 GB of memory, 2 processors and a 30 GB disk.

**VMware Workstation or Player.** Create a new machine, choose *I will install the operating system later*, then *Linux* and *Other Linux 6.x kernel 64-bit*. For the disk type choose **NVMe** (or SATA). The older *LSI Logic* type is not supported yet. In *Hardware → CD/DVD* pick the ISO. Under *Options → Advanced* choose *UEFI* and leave Secure Boot off. If the screen stays black, choose *basic graphics* in the start-up menu, or turn *Accelerate 3D graphics* off.

**VirtualBox.** Type *Linux*, version *Other Linux (64-bit)*. Turn on *EFI*, leave Secure Boot off, and use the *VMSVGA* graphics controller.

**QEMU.**

```bash
testing/run.sh AetherOS-2.1-beta1-x86_64.iso disk.qcow2     # try and install
testing/run.sh "" disk.qcow2                                # start the installed system
```

VMware's and VirtualBox's guest tools are not included, so there is no shared clipboard and the screen size is set in Settings → Displays.
