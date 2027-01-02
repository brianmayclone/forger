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

New since 0.7.32

- **Water on a Mac.** Lakes, rivers and ponds were invisible on a Mac. Now they
  are drawn there like everywhere else.
- **Walking.** People and animals pass between trees wherever there is room to
  see. Stairs and steps of one block need no jump any more, which the settings
  can switch off. The leaves of wild trees no longer carry anybody, leaves put
  somewhere by hand still do.
- **Nothing gets lost.** What lies on the ground, such as bread beside the fire,
  is saved with the world. A click at a campfire no longer eats what is in the
  hand, and the game tells when food is eaten or thrown away.
- To play together, everybody needs this version.

New in 0.7.32

- **Big cities.** New free worlds have up to three places where a hamlet can
  grow. With electricity it gets houses of brick, offices and towers of up to
  30 storeys, with stairs, lifts and furnished rooms. Streets have trees and
  lamps and run out into the land. What you have built stays as it is.
- **A town through the ages.** Every free world has a small town at the ford of a
  river, not far from the start. Its square with the bell tower stays, while the
  houses, vehicles and lamps go from a time of pioneers through five ages to one
  yet to come. Older worlds get it where nobody has changed anything.
- **Rain and water.** People and animals stay dry below a roof, panes inside a
  house have no drops, and with a strong card for 3D water runs down cliffs.
- **Large spiders** no longer get stuck in gaps of one block.

New in 0.7.31

- **Shores without blocks.** The edge of lakes and rivers follows the real shape
  of the ground. Water gets clear towards the sand, and foam runs along the
  shore in one line, also when the level sinks in a dry summer.
- **No white squares.** Blocks as high as the water are no longer covered with
  foam.
- **More depth in nature.** With a strong card for 3D, hills get bluer with the
  distance, meadows have dry and moist places, and clouds tower in the sky.

New in 0.7.30

- **Water stays.** After a while water disappeared as soon as creatures were in
  view. It was only missing in the picture, worlds are not damaged and need no
  repair.

New in 0.7.29

- **Display settings.** Window, borderless window or full screen, the monitor,
  its resolution and a limit of pictures per second. A new resolution goes back
  by itself unless you confirm it within 15 seconds. F11 and Alt+Enter switch
  full screen on and off.
- **Very fine screens.** Menus grow with the screen, or have the size you choose.
  The land can have fewer points than the screen, while menus and text stay sharp. "Auto" chooses by itself and goes lower when the
  graphics card does not keep up.

Coming from a version before 0.6.24, the first start of an older world changes
its file. The game keeps a copy from before, because those versions cannot
open the new file.

Since 0.5.0-build.9 the game gets new versions by itself: they load in the
background and run from the next start on. This was tried on Linux and Windows
on ARM, not yet on Windows x64 and macOS. If you have an older version, please
install this one by hand once.

**Multiplayer requires protocol 48.** Update both the server and every
player's copy of Forger before joining, even in an existing world.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@).
