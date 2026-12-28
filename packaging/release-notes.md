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

New since 0.5.20

- **Rain fills new holes and trenches.** Dig outside and watch the water rise.
  A roof keeps the rain out. Sand drains faster than earth, and clay holds
  water longer. Cut an outlet to drain a trench.
- Water can rise up to four blocks in a trench with up to 96 connected
  spaces per layer. Frost pauses filling and drainage.
  You can swim in it, and it puts out nearby flames. The host tracks the
  water for everyone and saves it with the world.
- Existing excavations stay as they were. To try it in an older world,
  dig a new hole with weather enabled.
- Pond reflections stay at the right height when nearby rivers rise.

Earlier changes

- **Pasture gates open again**, and helpers open and shut doors and gates on
  their way.
- Trains are solid: nobody walks through them any more, and creatures go around.
- Soft borders between materials, no sharp holes on desert slopes, no dark
  triangles on steep land and below trees.
- Trees have single leaves and twigs. Phones leave them out when they get slow.
- Dropped things lie on the ground instead of hovering, grass grows in slim bent
  blades, and rivers carry froth made of bubbles.
- People leave footprints in snow and grass.
- Shadows reach further on graphics cards.
- In the browser: a button for the whole screen.

New since 0.5.18:

- The figures of the night keep away from light and houses, and the first
  nights of a new world are quiet.
- Campfires keep burning after a saved game is opened again, with the food on
  the spit.
- The camera no longer ends up inside the train in tight tunnels.
- Steep rock shows no dark wedges, and snow and grass creep over the edges of
  old village paths.

New since 0.5.17:

- Play the campaign together, on a server of its own: `story = yes` in
  `server.conf` before the world is made.
- **Whoever still runs the server of 0.5.17 should update it.** It forgot at every
  start what was new in research, animals, laboratories, reactors, boilers,
  Tokamaks, lifts and young trees. That is kept now.
- Open your own world to others from the pause menu: choose how many may join,
  ask for a password, and let people in over the internet too. One click copies
  the invitation, Ctrl+V puts it into the page for joining (Cmd+V on a Mac).
- The backpack fits into every window.
- New players get a neutral name in place of the one they log in with. It can be
  changed on the page for joining.
- A server of its own, `forger-server`, keeps a world running for others: small,
  without window and sound, on the local network or, with a password, on the
  internet. See [how to run it](https://github.com/brianmayclone/forger/blob/main/docs/server.md).
  It was tried on Linux and Windows on ARM, not yet on macOS. It does not update
  itself.
- Games together are encrypted. Guests connect again by themselves after a
  break, and the game says which side has the older version.
- Several players sleep through the night together. You see who lies in bed, and
  the night passes when enough sleep. Whoever walks gets up again. After an
  accident everybody comes back to their own bed.
- People, animals and helpers were drawn inside out. Now you see their front.
- Electric high-speed trains with overhead wire, masts and substations.
- Lighthouses, and eight side tasks.
- Land loads faster, and saving or a busy disk no longer stops the game.
- You can [play in the browser](https://get-anyos.com/forger/play/). It is
  still a test version without ray tracing and without games together.
  `forger-play.zip` holds its files.

Not everything was played by hand yet, above all chapters 5 to 8 and the newer
side tasks. The new texts are in English and German only. Tell us if something
is wrong.

Since 0.5.0-build.9 the game gets new versions by itself: they load in the
background and run from the next start on. This was tried on Linux and Windows
on ARM, not yet on Windows x64 and macOS. If you have an older version, please
install this one by hand once.

For rain to fill trenches in multiplayer, update the host or server.
Players joining a game see the water level set by the host.
Saved worlds stay usable.

An early version, see the
[state](https://github.com/brianmayclone/forger#state) of every system.

No file is signed by a known publisher. Windows may warn before the setup
starts. On macOS allow the first start under System Settings, Privacy &
Security, "Open Anyway".

Built from [anyOS @COMMIT@](https://github.com/brianmayclone/anyos/commit/@COMMIT@).
