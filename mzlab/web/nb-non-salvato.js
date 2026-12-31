// @ts-strict
// Notebook, double failure: the engine did not confirm the write AND localStorage refused the pending copy (quota, private mode), so a reload would
// reopen the old notebook. While that holds, the page says so: the shared registry (dirty-registry.js) arms the browser prompt and the app's quit question,
// and a notice offers «Try again». The edit stays in the page (NB) and nothing is promised. Loaded with errori.js; nb-pendiente.js (a classic script) calls it
// through `window.NBL`. Page only: no CLI route, nothing in the engine.
import { register, setDirty, mountQuit } from "./dirty-registry.js";

const W = /** @type {any} */ (window);
const t = (/** @type {string} */ k) => W.I18N.t(k);
export const config = { delay: 1500 };       // ms before the notice: most writes are confirmed sooner and the prompt alone is enough
let snapshot = "", lostAt = 0, registered = false, timer = /** @type {ReturnType<typeof setTimeout> | null} */ (null), box = /** @type {HTMLElement | null} */ (null);

/** @param {string} body the JSON of a notebook write @returns {number} its time stamp `_t`, 1 when it has none */
const stamp = body => { try { return Number(JSON.parse(body)._t) || 1; } catch (_) { return 1; } };

/** Writes again the notebook the page holds. @returns {Promise<boolean>} true = a store holds it now */
async function retry() {
  try { if (typeof W.nbSync === "function") await W.nbSync(true); if (typeof W.nbSave === "function") await W.nbSave(true); } catch (_) { /* still failing: the state below says so */ }
  const ok = lostAt === 0;
  if (!ok && box) { const s = box.querySelector(".nbl-state"); if (s) s.textContent = t("nb.lost.still"); }
  return ok;
}

let previous = /** @type {HTMLElement | null} */ (null);
function dismiss() {
  if (!box) return;
  const held = box.contains(document.activeElement);
  box.remove(); box = null;
  if (held) {
    previous?.focus({ preventScroll: true });
    if (document.activeElement === document.body) document.getElementById("np-set")?.focus();
  }
  previous = null;
}

function show() {
  timer = null;
  if (!lostAt || box) return;
  const d = box = document.createElement("div"); d.id = "nb-lost"; d.setAttribute("role", "alert");
  previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  d.addEventListener("focusin", e => {
    if (e.relatedTarget instanceof HTMLElement && !d.contains(e.relatedTarget)) previous = e.relatedTarget;
  });
  d.style.cssText = "position:fixed;right:12px;bottom:12px;z-index:7000;max-width:320px;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;padding:8px 10px;box-shadow:0 2px 8px rgba(0,0,0,.2)";
  const msg = document.createElement("div"); msg.textContent = t("nb.lost.text");
  const state = document.createElement("div"); state.className = "nbl-state"; state.setAttribute("aria-live", "polite");
  const bar = document.createElement("div"); bar.style.cssText = "display:flex;flex-wrap:wrap;gap:10px;margin-top:6px;justify-content:flex-end";
  const again = document.createElement("button"); again.type = "button"; again.textContent = t("nb.lost.retry"); again.onclick = () => { retry(); };
  const copy = document.createElement("button"); copy.type = "button"; copy.textContent = t("nb.lost.copy");
  copy.onclick = () => {
    // Include edits made after the rejected write. Downloading never confirms persistence.
    try {
      const current = W.nbMerge(JSON.parse(snapshot));
      W.saveBlob(new Blob([JSON.stringify(current)], { type: "application/json" }), "mzLab-notebook.json", 30000);
    } catch (_) { state.textContent = t("nb.lost.copyFailed"); }
  };
  const close = document.createElement("button"); close.type = "button"; close.textContent = t("update.close"); close.onclick = dismiss;
  bar.append(again, copy, close); d.append(msg, state, bar); document.body.appendChild(d);
}

/** Neither store holds `body`: arm the guard and, if it lasts, show the notice. */
export function lost(/** @type {string} */ body) {
  if (stamp(body) >= lostAt) { snapshot = body; lostAt = stamp(body); }
  if (!registered) { registered = true; register({ id: "notebook", label: t("nb.lost.area"), refresh: async () => lostAt > 0, save: retry }); mountQuit(W.__TAURI__); }
  setDirty("notebook", true);
  if (!timer && !box) timer = setTimeout(show, config.delay);
}

/** A store holds `body`: a later or equal write clears the state (an older answer arriving late does not). */
export function safe(/** @type {string} */ body) {
  if (!lostAt || stamp(body) < lostAt) return;
  snapshot = ""; lostAt = 0; setDirty("notebook", false);
  if (timer) { clearTimeout(timer); timer = null; }
  dismiss();
}

W.NBL = { lost, safe };
