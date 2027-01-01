// Keyboard and mouse.

import { NAMED, KEY_UP, KEY_DOWN, RELEASE, PRESS, PLACE, WAY, WHEEL, BLUR, FULL, AWAY } from "./events.js";
import { Touch, icon } from "./touch.js";
import { words } from "./words.js";

/// Not on iPhones, and an app on the home screen has the whole screen already.
const CAN = document.fullscreenEnabled && !matchMedia("(display-mode: fullscreen)").matches;
const BUTTONS = [1, 3, 2];

function numbers(key) {
  if (NAMED[key]) return [NAMED[key], key === " " ? 32 : 0];
  const f = /^F(\d+)$/.exec(key);
  if (f) return [0x13f + Number(f[1]), 0];
  const letter = [...key];
  return letter.length === 1 ? [letter[0].codePointAt(0), letter[0].codePointAt(0)] : null;
}

/// Shift 1, Ctrl 2, Alt 4 and AltGr 16, as in crates/platform/src/input.rs.
/// Windows tells AltGr as Ctrl and Alt as well.
function held(e) {
  const third = e.getModifierState("AltGraph");
  return +e.shiftKey | (third ? 16 : (e.ctrlKey << 1) | (e.altKey << 2));
}

export class Input {
  /// `send` gets lists of events. `points` is the size of the picture.
  /// `fingers` is the place for the buttons on phones, or nothing.
  /// `whole` is the button for the whole screen in the menus.
  constructor(stage, send, points, hint, fingers, whole) {
    Object.assign(this, { stage, points, hint, whole });
    this.waiting = [];
    this.send = send;
    /// The game wants the mouse for itself.
    this.wanted = false;
    this.wheel = 0;
    this.rest = [0, 0];
    this.down = new Map();
    this.left = 0;
    if (fingers) this.touch = new Touch(fingers, stage, (...one) => this.event(...one), (e) => this.where(e), CAN && (() => this.fullscreen()), points);
    whole.onclick = () => {
      this.fullscreen();
      // Or the next Enter would press it again.
      stage.focus();
    };
    this.sign();
    const on = (what, where, work) => where.addEventListener(what, work, { passive: false });

    on("keydown", window, (e) => this.key(e, true));
    on("keyup", window, (e) => this.key(e, false));
    on("mousedown", stage, (e) => this.button(e, true));
    on("mouseup", window, (e) => this.button(e, false));
    on("mousemove", stage, (e) => this.move(e));
    on("contextmenu", stage, (e) => e.preventDefault());
    on("wheel", stage, (e) => this.turn(e));
    on("blur", window, () => this.blur());
    on("visibilitychange", document, () => {
      if (!document.hidden) return;
      // Phones may end a page out of sight without a word.
      if (this.wanted) this.escape();
      this.blur();
      this.event(AWAY);
      this.flush();
    });
    on("pointerlockchange", document, () => this.lock());
    on("pointerlockerror", document, () => this.tell());
    on("fullscreenchange", document, () => {
      const full = !!document.fullscreenElement;
      // Lets the key Escape reach the game, where the browser can do that.
      if (full) navigator.keyboard?.lock?.(["Escape"]).catch(() => {});
      this.event(FULL, +full);
      this.sign();
    });
  }

  /// The button shows what it will do.
  sign() {
    const name = document.fullscreenElement ? "window" : "full";
    for (const b of [this.whole, this.touch?.whole]) if (b) Object.assign(b, { innerHTML: icon(name), title: words[name], ariaLabel: words[name] });
  }

  /// `free`: the corner of the button is empty.
  corner(free) {
    this.whole.hidden = !CAN || !free;
  }

  get locked() {
    return document.pointerLockElement === this.stage;
  }

  event(...one) {
    if (!this.waiting.length) queueMicrotask(() => this.flush());
    this.waiting.push(one);
  }

  flush() {
    if (this.waiting.length) this.send(this.waiting.splice(0));
  }

  /// Where on the picture this is.
  where(e) {
    const [w, h] = this.points(), box = this.stage.getBoundingClientRect();
    return [Math.floor(((e.clientX - box.left) * w) / box.width), Math.floor(((e.clientY - box.top) * h) / box.height)];
  }

  escape() {
    this.event(KEY_DOWN, NAMED.Escape, 0, 0);
    this.event(KEY_UP, NAMED.Escape, 0, 0);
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
      this.event(KEY_DOWN, ...both, held(e));
    } else {
      // With Shift pressed in between, the same key has another letter.
      const both = this.down.get(e.code);
      if (!both) return;
      this.down.delete(e.code);
      this.event(KEY_UP, ...both, held(e));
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
      this.event(PLACE, ...this.where(e));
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
    if (this.touch) return this.touch.blur();
    this.event(BLUR);
  }

  capture(on) {
    this.wanted = on;
    this.rest = [0, 0];
    // Fingers need no mouse to be caught.
    if (this.touch) return;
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
    this.escape();
  }

  tell() {
    this.hint.hidden = !this.wanted || this.locked;
  }

  // Buttons and keys toggle directly in the gesture. The worker asks for
  // a particular state. If activation expired, never borrow a later click.
  async fullscreen(full = !(this.pendingFull ?? document.fullscreenElement)) {
    const pending = this.pendingFull !== undefined;
    this.pendingFull = full;
    if (pending) return;
    try {
      while (this.pendingFull !== !!document.fullscreenElement) {
        const enter = this.pendingFull;
        if (enter) {
          if (!CAN || navigator.userActivation?.isActive === false) break;
          await document.documentElement.requestFullscreen({ navigationUI: "hide" });
        } else {
          await document.exitFullscreen();
        }
        // Successful changes are reported by fullscreenchange, including
        // when the user leaves via the browser. Only follow a newer request.
        if (enter === this.pendingFull) return;
      }
    } catch (why) {
      console.log(`no whole screen: ${why}`);
    } finally {
      this.pendingFull = undefined;
    }
    this.event(FULL, +!!document.fullscreenElement);
  }
}
