# Forger for Windows, Linux and macOS

Forger is the voxel game of [anyOS](https://github.com/brianmayclone/anyos).
This repository builds it as a normal program for other systems.

The game itself is **not** in here. Its sources are in anyOS under
`apps/forger` and are fetched while building. This repository only holds what
connects them to Windows, Linux and macOS: window and input, graphics, sound,
files, network and packaging. How that works is in
[docs/architecture.md](docs/architecture.md).

## State

Work in progress, there is no release yet. "Builds", "starts" and "seen" are
different things, so they have a column each:

| System | Builds | Starts | Seen |
|---|---|---|---|
| Linux x86-64 | yes | yes, with Mesa's software OpenGL | title, menus, world, saving and loading |
| Windows x64 | yes | not tried | – |
| Windows ARM64 | yes | not tried | – |
| macOS, Apple Silicon | not tried | – | – |

Not tested so far: a real graphics card, sound from a speaker, playing
together over the network. The setup programs have been built but not run.

## Installers

GitHub builds them when a version is tagged or when somebody starts the
workflow "installers" by hand. Other pushes build nothing.

| System | File |
|---|---|
| Windows x64, ARM64 | `forger-…-setup.exe`, for the current user, no administrator needed |
| Debian, Ubuntu | `forger-…-linux-x64.deb` |
| Other Linux | `forger-…-linux-x64.tar.gz`, start `forger` in it |
| macOS | `forger-…-macos-arm64.dmg` |

None of them is signed by a known publisher. Windows therefore may warn before
the setup starts. macOS refuses the first start; allow it under System
Settings, Privacy & Security, "Open Anyway".

Removing Forger keeps the saved games.

## Build

Needed: Python 3, git, [Rust](https://rustup.rs) and a C compiler as linker.
Linux also needs the development files of ALSA (`libasound2-dev`) and
`pkg-config`.

```sh
python3 tools/fetch_anyos.py   # newest anyOS main into ./anyos
python3 tools/data.py          # textures, fonts, translations into ./data
cargo build --release
FORGER_DATA=$PWD/data target/release/forger
```

`tools/fetch_anyos.py --from FOLDER` takes a local copy of anyOS and
`--commit ID` a fixed commit. The commit in use is in `anyos/COMMIT`.

The same as installers, for example for Windows on ARM, made on Linux with
[llvm-mingw](https://github.com/mstorsjo/llvm-mingw) and NSIS in `PATH`:

```sh
rustup target add aarch64-pc-windows-gnullvm
python3 tools/build.py aarch64-pc-windows-gnullvm
python3 tools/package.py aarch64-pc-windows-gnullvm
```

The program needs OpenGL 3.3. Saved games, settings and `forger.log` are in
`.forger` in your home folder. F11 or Alt+Enter switches to the whole screen.

## Test

`cargo test --workspace` runs the tests of the connecting parts.
`tools/play.sh` plays a script of input on an invisible screen on Linux
(needs `xvfb`) and saves pictures. `tools/play_package.py PROGRAM FOLDER`
starts an installed game on any system and saves a picture of title and world.
GitHub runs no tests, computer time there costs money.

## License

MIT, see [LICENSE](LICENSE). The crates in use and their licenses are in
[THIRD-PARTY.md](THIRD-PARTY.md). The font Inter comes with the SIL Open Font
License.
