| System | File |
|---|---|
| Windows x64 | `forger-…-windows-x64-setup.exe` |
| Windows on ARM | `forger-…-windows-arm64-setup.exe` |
| Debian, Ubuntu | `forger-…-linux-x64.deb` |
| Other Linux | `forger-…-linux-x64.tar.gz` |
| macOS, Apple Silicon | `forger-…-macos-arm64.dmg` |

New:

- The edges of shadows no longer tremble while the sun moves.
- With ray tracing, light from coloured windows has no pale rim any more.

New since a few days:

- On Windows the game no longer crashes or hangs when it is closed.
- Ray tracing has run on a real card: an NVIDIA RTX Spark on Windows ARM64,
  with 60 pictures per second at 1680 by 945. Turn it on under Settings,
  Picture.
- Storms tear off what has no hold, rivers rise and snow slides off roofs.
- The exact view reaches up to 500 m, if the graphics card has room for it.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@).
