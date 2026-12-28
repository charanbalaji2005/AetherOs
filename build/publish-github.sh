#!/usr/bin/env bash
# Give an update to every BlackBox OS computer: upload the signed repositories to GitHub releases.
#   publish-github.sh <owner/name> [folder made by mkrepo.sh, default out/repo-online]
# Needs the GitHub program "gh", signed in (gh auth login). Only packages that are new or changed are uploaded.
set -euo pipefail
TOP=$(cd "$(dirname "$0")/.." && pwd); GH=${1:?usage: publish-github.sh <owner/name> [folder]}; ONLINE=${2:-${BLACKBOX_WORK:-$TOP/out}/repo-online}
for TAG in packages packages-extras; do
  cd "$ONLINE/$TAG"; [ -f index.json ] && [ -f index.json.sig ] || { echo "$ONLINE/$TAG is not a signed repository; run build/mkrepo.sh first" >&2; exit 1; }
  if bad=$(printf '%s\n' *.apkg | grep -vE '^[A-Za-z0-9._-]+$'); then echo "GitHub would rename: $bad" >&2; exit 1; fi
  n=$(printf '%s\n' *.apkg | wc -l); [ "$n" -le 998 ] || { echo "$n packages in $TAG; a GitHub release holds 1000 files" >&2; exit 1; }
done
for TAG in packages-extras packages; do
  cd "$ONLINE/$TAG"
  gh release view "$TAG" -R "$GH" >/dev/null 2>&1 || gh release create "$TAG" -R "$GH" --latest=false --prerelease --title "Package repository ($TAG)" --notes "Packages for BlackBox OS computers. They are installed by \"sudo bpm upgrade\" and BlackBox Settings; there is nothing to download here by hand."
  have=$(gh release view "$TAG" -R "$GH" --json assets --jq '.assets[] | "\(.name) \(.size)"')
  # Packages first, the signed list last: a computer never sees a list that names a missing file.
  todo=(); for f in *.apkg; do grep -qxF "$f $(stat -c %s "$f")" <<<"$have" || todo+=("$f"); done
  echo "$TAG: ${#todo[@]} of $(printf '%s\n' *.apkg | wc -l) packages to upload"
  for ((i = 0; i < ${#todo[@]}; i += 20)); do gh release upload "$TAG" "${todo[@]:i:20}" -R "$GH" --clobber; echo "  $((i + 20 < ${#todo[@]} ? i + 20 : ${#todo[@]}))"; done
  gh release upload "$TAG" index.json index.json.sig -R "$GH" --clobber
  # Then remove packages the new list no longer mentions.
  while read -r f _; do case $f in *.apkg) [ -e "$f" ] || { echo "removing $f"; gh release delete-asset "$TAG" "$f" -R "$GH" --yes </dev/null; };; esac; done <<<"$have"
done
echo "Published. Computers get it with: sudo bpm upgrade"
