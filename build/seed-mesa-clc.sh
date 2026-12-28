#!/usr/bin/env bash
# Build Mesa's OpenCL-C shader compiler on the host and add it to /seed.
# Mesa needs it at build time to precompile kernels for Intel GPUs. Doing this
# here avoids compiling Clang inside BlackBox OS just to run it once.
# Host needs: clang, LLVM and libclc dev files, SPIRV-LLVM-Translator, meson >= 1.4, mako, pyyaml.
set -euo pipefail
ROOT=${1:?usage: seed-mesa-clc.sh <buildroot> <mesa source tarball>}; SRC=${2:?}
SEED=$ROOT/seed; [ -x "$SEED/bin/mesa_clc" ] && exit 0
B=${MESA_CLC_BUILD:-}
if [ -z "$B" ]; then
  T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; tar xf "$SRC" -C "$T" --strip-components 1; B=$T/b
  meson setup "$B" "$T" -Dgallium-drivers= -Dvulkan-drivers= -Dmesa-clc=enabled -Dinstall-mesa-clc=true \
    -Dprecomp-compiler=enabled -Dinstall-precomp-compiler=true -Dplatforms= -Dglx=disabled -Degl=disabled \
    -Dgbm=disabled -Dopengl=false -Dgles1=disabled -Dgles2=disabled -Dllvm=enabled -Dbuildtype=release
  ninja -C "$B" src/compiler/clc/mesa_clc src/compiler/spirv/vtn_bindgen2
fi
for f in "$B/src/compiler/clc/mesa_clc" "$B/src/compiler/spirv/vtn_bindgen2"; do
  n=$(basename "$f"); cp "$f" "$SEED/bin/$n"; patchelf --set-rpath /seed/lib "$SEED/bin/$n"
  ldd "$f" | awk '/=> \//{print $3}' | while read -r l; do b=$(basename "$l")
    case $b in libc.so.*|libm.so.*|ld-linux*|libpthread*|libdl*|librt*) continue;; esac
    [ -e "$SEED/lib/$b" ] || { cp -L "$l" "$SEED/lib/$b"; chmod u+w "$SEED/lib/$b"; patchelf --set-rpath /seed/lib "$SEED/lib/$b"; }; done
  [ -e "$ROOT/usr/bin/$n" ] || ln -s "/seed/bin/$n" "$ROOT/usr/bin/$n"
done
# Clang looks for its own headers next to its library.
R=$(ldd "$B/src/compiler/clc/mesa_clc" | awk '/libclang-cpp/{print $3}'); V=$(basename "$(readlink -f "$R")" | grep -oE '[0-9]+' | head -1)
mkdir -p "$SEED/lib/clang"; cp -rL "/usr/lib/llvm-$V/lib/clang/$V" "$SEED/lib/clang/"
echo "mesa_clc (LLVM $V) added to the seed"
