---
title: First boot
summary: Start from USB, and what happens after installing
group: Getting started
order: 3
---
## Start from the USB drive

1. Turn **Secure Boot off** in the firmware settings. Microsoft has not signed the start-up files. You can turn it back on after installing.
2. Choose the USB drive in the start-up menu. The key is often F12, F9 or Esc.
3. Choose *Start BlackBox OS (try or install)*. If the screen stays black, restart and choose *Start with basic graphics*.

The desktop runs from the USB drive and changes nothing on the computer.

## Test your hardware

Before you install, check Wi-Fi, sound, the touchpad, brightness and suspend. These have not been tested on physical computers, so your result is useful. Please [report it](/support).

## After installing

There is no default account or password: you sign in with the account you made in the installer. If you chose encryption, the computer asks for the passphrase at each start. A forgotten passphrase cannot be recovered.

## Turn Secure Boot back on

```bash
sudo blackbox secureboot setup
```

The full steps are in [Security](/docs/security).
