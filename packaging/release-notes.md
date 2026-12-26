| System | File |
|---|---|
| Windows x64 | `forger-windows-x64-setup.exe` |
| Windows on ARM | `forger-windows-arm64-setup.exe` |
| Debian, Ubuntu | `forger-linux-x64.deb` |
| Other Linux | `forger-linux-x64.tar.gz` |
| macOS, Apple Silicon | `forger-macos-arm64.dmg` |

The files that end in `-update.tar.gz`, `update.txt` and `update.sig` are for
the game itself.

New:

- Tunnels have walled entrances with an arch and a vault of bricks inside.
- Coal power stations.
- In the browser the game is faster, above all in large windows. If a phone
  takes the graphics away, the next start uses a simpler picture. You can
  [play it here](https://get-anyos.com/forger/play/), it is still a test
  version without ray tracing and without games together. `forger-play.zip`
  holds its files.
- With ray tracing no dark patches stand on walls beside the lamps in tunnels.

Not everything was played by hand yet, above all chapters 5 to 8 and the newer
side tasks. The new texts are in English and German only. Tell us if something
is wrong. In a game together only the one who opened the world sees the story.

Since 0.5.0-build.9 the game gets new versions by itself: they load in the
background and run from the next start on. This was tried on Linux and Windows
on ARM, not yet on Windows x64 and macOS. If you have an older version, please
install this one by hand once.

To play together, everybody needs this version. Saved worlds stay usable.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@).
