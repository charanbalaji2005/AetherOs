#!/usr/bin/env bash
# Upload a signed repository to a GitHub release.  usage: publish-github.sh <owner/name> [repo folder] [release]
set -euo pipefail
TOP=$(cd "$(dirname "$0")/.." && pwd); GH=${1:?usage: publish-github.sh <owner/name> [folder] [release]}; DIR=${2:-${AETHER_WORK:-$TOP/out}/repo}; TAG=${3:-repo}
cd "$DIR"; [ -f index.json ] && [ -f index.json.sig ] || { echo "$DIR is not a signed repository; run build/mkrepo.sh first" >&2; exit 1; }
if bad=$(printf '%s\n' *.apkg | grep -vE '^[A-Za-z0-9._-]+$'); then echo "GitHub would rename: $bad" >&2; exit 1; fi
n=$(printf '%s\n' *.apkg | wc -l); [ "$n" -le 998 ] || { echo "$n packages; a GitHub release holds 1000 files" >&2; exit 1; }
gh release view "$TAG" -R "$GH" >/dev/null 2>&1 || gh release create "$TAG" -R "$GH" --latest=false --title "Package repository" --notes "Packages for AetherOS computers. Installed automatically; there is nothing to download here by hand."
have=$(gh release view "$TAG" -R "$GH" --json assets --jq '.assets[] | "\(.name) \(.size)"')
# Packages first, the signed list last: a computer never sees a list that names a missing file.
for f in *.apkg; do grep -qxF "$f $(stat -c %s "$f")" <<<"$have" && continue; echo "uploading $f"; gh release upload "$TAG" "$f" -R "$GH" --clobber; done
gh release upload "$TAG" index.json index.json.sig -R "$GH" --clobber
# Then remove packages the new list no longer mentions.
while read -r f _; do case $f in *.apkg) [ -e "$f" ] || { echo "removing $f"; gh release delete-asset "$TAG" "$f" -R "$GH" --yes </dev/null; };; esac; done <<<"$have"
echo "https://github.com/$GH/releases/download/$TAG is up to date."
