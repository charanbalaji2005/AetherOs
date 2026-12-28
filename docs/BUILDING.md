# Building BlackBox OS

You need an x86-64 Linux computer with root access, 8 GB of RAM, 60 GB of free disk, and time. Two CPU cores take most of a day; sixteen take a few hours. Later builds only redo what changed.

On Ubuntu 24.04:

```bash
sudo apt install build-essential patchelf rsync gperf flex bison gawk m4 gettext xsltproc ninja-build zstd curl \
  clang-18 llvm-18-dev libclang-18-dev libclc-18-dev libllvmspirvlib-18-dev libsqlite3-dev pkg-config \
  xorriso squashfs-tools mtools dosfstools qemu-system-x86 ovmf imagemagick
pip install meson mako pyyaml packaging         # Meson 1.4 or newer
curl https://sh.rustup.rs -sSf | sh && cargo install cbindgen bindgen-cli cargo-c
# Go 1.24.6 or newer from https://go.dev/dl, needed to compile Go itself
```

Then:

```bash
cargo build --release --manifest-path blackbox/Cargo.toml -p blackbox-pkg
blackbox/target/release/blackbox-pkg keygen ~/keys blackbox     # once; then replace packages/files/blackbox.pub
sudo build/build-all.sh
sudo build/mkrepo.sh ~/keys/blackbox.key
sudo build/mkiso.sh                    # --set base makes a small text-only image
```

Output goes to `out/`, or to `$BLACKBOX_WORK`.

## How the first compiler gets there

Every distribution is first compiled by another system. `seed.sh` copies the host's compiler and basic tools into a temporary `/seed` folder inside the build root, relinked so that they run on BlackBox OS's own C library. The first package built is that C library, then BlackBox OS's own GCC, and then everything else with it. As each tool is built, it replaces the seed copy. `blackbox-build verify --deep` checks that no finished package refers to `/seed`.

Two seed tools are used throughout and never shipped: the Rust compiler, and Mesa's shader compiler (`mesa_clc`), which avoids building Clang just to run it once.

## Working on packages

```bash
sudo build/blackbox-build build mutter          # one package and what it needs
sudo build/blackbox-build build --watch         # rebuild recipes as you edit them
sudo build/blackbox-build build gcc --resume    # continue a compile that stopped
sudo build/blackbox-build shell                 # look around the build root
```

Logs are in `out/logs/NAME.log`. Packages build without network access, except those with `network = true`, which fetch Rust crates pinned by a lock file.

## Sources

Checksums are pinned in every recipe. Many recipes download the original upstream archive from Ubuntu's source mirror because it is fast and keeps old versions. These are the upstream authors' files. Some had non-free documentation removed ("dfsg"). No Ubuntu patches or binaries are used.
