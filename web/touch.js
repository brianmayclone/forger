// Playing with fingers: a stick, buttons and swipes over the picture. The game
// gets the same keys and buttons as from a keyboard and a mouse. Only made on
// phones and tablets, see `mobile`.

import { NAMED, KEY_UP, KEY_DOWN, RELEASE, PRESS, PLACE, WAY, WHEEL, BLUR, TAP, SCROLL, SITUATION } from "./events.js";
import { words } from "./words.js";

const { WORLD, BAG, WRITES, READS, SEAT, ENGINE, MAY_FLY, DIARY, ONLINE, CAPTURED, TALKS } = SITUATION;
// A finger that moves less, in points of the page, stays in its place.
const STILL = 10;
// Milliseconds until a resting finger digs.
const REST = 280;
// Points of the page per step in a list.
const ROW = 40;
// How far the stick goes, and from where on it means running.
const REACH = 46, RUN = 74;

const line = (d) => `<path d="${d}"/>`;
const ICONS = {
  menu: line("M5 7h14M5 12h14M5 17h14"),
  bag: line("M7 9a5 5 0 0 1 10 0v10H7zM9 14h6M10 5V3h4v2"),
  more: '<g fill="currentColor"><circle cx="6" cy="12" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="18" cy="12" r="1.2"/></g>',
  jump: line("M12 19V6M6 12l6-6 6 6"),
  sneak: line("M12 5v13M6 12l6 6 6-6"),
  strike: line("M5 19 15 9M9 4c5-1 9 2 11 7l-4-2-3-3z"),
  use: line("M8 13V6a1.5 1.5 0 0 1 3 0v5-7a1.5 1.5 0 0 1 3 0v7-5a1.5 1.5 0 0 1 3 0v8c0 4-2 6-5 6s-4-1-7-7a1.5 1.5 0 0 1 3-1z"),
  map: line("m4 6 5-2 6 2 5-2v14l-5 2-6-2-5 2zM9 4v14M15 6v14"),
  diary: line("M6 4h12v16H6zM9 4v16M12 8h3"),
  helper: line("M12 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM5 20c0-4 3-6 7-6s7 2 7 6"),
  toss: line("M4 17c3-8 8-10 14-9M14 4l5 4-4 5"),
  talk: line("M4 5h16v11H11l-4 4v-4H4z"),
  fly: line("M3 9c4-1 6 1 9 5 3-4 5-6 9-5M12 14v5"),
  view: line("M3 12c5-7 13-7 18 0-5 7-13 7-18 0zM12 14.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z"),
  whistle: line("M4 10h9l7-3v10l-7-3H4zM8 14v4"),
  uncouple: line("M4 12h5M15 12h5M9 8v8M15 8v8"),
  close: line("m6 6 12 12M18 6 6 18"),
  full: line("M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"),
  window: line("M9 4v5H4M20 9h-5V4M15 20v-5h5M4 15h5v5"),
  write: line("M3 7h18v10H3zM7 10h.1M11 10h.1M15 10h.1M8 14h8"),
};

export const icon = (name) => `<svg viewBox="0 0 24 24">${ICONS[name]}</svg>`;

/// Phones and tablets. Computers with a touch screen have a mouse as well.
export function mobile() {
  const asked = new URLSearchParams(location.search).get("touch");
  if (asked !== null) return asked !== "0";
  const tablet = navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1;
  return navigator.userAgentData?.mobile === true || tablet || /Android|iPhone|iPad/.test(navigator.userAgent);
}

const letter = (c) => [NAMED[c] ?? c.codePointAt(0), NAMED[c] && c !== " " ? 0 : c.codePointAt(0)];

/// Nothing to read or to write is in the way.
const playing = (s) => s & WORLD && !(s & (BAG | WRITES | READS));

export class Touch {
  /// `place` turns a position on the page into one of the picture.
  /// `full` changes to the whole screen and back, if the browser can.
  constructor(root, stage, event, place, full, points) {
    this.points = points;
    this.fields = [];
    Object.assign(this, { root, stage, event, place, full });
    this.state = 0;
    /// Fingers on the picture by their number.
    this.fingers = new Map();
    this.held = new Set();
    this.build();
    for (const [what, work] of [["pointerdown", this.begin], ["pointermove", this.move], ["pointerup", this.end], ["pointercancel", this.end]]) stage.addEventListener(what, work.bind(this));
    // iPhones would zoom, select or scroll otherwise.
    for (const what of ["touchstart", "touchmove", "gesturestart", "dblclick"]) document.addEventListener(what, (e) => e.target !== this.text && !e.target.closest?.("#keep, #full, #card") && e.preventDefault(), { passive: false });
  }

  build() {
    const add = (parent, kind, name) => parent.appendChild(Object.assign(document.createElement(kind), { className: name }));
    const { root } = this;
    this.stick = add(root, "div", "stick");
    this.knob = add(this.stick, "i", "");
    this.top = add(root, "div", "top");
    this.extra = add(root, "div", "extra");
    this.hand = add(root, "div", "hand");
    this.buttons = [];
    const button = (parent, name, shown, down, up) => {
      const b = add(parent, "button", name);
      b.type = "button";
      b.ariaLabel = words.touch[name] ?? words[name];
      b.innerHTML = icon(name);
      this.press(b, down, up);
      this.buttons.push([b, shown]);
      return b;
    };
    const tap = (c) => () => this.key(c);
    button(this.top, "write", (s) => s & WRITES, null, () => this.write(this.fields.find((f) => f[4])));
    button(this.top, "close", (s) => s & WORLD && s & (BAG | READS), null, () => {
      this.text.blur();
      this.key(this.state & BAG && !(this.state & WRITES) ? "e" : "Escape");
    });
    button(this.top, "bag", playing, tap("e"));
    this.unfold = button(this.top, "more", playing, () => this.fold(!this.extra.classList.contains("open")));
    // On release, or the same finger would touch the menu below.
    button(this.top, "menu", playing, null, tap("Escape"));
    const extra = (name, shown, c) => button(this.extra, name, (s) => playing(s) && shown(s), () => {
      this.fold(false);
      this.key(c);
    });
    extra("map", () => true, "m");
    extra("diary", (s) => s & DIARY, "j");
    extra("helper", (s) => !(s & ENGINE), "h");
    extra("toss", () => true, "q");
    extra("talk", (s) => s & ONLINE, "t");
    this.fly = extra("fly", (s) => s & MAY_FLY, "g");
    // On release, as browsers ask for a finished touch.
    if (this.full) this.whole = button(this.extra, "full", playing, null, () => {
      this.fold(false);
      this.full();
    });
    button(this.hand, "whistle", (s) => playing(s) && s & ENGINE, tap("h"));
    button(this.hand, "uncouple", (s) => playing(s) && s & ENGINE, tap("x"));
    button(this.hand, "view", (s) => playing(s) && s & SEAT, tap("v"));
    button(this.hand, "strike", playing, () => this.event(PRESS, 1), () => this.event(RELEASE, 1));
    button(this.hand, "use", playing, () => this.event(PRESS, 2), () => this.event(RELEASE, 2));
    // Stays down until the next touch, so that the thumb is free.
    this.sneak = button(this.hand, "sneak", playing, () => this.hold("c", !this.held.has("c")));
    button(this.hand, "jump", playing, () => this.hold(" ", true), () => this.hold(" ", false));

    // Brings the keyboard of the phone.
    this.text = add(root, "textarea", "");
    Object.assign(this.text, { autocapitalize: "sentences", autocomplete: "off", spellcheck: false, rows: 1, ariaLabel: words.touch.write });
    this.text.setAttribute("autocorrect", "off");
    this.text.setAttribute("enterkeyhint", "done");
    this.known = "";
    this.text.addEventListener("blur", () => {
      this.active = undefined;
      this.stage.style.transform = "";
    });
    for (const what of ["resize", "scroll"]) window.visualViewport?.addEventListener(what, () => this.reveal());
    this.text.addEventListener("input", (e) => {
      if (!e.isComposing) this.typed();
    });
    this.text.addEventListener("compositionend", () => this.typed());
    this.text.addEventListener("beforeinput", (e) => {
      if (!e.isComposing && ["insertLineBreak", "insertParagraph"].includes(e.inputType)) {
        e.preventDefault();
        this.key("Enter");
        this.text.blur();
      }
    });
    for (const what of ["keydown", "keyup"]) this.text.addEventListener(what, (e) => {
      e.stopPropagation();
      if (e.key !== "Enter" || e.isComposing) return;
      e.preventDefault();
      if (what === "keydown") {
        this.key("Enter");
        this.text.blur();
      }
    });
  }

  fieldAt([x, y]) {
    return this.fields.find(([l, t, w, h]) => x >= l && x < l + w && y >= t && y < t + h);
  }

  // This must happen in the gesture itself, before the worker gets the tap.
  write(field) {
    if (this.active !== field || document.activeElement !== this.text) {
      this.limit = field?.[5] || Infinity;
      this.widths = field?.[5] ? field.slice(6) : Array(40).fill(1);
      this.text.value = this.known = " ".repeat(this.widths.length);
    }
    this.active = field;
    this.text.focus({ preventScroll: true });
    this.text.setSelectionRange(this.text.value.length, this.text.value.length);
    this.reveal();
  }

  reveal() {
    const view = window.visualViewport;
    if (!this.active || !view || document.activeElement !== this.text) return;
    const [, y, , h] = this.active;
    const scale = this.stage.clientHeight / this.points()[1];
    const bottom = (y + h) * scale;
    const shift = Math.max(view.offsetTop + 12 - y * scale, Math.min(0, view.offsetTop + view.height - bottom - 12));
    this.stage.style.transform = shift ? `translateY(${shift}px)` : "";
  }

  press(b, down, up) {
    b.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      b.setPointerCapture(e.pointerId);
      b.classList.add("down");
      down?.();
    });
    const end = (e) => {
      if (!b.classList.contains("down")) return;
      b.classList.remove("down");
      if (e.type === "pointerup" || down) up?.();
    };
    for (const what of ["pointerup", "pointercancel"]) b.addEventListener(what, end);
  }

  /// What was written since the last time, as keys. Phones change whole words.
  typed() {
    const [old, now] = [[...this.known], [...this.text.value]];
    let same = 0;
    while (same < old.length && same < now.length && old[same] === now[same]) same++;
    for (let i = same; i < old.length; i++) this.key("Backspace");
    this.widths.length = same;
    let used = this.widths.reduce((sum, n) => sum + n, 0);
    const accepted = old.slice(0, same);
    const encoder = new TextEncoder();
    for (const c of now.slice(same)) {
      if (c === "\n") {
        this.key("Enter");
        this.text.blur();
        break;
      }
      // Match the game even when a phone replaces a whole word. A rejected
      // character must never cause a Backspace in the following edit.
      const size = encoder.encode(c).length;
      if (used + size > this.limit || /[\x00-\x1f\x7f-\x9f]/.test(c)) continue;
      used += size;
      this.widths.push(size);
      accepted.push(c);
      // A printed character is not a key code. U+0100 would mean Enter.
      this.event(KEY_DOWN, 0, c.codePointAt(0), 0);
      this.event(KEY_UP, 0, c.codePointAt(0), 0);
    }
    this.known = accepted.join("");
    if (this.text.value !== this.known) this.text.value = this.known;
  }

  key(c) {
    this.event(KEY_DOWN, ...letter(c), 0);
    this.event(KEY_UP, ...letter(c), 0);
  }

  hold(c, on) {
    if (this.held.has(c) === on) return;
    this.held[on ? "add" : "delete"](c);
    this.event(on ? KEY_DOWN : KEY_UP, ...letter(c), 0);
    this.sneak.classList.toggle("on", this.held.has("c"));
  }

  fold(open) {
    this.extra.classList.toggle("open", open);
  }

  /// The game is somewhere else now.
  situation(state, fields = []) {
    this.fields = fields;
    if (this.active) {
      this.active = fields.find((field) => field[4]);
      if (this.active) this.reveal();
      else this.text.blur();
    }
    const old = this.state;
    this.state = state;
    this.root.hidden = false;
    for (const [b, shown] of this.buttons) b.hidden = !shown(state);
    const free = playing(state);
    this.stick.hidden = !free;
    this.root.classList.toggle("drives", !!(state & ENGINE));
    this.root.classList.toggle("packs", !!(state & BAG));
    if (!free) this.fold(false);
    // The world wants a click before it takes the mouse for looking around.
    if (state & WORLD && !(state & (BAG | WRITES | CAPTURED))) {
      this.letGo();
      this.event(PRESS, 1);
      this.event(RELEASE, 1);
    }
    if (old & WRITES && !(state & WRITES)) this.text.blur();
  }

  letGo() {
    for (const c of [...this.held]) this.hold(c, false);
    for (const f of this.fingers.values()) {
      clearTimeout(f.timer);
      if (f.digs) this.event(RELEASE, 1);
    }
    this.fingers.clear();
    this.lean(null);
  }

  begin(e) {
    if (e.pointerType === "mouse") return;
    e.preventDefault();
    this.stage.setPointerCapture(e.pointerId);
    this.fold(false);
    const f = { x: e.clientX, y: e.clientY, from: [e.clientX, e.clientY], moved: false, row: 0 };
    const free = !this.stick.hidden;
    const [w, h] = [innerWidth, innerHeight];
    if (free && ![...this.fingers.values()].some((o) => o.stick) && f.x < w * 0.42 && f.y > h * 0.35) f.stick = true;
    else if (free) f.looks = true;
    this.fingers.set(e.pointerId, f);
    if (f.stick) {
      // The stick comes to the thumb, not the other way around.
      this.stick.style.left = `${f.x}px`;
      this.stick.style.top = `${f.y}px`;
      this.stick.classList.add("near");
    } else if (f.looks) {
      f.timer = setTimeout(() => {
        f.digs = true;
        navigator.vibrate?.(12);
        this.event(PRESS, 1);
      }, REST);
    } else {
      this.event(PLACE, ...this.place(e));
    }
  }

  move(e) {
    const f = this.fingers.get(e.pointerId);
    if (!f) return;
    const [dx, dy] = [e.clientX - f.x, e.clientY - f.y];
    if (Math.hypot(e.clientX - f.from[0], e.clientY - f.from[1]) > STILL && !f.moved) {
      f.moved = true;
      if (!f.digs) clearTimeout(f.timer);
    }
    if (f.stick) return this.lean([e.clientX - f.from[0], e.clientY - f.from[1]]);
    if (!f.moved && !f.digs) return;
    [f.x, f.y] = [e.clientX, e.clientY];
    if (f.looks) {
      const way = [(f.rest?.[0] ?? 0) + dx * 1.2, (f.rest?.[1] ?? 0) + dy * 1.2];
      const whole = way.map(Math.trunc);
      f.rest = [way[0] - whole[0], way[1] - whole[1]];
      if (whole[0] || whole[1]) this.event(WAY, ...whole);
    } else {
      f.row += dy;
      const rows = Math.trunc(f.row / ROW);
      f.row -= rows * ROW;
      if (rows && this.state & BAG) this.event(SCROLL, -rows);
      else for (let i = 0; i < Math.abs(rows); i++) this.event(WHEEL, Math.sign(rows));
    }
  }

  end(e) {
    const f = this.fingers.get(e.pointerId);
    if (!f) return;
    this.fingers.delete(e.pointerId);
    clearTimeout(f.timer);
    if (f.stick) {
      this.lean(null);
      // The bar below reaches under the stick.
      if (!f.moved && e.type === "pointerup") this.event(TAP, ...this.place(e), 0);
      return;
    }
    if (f.digs) return this.event(RELEASE, 1);
    if (f.moved || e.type === "pointercancel") return;
    // In the world the game first looks whether something lies there.
    const { state } = this;
    const button = f.looks || state & TALKS ? 2 : state & READS ? 0 : 1;
    const at = this.place(e);
    const field = this.fieldAt(at);
    if (field) this.write(field);
    else this.text.blur();
    // A chat line is already accepting text. A click behind it uses a tool.
    if (state & WORLD && state & WRITES && !(state & BAG)) return;
    this.event(PLACE, ...at);
    this.event(TAP, ...at, button);
  }

  /// Where the stick stands, from its middle, as the four keys for walking.
  lean(to) {
    const far = to ? Math.hypot(...to) : 0;
    const [x, y] = far > 12 ? [to[0] / far, to[1] / far] : [0, 0];
    const runs = far > RUN && y < -0.7;
    if (runs && !this.runs) {
      // Twice in a row means running.
      this.hold("w", false);
      for (let i = 0; i < 2; i++) this.key("w");
    } else if (!runs && this.runs && far < RUN * 0.8) {
      this.hold("w", false);
      this.runs = false;
    }
    this.runs ||= runs;
    if (!to) this.runs = false;
    this.hold("w", y < -0.38);
    this.hold("s", y > 0.38);
    this.hold("a", x < -0.38);
    this.hold("d", x > 0.38);
    const k = Math.min(far, REACH) / (far || 1);
    this.knob.style.transform = to ? `translate(${to[0] * k}px, ${to[1] * k}px)` : "";
    this.stick.classList.toggle("fast", this.runs);
    if (to) return;
    this.stick.classList.remove("near");
    this.stick.style.left = this.stick.style.top = "";
  }

  blur() {
    this.text.blur();
    this.letGo();
    this.event(BLUR);
  }
}
