#!/usr/bin/env bash
# Look for programs and libraries in an unpacked image whose own libraries are missing.  usage: check-image.sh [image root]
R=${1:-$(cd "$(dirname "$0")/.." && pwd)/out/image/desktop/root}
bad=$(chroot "$R" /bin/bash -c 'export PATH=/usr/bin; for f in /usr/bin/* $(find /usr/lib -name "*.so*" -type f); do [ -L "$f" ] && continue
  n=$(ldd "$f" 2>/dev/null | sed -n "s/^[[:space:]]*\\([^ ]*\\) => not found/\\1/p" | sort -u); [ -z "$n" ] || echo "$f needs" $n; done' |
  grep -vE '^/usr/lib/(floorp|gnome-software/plugins-[0-9]+|systemd)/')  # loaded by programs that already have those libraries
[ -z "$bad" ] && echo "Every program has its libraries." || { echo "$bad"; exit 1; }
