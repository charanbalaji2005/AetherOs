---
title: Performance profiles
summary: What Lite, Balanced and Performance change
group: System
order: 6
---
A service called `blackboxd` picks the highest profile the hardware can sustain. You can [try its rules](/performance) on this site.

## The three profiles

| | Lite | Balanced | Performance |
|---|---|---|---|
| Intended for | 4 to 8 GB | 8 to 16 GB | 16 GB and up |
| Power profile | power-saver | balanced | performance |
| Compressed swap | 100% of memory | 50% | 25% |
| Animations | off | on | on |
| Background work | low priority | medium | normal |

Compressed swap is never larger than 8 GB.

## Choose one

```bash
blackbox profile               # what is chosen, what is in force, and why
blackbox profile performance
blackbox profile auto          # let the system decide again
```

The Power Mode switch in GNOME's Quick Settings does the same. Your choice overrides everything except overheating.

## How automatic mode reacts

- On battery, Performance becomes Balanced.
- At 20% charge or less, it uses Lite.
- At 90 °C it steps down one profile, and returns once the processor has cooled to 75 °C.

## Change the limits

Copy the defaults, then edit your copy:

```bash
sudo mkdir -p /etc/blackbox
sudo cp /usr/share/blackbox/defaults/performance.toml /etc/blackbox/
```

```toml
mode = "auto"
hot_celsius = 90.0
cool_celsius = 75.0
low_battery_percent = 20
```

To change what a profile does, copy its file from `/usr/share/blackbox/profiles/` to `/etc/blackbox/profiles.d/`.
