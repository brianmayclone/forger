// Numbers of keys and events, those of crates/platform/src/input.rs and
// web/window.rs. TAP is asked from the game itself, see touch.rs there.

export const NAMED = {
  Enter: 0x100, Backspace: 0x101, Tab: 0x102, Escape: 0x103, " ": 0x104, ArrowUp: 0x105, ArrowDown: 0x106, ArrowLeft: 0x107, ArrowRight: 0x108,
  Delete: 0x120, Home: 0x121, End: 0x122, PageUp: 0x123, PageDown: 0x124,
};
export const KEY_UP = 0, KEY_DOWN = 1, RELEASE = 2, PRESS = 3, PLACE = 4, WAY = 5, WHEEL = 6, BLUR = 7, FULL = 8;
// Not for the platform layer: a short touch with the button that
// is pressed if the game has nothing there (or 0), the page goes out of sight,
// and rows of the supplies.
export const TAP = 20, AWAY = 21, SCROLL = 22;
