// Threads of the program. Browsers only start a worker while nobody blocks,
// and the game does. So a few workers wait from the beginning on.

export const COUNT = 4;
// Numbers in the shared `control`: size of the picture in its own points and in
// those of the screen, the last thread, then
// for each worker what it does and with what.
export const WIDTH = 0, HEIGHT = 1, REAL_WIDTH = 2, REAL_HEIGHT = 3;
const LAST = 4, FIRST = 5, EACH = 3;
const FREE = 0, TAKEN = 1, WORKS = 2;
export const NUMBERS = FIRST + COUNT * EACH;

/// `thread-spawn` of WASI: the number of the thread, or negative.
export const spawner = (control) => (start) => {
  for (let i = 0; i < COUNT; i++) {
    const at = FIRST + i * EACH;
    if (Atomics.compareExchange(control, at, FREE, TAKEN) !== FREE) continue;
    const number = Atomics.add(control, LAST, 1) + 1;
    control[at + 1] = start;
    control[at + 2] = number;
    Atomics.store(control, at, WORKS);
    Atomics.notify(control, at);
    return number;
  }
  console.log("forger: too many threads");
  return -6;
};

/// Waits for work and does it, forever.
export function serve(control, i, work) {
  const at = FIRST + i * EACH;
  for (;;) {
    const state = Atomics.load(control, at);
    if (state !== WORKS) {
      Atomics.wait(control, at, state);
      continue;
    }
    work(control[at + 2], control[at + 1]);
    Atomics.store(control, at, FREE);
  }
}
