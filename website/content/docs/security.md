---
title: Security
summary: Secure Boot, encryption and home snapshots
group: System
order: 7
---
The firewall and AppArmor are on by default. BlackBox Settings → Security and Privacy shows their state. The [security page](/security) has the overview.

## Secure Boot

BlackBox OS can sign its start-up files with keys made on your own computer:

```bash
sudo blackbox secureboot setup
```

If the firmware already has a manufacturer's keys, the command signs everything and then asks you to do one step yourself:

1. Restart into the firmware settings and choose *Reset to Setup Mode*. Some computers call it *Clear keys*.
2. Start BlackBox OS and run the command again.
3. Restart, and turn Secure Boot on if it is not on by itself.
4. Check with `blackbox secureboot`.

New kernels are signed automatically. Microsoft's certificates are added beside yours, so Windows and graphics cards keep working. **If you use BitLocker, suspend it first.** Changing keys makes Windows ask for the recovery key.

This protects the boot loader and kernel. It does not cover the initramfs, so use disk encryption as well if someone else can reach the computer.

To go back, turn Secure Boot off in the firmware, then run `sudo blackbox secureboot off`.

## Disk encryption

Encryption uses LUKS2 and can only be chosen while installing. You type the passphrase each time the computer starts. If you forget it, the data cannot be recovered.

## Older versions of your files

```bash
sudo blackbox snapshot home create
```

You can then copy older versions from `/.snapshots`. They are on the same disk, so keep a separate backup.
