---
title: Package manager
summary: Install, search, verify and undo
group: System
order: 5
---
`blackbox-pkg` is the package manager, written in Rust for this system. You normally use it through the `blackbox` command.

## Everyday commands

```bash
blackbox search editor       # look for a package
blackbox info gcc            # version, licence and dependencies
blackbox install gcc         # install
blackbox remove gcc          # remove
blackbox owner /usr/bin/gcc  # which package a file belongs to
blackbox verify              # check installed files against their checksums
```

## What happens during a change

1. The signature of the package list is checked, dependencies are resolved, and packages are downloaded and checked.
2. On Btrfs, a snapshot is saved.
3. New files are written beside the old ones under temporary names, and checked again.
4. A journal is written, then every file is renamed into place.
5. The database is updated in one commit, and the old files are deleted.

A failure at any step puts everything back. If power is lost, the next run reads the journal and does the same.

## Settings you edited

Files in `/etc` that you changed are kept. The new version is saved beside yours as `NAME.blackboxnew`.

## Add another repository

Put the repository's public key in `/usr/share/blackbox/keys/`, then create `/etc/blackbox/repositories.d/myrepo.toml`:

```toml
name = "myrepo"
url = "https://example.com/blackbox"
key = "/usr/share/blackbox/keys/myrepo.pub"
priority = 10        # above the official repository (0)
```

Signature checks cannot be turned off.
