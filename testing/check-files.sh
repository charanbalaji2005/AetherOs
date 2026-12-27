#!/usr/bin/env bash
# Static checks for everything that is not Rust.
set -euo pipefail
cd "$(dirname "$0")/.."; bad=0; R=configs/root
ok() { printf 'ok   %s\n' "$1"; }; no() { printf 'FAIL %s\n' "$1"; bad=1; }
have() { command -v "$1" >/dev/null; }
for f in build/*.sh testing/*.sh $R/usr/lib/aether/kernel-hook $R/etc/profile $R/etc/bash.bashrc; do bash -n "$f" && ok "$f" || no "$f"; done
for f in $R/etc/grub.d/*; do sh -n "$f" && ok "$f" || no "$f"; done
if have shellcheck; then shellcheck -S error -s bash build/*.sh $R/usr/lib/aether/kernel-hook && ok "shellcheck" || no "shellcheck"; fi
python3 - <<'P' && ok "TOML, JSON and Python" || no "TOML, JSON and Python"
import ast, pathlib, tomllib
for p in [*pathlib.Path("packages/recipes").glob("*.toml"), *pathlib.Path("configs/root/usr/share/aether").rglob("*.toml")]: tomllib.loads(p.read_text())
for p in ["build/aether-build", *map(str, pathlib.Path("testing").glob("*.py")), "branding/generate.py"]: ast.parse(open(p).read(), p)
P
if have desktop-file-validate; then for f in $R/usr/share/applications/*.desktop; do desktop-file-validate "$f" && ok "$f" || no "$f"; done; fi
if have xmllint; then for f in $R/usr/share/polkit-1/actions/*.policy $R/usr/share/dbus-1/system.d/*.conf $R/usr/share/gnome-background-properties/*.xml; do xmllint --noout --nonet "$f" && ok "$f" || no "$f"; done; fi
if have nft && [ "$(id -u)" = 0 ] && nft list ruleset >/dev/null 2>&1; then T=$(mktemp); sed "s,/etc/nftables.d,$PWD/$R/etc/nftables.d," $R/etc/nftables.conf > "$T"; nft -c -f "$T" && ok "firewall rules" || no "firewall rules"; rm -f "$T"; fi
# seed.sh may skip host tools that are absent; nothing else may ignore a failure
# except clean-up of mounts and filtering of messages.
if grep -nE '\|\| *true' build/mk*.sh build/build-all.sh | grep -vE 'mountpoint|grep -v|head -1'; then no "suppressed errors in build scripts"; else ok "no suppressed errors"; fi
if grep -rlEiw 'fedora|dnf|rpmfusion|hyprland|sddm' configs build packages/recipes packages/sets aether/*/src 2>/dev/null | grep -vE 'gnome-online-accounts\.toml'; then no "leftover Fedora or Hyprland references"; else ok "no Fedora or Hyprland references"; fi
exit $bad
