// Worlds as one file to keep or to take along: a ZIP archive with the same
// folders as in the other versions of the game.

const LOCAL = 0x04034b50, CENTRAL = 0x02014b50, END = 0x06054b50;
const STORED = 0, DEFLATED = 8;
// More than any world has, against files that unpack without an end.
const MOST = 512 << 20;

const TABLE = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let i = 0; i < 8; i++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n;
});
function crc(bytes) {
  let c = ~0;
  for (const b of bytes) c = TABLE[(c ^ b) & 255] ^ (c >>> 8);
  return ~c >>> 0;
}

const through = (bytes, stream) => new Blob([bytes]).stream().pipeThrough(stream);

async function inflate(bytes, size) {
  const out = new Uint8Array(size);
  let at = 0;
  const reader = through(bytes, new DecompressionStream("deflate-raw")).getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    if (at + value.length > size) throw new Error("larger than it says");
    out.set(value, at);
    at += value.length;
  }
  if (at !== size) throw new Error("not complete");
  return out;
}

/// `files` are [path, bytes].
export async function pack(files) {
  const parts = [], central = [];
  let at = 0;
  for (const [path, bytes] of files) {
    const name = new TextEncoder().encode(path);
    const packed = new Uint8Array(await new Response(through(bytes, new CompressionStream("deflate-raw"))).arrayBuffer());
    const head = new DataView(new ArrayBuffer(46));
    head.setUint32(0, CENTRAL, true);
    head.setUint16(4, 20, true);
    // Needs version 2.0, names are UTF-8, packed, 1 January 1980.
    [20, 0x800, DEFLATED, 0, 0x21].forEach((n, i) => head.setUint16(6 + i * 2, n, true));
    [crc(bytes), packed.length, bytes.length].forEach((n, i) => head.setUint32(16 + i * 4, n, true));
    head.setUint16(28, name.length, true);
    head.setUint32(42, at, true);
    const local = new DataView(new ArrayBuffer(30));
    local.setUint32(0, LOCAL, true);
    new Uint8Array(local.buffer, 4).set(new Uint8Array(head.buffer, 6, 26));
    parts.push(local, name, packed);
    central.push(head, name);
    at += 30 + name.length + packed.length;
  }
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, END, true);
  end.setUint16(8, files.length, true);
  end.setUint16(10, files.length, true);
  end.setUint32(12, central.reduce((n, p) => n + p.byteLength, 0), true);
  end.setUint32(16, at, true);
  return new Blob([...parts, ...central, end], { type: "application/zip" });
}

/// Everything in an archive as [path, bytes]. Fails if something is wrong.
export async function unpack(bytes) {
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  let end = bytes.length - 22;
  while (end >= 0 && v.getUint32(end, true) !== END) end--;
  if (end < 0) throw new Error("no archive");
  const out = [];
  let at = v.getUint32(end + 16, true), all = 0;
  for (let i = v.getUint16(end + 10, true); i > 0; i--) {
    if (v.getUint32(at, true) !== CENTRAL) throw new Error("no archive");
    const kind = v.getUint16(at + 10, true);
    const [sum, packed, size] = [16, 20, 24].map((n) => v.getUint32(at + n, true));
    const [name, extra, note] = [28, 30, 32].map((n) => v.getUint16(at + n, true));
    const local = v.getUint32(at + 42, true);
    const path = new TextDecoder().decode(bytes.subarray(at + 46, at + 46 + name));
    at += 46 + name + extra + note;
    if (path.endsWith("/")) continue;
    all += size;
    if (all > MOST) throw new Error("too large");
    const from = local + 30 + v.getUint16(local + 26, true) + v.getUint16(local + 28, true);
    const part = bytes.subarray(from, from + packed);
    if (kind !== STORED && kind !== DEFLATED) throw new Error("packed in another way");
    const content = kind === STORED ? part.slice() : await inflate(part, size);
    if (crc(content) !== sum) throw new Error(`${path} is damaged`);
    out.push([path, content]);
  }
  return out;
}
