#!/usr/bin/env bash
# Collect built packages into a signed repository.  usage: mkrepo.sh <key> [outdir]
set -euo pipefail
TOP=$(cd "$(dirname "$0")/.." && pwd); WORK=${BLACKBOX_WORK:-$TOP/out}; KEY=${1:?usage: mkrepo.sh <secret key> [outdir]}; OUT=${2:-$WORK/repo}
PKG=${BLACKBOX_PKG:-$TOP/blackbox/target/release/blackbox-pkg}
mkdir -p "$OUT"
internal=$(grep -lE '^internal = true' "$TOP"/packages/recipes/*.toml | xargs -n1 basename | sed 's/\.toml$//')
declare -A want
for s in "$WORK"/packages/.*.stamp; do n=$(basename "$s" .stamp); n=${n#.}; grep -qx "$n" <<<"$internal" && continue
  [ -f "$TOP/packages/recipes/$n.toml" ] || continue
  while read -r f; do want[$f]=1; ln -f "$WORK/packages/$f" "$OUT/$f" 2>/dev/null || cp -u "$WORK/packages/$f" "$OUT/$f"; done < <(python3 -c 'import json,sys; print("\n".join(json.load(open(sys.argv[1]))["files"]))' "$s"); done
for f in "$OUT"/*.apkg; do [ -n "${want[$(basename "$f")]:-}" ] || rm -f "$f"; done
"$PKG" publish "$OUT" "$KEY"
# The same packages for GitHub, which holds at most 1000 files in one release: development files and documentation
# (-dev, -doc) go into a second repository, blackbox-extras. Hard links, so this takes no space.
for part in packages packages-extras; do
  O="$OUT-online/$part"; mkdir -p "$O"; for f in "$O"/*.apkg; do [ -e "$OUT/$(basename "$f")" ] || rm -f "$f"; done
  for f in "$OUT"/*.apkg; do b=$(basename "$f"); case $b in *-dev-[0-9]*|*-doc-[0-9]*) p=packages-extras;; *) p=packages;; esac; [ $p != $part ] || ln -f "$f" "$O/$b" 2>/dev/null || cp -u "$f" "$O/$b"; done
  "$PKG" publish "$O" "$KEY"
done
