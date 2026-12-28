---
title: Contributing
summary: Test, report, write and package
group: Development
order: 14
---
## Test on a real computer

This is the most useful thing you can do. The system has only been run in virtual machines, so every result from a laptop or desktop is new. Start the live session, then open an issue with:

- the output of `blackbox hardware`
- what works: Wi-Fi, sound, touchpad, brightness, suspend, graphics
- what does not, and any errors from GNOME Logs

## Report a problem

[Open an issue on GitHub](https://github.com/charanbalaji2005/BlackBox-Os/issues) and include the output of `blackbox doctor`.

## Change the code

| Folder | Contents |
|---|---|
| `blackbox/` | Rust workspace: `core`, `pkg`, `engine`, `cli`, `installer`, `apps` |
| `packages/recipes/` | How each package is built |
| `packages/sets/` | What goes into the image |
| `configs/root/` | System files, laid out as installed |
| `testing/` | Static checks and virtual machine tests |

Run the tests before you open a pull request:

```bash
cd blackbox && cargo test
cd .. && testing/check-files.sh
```

## Licence

Code is GPL-3.0-or-later. Artwork is CC BY-SA 4.0. Each package keeps its own licence, recorded in its recipe.
