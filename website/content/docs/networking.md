---
title: Networking
summary: Wi-Fi, VPN, hotspots and printers
group: System
order: 8
---
NetworkManager handles connections, and GNOME Settings is where you change them.

## VPN

WireGuard and OpenVPN are supported. To import an OpenVPN file, open Settings → Network and add a VPN from a file.

## Share a connection

You can turn on a hotspot in Settings. The firewall opens what it needs. This was tested in a virtual machine, not with a real Wi-Fi card.

## Printers

Network printers that support AirPrint or IPP Everywhere are found by themselves. Older printers that need a driver from their maker may not work.

## What connects by itself

| Request | Where | Turn it off |
|---|---|---|
| Is the internet working? | `nmcheck.gnome.org` | Settings → Privacy → Connectivity |
| Set the clock | `time.cloudflare.com` | Settings → Date & Time |
| Look for updates | The package repository | `check_updates` in `blackbox.toml` |

The first-run Flathub setup is the only other automatic request. Diagnostics are off, and no server exists to receive them.
