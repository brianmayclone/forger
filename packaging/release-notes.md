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

New since 0.6.26

- **Rain and snow.** Wet grass, earth, sand, wood and brick turn darker, not
  paler. Snow ends in round edges. With a 3D card, drops stand on window panes.
  With a strong one, puddles fill the real hollows of the ground and mirror the
  slopes around them.
- **Materials.** With a strong 3D card, joints and stones have real depth,
  throw small shadows, and each material shines in its own way.
- **Breaking.** Stone, ore, metal, wood and glass crack where the tool meets
  them and fall into pieces of their own kind, with dust in their colour.
- **Water.** Whoever wades pushes a wave ahead, animals leave a wake, and what
  falls in makes rings that come back from walls.
- **Caves and light.** Caves have rounded walls of rock and lakes with curved
  shores. Without a 3D card, torches, lamps and lava now light up what is
  around them.
- Heads, wings and tails of animals no longer stick in walls.
- With a 3D card, grass bends where somebody walks and stands up again.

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
