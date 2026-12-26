// The game runs in a worker, because it may wait there. The other workers
// are its threads.

import { Files, wasi, Exit } from "./wasi.js";
import { TAP, SCROLL, AWAY, PRESS, RELEASE } from "./events.js";
import { graphics } from "./gl.js";
import { Screen } from "./screen.js";
import { spawner, serve, WIDTH, HEIGHT, REAL_WIDTH, REAL_HEIGHT } from "./threads.js";

// Milliseconds to watch before the picture gets fewer points, and pictures per
// second that are enough on a phone.
const PATIENCE = 6000, ENOUGH = 28;

/// The game has set everything up and waits for pictures.
class Runs extends Error {}

const missing = (name) => () => {
  throw new Error(`threads do not ${name}`);
};

function thread({ module, memory, control, given, args, variables, place }) {
  const files = new Files(given);
  serve(control, place, (number, start) => {
    const only = (kind) => Object.fromEntries(WebAssembly.Module.imports(module).filter((i) => i.module === kind).map((i) => [i.name, missing(i.name)]));
    const program = new WebAssembly.Instance(module, {
      env: { memory },
      wasi: { "thread-spawn": spawner(control) },
      wasi_snapshot_preview1: wasi({ memory, files, args, variables, thread: number }),
      forger: only("forger"),
      gl: only("gl"),
    });
    try {
      program.exports.wasi_thread_start(number, start);
    } catch (why) {
      if (!(why instanceof Exit)) postMessage({ failed: String(why?.stack ?? why) });
    }
  });
}

/// Names every call that WebGL does not like. Slow, for ?debug in the address.
function told(gl, all) {
  const watch = ([name, work]) => [name, (...args) => {
    const out = work(...args);
    const error = name === "glGetError" ? 0 : gl.getError();
    if (error) console.log(`forger: ${name}(${args.join(", ")}): error 0x${error.toString(16)}`);
    return out;
  }];
  return Object.fromEntries(Object.entries(all).map(watch));
}

/// Reports how long pictures take without and within WebGL, for ?time
/// in the address.
function timed(all, clock) {
  return Object.fromEntries(Object.entries(all).map(([name, work]) => [name, (...args) => {
    const from = performance.now();
    const out = work(...args);
    clock.gl += performance.now() - from;
    return out;
  }]));
}

function game({ module, memory, control, given, saved, args, variables, canvas, debug, time, touch }) {
  const files = new Files(given, saved);
  const gl = canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: "high-performance", desynchronized: true });
  if (!gl) return postMessage({ failed: "no WebGL 2" });
  const screen = new Screen(gl, canvas);
  let running = false;
  const save = () => {
    const changes = files.changes();
    if (changes.length) postMessage({ changes }, changes.map(([, b]) => b?.buffer).filter(Boolean));
  };
  const clock = { gl: 0, all: 0, worst: 0, pictures: 0 };
  let calls = graphics(gl, memory, touch);
  if (debug) calls = told(gl, calls);
  // Without drawing, a processor that plays graphics card is not in the way.
  if (time === "blind") calls.glDrawArrays = calls.glDrawElements = () => {};
  if (time !== null) calls = timed(calls, clock);
  const measure = (from, before) => {
    const all = performance.now() - from;
    clock.all += all;
    clock.worst = Math.max(clock.worst, all - (clock.gl - before));
    if (++clock.pictures < 60) return;
    const each = (ms) => (ms / clock.pictures).toFixed(1);
    console.log(`forger: ${each(clock.all - clock.gl)} ms per picture for the game, ${clock.worst.toFixed(1)} at most, ${each(clock.gl)} for WebGL, memory ${memory.buffer.byteLength >> 20} MB`);
    clock.gl = clock.all = clock.worst = clock.pictures = 0;
  };
  const points = (at, w, h) => new Uint8Array(memory.buffer, at, w * h * 4);
  const program = new WebAssembly.Instance(module, {
    env: { memory },
    wasi: { "thread-spawn": spawner(control) },
    wasi_snapshot_preview1: wasi({ memory, files, args, variables }),
    gl: calls,
    forger: {
      size(out) {
        new Uint32Array(memory.buffer, out, 2).set([Atomics.load(control, WIDTH), Atomics.load(control, HEIGHT)]);
      },
      capture: (on) => postMessage({ capture: !!on }),
      show(at, w, h) {
        if (running) {
          screen.resize(control[REAL_WIDTH], control[REAL_HEIGHT]);
          return screen.show(points(at, w, h), w, h);
        }
        // Nothing drawn here is seen before the game lets go of this worker.
        const copy = points(at, w, h).slice();
        postMessage({ picture: copy, width: w, height: h }, [copy.buffer]);
      },
      save_picture(name, len, at, w, h) {
        const copy = points(at, w, h).slice();
        postMessage({ shot: new TextDecoder().decode(new Uint8Array(memory.buffer, name, len).slice()), pixels: copy, width: w, height: h }, [copy.buffer]);
      },
      sound(ring, room) {
        postMessage({ sound: { ring, room } });
        return 1;
      },
      run() {
        throw new Runs();
      },
    },
  });

  const end = (why) => {
    running = false;
    save();
    if (why instanceof Exit && why.code === 0) postMessage({ closed: true });
    else postMessage({ failed: String(why?.stack ?? why) });
  };
  try {
    program.exports._start();
    return end(new Exit(0));
  } catch (why) {
    if (!(why instanceof Runs)) return end(why);
  }
  running = true;
  save();
  let first = true, situation = -1;
  const { forger_event: event, forger_tap: tap, forger_scroll: scroll, forger_situation: asked } = program.exports;
  if (touch) program.exports.forger_touch(1);
  const step = () => {
    const from = performance.now(), before = clock.gl;
    try {
      if (!program.exports.forger_picture()) return end(new Exit(0));
    } catch (why) {
      return end(why);
    }
    if (time !== null) measure(from, before);
    save();
    if (first) postMessage({ runs: true });
    first = false;
    if (situation !== (situation = asked())) postMessage({ situation });
    return true;
  };
  // Only what comes one after the other in the world counts, not the pause
  // while a page is out of sight or a world begins.
  let last = 0, spent = 0, pictures = 0;
  const pace = (now) => {
    const gap = now - last;
    last = now;
    if ((situation & 9) !== 1 || gap > 1000) return void (spent = pictures = 0);
    spent += gap;
    pictures++;
    if (spent < PATIENCE) return;
    const speed = (pictures * 1000) / spent;
    if (speed < ENOUGH) postMessage({ slow: speed });
    spent = pictures = 0;
  };
  const picture = (now) => {
    if (touch) pace(now);
    return step() && requestAnimationFrame(picture);
  };
  requestAnimationFrame(picture);
  onmessage = ({ data }) => {
    for (const [kind, a = 0, b = 0, c = 0] of data) {
      if (!running) return;
      if (kind === TAP) tap(a, b) || (c && [PRESS, RELEASE].forEach((k) => event(k, c, 0, 0)));
      else if (kind === SCROLL) scroll(a);
      // There are no pictures out of sight, but the world has to be saved.
      else if (kind === AWAY) step();
      else event(kind, a, b, c);
    }
  };
}

onmessage = ({ data }) => (data.canvas ? game(data) : thread(data));
