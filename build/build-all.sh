#!/usr/bin/env bash
# Build every package from source.  Needs root, about 60 GB of disk and 8 GB of RAM.
set -euo pipefail
TOP=$(cd "$(dirname "$0")/.." && pwd); WORK=${BLACKBOX_WORK:-$TOP/out}
[ "$(id -u)" = 0 ] || { echo "run as root" >&2; exit 1; }
miss=; for t in gcc g++ cargo cbindgen patchelf rsync gperf flex bison gawk m4 msgfmt xgettext xsltproc meson ninja readelf zstd curl python3; do command -v $t >/dev/null || miss="$miss $t"; done
[ -z "$miss" ] || { echo "missing on this computer:$miss (see docs/BUILDING.md)" >&2; exit 1; }
"$TOP/build/blackbox-build" fetch
"$TOP/build/seed.sh" "$WORK/buildroot"
"$TOP/build/seed-mesa-clc.sh" "$WORK/buildroot" "$(ls "$WORK"/sources/mesa_*.tar.xz)"
"$TOP/build/blackbox-build" build -w "${WORKERS:-2}"
"$TOP/build/blackbox-build" verify
