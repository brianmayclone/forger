<div align="center">

<img src="docs/images/icon.png" width="112" alt="">

# Forger

**Build, craft and explore. For Windows, Linux and macOS.**

[![Release](https://img.shields.io/github/v/release/brianmayclone/forger?label=download&color=e8912d)](https://github.com/brianmayclone/forger/releases/latest)
[![Installers](https://github.com/brianmayclone/forger/actions/workflows/build.yml/badge.svg)](https://github.com/brianmayclone/forger/actions/workflows/build.yml)
[![License](https://img.shields.io/badge/license-MIT-4c9a2a)](LICENSE)

![The title of Forger in front of a snowy village](docs/images/title.jpg)

</div>

Forger is a voxel game: a world of blocks with real light and shadow, rivers
that flow, villages, animals and steam trains. It comes from
[anyOS](https://github.com/brianmayclone/anyos), an operating system of its
own. This repository makes it a normal program for your computer.

<table>
<tr>
<td width="50%"><img src="docs/images/train.jpg" alt="A steam engine with a carriage on its way through the hills"><br><b>Drive.</b> Steam engines need water and coal.</td>
<td width="50%"><img src="docs/images/night.jpg" alt="A railway station at night, lit by torches"><br><b>Stay up late.</b> At night torches and windows glow.</td>
</tr>
<tr>
<td><img src="docs/images/animals.jpg" alt="A sheep and a rabbit at the shore of a lake"><br><b>Meet animals.</b> They live on the land around you.</td>
<td><img src="docs/images/crafting.jpg" alt="The crafting page with recipes"><br><b>Craft.</b> From the first plank to machines.</td>
</tr>
</table>

<sub>All pictures are from the game itself, on Linux.</sub>

## The last rail

Choose **Campaign** and begin a new story to arrive in Eikdal. Press Escape
or click to skip the opening journey. **Replay introduction** in the campaign
menu shows it again without changing a saved game.

Campaign lines are spoken in English, German, French and Italian. Adjust the voice volume or turn speech off in Settings.
Subtitles stay on.

Twelve instrumental pieces follow the weather, time of day and
surroundings. The music fades down during conversations. Settings has a
separate switch and volume control for music. The browser
fetches both while you play: your language, chapter by chapter, and each piece
of music when it is needed.

In the first two chapters, people in the village offer hints when you get
stuck. You can turn hints off in Settings. New campaigns have coal and iron
near the station. Existing worlds keep their terrain.

For multiplayer, update the host and all players together. This version
uses protocol 46, including when you load an older save.

## Download

Get the newest version from the
[releases](https://github.com/brianmayclone/forger/releases/latest):

| System | File |
|---|---|
| **Windows** x64 or ARM64 | `forger-windows-…-setup.exe`, for the current user, no administrator needed |
| **Debian, Ubuntu** | `forger-linux-x64.deb` |
| **Other Linux** | `forger-linux-x64.tar.gz`, start `forger` in it |
| **macOS**, Apple Silicon | `forger-macos-arm64.dmg` |

You need a graphics card with OpenGL 3.3.

**Ray tracing** is an experiment and off at first. Turn it on under Settings,
Picture. It needs a card and driver with ray queries in Vulkan, such as
NVIDIA RTX. Without one the game looks and runs as before.

> [!NOTE]
> No file is signed by a known publisher. Windows may warn before the setup
> starts. macOS refuses the first start; allow it under System Settings,
> Privacy & Security, "Open Anyway".

**Updates** are checked at startup and every six hours on desktop systems.
The main menu shows the download percentage or the amount received when
the size is unknown. Choose **Try again** after a failure. Once the update
is ready, restart or keep playing until the next launch. Turning off
automatic updates under Settings, Game stops future checks. An active
download can finish.

The game sends nothing about you and accepts only signed updates. It falls
back to the installed version after three unsuccessful starts and skips the
rejected version on later checks. If you have 0.5.0-build.8 or earlier,
install a newer version manually once.

The last number of the version rises with every build: 0.5.13 comes after
0.5.0-build.12, the last one with the old kind of name.

## In a browser

The game also runs in browsers, without installing anything. It needs WebGL 2
and shared memory. Playing with others is not possible there. With the first
start it loads about 30 MB, on phones about 11 MB, and later only what is new.

Phones get a stick, buttons and the rest by touching the picture. The menu of
the browser can put the game on the home screen.

Worlds stay in the browser. The list of worlds saves them as a file and loads
them again; the file has the same folders as `.forger`. Browsers may delete
what a page has stored, so save worlds you care about.

## Controls

| Key | |
|---|---|
| <kbd>W</kbd> <kbd>A</kbd> <kbd>S</kbd> <kbd>D</kbd> | Walk |
| Mouse | Look around, after a click into the window |
| <kbd>E</kbd> | Inventory and crafting |
| <kbd>M</kbd> | Map |
| <kbd>H</kbd> | Helper |
| <kbd>Esc</kbd> | Pause |
| <kbd>F11</kbd> or <kbd>Alt</kbd>+<kbd>Enter</kbd> | Toggle full screen |

Saved games, settings and `forger.log` are in the folder `.forger` in your
home folder. They stay when you remove Forger. Newer versions that the game
has loaded are in `.forger/program`; you can delete that folder any time.

## State

Forger is young. "Builds", "starts" and "seen" are different things, so they
have a column each:

| System | Builds | Starts | Seen by a person |
|---|---|---|---|
| Linux x86-64 | ✅ | ✅ | title, menus, world, saving and loading, two games together, updating itself |
| Windows ARM64 | ✅ | ✅ | title, cave, chapel and village, each with and without ray tracing, updating itself |
| Windows x64 | ✅ | ✅ | title |
| macOS, Apple Silicon | ✅ | ✅ | title |

Most of this happened on computers that calculate the picture without a
graphics card. On a real one a player had steady 60 pictures per second.
Ray tracing ran with 60 on an NVIDIA RTX Spark under Windows ARM64. Not tried
so far: updates on Windows x64 and macOS, ray tracing on other cards, sound from a speaker, and playing
together between two computers.

## How it works

The game is **not** in this repository. Its sources are in anyOS under
`apps/forger` and are fetched while building, so there is only one Forger.
Here is what connects it to other systems.

```mermaid
flowchart LR
    game["Forger<br>from anyOS, unchanged"] --> libs["Stand-ins for the<br>libraries of anyOS"]
    libs --> platform["platform<br>window, input, graphics,<br>sound, files, network"]
    platform --> windows["Windows<br>x64, ARM64"]
    platform --> linux["Linux<br>x86-64"]
    platform --> mac["macOS<br>Apple Silicon"]
```

More about it: [docs/architecture.md](docs/architecture.md).

## Build it yourself

Needed: Python 3, git, [Rust](https://rustup.rs) and a C compiler as linker.
Linux also needs `libasound2-dev` and `pkg-config`.

```sh
python3 tools/fetch_anyos.py   # newest anyOS main into ./anyos
python3 tools/data.py          # textures, fonts, translations into ./data
python3 tools/fetch_voices.py  # optional desktop recordings
# Optional for desktop builds with a local copy of the Forger soundtrack
# FORGER_MUSIC=/path/to/music python3 tools/fetch_music.py
cargo build --release
FORGER_DATA=$PWD/data target/release/forger
```

<details>
<summary>Another version of anyOS, installers, tests</summary>

`tools/fetch_anyos.py --from FOLDER` takes a local copy of anyOS and
`--commit ID` a fixed commit. The commit in use is in `anyos/COMMIT`.

Installers, for example for Windows on ARM, made on Linux with
[llvm-mingw](https://github.com/mstorsjo/llvm-mingw) and NSIS in `PATH`:

```sh
rustup target add aarch64-pc-windows-gnullvm
python3 tools/build.py aarch64-pc-windows-gnullvm
python3 tools/package.py aarch64-pc-windows-gnullvm
```

`cargo test --workspace` runs the tests of the connecting parts.
`tools/display.sh` checks window sizes, fullscreen shortcuts and missing
monitor settings on private 1440×900 and 5120×2880 Linux displays. It needs
Xvfb, Openbox, xprop, xrandr and xdotool.
`tools/play.sh` plays a script of input on an invisible screen on Linux (needs
`xvfb`) and saves pictures. `tools/play_package.py PROGRAM FOLDER` starts an
installed game on any system and saves a picture of title and world.

On GitHub the workflow "installers" builds everything and publishes a release,
for a tagged version or by hand. "start" starts such a build once for a
picture. Other pushes build nothing.

</details>

## License

MIT, see [LICENSE](LICENSE). The crates in use and their licenses are in
[THIRD-PARTY.md](THIRD-PARTY.md). The fonts Inter and EB Garamond come with the SIL Open Font
License. The game packages include separate terms for the recordings in
`data/voices/LICENSE.txt` and `data/music/LICENSE.txt`. The soundtrack may
only be distributed as part of Forger.
