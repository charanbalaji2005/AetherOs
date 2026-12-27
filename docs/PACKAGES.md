# Packages

## Format

An `.apkg` file is a zstd-compressed tar. Its first member, `.AETHER/manifest.json`, lists the name, version, dependencies and every file with its mode, owner and SHA-256. Packages contain no scripts. System caches are rebuilt by a fixed list of triggers in `aether-pkg`.

Library dependencies are found automatically: a program that needs `libz.so.1` depends on `so:libz.so.1`, which the `zlib` package provides. Headers go to `NAME-dev` and manuals to `NAME-doc`.

## Transactions

1. The package list's signature is checked, dependencies are resolved and packages are downloaded and checked.
2. On Btrfs, a snapshot is saved.
3. New files are written beside the old ones under temporary names, and checked again.
4. A journal is written, then every file is renamed into place.
5. The database is updated in one commit, and the old files are deleted.

A failure at any step puts everything back. If power is lost, the next run reads the journal and does the same.

Settings in `/etc` that you edited are kept, and the new version is saved as `NAME.aethernew`.

## Your own repository

```bash
aether-pkg keygen ~/keys myrepo          # myrepo.key stays secret
aether-pkg publish ./folder ~/keys/myrepo.key
```

Upload the folder to any HTTPS server, then on each computer put `myrepo.pub` in `/usr/share/aether/keys/` and add `/etc/aether/repositories.d/myrepo.toml`:

```toml
name = "myrepo"
url = "https://example.com/aether"
key = "/usr/share/aether/keys/myrepo.pub"
priority = 10        # above the official repository (0)
```

## The official repository

It is a GitHub release named `repo` with every package attached. After signing it with `build/mkrepo.sh`, upload it with:

```bash
gh auth login
build/publish-github.sh charanbalaji2005/AetherOs
```

The script uploads new packages first and the signed list last, so computers never see a list that names a missing file. Until this has been run once, installed computers have no packages to download and `aether upgrade` reports that the list could not be fetched. GitHub Pages is not suitable because its limit is about 1 GB per site.

## Writing a recipe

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

Scripts can use `$S` (source), `$D` (install here), `$L` (files from this repository), `$W` (work folder) and `$J` (parallel jobs). Then:

```bash
sudo build/aether-build build hello
```
