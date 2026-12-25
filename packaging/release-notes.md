| System | File |
|---|---|
| Windows x64 | `forger-…-windows-x64-setup.exe` |
| Windows on ARM | `forger-…-windows-arm64-setup.exe` |
| Debian, Ubuntu | `forger-…-linux-x64.deb` |
| Other Linux | `forger-…-linux-x64.tar.gz` |
| macOS, Apple Silicon | `forger-…-macos-arm64.dmg` |

New:

- Ray tracing as an experiment, for cards such as NVIDIA RTX. It is off until
  you turn it on under Settings, Picture. Nobody has tried it on such a card yet.
- An introduction for new players, and a page with all keys: F1.
- The view from outside stays calm when a train goes through a tunnel.
- Grass, sand and rock run into each other softly.
- No more dark lines on walls while you move.
- Smoother edges as a choice under Settings, Picture.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@)
with the changes in `patches/` of this repository.
