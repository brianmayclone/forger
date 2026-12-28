// Threads need a page that is cut off from others.

/// The service worker brings the headers for threads if the server has none,
/// and the page without a connection. False if the page has to load again.
export async function serviced() {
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
