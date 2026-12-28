#!/usr/bin/env bash
# Create the temporary /seed toolchain inside the BlackBox OS build root.
#
# Every distribution is bootstrapped with a compiler from somewhere. BlackBox OS
# copies the *host's* tools to /seed, relinked so they use BlackBox OS's own glibc,
# and exposes them through symlinks in /usr/bin. Each symlink is replaced as the
# matching BlackBox OS package is built. /seed is never packaged: `blackbox-build
# verify` fails if any package refers to it.
set -euo pipefail
ROOT=${1:?usage: seed.sh <buildroot>}
SEED=$ROOT/seed
[ -e "$SEED/.done" ] && { echo "seed: already present"; exit 0; }
mkdir -p "$SEED"/{bin,lib,libexec} "$ROOT"/usr/{bin,lib,include,share} \
         "$ROOT"/{etc,var,tmp,dev,proc,sys,run,build,root}
chmod 1777 "$ROOT/tmp"
for l in bin sbin; do [ -L "$ROOT/$l" ] || ln -s usr/bin "$ROOT/$l"; done
for l in lib lib64; do [ -L "$ROOT/$l" ] || ln -s usr/lib "$ROOT/$l"; done
ln -sfn bin "$ROOT/usr/sbin"; ln -sfn lib "$ROOT/usr/lib64"

# C library pieces must come from BlackBox OS, never from the host.
is_libc() { case "$(basename "$1")" in
  libc.so.*|libm.so.*|libpthread.so.*|libdl.so.*|librt.so.*|libresolv.so.*|\
  libutil.so.*|libmvec.so.*|libnss_*|ld-linux*|libanl.so.*) return 0;; esac; return 1; }
add_libs() { ldd "$1" 2>/dev/null | awk '/=> \//{print $3}' | while read -r l; do
    is_libc "$l" && continue
    b=$(basename "$l"); [ -e "$SEED/lib/$b" ] || { cp -L "$l" "$SEED/lib/$b"; chmod u+w "$SEED/lib/$b"
      patchelf --set-rpath /seed/lib "$SEED/lib/$b" 2>/dev/null || true; }
  done; }
add_bin() { # <host path> [dest]
  local d=${2:-$SEED/bin/$(basename "$1")}
  mkdir -p "$(dirname "$d")"; cp -L "$1" "$d"; chmod u+w "$d"
  if file -b "$d" | grep -q '^ELF.*dynamic'; then patchelf --set-rpath /seed/lib "$d"; add_libs "$1"; fi; }

COREUTILS='[ arch b2sum base32 base64 basename cat chcon chgrp chmod chown chroot cksum comm cp csplit cut date dd df dir dircolors dirname du echo env expand expr factor false fmt fold groups head hostid id install join link ln logname ls md5sum mkdir mkfifo mknod mktemp mv nice nl nohup nproc numfmt od paste pathchk pr printenv printf ptx pwd readlink realpath rm rmdir seq sha1sum sha224sum sha256sum sha384sum sha512sum shred shuf sleep sort split stat stdbuf stty sum sync tac tail tee test timeout touch tr true truncate tsort tty uname unexpand uniq unlink wc who whoami yes'
TOOLS='bash sed grep egrep fgrep gawk find xargs diff cmp tar gzip gunzip zcat bzip2 bunzip2 xz unxz xzcat zstd make m4 patch file bc which cpio rsync hostname msgfmt xgettext msgmerge msginit msgcat msgconv msgattrib gettext ngettext envsubst flex bison ninja perl gperf xsltproc xmllint gettextize itstool rev column getopt flock mold git openssl'
for t in $COREUTILS $TOOLS; do p=$(command -v "$t" 2>/dev/null || true)
  [ -x "/usr/bin/$t" ] && p=/usr/bin/$t
  [ -n "$p" ] && [ -f "$p" ] && add_bin "$p"; done
ln -sf bash "$SEED/bin/sh"; ln -sf gawk "$SEED/bin/awk"; ln -sf flex "$SEED/bin/lex"
cp -r /usr/share/bison "$SEED/bison-data"

# Compiler. GCC locates its parts relative to its own binary, so it relocates.
V=$(gcc -dumpversion | cut -d. -f1); T=$(gcc -dumpmachine)
mkdir -p "$SEED/lib/gcc/$T" "$SEED/libexec/gcc/$T"
cp -a "/usr/lib/gcc/$T/$V" "$SEED/lib/gcc/$T/"; cp -a "/usr/libexec/gcc/$T/$V" "$SEED/libexec/gcc/$T/"
find "$SEED/lib/gcc/$T" -xtype l -delete
cp -L "/usr/lib/$T/libstdc++.so.6" "/usr/lib/$T/libgcc_s.so.1" "$SEED/lib/"
for so in libstdc++ libgcc_s; do rm -f "$SEED/lib/gcc/$T/$V/$so.so"; done
ln -sf ../../../libstdc++.so.6 "$SEED/lib/gcc/$T/$V/libstdc++.so"
printf 'GROUP ( /seed/lib/libgcc_s.so.1 -lgcc )\n' > "$SEED/lib/gcc/$T/$V/libgcc_s.so"
for b in cc1 cc1plus collect2 lto1 lto-wrapper; do f="$SEED/libexec/gcc/$T/$V/$b"
  [ -f "$f" ] && { add_libs "$f"; patchelf --set-rpath /seed/lib "$f"; }; done
cp -r "/usr/include/c++" "$SEED/include-cxx"
for b in gcc g++ cpp gcc-ar gcc-nm gcc-ranlib; do add_bin "$(readlink -f "/usr/bin/$b")" "$SEED/bin/$b"; done
ln -sf gcc "$SEED/bin/cc"; ln -sf g++ "$SEED/bin/c++"
for b in ld.bfd as ar ranlib nm objcopy objdump strip readelf addr2line strings; do add_bin "$(readlink -f "/usr/bin/$b")" "$SEED/bin/$b"; done
ln -sf ld.bfd "$SEED/bin/ld"
mkdir -p "$SEED/include"; ln -sfn ../include-cxx "$SEED/include/c++"
mkdir -p "$SEED/include/$T"; cp -r "/usr/include/$T/c++" "$SEED/include/$T/c++"

# Perl and Python need their libraries.
mkdir -p "$SEED/perl"
for d in /usr/share/perl/5.* /usr/lib/$T/perl/5.* /usr/lib/$T/perl-base /usr/share/perl5; do [ -d "$d" ] && cp -rL "$d/." "$SEED/perl/" 2>/dev/null || true; done
PY=$(python3 -c 'import sys;print(sys.base_prefix)'); PV=$(python3 -c 'import sys;print("%d.%d"%sys.version_info[:2])')
mkdir -p "$SEED/py/bin" "$SEED/py/lib"; add_bin "$PY/bin/python$PV" "$SEED/py/bin/python$PV"
rsync -a --exclude site-packages --exclude test --exclude __pycache__ "$PY/lib/python$PV" "$SEED/py/lib/"
for so in "$SEED/py/lib/python$PV"/lib-dynload/*.so; do add_libs "$so"; patchelf --set-rpath /seed/lib "$so"; done
[ -e "$PY/lib/libpython$PV.so.1.0" ] && cp -L "$PY/lib/libpython$PV.so.1.0" "$SEED/lib/"
printf '#!/bin/sh\nexec /seed/py/bin/python%s "$@"\n' "$PV" > "$SEED/bin/python3"; chmod +x "$SEED/bin/python3"

# Rust (build tool only; BlackBox OS links its output with its own GCC and glibc).
RUST=$(rustc --print sysroot); mkdir -p "$SEED/rust"; cp -a "$RUST/." "$SEED/rust/"
for f in "$SEED"/rust/bin/*; do file -b "$f" | grep -q '^ELF.*dynamic' && add_libs "$f"; done
rm -rf "$SEED/rust/share/doc"
# Go is written in Go, so the first compiler has to come from the host too.
GOROOT_HOST=$(go env GOROOT); mkdir -p "$SEED/go"; cp -a "$(readlink -f "$GOROOT_HOST")/." "$SEED/go/"; rm -rf "$SEED/go"/{test,doc,api}
[ -x "$HOME/.cargo/bin/cbindgen" ] && add_bin "$HOME/.cargo/bin/cbindgen"
[ -x "$HOME/.cargo/bin/bindgen" ] && add_bin "$HOME/.cargo/bin/bindgen"
[ -x "$HOME/.cargo/bin/cargo-cbuild" ] && for b in cbuild cinstall ctest capi; do add_bin "$HOME/.cargo/bin/cargo-$b"; done
mkdir -p "$SEED/ssl"; cp -L /etc/ssl/certs/ca-certificates.crt "$SEED/ssl/ca.crt"

# Info manuals are not shipped, so Texinfo is not needed: create empty outputs.
cat > "$SEED/bin/makeinfo" <<'STUB'
#!/bin/sh
case "$*" in *--version*) echo "texi2any (GNU texinfo) 7.2"; exit 0;; esac
while [ $# -gt 0 ]; do case $1 in -o) : > "$2"; shift;; --output=*) : > "${1#--output=}";; *.texi|*.texinfo|*.txi) b=${1##*/}; : > "${b%.*}.info";; esac; shift; done
STUB
chmod +x "$SEED/bin/makeinfo"

for f in "$SEED"/bin/*; do b=$(basename "$f"); [ -e "$ROOT/usr/bin/$b" ] || [ -L "$ROOT/usr/bin/$b" ] || ln -s "/seed/bin/$b" "$ROOT/usr/bin/$b"; done
for l in libstdc++.so.6 libgcc_s.so.1; do [ -e "$ROOT/usr/lib/$l" ] || ln -s "/seed/lib/$l" "$ROOT/usr/lib/$l"; done
printf 'root:x:0:0:root:/root:/bin/bash\nnobody:x:65534:65534:nobody:/:/usr/bin/nologin\n' > "$ROOT/etc/passwd"
printf 'root:x:0:\ntty:x:5:\nnogroup:x:65534:\n' > "$ROOT/etc/group"
touch "$SEED/.done"; du -sh "$SEED"
