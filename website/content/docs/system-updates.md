---
title: System updates
summary: Update, undo and go back
group: System
order: 4
---
> **Not live yet.** The online package repository has not been published. Until it is, `blackbox install` and `blackbox upgrade` report that the list could not be fetched. [System status](/status) shows the current state.

## Update

```bash
blackbox upgrade
```

You can also use BlackBox Settings → Updates. The system looks for updates once a day on mains power and never installs them by itself.

## Undo a package change

```bash
blackbox history
blackbox undo
```

`blackbox undo` goes back to the versions from before the last change. It works on both Btrfs and ext4.

## Go back to a snapshot

On Btrfs, the system saves a snapshot before each change and keeps the last ten.

```bash
blackbox snapshot list
sudo blackbox snapshot rollback 11
```

The snapshot is used from the next restart. Your home folder is not affected, and the replaced system is kept as a snapshot too.

## If the computer does not reach the login screen

1. In the start-up menu, open *BlackBox OS snapshots*.
2. Pick one from before the problem. It starts read-only.
3. Run `blackbox snapshot list`, then `sudo blackbox snapshot rollback` with its number.

## Update from 2.0

`blackbox upgrade` brings the new kernel and programs. It does not add the new optional parts or turn on new services, so run this afterwards:

```bash
sudo blackbox install papers iio-sensor-proxy switcheroo-control exfatprogs dnsmasq networkmanager-openvpn mandoc shim sbsigntools
sudo systemctl enable --now avahi-daemon iio-sensor-proxy switcheroo-control
sudo usermod --add-subuids 100000-165535 --add-subgids 100000-165535 "$USER"   # for containers
```
