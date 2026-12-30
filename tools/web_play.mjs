#!/usr/bin/env node
// Plays the version for browsers without a window and saves pictures, for
// tests without a person. Needs tools/web.py --serve.
//
//   tools/web_play.mjs FOLDER [--browser=firefox] [--program=PATH]
//       [--args="--showcase"] [--size=1280x720] [--deeds=FILE]
//
// Deeds are lines with a time in seconds after the game runs, and
//   shot NAME | key Escape | down w | up w | type TEXT | move X Y
//   finger N X Y | lift N | tap X Y | button NAME      (with --touch)
//   click X Y [right] | hold SECONDS [right] | turn DX DY | js CODE | reload

import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

const [folder, ...rest] = process.argv.slice(2);
const option = (name, or) => rest.find((r) => r.startsWith(`--${name}=`))?.slice(name.length + 3) ?? or;
const [width, height] = option("size", "1280x720").split("x").map(Number);
const url = `${option("url", "http://127.0.0.1:8765/")}?lang=${option("lang", "de")}&args=${encodeURIComponent(option("args", ""))}${option("query", "")}${rest.includes("--touch") ? "&touch=1" : ""}`;
const profile = mkdtempSync(join(tmpdir(), "forger-browser-"));
const patience = Number(option("patience", 40));
mkdirSync(folder, { recursive: true });

const log = [];
const say = (line) => {
  log.push(line);
  console.log(line);
};
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const { open } = await import(`./web_play/${option("browser", "chrome")}.mjs`);
const browser = await open({ program: option("program"), profile, width, height, scale: Number(option("scale", 1)), fingers: rest.includes("--touch"), flags: option("flags", "").split(" ").filter(Boolean), say });
const shot = async (name) => writeFileSync(join(folder, `${name}.png`), Buffer.from(await browser.picture(), "base64"));
const text = (id) => browser.run(`document.getElementById("${id}")?.textContent ?? ""`).catch(() => "");

/// Waits until the game runs, false if it does not.
async function begin() {
  const from = Date.now();
  await browser.go(url);
  while (!(await browser.run("globalThis.forgerRuns === true").catch(() => false))) {
    const why = await text("details");
    if (why || Date.now() - from > patience * 1000) {
      say(`the game does not run: ${await text("words")} ${why}`);
      await shot("stopped");
      return false;
    }
    await sleep(100);
  }
  say(`runs after ${((Date.now() - from) / 1000).toFixed(1)} s`);
  return true;
}

let mouse = [0, 0];
const move = (x, y) => browser.move(...(mouse = [Number(x), Number(y)]));
const deeds = {
  shot,
  move,
  down: (k) => browser.down(k),
  up: (k) => browser.up(k),
  async key(k) {
    await browser.down(k);
    await sleep(60);
    await browser.up(k);
  },
  async type(...words) {
    for (const c of words.join(" ")) await deeds.key(c);
  },
  async click(x, y, button = "left") {
    await move(x, y);
    await sleep(80);
    await browser.press(...mouse, button);
    await sleep(60);
    await browser.release(...mouse, button);
  },
  // The button stays down for so many seconds, where the pointer is.
  async hold(seconds, button = "left") {
    await browser.press(...mouse, button);
    await sleep(seconds * 1000);
    await browser.release(...mouse, button);
  },
  finger: (n, x, y) => browser.finger(Number(n), Number(x), Number(y)),
  lift: (n) => browser.finger(Number(n)),
  async tap(x, y) {
    await deeds.finger(9, x, y);
    await sleep(60);
    await deeds.lift(9);
  },
  async button(name) {
    const at = await browser.run(`(() => { const b = document.querySelector("#touch button.${name}").getBoundingClientRect(); return b.width ? [b.x + b.width / 2, b.y + b.height / 2] : null; })()`);
    if (!at) throw new Error(`no button ${name}`);
    await deeds.tap(...at);
  },
  // As if a phone needs its graphics for something else, in Chrome only.
  lose: () => browser.lose(),
  // As if a phone is turned or unfolded, in Chrome only.
  size: (w, h) => browser.resize(Number(w), Number(h)),
  turn: (x, y) => move(mouse[0] + Number(x), mouse[1] + Number(y)),
  js: async (...code) => say(`js: ${JSON.stringify(await browser.run(code.join(" ")))}`),
};

let good = false;
try {
  good = await begin();
  let from = Date.now();
  const lines = option("deeds") ? readFileSync(option("deeds"), "utf8").split("\n") : ["2 shot picture"];
  for (const line of lines.filter((l) => l.trim() && !l.startsWith("#"))) {
    if (!good) break;
    const [at, deed, ...what] = line.trim().split(/\s+/);
    await sleep(Math.max(0, from + at * 1000 - Date.now()));
    if (deed === "reload") {
      good = await begin();
      from = Date.now() - at * 1000;
    } else {
      await deeds[deed](...what);
    }
    const why = await text("details");
    if (why) {
      say(`the game has stopped: ${why}`);
      await shot("stopped");
      good = false;
    }
  }
} catch (why) {
  say(`error: ${why.stack}`);
  good = false;
} finally {
  writeFileSync(join(folder, "log.txt"), log.join("\n") + "\n");
  await browser.close();
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}
process.exit(good ? 0 : 1);
