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

New since 0.5.21

- **Take the last train to Eikdal.** A narrated opening follows the railway
  through the landscape of your new campaign. Press Escape or click to skip
  it. Choose **Replay introduction** in the campaign menu to see it again.
- **Hear the campaign in English, German, French or Italian.** Desktop
  installers include the recordings. You can turn speech off or adjust
  its volume in Settings. Subtitles stay on even when no recording is
  available.
- **Listen to the landscape.** Eight pieces blend into one another as you
  enter a village, head underground or watch the weather change. The music
  gets quieter when someone speaks. Adjust it separately under Sound.
- **Find your footing in Eikdal.** New campaigns start in green or cool
  country with coal and iron near the station. Smaller orders leave more
  time to explore. Optional hints help with the first two chapters.
- Continue an existing world without starting over. The
  [browser version](https://get-anyos.com/forger/play/) uses subtitles
  without downloading the recordings.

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
