| System | File |
|---|---|
| Windows x64 | `forger-…-windows-x64-setup.exe` |
| Windows on ARM | `forger-…-windows-arm64-setup.exe` |
| Debian, Ubuntu | `forger-…-linux-x64.deb` |
| Other Linux | `forger-…-linux-x64.tar.gz` |
| macOS, Apple Silicon | `forger-…-macos-arm64.dmg` |

New:

- On Windows the game could crash or hang when it was closed. It now gives
  the graphics card back in the right order.
- Ray tracing has run on a real card: an NVIDIA RTX Spark on Windows ARM64,
  with 60 pictures per second at 1680 by 945. Turn it on under Settings,
  Picture. Light from coloured windows has clean edges now.
- Storms tear off what has no hold, rivers rise and snow slides off roofs.
- The exact view reaches up to 500 m, if the graphics card has room for it.
- In a tunnel the view from outside turns behind the train.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@).
