// @ts-strict
// Desktop app: the process that draws the page can end while the engine goes on; the app then loads the page again (`view_lost_app.rs`). This says so, once.
// Page only, loaded by desktop-shim.js inside the app.

/** @param {any} tau window.__TAURI__ @returns {Promise<boolean>} true = the notice was shown */
export async function mount(tau) {
  if (!tau || !tau.core || await tau.core.invoke("view_back").catch(() => false) !== true) return false;
  if (document.readyState !== "complete") await new Promise(done => addEventListener("load", done, { once: true }));      // the notice needs the scripts of the page
  const w = /** @type {any} */ (window), host = document.getElementById("toast-container") || document.createElement("div"), box = document.createElement("div");
  host.id = host.className = "toast-container";
  host.setAttribute("role", "status");
  host.setAttribute("aria-live", "polite");
  box.className = "toast-msg show"; box.style.pointerEvents = "auto";
  box.textContent = w.I18N.t("view.back");
  document.body.appendChild(host).appendChild(box);
  w.avvisoAuto(box);          // stays 20 s, with its X
  return true;
}
