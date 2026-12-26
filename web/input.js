// Keyboard and mouse. The numbers of keys and events are those of
// crates/platform/src/input.rs and web/window.rs.

const NAMED = {
  Enter: 0x100, Backspace: 0x101, Tab: 0x102, Escape: 0x103, " ": 0x104, ArrowUp: 0x105, ArrowDown: 0x106, ArrowLeft: 0x107, ArrowRight: 0x108,
  Delete: 0x120, Home: 0x121, End: 0x122, PageUp: 0x123, PageDown: 0x124,
};
const KEY_UP = 0, KEY_DOWN = 1, RELEASE = 2, PRESS = 3, PLACE = 4, WAY = 5, WHEEL = 6, BLUR = 7, FULL = 8;
const BUTTONS = [1, 3, 2];

function numbers(key) {
  if (NAMED[key]) return [NAMED[key], key === " " ? 32 : 0];
  const f = /^F(\d+)$/.exec(key);
  if (f) return [0x13f + Number(f[1]), 0];
  const letter = [...key];
  return letter.length === 1 ? [letter[0].codePointAt(0), letter[0].codePointAt(0)] : null;
}

export class Input {
  /// `send` gets lists of events. `points` is the size of the picture.
  constructor(stage, send, points, hint) {
    Object.assign(this, { stage, points, hint });
    this.waiting = [];
    this.send = send;
    /// The game wants the mouse for itself.
    this.wanted = false;
    this.wheel = 0;
    this.rest = [0, 0];
    this.down = new Map();
    this.left = 0;
    const on = (what, where, work) => where.addEventListener(what, work, { passive: false });

    on("keydown", window, (e) => this.key(e, true));
    on("keyup", window, (e) => this.key(e, false));
    on("mousedown", stage, (e) => this.button(e, true));
    on("mouseup", window, (e) => this.button(e, false));
    on("mousemove", stage, (e) => this.move(e));
    on("contextmenu", stage, (e) => e.preventDefault());
    on("wheel", stage, (e) => this.turn(e));
    on("blur", window, () => this.blur());
    on("visibilitychange", document, () => document.hidden && this.blur());
    on("pointerlockchange", document, () => this.lock());
    on("pointerlockerror", document, () => this.tell());
    on("fullscreenchange", document, () => {
      const full = !!document.fullscreenElement;
      // Lets the key Escape reach the game, where the browser can do that.
      if (full) navigator.keyboard?.lock?.(["Escape"]).catch(() => {});
      this.event(FULL, +full);
    });
  }

  get locked() {
    return document.pointerLockElement === this.stage;
  }

  event(...one) {
    if (!this.waiting.length) queueMicrotask(() => this.send(this.waiting.splice(0)));
    this.waiting.push(one);
  }

  key(e, down) {
    const full = e.key === "F11" || (e.key === "Enter" && e.altKey);
    if (full) {
      e.preventDefault();
      if (down && !e.repeat) this.fullscreen();
      return;
    }
    // What belongs to the browser stays there: reload, tabs, tools.
    if ((e.ctrlKey || e.metaKey) && !e.getModifierState("AltGraph")) return;
    if (e.key === "F5" || e.key === "F12") return;
    if (down) {
      const both = numbers(e.key);
      if (!both) return;
      e.preventDefault();
      if (e.key === "Escape" && performance.now() - this.left < 200) return;
      this.down.set(e.code, both);
      this.event(KEY_DOWN, ...both, +e.shiftKey | (e.altKey << 2));
    } else {
      // With Shift pressed in between, the same key has another letter.
      const both = this.down.get(e.code);
      if (!both) return;
      this.down.delete(e.code);
      this.event(KEY_UP, ...both, +e.shiftKey | (e.altKey << 2));
    }
  }

  button(e, down) {
    const button = BUTTONS[e.button];
    if (!button) return;
    e.preventDefault();
    this.stage.focus();
    // This click only brings the mouse back.
    if (down && this.wanted && !this.locked) return this.ask();
    if (!this.locked) this.move(e);
    if (down || this.held === button) this.event(down ? PRESS : RELEASE, button);
    this.held = down ? button : 0;
  }

  move(e) {
    if (this.locked) {
      const k = devicePixelRatio;
      const [x, y] = [this.rest[0] + e.movementX * k, this.rest[1] + e.movementY * k];
      const way = [Math.trunc(x), Math.trunc(y)];
      this.rest = [x - way[0], y - way[1]];
      if (way[0] || way[1]) this.event(WAY, ...way);
    } else if (!this.wanted) {
      const [w, h] = this.points(), box = this.stage.getBoundingClientRect();
      this.event(PLACE, Math.floor(((e.clientX - box.left) * w) / box.width), Math.floor(((e.clientY - box.top) * h) / box.height));
    }
  }

  turn(e) {
    e.preventDefault();
    this.wheel -= e.deltaMode === 1 ? e.deltaY / 3 : e.deltaMode === 2 ? e.deltaY : e.deltaY / 100;
    const whole = Math.trunc(this.wheel);
    if (whole) this.event(WHEEL, whole);
    this.wheel -= whole;
  }

  blur() {
    this.down.clear();
    this.held = 0;
    this.event(BLUR);
  }

  capture(on) {
    this.wanted = on;
    this.rest = [0, 0];
    if (on && !this.locked) this.ask();
    if (!on && this.locked) document.exitPointerLock();
    this.tell();
  }

  async ask() {
    try {
      // The way of the mouse without the acceleration of the system.
      await this.stage.requestPointerLock({ unadjustedMovement: true });
    } catch (why) {
      if (why?.name === "NotSupportedError") await this.stage.requestPointerLock()?.catch?.(() => {});
    }
    this.tell();
  }

  lock() {
    this.tell();
    if (this.locked || !this.wanted || !document.hasFocus()) return;
    // The browser took Escape for itself, the game shall know of it.
    this.left = performance.now();
    this.event(KEY_DOWN, NAMED.Escape);
    this.event(KEY_UP, NAMED.Escape);
  }

  tell() {
    this.hint.hidden = !this.wanted || this.locked;
  }

  fullscreen() {
    const done = document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen({ navigationUI: "hide" });
    done.catch((why) => console.log(`no whole screen: ${why}`));
  }
}
