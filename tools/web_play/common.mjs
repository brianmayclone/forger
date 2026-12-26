// What both browsers have in common: a program that names an address, and
// questions and answers over it.

import { spawn } from "node:child_process";

export const CODES = { Escape: 27, Enter: 13, Backspace: 8, Tab: 9, Space: 32, ArrowUp: 38, ArrowDown: 40, ArrowLeft: 37, ArrowRight: 39, F1: 112, F11: 122 };
export const letter = (name) => (name === "Space" ? " " : name);

export async function launch(program, args, variables = {}) {
  const child = spawn(program, args, { stdio: ["ignore", "ignore", "pipe"], env: { ...process.env, ...variables } });
  const ended = new Promise((done) => child.on("exit", done));
  const address = await new Promise((done, failed) => {
    let text = "";
    child.stderr.on("data", (d) => {
      text += d;
      const found = /ws:\/\/\S+/.exec(text);
      if (found) done(found[0]);
    });
    ended.then(() => failed(new Error(`${program} has ended: ${text}`)));
    setTimeout(() => failed(new Error(`${program} says nothing: ${text}`)), 20000).unref();
  });
  return { process: { ended }, address };
}

export async function connect(address) {
  const ws = new WebSocket(address);
  await new Promise((done, failed) => {
    ws.onopen = done;
    ws.onerror = () => failed(new Error(`no connection to ${address}`));
  });
  let last = 0;
  const open = new Map(), heard = new Map();
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id === undefined || m.id === null) return heard.get(m.method)?.(m.params);
    const { done, failed } = open.get(m.id);
    open.delete(m.id);
    if (m.error) failed(new Error(m.message ?? m.error.message));
    else done(m.result);
  };
  // Closing the browser ends the connection without an answer.
  ws.onclose = () => open.forEach(({ failed }) => failed(new Error("the browser is gone")));
  return {
    ask: (method, params = {}, sessionId) => new Promise((done, failed) => {
      open.set(++last, { done, failed });
      ws.send(JSON.stringify({ id: last, method, params, ...(sessionId && { sessionId }) }));
    }),
    on: (method, work) => heard.set(method, work),
  };
}
