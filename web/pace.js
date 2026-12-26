// Keeps phones cool: a limit for the pictures per second, fewer where nothing
// happens, and less detail if the phone does not reach the limit. Browsers do
// not tell how warm a phone is, but a warm one gets slower.

// From apps/forger/src/touch.rs.
const WORLD = 1, BAG = 2, WRITES = 4, READS = 8, SEAT = 16;
export const LEVELS = 6;
// A careful beginning, better comes by itself.
const FIRST = 2;
// Pictures per second in menus, and in a world nobody touches for a while.
const CALM = 20, ASLEEP = 15, SLEEP = 60000;
// Milliseconds to watch at a time, and to let a change or a new world settle.
const WATCH = 3000, SETTLE = 4000;
// Milliseconds without trouble before more detail is tried, and the most.
const TRY = 15000, LONGEST = 600000;

export class Pace {
  /// `use` gets the level of detail whenever it changes.
  constructor(kept, use) {
    const level = Number.parseInt(kept, 10);
    this.level = level >= 0 && level < LEVELS ? level : FIRST;
    this.use = use;
    this.last = this.before = this.touched = -Infinity;
    this.wait = TRY;
    this.raised = -Infinity;
    this.settle(0);
    use(this.level);
  }

  settle(until) {
    this.until = until;
    this.spent = this.pictures = 0;
  }

  /// Somebody touched the picture.
  moved() {
    this.awake = true;
  }

  /// Whether a picture is wanted now. `asked` is the limit that the player
  /// chose, and 256 more if details may be left out.
  due(now, situation, asked) {
    if (this.awake || this.touched === -Infinity) this.touched = now;
    this.awake = false;
    const most = asked & 255 || 60, spares = asked > 255;
    const plays = !!(situation & WORLD) && !(situation & (BAG | WRITES | READS));
    const sleeps = plays && !(situation & SEAT) && now - this.touched > SLEEP;
    const limit = Math.min(most, sleeps ? ASLEEP : plays ? most : CALM);
    const step = 1000 / limit;
    // Screens are not exact.
    if (now - this.last < step - 4) return false;
    this.last = now - this.last < 2 * step ? this.last + step : now;
    const gap = now - this.before;
    this.before = now;
    if (!spares) {
      // As the player has chosen, whatever it costs.
      this.change(LEVELS - 1, now);
      this.settle(now + SETTLE);
    } else if (!plays || sleeps || gap > 1000) {
      this.settle(now + SETTLE);
    } else if (now > this.until) {
      this.watch(now, gap, most);
    }
    return true;
  }

  watch(now, gap, most) {
    this.spent += gap;
    this.pictures++;
    if (this.spent < WATCH) return;
    const part = (this.pictures * 1000) / this.spent / most;
    this.spent = this.pictures = 0;
    if (part < 0.85) {
      // More was too much, so the next try comes later.
      if (now - this.raised < 2 * TRY) this.wait = Math.min(LONGEST, this.wait * 2);
      this.good = now;
      this.change(this.level - (part < 0.5 ? 2 : 1), now);
    } else if (part < 0.94) {
      this.good = now;
    } else if (now - (this.good ??= now) >= this.wait && this.level < LEVELS - 1) {
      this.good = this.raised = now;
      this.change(this.level + 1, now);
    }
  }

  change(level, now) {
    level = Math.max(0, Math.min(LEVELS - 1, level));
    if (level === this.level) return;
    this.level = level;
    this.use(level);
    this.settle(now + SETTLE / 2);
  }
}
