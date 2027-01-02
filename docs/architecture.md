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
| `context` | OpenGL context (glutin) and choice of window output |
| `gl` | functions of OpenGL, loaded at run time |
| `audio` | 48 kHz stereo to the sound device (cpal) |
| `net` | TCP and UDP |
| `paths`, `log` | folders and `forger.log` |
| `secret` | strong random numbers, files only their owner may read |
| `stop` | Ctrl+C, signals and the end of the session, for servers |
| `role` | whether this is the game or the server |
| `service` | the server as a service of Windows |
| `android` | the app for Android, see [android.md](android.md) |
| `bare` | stands in for window and sound in the server |
| `script`, `picture` | input from a file and pictures, for tests |

The window belongs to the main thread, as macOS demands. Events are collected
and handed out afterwards, so the game is never called while it still runs.

## Graphics

The game draws on the graphics card. `libgl_client` changes its shaders from
GLSL ES 1.00 to GLSL 3.30 for desktop OpenGL or GLSL ES 3.00 for ANGLE and WebGL 2.

Pictures of anyOS begin with their top row, those of OpenGL with the bottom
one. Every vertex shader therefore gets a last line that turns the picture
over, and front faces change their direction. What the game takes for the
window is a texture.

The game reads the finished 3D picture back and draws menus and displays over
it with the processor. On macOS, the scene stays offscreen. A Metal pass samples the finished BGRA
canvas and draws it to a CAMetalLayer at the physical window size. Three
textures allow uploads to overlap drawing. Screenshots copy the drawable
into a shared buffer before presentation. By default CGL renders the scene and can present
it if Metal initialization fails. The ANGLE build uses Metal for both stages
and reports an initialization error if that backend is unavailable.

On a Mac with a GPU, run `FORGER_REQUIRE_METAL=1 python3 tools/play_package.py
PROGRAM OUTPUT-FOLDER title world` to check the Metal path, including two
different menu pictures after the event loop starts.

Materials are compressed as BC7 and BC5. BC7 is unpacked while loading if the
driver cannot read it, as on macOS. `FORGER_NO_BC7=1` tries that elsewhere.

## Ray tracing

`trace` follows rays with Vulkan 1.2 and ray queries, next to OpenGL. The
library is loaded while the game runs, so the game also starts without Vulkan.
Meshes of the land and of everything that moves go into it as they go to
OpenGL. Per picture it finds the light of the sun, the sky and the lamps and
one bounce, smooths it over time and space, and gives back two textures.

`libgl_client::rays` is what the game sees of it. The game replaces a few
lines of its ground shader only if `rays_available` says yes and the player
has turned it on. `FORGER_RAYS=off` hides it, `FORGER_RAYS=any` also takes
Vulkan on the processor, which is slow but shows the picture. `forger.log`
has the time per picture.

## Browsers

`tools/web.py` builds for `wasm32-wasip1-threads` and puts the page together.
There is no library between the program and the browser, everything is in
`web/`:

- `page.js` loads the files and starts the workers. The game runs in one of
  them and draws on its canvas itself, `threads.js` has the others.
- `events.js` has every number that the page and the game share.
  `tools/web_numbers.py` compares them with the game before each build.
- `wasi.js` and `store.js` are files: data comes from the server, `.forger`
  is kept in the browser (IndexedDB).
- `gl.js` gives the game WebGL 2 under the names it knows from OpenGL.
- `screen.js` lays menus and displays over the picture of the game, which
  stays on the graphics card here. Only stripes that changed go there.
- `sounds.js` fetches speech and music while the game runs. `files.json` lists
  them as parts: one for each language and chapter (`tools/voices.chapters`),
  one for each piece. A file that is not there yet makes `wasi.js` ask for its
  part, and the game looks again shortly after. `tools/web.py --sounds` gives
  them another address than the other large files.
- `start.js` watches the graphics until the first picture. If a phone takes
  them away before that, the next start uses plain shaders (`--software`),
  until there is a new version.
- `touch.js` has the controls for phones. The game says what is on the
  picture (`touch.rs`), the page shows the buttons for it.
- `service.js` adds the headers for shared memory where a server does not
  send them, and starts the game without a connection.

`isolate.js` starts `service.js`, `shelf.js` keeps worlds as a file, and
`speaker.js` with `sound.js` is the sound.

Phones leave out the finest level of the materials. `pace.js` keeps them cool:
30 pictures per second at most, fewer in menus and while nobody plays. If a
phone is slower, the game draws a smaller picture, then leaves out depth of
field, reflections and shadows and shows less of the distance (`DETAILS` in
`touch.rs`). More comes back slowly. Players can change both in the settings.
`node tools/web_pace.mjs` tries this on made up phones.

`node tools/web_play.mjs` plays with a list of deeds and takes pictures, in
Chrome or Firefox.

A tag such as `web-v0.5.19.1` publishes this version alone (`web.yml`), with
the game of the release it names. It never becomes the latest release, where
installed games look for updates.

## Installers

`tools/build.py` compiles without paths of the computer in the program,
`tools/package.py` makes the installers with the files in `packaging/`. One
Linux computer does this for Linux and both kinds of Windows. Only macOS needs
a Mac, which gets the finished textures and just compiles and packs.

## Planned

- DLSS, where the card and the system have it.
- Traced light stays on the card instead of a way through main memory.

### Metal scene build on macOS

Set `FORGER_ANGLE` for both `tools/build.py` and `tools/package.py` to a
directory containing an ANGLE build for the target Mac with the Metal
backend, EGL 1.5 and GLES 3. Include `libEGL.dylib`, `libGLESv2.dylib`,
`LICENSE` and the complete `THIRD_PARTY_NOTICES` of that build. The libraries
must be self-contained apart from system libraries and each other.
Packaging checks the architecture, rewrites sibling references and signs
both libraries before signing the app. No third-party binaries are in Git.

The angle feature selects a Metal EGL display with a one-pixel pbuffer.
The scene has its own full-size framebuffer. Menus are composited on the
CPU and presented by the same Metal layer as above. Run
`FORGER_REQUIRE_METAL=scene python3 tools/play_package.py Forger.app/Contents/MacOS/forger output title world`
on a Mac to require both rendering stages in the log and test the pictures.
