// @ts-strict
// Unsaved work of the page, one registry for every area that holds work a quit would lose (Draw today; survey in docs/agenti/quit-results.md).
// An area registers itself with a name, a way to refresh its state, a save and its own question; `setDirty` arms the desktop quit guard and the
// browser `beforeunload` prompt while any area is dirty. Quit with one dirty area asks that area's own question; with two or more, one question lists them.
// Areas that autosave to the notebook never register. Page only: no CLI route, nothing in the engine.

/** @typedef {{ id: string, label: string, refresh: () => Promise<boolean>, save: () => Promise<boolean>, confirm?: (why: "close") => Promise<boolean> }} Area */  // `confirm` = the area's own question for a quit with only this area dirty; without it the shared question lists the one area
/** @type {Map<string, Area & { dirty: boolean }>} */ const areas = new Map();
let armed = false, mounted = false;

const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => /** @type {any} */ (window).I18N.t(k, p);
const warn = (/** @type {Event} */ e) => { if (/** @type {any} */ (window).QQ_RESETTING) return; e.preventDefault(); /** @type {any} */ (e).returnValue = ""; };       // the browser shows its own generic prompt; a reload the page makes itself has saved or asked already

/** @param {Area} area added in call order; the same id again replaces the area and keeps its place */
export function register(area) { const old = areas.get(area.id); areas.set(area.id, { ...area, dirty: old ? old.dirty : false }); }

/** @returns {string[]} the ids of the dirty areas, in registration order */
export function dirtyIds() { return [...areas.values()].filter(a => a.dirty).map(a => a.id); }

/** The same after every area looked at its state again. @returns {Promise<string[]>} */
export async function dirtyNow() { for (const a of [...areas.values()]) setDirty(a.id, await a.refresh().catch(() => a.dirty)); return dirtyIds(); }

/** @param {string} id @param {boolean} on the area holds (or no longer holds) work to lose; arms or releases the guard when the sum changes */
export function setDirty(id, on) {
  const a = areas.get(id);
  if (a) a.dirty = on;
  const any = dirtyIds().length > 0;
  if (any === armed) return;
  armed = any;
  const tau = /** @type {any} */ (window).__TAURI__;
  if (tau && tau.core) tau.core.invoke("quit_guard", { on: any }).catch(() => {});     // desktop app: Cmd+Q and the menu are held while there is work to lose
  if (any) window.addEventListener("beforeunload", warn); else window.removeEventListener("beforeunload", warn);
}

/** @param {Area[]} list @returns {Promise<boolean>} one question for several areas: true = go on (all saved, or the user chose to lose them) */
async function askMany(list) {
  const { choiceBox } = await import("./memoria-avviso.js");
  const names = list.map(a => a.label).join(", ");
  const key = await choiceBox({
    id: "quit-areas", title: t("quit.areas.title"), text: t("quit.areas.text", { areas: names }), cancel: "cancel",
    buttons: [{ key: "save", label: t("quit.areas.save"), run: async () => { for (const a of list) if (!(await a.save())) return t("quit.areas.failed", { area: a.label }); return true; } },
      { key: "drop", label: t("quit.areas.drop") }, { key: "cancel", label: t("quit.areas.cancel") }],
  });
  return key !== "cancel";
}

/** @param {(list: Area[]) => Promise<boolean>} [many] the question for several areas (a test gives its own) @returns {Promise<boolean>} true = nothing is lost, or the user agreed */
export async function leave(many = askMany) {
  await dirtyNow();       // the guard follows what the refresh found
  const list = [...areas.values()].filter(a => a.dirty);
  if (!list.length) return true;
  return list.length === 1 && list[0].confirm ? list[0].confirm("close") : many(list);
}

let asking = false;
/** @param {(list: Area[]) => Promise<boolean>} many @returns {Promise<boolean>} one quit question at a time: a second request while one is open is refused (false) until the first is answered */
async function decide(many, /** @type {any} */ tau) {
  if (asking) return false;
  asking = true;
  try {
    if (await leave(many)) return true;
    // Staying also cancels permission to interrupt jobs on a later quit.
    await tau.core.invoke("quit_jobs_ok", { on: false });
    return false;
  } finally { asking = false; }
}

/** @param {any} tau window.__TAURI__ @param {(list: Area[]) => Promise<boolean>} [many] once per page: the close button, Cmd+Q and the menu all end in `leave`, «go on» lets the exit through (`quit_guard.rs`) */
export function mountQuit(tau, many = askMany) {
  if (mounted) return;
  const w = tau && tau.window && typeof tau.window.getCurrentWindow === "function" ? tau.window.getCurrentWindow() : null;
  if (!w || typeof w.onCloseRequested !== "function") return;
  mounted = true;
  const out = async () => { await tau.core.invoke("quit_confirmed"); await w.destroy(); };       // the permission to destroy the window is in capabilities/default.json
  w.onCloseRequested(async (/** @type {{ preventDefault: () => void }} */ ev) => { if (asking || await tau.core.invoke("quit_jobs_ask").catch(() => false) === true) { ev.preventDefault(); return; }      /* jobs running: their question comes first (quit-jobs.js) */
    if ((await dirtyNow()).length) { ev.preventDefault(); if (await decide(many, tau)) await out(); } });
  if (tau.event && typeof tau.event.listen === "function") tau.event.listen("quit-requested", async () => { if (await decide(many, tau)) await out(); });
}
