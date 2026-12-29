// The numbers that the page and the game share. Everything else in web/ takes
// them from here. tools/web_numbers.py compares keys, situation and levels
// with the game before every build.

// As in crates/platform/src/input.rs.
export const NAMED = {
  Enter: 0x100, Backspace: 0x101, Tab: 0x102, Escape: 0x103, " ": 0x104, ArrowUp: 0x105, ArrowDown: 0x106, ArrowLeft: 0x107, ArrowRight: 0x108,
  Delete: 0x120, Home: 0x121, End: 0x122, PageUp: 0x123, PageDown: 0x124,
};
// As in crates/platform/src/web/window.rs.
export const KEY_UP = 0, KEY_DOWN = 1, RELEASE = 2, PRESS = 3, PLACE = 4, WAY = 5, WHEEL = 6, BLUR = 7, FULL = 8;
// Not for the platform layer: a short touch with the button that
// is pressed if the game has nothing there (or 0), the page goes out of sight,
// and rows of the supplies.
export const TAP = 20, AWAY = 21, SCROLL = 22;
// What is on the picture, as in apps/forger/src/touch/situation.rs.
export const SITUATION = {
  WORLD: 1, BAG: 2, WRITES: 4, READS: 8, SEAT: 16, ENGINE: 32, MAY_FLY: 64, DIARY: 128, ONLINE: 256, CAPTURED: 512, TALKS: 1024, MACHINE: 2048, WORLDS: 4096, FILM: 8192,
};
// Levels of detail, as many as in apps/forger/src/touch/detail.rs.
export const LEVELS = 6;
