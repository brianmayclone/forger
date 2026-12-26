// Saved games and settings: files by their path in IndexedDB.

const NAME = "forger", TABLE = "files";

function open() {
  return new Promise((done, failed) => {
    const ask = indexedDB.open(NAME, 1);
    ask.onupgradeneeded = () => ask.result.createObjectStore(TABLE);
    ask.onsuccess = () => done(ask.result);
    ask.onerror = () => failed(ask.error);
  });
}

export class Store {
  static async open() {
    const store = new Store();
    store.base = await open();
    return store;
  }

  /// All files as [path, bytes].
  all() {
    return new Promise((done, failed) => {
      const table = this.base.transaction(TABLE).objectStore(TABLE);
      const names = table.getAllKeys(), files = table.getAll();
      files.onsuccess = () => done(names.result.map((name, i) => [name, files.result[i]]));
      files.onerror = () => failed(files.error);
    });
  }

  /// Changes belong together: either all of them arrive or none. Files
  /// without bytes are deleted.
  put(changes) {
    return new Promise((done, failed) => {
      const work = this.base.transaction(TABLE, "readwrite", { durability: "strict" });
      const table = work.objectStore(TABLE);
      for (const [path, bytes] of changes) bytes ? table.put(bytes, path) : table.delete(path);
      work.oncomplete = done;
      work.onabort = work.onerror = () => failed(work.error);
    });
  }
}
