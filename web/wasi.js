// The functions of WASI that the program calls: files, time and threads.
// Every worker has its own; files of the game are shared, saved ones belong
// to the worker of the game.

const FINE = 0, BADF = 8, EXIST = 20, INVAL = 28, ISDIR = 31, NOENT = 44, NOTSUP = 58, IO = 29;
const FOLDER = 3, FILE = 4;
const CREATE = 1, ONLY_FOLDER = 2, ONLY_NEW = 4, EMPTY = 8;
const ROOT = 3;
/// Parts of the sounds that stay in memory.
const SOUNDS = 5;

/// The program wants to end.
export class Exit extends Error {
  constructor(code) {
    super(`exit ${code}`);
    this.code = code;
  }
}

/// Waits until a file has that many bytes.
function wait(file, bytes) {
  if (!file.here) return true;
  for (;;) {
    const here = Atomics.load(file.here, 0);
    if (here < 0) return false;
    if (here >= Math.min(bytes, file.bytes.length)) return true;
    Atomics.wait(file.here, 0, here);
  }
}

export class Files {
  /// `given` are the files of the game, `saved` those of the player. `sounds`
  /// has the parts of speech and music, which are asked for when needed.
  constructor(given, saved = [], sounds = []) {
    this.files = new Map(given.map((f) => [f.path, { bytes: f.bytes, here: f.here }]));
    for (const [path, bytes] of saved) this.files.set(path, { bytes, size: bytes.length });
    this.folders = new Set(["", "home"]);
    for (const path of this.files.keys()) this.around(path);
    this.changed = new Set();
    this.parts = new Map(sounds.flatMap(({ id, files }) => [[id, id], ...files.map(([path]) => [path, id])]));
    this.wanted = new Set();
    this.arrived = new Map();
  }

  /// A file that is not there may be a sound that has to be fetched.
  ask(path) {
    const part = this.parts.get(path);
    if (part && !this.arrived.has(part)) this.wanted.add(part);
  }

  /// A part of the sounds is here. The oldest ones make room.
  arrive(part, files) {
    for (const [path, bytes] of files) this.files.set(path, { bytes, size: bytes.length });
    this.arrived.delete(part);
    this.arrived.set(part, files.map(([path]) => path));
    while (this.arrived.size > SOUNDS) {
      const [oldest, paths] = this.arrived.entries().next().value;
      for (const path of paths) this.files.delete(path);
      this.arrived.delete(oldest);
    }
  }

  around(path) {
    for (let at = path.lastIndexOf("/"); at > 0; at = path.lastIndexOf("/", at - 1)) this.folders.add(path.slice(0, at));
  }

  /// What has changed since the last time, as [path, bytes].
  changes() {
    const all = [...this.changed].map((path) => {
      const file = this.files.get(path);
      return [path, file && file.bytes.slice(0, file.size)];
    });
    this.changed.clear();
    return all;
  }
}

const size = (file) => file.size ?? file.bytes.length;

export function wasi({ memory, files, args, variables, control, thread = 0 }) {
  const text = new TextDecoder(), bytes = new TextEncoder();
  const view = () => new DataView(memory.buffer);
  const part = (at, len) => new Uint8Array(memory.buffer, at, len);
  // TextDecoder does not take shared memory.
  const read = (at, len) => text.decode(part(at, len).slice());
  const path = (at, len) => read(at, len).split("/").filter((p) => p && p !== ".").join("/");
  const open = new Map();
  // Threads share the numbers but not what is behind them.
  let next = 16 + thread * 4096;
  const lines = ["", "", ""];
  const nothing = new Int32Array(new SharedArrayBuffer(4));

  function list(texts, table, at) {
    const v = view();
    for (const t of texts) {
      v.setUint32(table, at, true);
      table += 4;
      const b = bytes.encode(t + "\0");
      part(at, b.length).set(b);
      at += b.length;
    }
    return FINE;
  }
  function sizes(texts, count, room) {
    view().setUint32(count, texts.length, true);
    view().setUint32(room, texts.reduce((n, t) => n + bytes.encode(t).length + 1, 0), true);
    return FINE;
  }
  function about(out, kind, length) {
    part(out, 64).fill(0);
    view().setUint8(out + 16, kind);
    view().setBigUint64(out + 24, 1n, true);
    view().setBigUint64(out + 32, BigInt(length), true);
    return FINE;
  }
  const now = (clock) => BigInt(Math.round((clock === 0 ? Date.now() : performance.timeOrigin + performance.now()) * 1e6));

  return {
    args_sizes_get: (count, room) => sizes(args, count, room),
    args_get: (table, at) => list(args, table, at),
    environ_sizes_get: (count, room) => sizes(variables, count, room),
    environ_get: (table, at) => list(variables, table, at),
    clock_time_get(clock, _precision, out) {
      view().setBigUint64(out, now(clock), true);
      return FINE;
    },
    random_get(at, len) {
      const some = new Uint8Array(len);
      crypto.getRandomValues(some);
      part(at, len).set(some);
      return FINE;
    },
    sched_yield: () => FINE,
    proc_exit(code) {
      throw new Exit(code);
    },
    /// Only used for sleeping.
    poll_oneoff(asks, events, count, out) {
      const v = view();
      let shortest = Infinity, which = asks;
      for (let i = 0; i < count; i++) {
        const ask = asks + i * 48;
        if (v.getUint8(ask + 8) !== 0) return NOTSUP;
        let time = v.getBigUint64(ask + 24, true);
        if (v.getUint16(ask + 40, true) & 1) time -= now(v.getUint32(ask + 16, true));
        if (Number(time) < shortest) [shortest, which] = [Number(time), ask];
      }
      if (shortest > 0) Atomics.wait(nothing, 0, 0, shortest / 1e6);
      part(events, 32).fill(0);
      v.setBigUint64(events, v.getBigUint64(which, true), true);
      v.setUint32(out, 1, true);
      return FINE;
    },

    fd_prestat_get(fd, out) {
      if (fd !== ROOT) return BADF;
      view().setUint32(out, 0, true);
      view().setUint32(out + 4, 1, true);
      return FINE;
    },
    fd_prestat_dir_name(fd, at) {
      if (fd !== ROOT) return BADF;
      part(at, 1)[0] = 47;
      return FINE;
    },
    fd_fdstat_get(fd, out) {
      if (fd > ROOT && !open.has(fd)) return BADF;
      part(out, 24).fill(0);
      view().setUint8(out, fd < ROOT ? 2 : fd === ROOT ? FOLDER : FILE);
      view().setBigUint64(out + 8, ~0n, true);
      view().setBigUint64(out + 16, ~0n, true);
      return FINE;
    },
    fd_fdstat_set_flags: () => FINE,
    fd_filestat_get(fd, out) {
      const one = open.get(fd);
      return one ? about(out, FILE, size(one.file)) : BADF;
    },
    fd_read(fd, parts, count, out) {
      const one = open.get(fd);
      if (!one) return BADF;
      let sum = 0;
      for (let i = 0; i < count; i++) {
        const at = view().getUint32(parts + i * 8, true), room = view().getUint32(parts + i * 8 + 4, true);
        const n = Math.min(room, size(one.file) - one.at);
        if (!wait(one.file, one.at + n)) return IO;
        part(at, n).set(one.file.bytes.subarray(one.at, one.at + n));
        one.at += n;
        sum += n;
      }
      view().setUint32(out, sum, true);
      return FINE;
    },
    fd_write(fd, parts, count, out) {
      const one = open.get(fd);
      if (fd !== 1 && fd !== 2 && !one) return BADF;
      if (one?.file.here) return BADF;
      let sum = 0;
      for (let i = 0; i < count; i++) {
        const at = view().getUint32(parts + i * 8, true), len = view().getUint32(parts + i * 8 + 4, true);
        sum += len;
        if (!one) {
          lines[fd] += read(at, len);
          continue;
        }
        const file = one.file, end = one.at + len;
        if (end > file.bytes.length) {
          const larger = new Uint8Array(Math.max(end, file.bytes.length * 2));
          larger.set(file.bytes.subarray(0, file.size));
          file.bytes = larger;
        }
        file.bytes.set(part(at, len), one.at);
        one.at = end;
        file.size = Math.max(file.size, end);
        files.changed.add(one.path);
      }
      if (!one) {
        const full = lines[fd].split("\n");
        lines[fd] = full.pop();
        for (const line of full) console.log(line);
      }
      view().setUint32(out, sum, true);
      return FINE;
    },
    fd_sync: () => FINE,
    fd_close: (fd) => (open.delete(fd) ? FINE : BADF),

    path_filestat_get(_fd, _flags, at, len, out) {
      const name = path(at, len), file = files.files.get(name);
      if (file) return about(out, FILE, size(file));
      files.ask(name);
      return files.folders.has(name) ? about(out, FOLDER, 0) : NOENT;
    },
    path_create_directory(_fd, at, len) {
      const name = path(at, len);
      if (files.folders.has(name) || files.files.has(name)) return EXIST;
      files.folders.add(name);
      files.around(name);
      return FINE;
    },
    path_open(_fd, _look, at, len, how, _rights, _inherit, flags, out) {
      const name = path(at, len);
      let file = files.files.get(name);
      if (!file) {
        if (files.folders.has(name)) return ISDIR;
        files.ask(name);
        if (how & ONLY_FOLDER || !(how & CREATE)) return NOENT;
        file = { bytes: new Uint8Array(256), size: 0 };
        files.files.set(name, file);
        files.around(name);
        files.changed.add(name);
      } else if (how & ONLY_NEW) {
        return EXIST;
      } else if (how & EMPTY) {
        if (file.here) return INVAL;
        file.size = 0;
        files.changed.add(name);
      }
      open.set(next, { file, path: name, at: flags & 1 ? size(file) : 0 });
      view().setUint32(out, next++, true);
      return FINE;
    },
    path_rename(_from, at, len, _to, at2, len2) {
      const old = path(at, len), name = path(at2, len2), file = files.files.get(old);
      if (!file) return NOENT;
      files.files.delete(old);
      files.files.set(name, file);
      files.around(name);
      files.changed.add(old).add(name);
      return FINE;
    },
    path_unlink_file(_fd, at, len) {
      const name = path(at, len);
      if (!files.files.delete(name)) return NOENT;
      files.changed.add(name);
      return FINE;
    },
    sock_accept: () => NOTSUP,
  };
}
