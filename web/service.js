// Between the page and its server: the newest version whenever there is a
// connection, the last one without. It also adds the headers that threads
// need, for servers that do not send them. The large files are kept by load.js
// and saved games are in IndexedDB, both are none of its business.

const CACHE = "forger-page";
const HEADERS = { "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Embedder-Policy": "require-corp", "Cross-Origin-Resource-Policy": "same-origin" };

/// Everything the page consists of, so that the next start works offline.
async function fill() {
  const { page } = await (await fetch("files.json", { cache: "no-cache" })).json();
  const cache = await caches.open(CACHE);
  await cache.addAll(page.map((path) => new Request(path, { cache: "no-cache" })));
}

/// Files that no longer belong to the page leave the store.
async function tidy() {
  const cache = await caches.open(CACHE);
  const about = await cache.match("files.json");
  if (!about) return;
  const wanted = new Set((await about.json()).page.map((path) => new URL(path, registration.scope).href));
  for (const old of await cache.keys()) if (!wanted.has(old.url)) await cache.delete(old);
}

function isolated(answer) {
  // Opaque answers and redirects cannot be written anew.
  if (!answer.status || answer.redirected || answer.type === "opaqueredirect") return answer;
  const headers = new Headers(answer.headers);
  for (const [name, value] of Object.entries(HEADERS)) headers.set(name, value);
  return new Response(answer.body, { status: answer.status, statusText: answer.statusText, headers });
}

async function answer(event) {
  const cache = await caches.open(CACHE);
  // One page for all addresses that differ only behind the question mark.
  const url = new URL(event.request.url);
  url.search = "";
  try {
    const fresh = await fetch(event.request, { cache: "no-cache" });
    if (fresh.ok && !fresh.redirected) event.waitUntil(cache.put(url, fresh.clone()).catch(() => {}));
    return isolated(fresh);
  } catch (why) {
    const known = await cache.match(url);
    if (known) return isolated(known);
    throw why;
  }
}

addEventListener("install", (e) => e.waitUntil(fill().then(() => skipWaiting())));
addEventListener("activate", (e) => e.waitUntil(tidy().then(() => clients.claim())));
addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== "GET" || !url.href.startsWith(registration.scope)) return;
  // Without a server for large files of their own, these lie next to the page.
  if (url.pathname.slice(new URL(registration.scope).pathname.length).startsWith("files/")) return;
  e.respondWith(answer(e));
});
