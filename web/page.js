// Loads the game, starts its workers and connects them with the page.

import { SITUATION } from "./events.js";
import { Input } from "./input.js";
import { Loader } from "./load.js";
import { Store } from "./store.js";
import { COUNT, NUMBERS, WIDTH, HEIGHT, REAL_WIDTH, REAL_HEIGHT } from "./threads.js";
import { mobile } from "./touch.js";
import { add, worlds } from "./worlds.js";
import { language, words } from "./words.js";

// The same as in .cargo/config.toml, in pages of 64 KiB.
const PAGES = { initial: 2048, maximum: 16384 };

const $ = (id) => document.getElementById(id);
const stage = $("stage"), card = $("card"), splash = $("splash");
const query = new URLSearchParams(location.search);

document.documentElement.lang = words === undefined ? "en" : language;
$("hint").textContent = words.click;

function say(text, button, details) {
  card.hidden = false;
  $("bar").hidden = !!button;
  $("words").textContent = text;
  $("again").hidden = !button;
  if (button) $("again").textContent = button;
  $("details").hidden = !details;
  $("details").textContent = details ?? "";
}
$("again").onclick = () => location.reload();

// With fingers: what the pages of the game need at least, in points of the
// picture. A world is still fine on less than a full page.
const NEEDS = { world: [500, 330], page: [560, 480], bag: [800, 670] };
const fingers = mobile();
// How much detail this phone could show the last time.
const LEVEL = "forger-detail";
const PLAIN = "forger-plain";
document.documentElement.classList.toggle("touch", fingers);

/// Size of the picture in its own points, on computers whole numbers of those
/// of the screen.
function fit(control, needs) {
  const wide = Math.max(1, Math.round(stage.clientWidth * devicePixelRatio)), high = Math.max(1, Math.round(stage.clientHeight * devicePixelRatio));
  let k = Math.max(1, Math.round(devicePixelRatio));
  if (needs) k = Math.min(devicePixelRatio, wide / needs[0], high / needs[1]);
  control[REAL_WIDTH] = wide;
  control[REAL_HEIGHT] = high;
  Atomics.store(control, WIDTH, Math.max(1, Math.floor(wide / k)));
  Atomics.store(control, HEIGHT, Math.max(1, Math.floor(high / k)));
  $("touch").style.setProperty("--point", `${k / devicePixelRatio}px`);
}

class Sound {
  /// Browsers allow sound only after a click or a key.
  constructor(memory, { ring, room }) {
    this.context = new AudioContext({ sampleRate: 48000, latencyHint: "interactive" });
    this.ready = this.context.audioWorklet.addModule("sound.js").then(() => {
      const node = new AudioWorkletNode(this.context, "forger-ring", { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { memory: memory.buffer, ring, room } });
      node.connect(this.context.destination);
      this.node = node;
    });
    this.ready.catch((why) => console.log(`forger: no sound: ${why}`));
    const wake = () => this.context.state === "running" || this.context.resume();
    for (const what of ["pointerdown", "keydown"]) window.addEventListener(what, wake);
    // Nobody wants to hear a game that is out of sight.
    document.addEventListener("visibilitychange", () => (document.hidden ? this.context.suspend() : this.context.resume()));
  }
}

/// ARGB in the numbers of the processor as a picture.
function image(points, width, height) {
  const out = new ImageData(width, height), to = out.data;
  for (let i = 0; i < to.length; i += 4) [to[i], to[i + 1], to[i + 2], to[i + 3]] = [points[i + 2], points[i + 1], points[i], 255];
  return out;
}

/// The service worker brings the headers for threads if the server has none,
/// and the page without a connection. False if the page has to load again.
async function serviced() {
  if (!navigator.serviceWorker) return true;
  const once = "forger-isolated";
  const begun = navigator.serviceWorker.register("service.js", { updateViaCache: "none" });
  if (crossOriginIsolated) {
    begun.catch((why) => console.log(`forger: no service worker: ${why}`));
    sessionStorage.removeItem(once);
    return true;
  }
  if (sessionStorage.getItem(once)) return true;
  try {
    await begun;
    if (!navigator.serviceWorker.controller) await new Promise((done, failed) => {
      navigator.serviceWorker.addEventListener("controllerchange", done, { once: true });
      setTimeout(() => failed(new Error("it does not start")), 15000);
    });
  } catch (why) {
    console.log(`forger: no service worker: ${why}`);
    return true;
  }
  sessionStorage.setItem(once, "1");
  location.reload();
  return false;
}

async function start() {
  if (!globalThis.WebAssembly || !globalThis.OffscreenCanvas || !globalThis.DecompressionStream || !$("picture").transferControlToOffscreen) return say(words.old, words.reload);
  if (!(await serviced())) return;
  if (!crossOriginIsolated) return say(globalThis.SharedArrayBuffer ? words.isolated : words.old, words.reload);
  say(words.loading);

  // Two games would write over each other's worlds.
  const mine = await new Promise((done) => {
    navigator.locks.request("forger", { ifAvailable: true }, (lock) => {
      done(!!lock);
      return lock && new Promise(() => {});
    });
  });
  if (!mine) return say(words.other, words.reload);

  const about = await (await fetch("files.json", { cache: "no-cache" })).json();
  $("version").textContent = `${words.trial} ${about.version}`;
  const loader = new Loader(about.files, new URL(about.base, location.href), fingers);
  await loader.begin();
  // Only what the start needs. The rest comes while the game already runs.
  const first = loader.files.filter((f) => !f.later), later = loader.files.filter((f) => f.later);
  const all = first.reduce((n, f) => n + f.packed, 0);
  let here = 0;
  const progress = (n) => {
    here += n;
    $("bar").firstElementChild.style.width = `${Math.min(100, (here / all) * 100)}%`;
  };
  const program = loader.files.find((f) => f.path === "forger.wasm");
  const [saved, module] = await Promise.all([
    Store.open().then(async (store) => ({ store, files: await store.all() })),
    loader.load(program, progress).then(() => WebAssembly.compile(program.bytes.slice())),
    ...first.filter((f) => f !== program).map((f) => loader.load(f, progress)),
  ]);
  for (const file of later) loader.load(file).catch((why) => console.log(`forger: ${why}`));
  say(words.starting);

  const memory = new WebAssembly.Memory({ ...PAGES, shared: true });
  const control = new Int32Array(new SharedArrayBuffer(NUMBERS * 4));
  let needs = fingers ? NEEDS.page : null;
  fit(control, needs);
  const given = loader.files.filter((f) => f !== program).map(({ path, bytes, here }) => ({ path, bytes, here }));
  const args = ["forger", ...(query.get("args") ?? "").split(" ").filter(Boolean)];
  // Where the graphics were lost before the first picture, this version does
  // with plain shaders. The next version tries the good ones again.
  const plain = localStorage.getItem(PLAIN) === about.version;
  if (plain) args.push("--software");
  const variables = ["HOME=/home", "FORGER_DATA=/data", `FORGER_LANG=${language}`];
  if (query.has("script")) {
    saved.files.push(["script", new Uint8Array(await (await fetch(query.get("script"))).arrayBuffer())]);
    variables.push("FORGER_SCRIPT=/script");
  }
  const common = { module, memory, control, given, args, variables };
  const make = (name) => new Worker("worker.js", { type: "module", name });
  const threads = Array.from({ length: COUNT }, (_, place) => {
    const thread = make(`forger-thread-${place}`);
    thread.postMessage({ ...common, place });
    return thread;
  });
  const game = make("forger");
  const canvas = $("picture").transferControlToOffscreen();
  game.postMessage({ ...common, saved: saved.files, canvas, debug: query.has("debug"), time: query.get("time"), touch: fingers, level: localStorage.getItem(LEVEL) }, [canvas]);

  new ResizeObserver(() => fit(control, needs)).observe(stage);
  const input = new Input(stage, (events) => game.postMessage(events), () => [control[WIDTH], control[HEIGHT]], $("hint"), fingers ? $("touch") : null, $("full"));
  const over = (text, button, details) => {
    input.capture(false);
    [game, ...threads].forEach((w) => w.terminate());
    $("touch").hidden = $("keep").hidden = $("full").hidden = true;
    if (document.fullscreenElement) document.exitFullscreen();
    say(text, button, details);
  };
  const note = (text) => {
    $("hint").textContent = text;
    $("hint").hidden = false;
    setTimeout(() => {
      $("hint").textContent = words.click;
      input.tell();
    }, 5000);
  };
  $("save").textContent = words.save;
  $("load").textContent = words.load;
  $("save").onclick = async () => {
    const file = await worlds(saved.store).catch((why) => console.log(`forger: ${why}`));
    if (!file) return note(words.none);
    const link = Object.assign(document.createElement("a"), { href: URL.createObjectURL(file), download: `forger-${new Date().toISOString().slice(0, 10)}.zip` });
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  };
  $("load").onclick = () => $("file").click();
  $("file").onchange = async () => {
    const [file] = $("file").files;
    $("file").value = "";
    if (!file) return;
    try {
      // The game reads its list anew from the beginning.
      if (await add(saved.store, file)) return location.reload();
      note(words.none);
    } catch (why) {
      console.log(`forger: ${why?.stack ?? why}`);
      note(words.damaged);
    }
  };
  // Worlds that the browser shall not throw away when it needs room.
  let precious = false, kept = false;
  const told = {
    picture({ picture, width, height }) {
      card.hidden = true;
      splash.hidden = false;
      if (splash.width !== width || splash.height !== height) [splash.width, splash.height] = [width, height];
      splash.getContext("2d").putImageData(image(picture, width, height), 0, 0);
    },
    runs() {
      splash.hidden = card.hidden = true;
      stage.focus();
      globalThis.forgerRuns = true;
    },
    capture({ capture }) {
      input.capture(capture);
      // Some browsers ask the player, so this waits for a pause.
      if (!capture && precious) navigator.storage?.persist?.();
      precious &&= capture;
    },
    sound({ sound }) {
      globalThis.forgerSound = new Sound(memory, sound);
    },
    changes({ changes }) {
      precious ||= !kept && changes.some(([path]) => path.includes("/worlds/"));
      kept ||= precious;
      saved.store.put(changes).catch((why) => {
        console.log(`forger: not saved: ${why}`);
        $("hint").textContent = words.unsaved;
        $("hint").hidden = false;
      });
    },
    situation({ situation }) {
      $("keep").hidden = !(situation & SITUATION.WORLDS);
      // In a world the mouse is caught, and fingers find it under "More".
      const plays = situation & SITUATION.WORLD && !(situation & SITUATION.READS);
      input.corner(!plays);
      if (!fingers) return;
      needs = situation & SITUATION.MACHINE ? NEEDS.bag : plays ? NEEDS.world : NEEDS.page;
      fit(control, needs);
      input.touch.situation(situation);
    },
    level({ level }) {
      console.log(`forger: detail ${level}`);
      localStorage.setItem(LEVEL, level);
    },
    // For tests, see tools/web_play.mjs.
    shot({ shot, pixels, width, height }) {
      (globalThis.forgerShots ??= []).push({ name: shot, image: image(pixels, width, height) });
    },
    lost({ lost, early }) {
      if (early) localStorage.setItem(PLAIN, about.version);
      if (plain) lost.push("plain");
      // The next start is careful.
      localStorage.setItem(LEVEL, 0);
      // Only shown, for those who report it. Nothing is sent.
      over(words.lost, words.again, [...lost, document.hidden ? "out of sight" : "in sight"].join("\n"));
    },
    closed: () => over(words.closed, words.again),
    failed: ({ failed }) => over(words.failed, words.reload, failed),
  };
  for (const worker of [game, ...threads]) {
    worker.onmessage = ({ data }) => told[Object.keys(data)[0]](data);
    worker.onerror = (e) => over(words.failed, words.reload, `${e.message} ${e.filename}:${e.lineno}`);
  }
}

start().catch((why) => {
  console.log(`forger: ${why?.stack ?? why}`);
  say(words.network, words.reload, String(why));
});
