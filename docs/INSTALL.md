# Installing BlackBox OS

## What you need

- A 64-bit Intel or AMD computer with 4 GB of memory or more
- A disk, or unused space on one, of at least 20 GB
- A USB drive of 4 GB or more, which will be erased
- A backup of anything you want to keep

Read [STATUS.md](STATUS.md) first. BlackBox OS has been tested in virtual machines, not on physical computers. Try the live session on your own hardware before installing.

## Make the USB drive

On Linux:

```bash
sha256sum -c blackbox-os-1.0-x86_64.iso.sha256
lsblk                                   # find the USB drive, for example /dev/sdb
sudo dd if=blackbox-os-1.0-x86_64.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

On Windows or macOS use balenaEtcher, or Rufus in *DD image* mode.

## Start from it

1. Turn **Secure Boot off** in the firmware settings. The start-up files are not signed by Microsoft. You can turn it back on after installing; see *Secure Boot* below.
2. Choose the USB drive in the start-up menu (often F12, F9 or Esc).
3. Choose *Start BlackBox OS*. If the screen stays black, use *Start with basic graphics*.

The desktop runs from the USB drive and changes nothing on the computer. Check Wi-Fi, sound, the touchpad, brightness and suspend before you install.

## Install

The installer opens by itself. It asks for language, keyboard, time zone, disk, encryption and your account, then shows a summary. **Nothing is written until you confirm on that last page.**

| Choice | What happens |
|---|---|
| Erase a disk | Everything on that disk is deleted. You confirm it a second time, by name |
| Install beside another system | Offered on UEFI computers when a disk has 20 GB or more of *unpartitioned* space. Existing partitions are not changed |
| Make room beside Windows | Offered on UEFI computers with a Windows (NTFS) partition that has enough free space. The installer makes that partition smaller, keeps its files, and uses the space it gave up |

**Before you make room beside Windows:** back up your files, turn off Fast Startup, shut Windows down fully and suspend BitLocker. The installer refuses a hibernated, damaged or encrypted Windows partition, rehearses the change first, and saves the old partition table in `/var/log/blackbox`. You can also shrink the partition yourself in Windows Disk Management and choose *Install beside another system*.

For other changes to partitions, open **Disks** in the live session before you install. `parted`, `testdisk`, `ddrescue`, `smartctl` and `nvme` are there too.

**File system.** Btrfs is recommended because it allows snapshots. ext4 works, but without going back after a bad update (`blackbox undo` still works).

**Encryption** uses LUKS2. You type the passphrase each time the computer starts. If you forget it, the data cannot be recovered. With *Install beside*, only the BlackBox OS partition is encrypted.

There is no default account or password.

## First login

Welcome opens once and offers appearance, performance, applications and developer tools. Every page can be skipped. Open it again from the applications list.

## Secure Boot

BlackBox OS can sign its start-up files with keys made on your own computer:

```bash
sudo blackbox secureboot setup
```

If the firmware already has a manufacturer's keys, the command signs everything and then asks you to do one thing only you can do: restart into the firmware settings, choose *Reset to Setup Mode* (some call it *Clear keys*), start BlackBox OS and run the command again. Restart, turn Secure Boot on if it is not on by itself, and check with `blackbox secureboot`.

New kernels are signed automatically. Microsoft's certificates are added beside yours, so Windows and graphics cards keep working. If you use BitLocker, suspend it first: changing keys makes Windows ask for the recovery key.

This protects the boot loader and kernel. It does not cover the initramfs, so use disk encryption as well if someone else can reach the computer.

To go back: turn Secure Boot off in the firmware, then run `sudo blackbox secureboot off`.

## NVIDIA cards

RTX and GTX 16 series cards or newer can use NVIDIA's own driver, which also runs CUDA programs:

```bash
sudo blackbox install nvidia-driver
```

Restart afterwards. If the screen stays black, choose a snapshot from before the change in the start-up menu. Cards older than GTX 750 use the open nouveau driver.

GTX 750 to GTX 10 and Volta cards need the older driver: `sudo blackbox install nvidia-driver-580`. BlackBox Drivers suggests the right one.

## If something goes wrong

| Problem | Try |
|---|---|
| An update broke something | BlackBox Settings → Recovery → go back, or `blackbox undo` |
| The computer does not reach the login screen | In the start-up menu open *BlackBox OS snapshots* and pick one from before the problem. It starts read-only. Then run `blackbox snapshot list` and `blackbox snapshot rollback <id>` |
| The start-up menu is missing | Start from the USB drive, or choose BlackBox OS in the firmware's own menu |
| Something else | `blackbox doctor`, then GNOME Logs |

A rollback replaces the system, not your home folder. For your own files, `sudo blackbox snapshot home create` keeps the current versions, and you can copy older ones from `/.snapshots`. Snapshots are on the same disk, so they are not a backup.

## Without the graphical installer

`blackbox-install` reads its settings as JSON on standard input. `blackbox-install --list-disks` prints the disks it can use, and `testing/test_image.py` has working examples of the settings.

## In a virtual machine

The same ISO works for virtual machines and USB drives. Give the machine 4 GB of memory, 2 processors and a 30 GB disk.

**VMware Workstation or Player.** Create a new machine, choose *I will install the operating system later*, then *Linux* and *Other Linux 6.x kernel 64-bit*. Any disk type works: NVMe, SATA, or LSI Logic. In *Hardware → CD/DVD* pick the ISO. Under *Options → Advanced* choose *UEFI* and leave Secure Boot off. If the screen stays black, choose *Start with basic graphics* in the start-up menu, or turn *Accelerate 3D graphics* off.

**VirtualBox.** Type *Linux*, version *Other Linux (64-bit)*. Turn on *EFI*, leave Secure Boot off, and use the *VMSVGA* graphics controller.

**QEMU.**

```bash
testing/run.sh blackbox-os-1.0-x86_64.iso disk.qcow2     # try and install
testing/run.sh "" disk.qcow2                                # start the installed system
```

The desktop follows the size of the VMware or VirtualBox window, also in full screen. In VirtualBox keep the graphics controller on **VMSVGA** or **VBoxSVGA**. There is no shared clipboard.

**If a VirtualBox machine is slow or its sound breaks up on Windows:** look for a green turtle in the bottom bar of its window. It means that Windows Hyper-V holds the processor and VirtualBox runs in its slow mode. Turning off *Memory integrity*, *Virtual Machine Platform* and *Hyper-V* in Windows brings full speed back, but WSL 2 and Docker Desktop need them. In the machine's settings choose *Intel HD Audio* for sound, and try *Enable 3D Acceleration*.

## The source code

The whole project travels with the system: in the folder `source` on the ISO, and in `/usr/share/blackbox/source` on an installed disk.
