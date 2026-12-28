// Tries web/pace.js on made up phones: node tools/web_pace.mjs
import assert from "node:assert";
import { LEVELS } from "../web/events.js";
import { Pace } from "../web/pace.js";

const TICK = 1000 / 60, SPARES = 256;

/// `cost` is the time for a picture in milliseconds at a level and a second.
function play(cost, { seconds = 600, asked = 30 + SPARES, kept = null, situation = 1, touched = true } = {}) {
  let now = 1000, drawn = 0;
  const changes = [], at = () => (now - 1000) / 1000;
  const pace = new Pace(kept, (level) => changes.push([at(), level]));
  while (at() < seconds) {
    if (touched) pace.moved();
    const spent = pace.due(now, situation, asked) ? (drawn++, cost(pace.level, at())) : 0;
    now += Math.max(1, Math.ceil(spent / TICK - 0.01)) * TICK;
  }
  return { speed: drawn / seconds, level: pace.level, changes };
}
const levels = (...ms) => (level) => ms[level];

const fast = play(() => 8);
assert.equal(fast.level, LEVELS - 1);
assert(fast.speed > 29 && fast.speed < 30.5, "no more pictures than the limit");
assert.equal(fast.changes[0][1], 2, "a careful beginning");

const middle = play(levels(15, 18, 22, 28, 38, 50));
assert(middle.speed > 29, "less detail keeps the speed");
assert(middle.changes.length < 14, "it does not go to and fro");

const slow = play(() => 80);
assert.equal(slow.level, 0);
assert(slow.changes.length <= 3);

const warm = play((level, s) => [15, 18, 22, 26, 29, 31][level] * (s > 120 ? 1.5 : 1));
assert(warm.changes.some(([s, level]) => s < 120 && level === 5) && warm.level <= 3, "a warm phone gets less to do");

assert(play(() => 8, { situation: 0 }).speed < 21, "menus are calm");
assert(play(() => 8, { touched: false }).speed < 20, "nobody looks");
assert(play(() => 8, { asked: 60 + SPARES }).speed > 57);
assert.deepEqual(play(() => 80, { asked: 30 }).changes.map(([, level]) => level), [2, LEVELS - 1], "as the player has chosen");
assert.equal(play(() => 8, { kept: "4", seconds: 1 }).level, 4);
console.log("pace: good");
