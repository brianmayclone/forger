// Firefox without a window, over WebDriver BiDi. It draws with Mesa on the
// processor.

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { launch, connect, letter } from "./common.mjs";

const KEYS = { Escape: "\uE00C", Enter: "\uE007", Backspace: "\uE003", Tab: "\uE004", ArrowUp: "\uE013", ArrowDown: "\uE015", ArrowLeft: "\uE012", ArrowRight: "\uE014", F1: "\uE031", F11: "\uE03B" };
const SETTINGS = { "webgl.force-enabled": true, "focusmanager.testmode": true, "media.volume_scale": "0.0", "datareporting.policy.dataSubmissionEnabled": false, "app.update.enabled": false, "app.normandy.enabled": false, "browser.shell.checkDefaultBrowser": false, "full-screen-api.warning.timeout": 0 };

export async function open({ program, profile, width, height, flags, say }) {
  writeFileSync(join(profile, "user.js"), Object.entries(SETTINGS).map(([k, v]) => `user_pref(${JSON.stringify(k)}, ${JSON.stringify(v)});\n`).join(""));
  const { process, address } = await launch(program ?? "firefox", ["--no-remote", "--profile", profile, "--remote-debugging-port=0", ...flags, "about:blank"], {
    LIBGL_ALWAYS_SOFTWARE: "1", __EGL_VENDOR_LIBRARY_FILENAMES: "/usr/share/glvnd/egl_vendor.d/50_mesa.json", MOZ_HEADLESS_WIDTH: String(width), MOZ_HEADLESS_HEIGHT: String(height),
  });
  const { ask, on } = await connect(`${address}/session`);
  on("log.entryAdded", (p) => say(p.type === "console" && p.level === "info" ? p.text : `${p.level}: ${p.text}`));
  await ask("session.new", { capabilities: {} });
  await ask("session.subscribe", { events: ["log.entryAdded"] });
  const { contexts } = await ask("browsingContext.getTree");
  const context = contexts[0].context;
  await ask("browsingContext.setViewport", { context, viewport: { width, height } });
  const act = (type, id, actions, more = {}) => ask("input.performActions", { context, actions: [{ type, id, actions, ...more }] });
  const key = (type) => (name) => act("key", "keys", [{ type, value: KEYS[name] ?? letter(name) }]);
  const button = (type) => (_x, _y, which) => act("pointer", "mouse", [{ type, button: which === "right" ? 2 : 0 }]);
  return {
    go: (url) => ask("browsingContext.navigate", { context, url, wait: "interactive" }),
    async run(expression) {
      const { result, exceptionDetails } = await ask("script.evaluate", { expression: `(async () => JSON.stringify(await (${expression})))()`, target: { context }, awaitPromise: true, userActivation: true });
      if (exceptionDetails) throw new Error(exceptionDetails.text);
      return result.value === undefined ? undefined : JSON.parse(result.value);
    },
    picture: async () => (await ask("browsingContext.captureScreenshot", { context })).data,
    down: key("keyDown"),
    up: key("keyUp"),
    move: (x, y) => act("pointer", "mouse", [{ type: "pointerMove", x: Math.round(x), y: Math.round(y) }]),
    press: button("pointerDown"),
    release: button("pointerUp"),
    async close() {
      await ask("browser.close").catch(() => {});
      await process.ended;
    },
  };
}
