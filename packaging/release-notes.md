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

New since 0.6.22

- **A new look for the land.** Spruces have boughs, oaks round crowns, houses
  shingle roofs with gables. Blades of grass cover the meadows, loose pebbles
  lie at the shore, and narrow foam rolls in.
- **A calmer picture.** Trees, roofs and water no longer flicker when you
  stand still, and flicker less while you move.
- **Choose how edges are smoothed** in Settings, from off to DLSS where the
  graphics card has it. If a card stays slow, "Automatic" switches to FSR.
- **Speech and music in the browser.** The
  [browser version](https://get-anyos.com/forger/play/) loads only your
  language, chapter by chapter, while you already play.
- Music and speech keep playing smoothly while a new part of the land loads.
- Caves that are open to the sky keep their way in, and worlds you have
  saved go on where you left them.

Since 0.5.0-build.9 the game gets new versions by itself: they load in the
background and run from the next start on. This was tried on Linux and Windows
on ARM, not yet on Windows x64 and macOS. If you have an older version, please
install this one by hand once.

**Multiplayer requires protocol 43.** Update both the server and every
player's copy of Forger before joining, even in an existing world.
Older saves keep their original terrain.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@).
