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

New since 0.6.25

- **Hands and tools.** While you dig, you see your own hands: a pickaxe strikes
  stone, an axe chops wood, and without a pickaxe you dig with bare hands. The
  last blow breaks the block, and chips of it fly.
- **Trees and snow.** Boughs and leaves give way to the wind, and a storm tears
  at them. With a 3D card, snow melts first where the sun shines and stays
  longer in the shade.
- **Shores.** Shallow water ends softly and in curves instead of along a hard,
  angular line.
- **Slow computers.** Without a 3D card, trees near you have leaves, volcanoes
  are dark with soft cinders, and gravel, sand, grass and snow meet in smooth
  lines.
- **Mac.** The finished picture now reaches the screen through Metal.
  This was not yet tried on a Mac at home, so please tell us how it goes.
- The middle of a sunflower stays with its petals in the wind.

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
