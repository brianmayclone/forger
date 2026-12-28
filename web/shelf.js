// The buttons below the list of worlds: keep them as a file and bring them back.

import { words } from "./words.js";
import { add, worlds } from "./worlds.js";

const $ = (id) => document.getElementById(id);

/// `tell` shows the usual hint again, or none.
export function shelf(store, hint, tell) {
  const note = (text) => {
    hint.textContent = text;
    hint.hidden = false;
    setTimeout(() => {
      hint.textContent = words.click;
      tell();
    }, 5000);
  };
  $("save").textContent = words.save;
  $("load").textContent = words.load;
  $("save").onclick = async () => {
    const file = await worlds(store).catch((why) => console.log(`forger: ${why}`));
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
      if (await add(store, file)) return location.reload();
      note(words.none);
    } catch (why) {
      console.log(`forger: ${why?.stack ?? why}`);
      note(words.damaged);
    }
  };
}
