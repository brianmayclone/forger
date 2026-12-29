// Speech and music. They come while the game already runs, in parts: speech by
// language and chapter, music piece by piece, and only what the game asks for.
// Without a connection the game goes on in silence.

/// Milliseconds until a part that failed is tried again, twice as long each time.
const PAUSE = 5000, LONGEST = 80000;
/// The game may ask once more while a part is on its way to it.
const WAY = 3000;

/// The part after this one, as chapters follow each other.
const next = (id) => id.replace(/\d+$/, (n) => Number(n) + 1);

export class Sounds {
  /// `about` is from files.json: `parts` with their id, name and files. `give`
  /// brings [path, bytes] of each file to the game.
  constructor(loader, about, give) {
    this.loader = loader;
    this.parts = new Map(about.parts.map((p) => [p.id, { ...p, name: new URL(p.name, new URL(about.base, location.href)).href, size: p.files.reduce((n, [, size]) => n + size, 0) }]));
    this.give = give;
    this.busy = new Set();
    this.failed = new Map();
  }

  /// The game needs this part now or soon.
  async want(id) {
    const part = this.parts.get(id), before = this.failed.get(id);
    if (!part || this.busy.has(id) || performance.now() < before?.until) return;
    this.busy.add(id);
    try {
      const bytes = new Uint8Array(part.size);
      await this.loader.part({ bytes }, { ...part, from: 0 }, () => {}, () => {});
      let at = 0;
      this.give(id, part.files.map(([path, size]) => [path, bytes.slice(at, (at += size))]));
      this.failed.delete(id);
      if (next(id) !== id) this.keep(this.parts.get(next(id)));
    } catch (why) {
      console.log(`forger: no sound yet: ${why}`);
      this.loader.cache?.delete(part.name);
      const pause = Math.min(LONGEST, (before?.pause ?? PAUSE / 2) * 2);
      this.failed.set(id, { pause, until: performance.now() + pause });
    } finally {
      setTimeout(() => this.busy.delete(id), WAY);
    }
  }

  /// Only into the store of the browser, so that it is at hand later.
  async keep(part) {
    const cache = this.loader.cache;
    if (part && cache && !(await cache.match(part.name))) cache.add(part.name).catch(() => {});
  }
}
