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

/// `list` is from files.json: path, name on the server, size and packed size.
/// `base` is the address of that server, which may be another than of the page.
export class Loader {
  constructor(list, base) {
    this.packed = 0;
    this.all = 0;
    this.files = list.map((file) => ({
      ...file,
      name: new URL(file.name, base).href,
      bytes: new Uint8Array(new SharedArrayBuffer(file.size)),
      /// Bytes that are there, -1 after a failure.
      here: new Int32Array(new SharedArrayBuffer(4)),
    }));
  }

  /// Old files leave the store of the browser.
  async begin() {
    this.cache = await globalThis.caches?.open(CACHE).catch(() => undefined);
    const wanted = new Set(this.files.map((f) => f.name));
    for (const old of (await this.cache?.keys()) ?? []) if (!wanted.has(old.url)) this.cache.delete(old);
  }

  async load(file, progress = () => {}) {
    try {
      const packed = (await answer(this.cache, file.name)).body;
      const counted = packed.pipeThrough(new TransformStream({
        transform(part, on) {
          progress(part.length);
          on.enqueue(part);
        },
      }));
      const reader = counted.pipeThrough(new DecompressionStream("gzip")).getReader();
      let at = 0;
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        file.bytes.set(value, at);
        at += value.length;
        Atomics.store(file.here, 0, at);
        Atomics.notify(file.here, 0);
      }
      if (at !== file.size) throw new Error(`${file.name} is not complete`);
    } catch (why) {
      this.cache?.delete(file.name);
      Atomics.store(file.here, 0, -1);
      Atomics.notify(file.here, 0);
      throw why;
    }
  }
}
