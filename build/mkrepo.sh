#!/usr/bin/env bash
# Collect built packages into a signed repository.  usage: mkrepo.sh <key> [outdir]
set -euo pipefail
TOP=$(cd "$(dirname "$0")/.." && pwd); WORK=${AETHER_WORK:-$TOP/out}; KEY=${1:?usage: mkrepo.sh <secret key> [outdir]}; OUT=${2:-$WORK/repo}
PKG=${AETHER_PKG:-$TOP/aether/target/release/aether-pkg}
mkdir -p "$OUT"
internal=$(grep -lE '^internal = true' "$TOP"/packages/recipes/*.toml | xargs -n1 basename | sed 's/\.toml$//')
declare -A want
for s in "$WORK"/packages/.*.stamp; do n=$(basename "$s" .stamp); n=${n#.}; grep -qx "$n" <<<"$internal" && continue
  [ -f "$TOP/packages/recipes/$n.toml" ] || continue
  while read -r f; do want[$f]=1; ln -f "$WORK/packages/$f" "$OUT/$f" 2>/dev/null || cp -u "$WORK/packages/$f" "$OUT/$f"; done < <(python3 -c 'import json,sys; print("\n".join(json.load(open(sys.argv[1]))["files"]))' "$s"); done
for f in "$OUT"/*.apkg; do [ -n "${want[$(basename "$f")]:-}" ] || rm -f "$f"; done
"$PKG" publish "$OUT" "$KEY"
