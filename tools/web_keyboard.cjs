// Run with Playwright for Node and the local web server from tools/web.py.
// Test the actual touch controls with known rectangles and no GPU or game.
const { chromium, webkit } = require("playwright");
const assert = require("node:assert/strict");
const origin = process.argv[2] || "http://127.0.0.1:8765";

async function check(browser, width, height) {
  const page = await browser.newPage({ viewport: { width, height }, isMobile: true, hasTouch: true });
  await page.route("**/keyboard-test", (route) => route.fulfill({
    contentType: "text/html",
    body: `<!doctype html><meta name="viewport" content="width=device-width, initial-scale=1">
      <link rel="stylesheet" href="style.css">
      <main id="stage" tabindex="0"><canvas></canvas></main><div id="touch"></div>`,
  }));
  await page.goto(origin + "/keyboard-test");
  await page.evaluate(async () => {
    const { Touch } = await import("./touch.js");
    const { KEY_DOWN, NAMED, SITUATION } = await import("./events.js");
    const stage = document.querySelector("#stage");
    window.result = { text: "Altx", blurs: 0, events: [] };
    const send = (kind, key, ch) => {
      result.events.push(kind);
      if (kind !== KEY_DOWN) return;
      result.lastKey = key;
      if (key === NAMED.Backspace) result.text = [...result.text].slice(0, -1).join("");
      else if (ch) result.text += String.fromCodePoint(ch);
    };
    window.controls = new Touch(document.querySelector("#touch"), stage, send,
      (e) => [e.clientX, e.clientY - stage.getBoundingClientRect().top], null,
      () => [innerWidth, innerHeight]);
    controls.text.onblur = () => result.blurs++;
    controls.situation(SITUATION.WRITES, [[100, innerHeight * 0.8 - 14, 206, 28, 1]]);
  });
  const active = () => page.evaluate(() => document.activeElement === controls.text);
  const tap = (y) => page.touchscreen.tap(174, Math.round(y));
  await tap(height * 0.8);
  assert(await active());
  await page.keyboard.press("Backspace");
  await page.keyboard.insertText("Mühl");
  await page.evaluate(() => {
    const box = controls.text;
    box.value = box.value.slice(0, -4) + "Mühle";
    box.dispatchEvent(new InputEvent("input", { inputType: "insertReplacementText" }));
  });
  assert.equal(await page.evaluate(() => result.text), "AltMühle");
  // Emulation does not bring up a physical keyboard. Model the smaller view.
  const y = await page.evaluate(() => {
    Object.defineProperty(visualViewport, "height", { configurable: true, value: innerHeight * 0.45 });
    visualViewport.dispatchEvent(new Event("resize"));
    return controls.stage.getBoundingClientRect().top + innerHeight * 0.8;
  });
  assert(y > 10 && y < height * 0.45);
  await tap(y);
  assert(await active());
  assert.equal(await page.evaluate(() => result.blurs), 0);
  await page.keyboard.press("Enter");
  assert(!(await active()));
  assert.equal(await page.evaluate(() => controls.stage.getBoundingClientRect().top), 0);
  await tap(height * 0.8);
  assert(await active());
  await tap(72);
  assert(!(await active()));
  await page.evaluate(() => { delete visualViewport.height; });
  await page.touchscreen.tap(30, 30);
  assert(await active());
  await page.evaluate(() => controls.text.dispatchEvent(new InputEvent("beforeinput",
    { inputType: "insertLineBreak", cancelable: true })));
  assert(!(await active()));
  await page.evaluate(async () => {
    const { SITUATION } = await import("./events.js");
    controls.situation(SITUATION.WORLD | SITUATION.WRITES, [[80, 100, 200, 30, 1]]);
    result.events.length = 0;
  });
  await tap(115);
  assert(await active());
  assert(!(await page.evaluate(async () => result.events.includes((await import("./events.js")).TAP))));
  await tap(215);
  assert(!(await active()));
  assert(!(await page.evaluate(async () => result.events.includes((await import("./events.js")).TAP))));
  await tap(115);
  assert(await active());
  await page.evaluate(() => controls.situation(0));
  assert(!(await active()));
  await tap(115);
  assert(!(await active()));
  await page.evaluate(async () => {
    const { SITUATION } = await import("./events.js");
    controls.situation(SITUATION.WRITES, [[80, 100, 200, 30, 1], [80, 180, 200, 30, 0]]);
  });
  await tap(115);
  await page.keyboard.insertText("A");
  await tap(195);
  assert(await active());
  assert.equal(await page.evaluate(() => controls.text.value.trim()), "");
  await page.evaluate(() => {
    Object.defineProperty(visualViewport, "offsetTop", { configurable: true, value: 200 });
    visualViewport.dispatchEvent(new Event("scroll"));
  });
  assert(await page.evaluate(() => controls.stage.getBoundingClientRect().top + 180 >= 200));
  await page.evaluate(async () => {
    delete visualViewport.offsetTop;
    controls.blur();
    const { WORLD, BAG } = (await import("./events.js")).SITUATION;
    controls.situation(WORLD | BAG, [[80, 100, 200, 30, 0]]);
  });
  assert(!(await active()));
  await tap(115);
  assert(await active());
  await page.evaluate(async () => {
    const { WORLD, BAG, WRITES } = (await import("./events.js")).SITUATION;
    controls.situation(WORLD | BAG | WRITES, [[80, 100, 200, 30, 1]]);
  });
  await page.locator("#touch .close").tap();
  assert(!(await active()));
  assert(await page.evaluate(async () => result.lastKey === (await import("./events.js")).NAMED.Escape));
  await page.evaluate(async () => {
    const { WRITES } = (await import("./events.js")).SITUATION;
    result.text = "ü".repeat(19);
    controls.situation(WRITES, [[80, 100, 200, 30, 1, 40, ...Array(19).fill(2)]]);
  });
  await tap(115);
  await page.keyboard.insertText("ABC");
  assert.equal(await page.evaluate(() => controls.text.value.trim()), "AB");
  await page.evaluate(() => {
    const box = controls.text;
    box.value = " ".repeat(19) + "ABD";
    box.dispatchEvent(new InputEvent("input", { inputType: "insertReplacementText" }));
  });
  assert.equal(await page.evaluate(() => result.text), "ü".repeat(19) + "AB");
  await page.keyboard.press("Backspace");
  await page.keyboard.insertText("öX");
  assert.equal(await page.evaluate(() => result.text), "ü".repeat(19) + "AX");
  for (let i = 0; i < 3; i++) await page.keyboard.press("Backspace");
  await page.keyboard.insertText("🌲");
  assert.equal(await page.evaluate(() => result.text), "ü".repeat(18) + "🌲");
  await page.keyboard.press("Backspace");
  await page.keyboard.insertText("Ā\u0085ā");
  assert.equal(await page.evaluate(() => result.text), "ü".repeat(18) + "Āā");
  assert.equal(await page.evaluate(() => result.lastKey), 0);
  await page.close();
  console.log(browser.browserType().name(), width, height, "OK");
}

(async () => {
  for (const engine of [chromium, webkit]) {
    const browser = await engine.launch(engine === chromium ? { executablePath: process.env.CHROME } : {});
    try {
      await check(browser, 844, 390);
      await check(browser, 390, 844);
    } finally {
      await browser.close();
    }
  }
})().catch((error) => { console.error(error); process.exitCode = 1; });
