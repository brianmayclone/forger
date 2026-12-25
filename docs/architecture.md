# How Forger gets to other systems

## The idea

Forger is written for anyOS and uses its libraries: `anyos_std`,
`libanyui_client`, `libgl_client`, `libphysics_client`, `libconf_schema` and
`libsynth`. Here every one of them exists a second time under the same name,
with the same functions, on top of Windows, Linux or macOS. So the sources of
the game compile unchanged and there is no second version of the game.

```
anyos/apps/forger            the game, fetched, never edited here
  anyos_std                  files, threads, network, sound
  libanyui_client            one window, one canvas, text, events
  libgl_client               OpenGL ES 2.0 on OpenGL 3.3
  libconf_schema             settings in a JSON file
  libphysics_client          the library of anyOS itself, linked in
  libsynth                   straight from anyOS
    platform                 the only crate that knows the system
```

## Where the game comes from

`tools/fetch_anyos.py` brings the needed folders of anyOS `main`, or of a local
copy, to `anyos/` and writes the commit to `anyos/COMMIT`. Changes the game
needs for other systems belong into anyOS. Until they are there, they wait in
`patches/`; the script applies them and says when one can be deleted.

`tools/data.py` paints the textures with the tool of anyOS. The game never
does that at the start.

## platform

| Module | Area |
|---|---|
| `window` | window, keyboard, mouse, whole screen (winit) |
| `context` | OpenGL for that window (glutin), brings the picture there |
| `gl` | functions of OpenGL, loaded at run time |
| `audio` | 48 kHz stereo to the sound device (cpal) |
| `net` | TCP and UDP |
| `paths`, `log` | folders and `forger.log` |
| `script`, `picture` | input from a file and pictures, for tests |

The window belongs to the main thread, as macOS demands. Events are collected
and handed out afterwards, so the game is never called while it still runs.

## Graphics

The game draws on the graphics card. `libgl_client` changes its shaders from
GLSL ES 1.00 to GLSL 3.30 word by word.

Pictures of anyOS begin with their top row, those of OpenGL with the bottom
one. Every vertex shader therefore gets a last line that turns the picture
over, and front faces change their direction. What the game takes for the
window is a texture.

The game reads the finished 3D picture back and draws menus and displays over
it with the processor. The result goes to the window. That costs time per
picture; it will be measured before anything changes.

Materials are compressed as BC7 and BC5. BC7 is unpacked while loading if the
driver cannot read it, as on macOS. `FORGER_NO_BC7=1` tries that elsewhere.

## Installers

`tools/build.py` compiles without paths of the computer in the program,
`tools/package.py` makes the installers with the files in `packaging/`. One
Linux computer does this for Linux and both kinds of Windows. Only macOS needs
a Mac, which gets the finished textures and just compiles and packs.

## Planned

- Ray tracing on RTX cards under Windows, x64 and ARM64, through Vulkan and
  next to OpenGL. The game has to stay the same without it.
