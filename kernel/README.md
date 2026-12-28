# The BlackBox kernel

`uname -r` shows `6.18.40-blackbox`. It is the Linux long-term kernel 6.18.40 from kernel.org, unmodified, compiled with
BlackBox OS's own settings. `uname -s` stays `Linux`: programs, drivers and installers look at that word, and stop working
when it is different.

| Here | What it is |
| --- | --- |
| `blackbox.config` | Every setting that differs from the kernel's own x86-64 defaults. The build stops if one is lost. |
| `patches/` | Changes to the kernel's source. Empty now. A file here has to be named in the recipe to be applied. |
| `build-kernel.sh` | Builds only the kernel package (about an hour on two processor cores). |

The recipe is `packages/recipes/linux.toml` (package `linux`). A changed kernel needs a higher `release` number there, and the
two NVIDIA drivers have to be built again, which `build/blackbox-build build` does by itself.

## What normal users cannot see

| Hidden | How |
| --- | --- |
| Kernel messages, addresses, performance counters | `dmesg_restrict`, `kptr_restrict = 2`, `perf_event_paranoid = 3` |
| Symbols, modules, memory maps, timers, keys in `/proc` | readable by the administrator only (`tmpfiles.d/blackbox-kernel.conf`) |
| The settings the kernel was built with | `/proc/config.gz` does not exist |
| The kernel, its modules and start-up files on disk | `/boot` and `/usr/lib/modules` open only for the administrator |
| Kernel memory (`/proc/kcore`), replacing the running kernel (kexec) | not compiled in |

Settings: `configs/root/usr/lib/sysctl.d/60-blackbox.conf` and `configs/root/usr/lib/tmpfiles.d/blackbox-kernel.conf`.

## What this cannot do

An administrator (anyone who may use `sudo`) sees everything, and whoever has the ISO file can unpack it: the computer has to be
able to read the kernel to start it. Secure Boot and disk encryption protect against changes and theft; nothing hides an ISO's
contents from its owner. The kernel is also licensed under the GPL version 2, which requires giving its source and these
settings to everybody who receives the system. This folder and the address in the recipe do that.
