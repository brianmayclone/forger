// Chrome without a window, over the protocol of its developer tools.

import { launch, connect, CODES, letter } from "./common.mjs";

export async function open({ program, profile, width, height, scale, fingers, flags, say }) {
  const { process, address } = await launch(program ?? "google-chrome", [
    "--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, `--window-size=${width},${height}`, "--no-first-run", "--no-default-browser-check",
    // Chrome loads nothing while the keyring of the user is locked, and trials have no business there.
    "--password-store=basic",
    "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--mute-audio", "--disable-background-networking", "--disable-sync", ...flags, "about:blank",
  ]);
  const page = (await (await fetch(`http://127.0.0.1:${new URL(address).port}/json`)).json()).find((t) => t.type === "page");
  const { ask, on } = await connect(page.webSocketDebuggerUrl);
  on("Runtime.consoleAPICalled", (p) => say(p.args.map((a) => a.value ?? a.description).join(" ")));
  on("Runtime.exceptionThrown", (p) => say(`error: ${p.exceptionDetails.exception?.description ?? p.exceptionDetails.text}`));
  on("Log.entryAdded", ({ entry }) => say(entry.level === "info" ? entry.text : `${entry.level}: ${entry.text} ${entry.url ?? ""}`));
  on("Target.attachedToTarget", (p) => ask("Log.enable", {}, p.sessionId).catch(() => {}));
  await Promise.all(["Runtime.enable", "Log.enable", "Page.enable"].map((m) => ask(m)));
  await ask("Target.setAutoAttach", { autoAttach: true, waitForDebuggerOnStart: false, flatten: true });
  const resize = (width, height) => ask("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: fingers });
  await resize(width, height);
  if (fingers) await ask("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  const down = new Map();
  const mouse = (type) => (x, y, button) => ask("Input.dispatchMouseEvent", { type, x, y, ...(button && { button, clickCount: 1 }) });
  const key = (type) => (name) => {
    const k = letter(name);
    const code = /^[a-z]$/i.test(k) ? `Key${k.toUpperCase()}` : name;
    return ask("Input.dispatchKeyEvent", { type, key: k, code, windowsVirtualKeyCode: CODES[name] ?? k.toUpperCase().charCodeAt(0), text: type === "keyDown" && k.length === 1 ? k : undefined });
  };
  return {
    resize,
    // Takes the graphics away from all pages, as phones do.
    lose: async () => (await connect(address)).ask("Browser.crashGpuProcess").catch(() => {}),
    go: (url) => ask("Page.navigate", { url }),
    run: async (expression) => (await ask("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true, userGesture: true })).result.value,
    picture: async () => (await ask("Page.captureScreenshot", { format: "png" })).data,
    down: key("keyDown"),
    up: key("keyUp"),
    move: mouse("mouseMoved"),
    press: mouse("mousePressed"),
    release: mouse("mouseReleased"),
    /// All fingers that are down belong to every message.
    async finger(id, x, y) {
      const begins = !down.has(id);
      if (x === undefined) down.delete(id);
      else down.set(id, { id, x, y });
      const type = x === undefined ? (down.size ? "touchMove" : "touchEnd") : begins ? "touchStart" : "touchMove";
      await ask("Input.dispatchTouchEvent", { type, touchPoints: [...down.values()] });
    },
    async close() {
      await ask("Browser.close").catch(() => {});
      await process.ended;
    },
  };
}
