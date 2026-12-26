// Saving worlds as a file and loading them from one. The game reads its list
// of worlds when its menu begins, so the page starts anew afterwards.

import { pack, unpack } from "./zip.js";

const ROOT = "home/.forger/worlds/", INDEX = "index.json";
const text = (value) => new TextEncoder().encode(JSON.stringify(value));
const json = (bytes) => JSON.parse(new TextDecoder().decode(bytes));

/// All worlds of `store` as a file, or null if there are none.
export async function worlds(store) {
  const files = (await store.all()).filter(([path]) => path.startsWith(ROOT));
  if (!files.some(([path]) => path.endsWith("/world.json"))) return null;
  return pack(files.map(([path, bytes]) => [`worlds/${path.slice(ROOT.length)}`, bytes]));
}

/// Adds the worlds of a file to those of `store`. None is replaced: a world
/// with a name in use gets a new folder. Returns how many there were.
export async function add(store, file) {
  const found = new Map();
  let list = [];
  for (const [path, bytes] of await unpack(new Uint8Array(await file.arrayBuffer()))) {
    // Also an archive of the folder ~/.forger or of one world.
    const parts = path.split("/").filter((p) => p && p !== "." && p !== "..");
    if (parts.at(-1) === INDEX) list = json(bytes).worlds ?? [];
    if (parts.length < 2 || !/^world.*\.json$/.test(parts.at(-1))) continue;
    const id = parts.at(-2);
    if (!found.has(id)) found.set(id, new Map());
    found.get(id).set(parts.at(-1), bytes);
  }
  const own = await store.all();
  const old = own.find(([path]) => path === ROOT + INDEX);
  const index = old ? json(old[1]) : {};
  index.worlds ??= [];
  const used = new Set([...index.worlds.map((w) => w.id), ...own.map(([path]) => path.slice(ROOT.length).split("/")[0])]);
  const changes = [];
  let count = 0;
  for (const [id, files] of found) {
    if (!files.has("world.json")) continue;
    const world = json(files.get("world.json"));
    const known = list.find((w) => w.id === id) ?? world;
    let free = id.toLowerCase().replace(/[^a-z0-9_-]+/g, "-").slice(0, 60) || "world";
    for (let i = 2; used.has(free); i++) free = `${id.toLowerCase().replace(/[^a-z0-9_-]+/g, "-").slice(0, 60)}-${i}`;
    used.add(free);
    index.worlds.push({ ...known, id: free, name: String(known.name ?? world.name ?? id), seed: Number(known.seed ?? world.seed ?? 42), land: Number(known.land ?? world.land ?? 0) });
    // The world knows its own folder, too.
    if ("id" in world) files.set("world.json", text({ ...world, id: free }));
    for (const [name, bytes] of files) changes.push([`${ROOT}${free}/${name}`, bytes]);
    count++;
  }
  if (count) await store.put([...changes, [ROOT + INDEX, text(index)]]);
  return count;
}
