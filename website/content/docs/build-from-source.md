---
title: Build from source
summary: Compile the whole system yourself
group: Development
order: 12
---
You need an x86-64 Linux computer with root access, 8 GB of memory, 60 GB of free disk, and time. Two processor cores take most of a day; sixteen take a few hours. Later builds only redo what changed.

> Building everything from an empty folder in one run has not been tested yet. The packages were built over many runs.

## Install the tools

On Ubuntu 24.04:

```bash
sudo apt install build-essential patchelf rsync gperf flex bison gawk m4 gettext xsltproc ninja-build zstd curl \
  clang-18 llvm-18-dev libclang-18-dev libclc-18-dev libllvmspirvlib-18-dev libsqlite3-dev pkg-config \
  xorriso squashfs-tools mtools dosfstools qemu-system-x86 ovmf imagemagick
pip install meson mako pyyaml packaging         # Meson 1.4 or newer
curl https://sh.rustup.rs -sSf | sh && cargo install cbindgen bindgen-cli cargo-c
```

You also need Go 1.24.6 or newer from [go.dev](https://go.dev/dl).

## Get the source and make a key

```bash
git clone https://github.com/charanbalaji2005/BlackBox-Os
cd BlackBox-Os
cargo build --release --manifest-path blackbox/Cargo.toml -p blackbox-pkg
blackbox/target/release/blackbox-pkg keygen ~/keys blackbox
```

Do this once, then replace `packages/files/blackbox.pub` with your public key. Never share the file that ends in `.key`.

## Build

```bash
sudo build/build-all.sh                      # compile everything
sudo build/mkrepo.sh ~/keys/blackbox.key     # sign the repository
sudo build/mkiso.sh                          # make the ISO
```

The result is in `out/`.

## Try your ISO

```bash
testing/run.sh out/your.iso disk.qcow2
```

## Where the first compiler comes from

Every distribution is first compiled by another system. `seed.sh` copies the host's compiler into a temporary `/seed` folder. The first packages built are the C library and GCC, and everything else is compiled with those. `blackbox-build verify --deep` checks that no finished package still refers to `/seed`.
