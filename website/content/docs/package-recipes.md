---
title: Package recipes
summary: Describe a package in one TOML file
group: Development
order: 13
---
Each package is one file in `packages/recipes/`.

## Write a recipe

```toml
name = "hello"
version = "2.12"
release = 1
summary = "Prints a greeting"
license = "GPL-3.0-or-later"
build = "autotools"          # or meson, cmake, make, python, script
configure = ["--disable-nls"]
makedepends = ["gcc", "make"]

[[source]]
url = "https://ftp.gnu.org/gnu/hello/hello-2.12.tar.gz"
sha256 = "..."
```

Scripts can use `$S` (source), `$D` (install here), `$L` (files from this repository), `$W` (work folder) and `$J` (parallel jobs).

## Build it

```bash
sudo build/blackbox-build build hello           # this package and what it needs
sudo build/blackbox-build build --watch         # rebuild recipes as you edit them
sudo build/blackbox-build build gcc --resume    # continue a compile that stopped
sudo build/blackbox-build shell                 # look around the build root
```

Logs are in `out/logs/NAME.log`. Packages build without network access unless the recipe sets `network = true`.

## The package format

An `.apkg` file is a zstd-compressed tar. Its first member, `.AETHER/manifest.json`, lists the name, version, dependencies and every file with its mode, owner and SHA-256. Packages contain no scripts.

Library dependencies are found automatically. Headers go to `NAME-dev` and manuals to `NAME-doc`.

## Run your own repository

```bash
blackbox-pkg keygen ~/keys myrepo
blackbox-pkg publish ./folder ~/keys/myrepo.key
```

Upload the folder to any HTTPS server. [Package manager](/docs/package-manager) shows how to add it to a computer.
