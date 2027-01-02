# Forger on Android

A native app for phones and tablets with Android 8 or newer and OpenGL ES 3.
The game is the same Rust code as everywhere, in one library. There is no
browser in it.

## Parts

| Where | What |
|---|---|
| `crates/android` | the game as the library `libforger_game.so` |
| `crates/platform/src/android` | surface, events, pace, files in the package, the way to Java |
| `packaging/android/java` | a thin activity: touch controls, keyboard, gamepad, downloads, the question before an update |
| `crates/update/src/here/store.rs`, `install.rs` | newer versions |
| `tools/android.py` | makes the package with the SDK alone, without Gradle |

The activity runs in the main thread of Android, the game in a thread of its
own. What happens goes into a queue that the game empties between two steps.
`touch.rs` of the game tells what is on the picture, `Touch.java` shows the
buttons for it, with the same measures as `web/touch.js` in browsers.

- **Out of sight:** `onPause` waits until the world is saved, three seconds at
  most. The game opens its pause, the sound rests and nothing is drawn.
- **Surface:** Android takes it away at any time. The OpenGL context stays. If
  even that is lost, the game saves and starts again.
- **Files** of the game stay in the package without compression and are read
  there. Worlds are in the private folder of the app, `files/.forger`. They move
  to a new phone with the transfer of Android, but not to a cloud. **Whoever
  removes the app removes the worlds.**
- **Pictures:** the first start tries more and more detail and keeps what the
  phone can do. A phone that reaches everything draws with the finest programs
  of strong computers from its next start on, until that is too much. The player
  can switch "less detail if it is slow" off. As many pictures per second as
  chosen, up to 120 where the screen can show them. A hot phone gets less detail
  first, then 30 pictures per second.
- **Materials:** the same files as everywhere. Their blocks of BC7 become ASTC
  while they load, see `libgl_client/src/astc.rs`. Devices with 5 GB of memory or
  more get them in full size, others in half of it.
- **With others:** as on computers. The world of a phone is only open while the
  game is in sight. Who visits one and comes back from elsewhere, or from Wi-Fi to
  the mobile network, calls again by itself.
- **Permissions:** the network, being found in it, and to hand over packages for
  its own updates.

## Gamepad

Left stick walks (all the way: runs), right stick looks, RT digs, LT places and
uses, A jumps, B walks quietly, X supplies, Y throws away, LB and RB choose the
slot, cross up the map, cross down the helper, Start the menu. In menus the left
stick moves a pointer and A chooses.

## Updates

The game looks for `update-android.txt` in the newest release, signed with the
same key as `update.txt` of the other versions. If the signature and the SHA-256
of the package are right, the first page asks "Install now / Later", never while
somebody plays. After "Later" there is still a button. Then **Android asks the
player**, as it does for every app from outside a store. The first time it also
wants the permission to install from Forger, which the game explains before.
Over mobile data nothing is loaded without a yes. Otherwise it waits for Wi-Fi,
and goes on where a download has stopped. Android itself
refuses packages that are not signed with the same key as the installed one.

## Key of the package

`tools/new_android_keys.sh` has made it once, in `~/.config/anyos-forger-android`
of the maker. Without it no installed game can be updated ever again, so there is
a copy in a safe place. It is not in this repository and not on GitHub.
`packaging/android/certificate.txt` has the SHA-256 of its certificate.

## A release

1. `build.yml` makes `android-unsigned` beside the other installers.
2. Before the release becomes the latest: `tools/release_android.sh v0.7.34` on
   the computer of the maker. It fetches that package, signs it, adds
   `forger-android.apk` and starts `android-list.yml`, which adds the signed list.

## Tests

`android.yml` runs for the branch `android`, or by hand. It makes two versions
with keys of their own and `tools/android_play.py` plays on emulators: start, a
new world with the keyboard of the phone, walking and digging, out of sight, ended
by Android, the other orientation, water, and an update from the older version.
Packages made with `--test` read `files/test-variables`, lines such as
`FORGER_ARGS=--showcase`.
