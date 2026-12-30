| System | File |
|---|---|
| Windows x64 | `forger-windows-x64-setup.exe` |
| Windows on ARM | `forger-windows-arm64-setup.exe` |
| Debian, Ubuntu | `forger-linux-x64.deb` |
| Other Linux | `forger-linux-x64.tar.gz` |
| macOS, Apple Silicon | `forger-macos-arm64.dmg` |
| Server for Windows | `forger-server-windows-x64.zip`, `forger-server-windows-arm64.zip` |
| Server for Linux | `forger-server-linux-x64.deb`, `forger-server-linux-x64.tar.gz` |
| Server for macOS | `forger-server-macos-arm64.tar.gz` |

The files that end in `-update.tar.gz`, `update.txt` and `update.sig` are for
the game itself.

New since 0.6.24

- **Smoother on slow graphics cards.** A picture of the lake or the castle
  takes about a fifth less time on a weak built-in graphics card, measured on
  Linux.
- **Moonlight on water** is a soft path that glitters close by, not a row of
  hard white stripes.
- **Rock on slopes** comes through the grass with clear, uneven edges instead
  of blurred slanted streaks.
- With ray tracing, narrow banks and ridges no longer turn black.

Coming from a version before 0.6.24, the first start of an older world changes
its file. The game keeps a copy from before, because those versions cannot
open the new file.

Since 0.5.0-build.9 the game gets new versions by itself: they load in the
background and run from the next start on. This was tried on Linux and Windows
on ARM, not yet on Windows x64 and macOS. If you have an older version, please
install this one by hand once.

**Multiplayer requires protocol 46.** Update both the server and every
player's copy of Forger before joining, even in an existing world.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@).
