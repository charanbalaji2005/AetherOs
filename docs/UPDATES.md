# How to give updates to BlackBox OS

Installed computers look at two GitHub releases of [BlackBox-Os](https://github.com/charanbalaji2005/BlackBox-Os): `packages` and
`packages-extras`. Every file there is listed in `index.json`, which is signed with your secret key. Computers refuse a list with a
wrong signature, a file that differs from the list, and a list older than the one they have.

## First time

1. Install [GitHub's program](https://cli.github.com) and sign in: `gh auth login`
2. Sign the packages: `sudo build/mkrepo.sh ~/keys/blackbox.key`
3. Upload them: `build/publish-github.sh charanbalaji2005/BlackBox-Os`

Keep `blackbox.key` safe and private, with a copy on a USB drive. Whoever has it can give updates to every BlackBox OS computer. If it
is lost, installed computers cannot get updates any more. Never put it on GitHub.

## Every update

1. Change something: a file in `configs/`, `blackbox/`, `branding/` or `kernel/`, or a newer version in a recipe.
2. Raise `release` (or `version`) in the recipe `packages/recipes/<name>.toml`. Computers only install what has a higher number.
3. `sudo build/blackbox-build build` compiles only what changed.
4. `sudo build/mkrepo.sh ~/keys/blackbox.key`
5. `build/publish-github.sh charanbalaji2005/BlackBox-Os` uploads only what is new.

## What users do

`sudo bpm upgrade` in the terminal, or BlackBox Settings → Updates. A daily check shows a notification. On Btrfs a snapshot is made
first, and `sudo bpm undo` goes back.

A new ISO is needed only for new installations.
