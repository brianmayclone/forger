// Brings the packed files of the game into shared memory. Large ones may
// still be on their way while the game reads them, see `wait` in wasi.js.

const CACHE = "forger-files";

async function answer(cache, url) {
  const known = await cache?.match(url);
  if (known) return known;
  const fresh = await fetch(url);
  if (!fresh.ok) throw new Error(`${url}: ${fresh.status}`);
  // Keeping it is a help for the next start, not a condition.
  cache?.put(url, fresh.clone()).catch(() => {});
  return fresh;
}

/// `list` is from files.json: path, size and the parts that are packed one by
/// one. `base` is the address of their server, which may be another than of
/// the page. `small` leaves out what is only for large screens. `others` are
/// addresses that stay in the store as well.
export class Loader {
  constructor(list, base, small, others = []) {
    this.others = others;
    this.files = list.map((file) => {
      const parts = file.parts.map((p) => ({ ...p, name: new URL(p.name, base).href, left: small && p.fine }));
      return {
        ...file,
        parts,
        packed: parts.reduce((n, p) => n + (p.left ? 0 : p.packed), 0),
        bytes: new Uint8Array(new SharedArrayBuffer(file.size)),
        /// Bytes that are there, -1 after a failure.
        here: new Int32Array(new SharedArrayBuffer(4)),
      };
    });
  }

  /// Old files leave the store of the browser.
  async begin() {
    this.cache = await globalThis.caches?.open(CACHE).catch(() => undefined);
    const wanted = new Set(this.files.flatMap((f) => f.parts.map((p) => p.name)).concat(this.others));
    for (const old of (await this.cache?.keys()) ?? []) if (!wanted.has(old.url)) this.cache.delete(old);
  }

  async load(file, progress = () => {}) {
    const reached = (at) => {
      Atomics.store(file.here, 0, at);
      Atomics.notify(file.here, 0);
    };
    let now;
    try {
      for (now of file.parts) {
        if (!now.left) await this.part(file, now, progress, reached);
        // What was left out stays empty.
        reached(now.from + now.size);
      }
    } catch (why) {
      this.cache?.delete(now.name);
      reached(-1);
      throw why;
    }
  }

  async part(file, { name, from, size }, progress, reached) {
    const packed = (await answer(this.cache, name)).body;
    const counted = packed.pipeThrough(new TransformStream({
      transform(part, on) {
        progress(part.length);
        on.enqueue(part);
      },
    }));
    const reader = counted.pipeThrough(new DecompressionStream("gzip")).getReader();
    let at = from;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      file.bytes.set(value, at);
      at += value.length;
      reached(at);
    }
    if (at !== from + size) throw new Error(`${name} is not complete`);
  }
}
