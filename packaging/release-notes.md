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

New since 0.6.23

- **Water flows.** It fills pits, runs from one into the next, and rain
  gathers in hollows.
- **Real leaves.** Oaks and spruces have branches with leaves and twigs
  instead of ragged blocks.
- **A softer land.** Pits show the soil that is there, bridges have round
  arches, the railway lies on real gravel, and bushes no longer float beside
  slopes. Narrow holes in the ground have closed, wide caves stay open.
- **A still lake** with a field of sunflowers and an old castle above it, in
  every world. In worlds from before it goes where nobody has built, and
  everything players have built, planted or dug stays as it was.
- **New music** for the lake and the castle.
- **Updates show how far they are**, and a failed download can be tried again.
- In browsers sound no longer stutters while the picture is slow.

The first start of an older world changes its file. The game keeps a copy
from before, because Forger 0.6.23 cannot open the new file.

Since 0.5.0-build.9 the game gets new versions by itself: they load in the
background and run from the next start on. This was tried on Linux and Windows
on ARM, not yet on Windows x64 and macOS. If you have an older version, please
install this one by hand once.

**Multiplayer requires protocol 45.** Update both the server and every
player's copy of Forger before joining, even in an existing world.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@).
