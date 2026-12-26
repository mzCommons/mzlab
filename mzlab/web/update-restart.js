// @ts-strict
"use strict";
// Lazy (loadScript("update-restart.js")) from aggiorna.js and aggiorna-app.js, desktop app only: the restart after an update (owner, 26 Dec 2026). Once the new pages
// are downloaded the app restarts by itself, with no question; it waits while something runs or is written, and says what for. The work is saved first
// and a mark tells the next start to press «Reopen last session» by itself (shim/session-last.js): the app comes back as it was left. A click on
// «Reopen» stays needed after any other start.
/** What a restart would cut or lose now: "jobs" (it ends by itself), "unsaved" (the user saves it), "hands" (someone is at work), "" = nothing; null = this copy cannot tell
 * @param {Bag} c @param {number} last the last input @returns {Promise<string | null>} */
async function updHolds(c, last) {
  const W = /** @type {any} */ (window), j = await c.call("selfupdate_busy");
  if (!j || typeof j.total !== "number") return null;
  if (j.total || LAVORI.jobs().total || UPBUSY || OPENNOW.busy() || S.opening || S.adding || E.pending?.length || W.MZLAB_RUST?.waiting?.()) return "jobs";
  // a panel at work on the screen: an export, a library package
  if ([...document.querySelectorAll("[aria-busy=true],.avanza [data-r=bar]")].some(x => x.getClientRects().length)) return "jobs";
  const at = /** @type {HTMLInputElement | null} */ (document.activeElement);
  if (at?.matches("textarea,[contenteditable],input:not([type=checkbox],[type=radio],[type=range],[type=color])") && at.value !== at.defaultValue) return "unsaved";
  if ((await (await import("./dirty-registry.js")).dirtyNow()).length) return "unsaved";
  // 3 s without input: a click or a key under way is finished
  return document.querySelector("dialog[open]") || Date.now() - last < 3000 ? "hands" : "";
}

const DESKRESTART = (() => {
  const W = /** @type {any} */ (window);
  const MARK = NOMI.KEY("upd.reopen");      // under `upd.`: the clean start of the app keeps it (KEEP_LS of reset.js)
  const FRESH = 15 * 60e3;                  // an older mark is of a restart that never came
  const ACTS = ["pointerdown", "keydown", "wheel", "input", "drop"];
  let last = 0, tm = 0;
  ACTS.forEach(n => window.addEventListener(n, () => { last = Date.now(); }, { capture: true, passive: true }));

  /** The mark for the next start: what is open now. */
  function mark() {
    const files = E.files.some((/** @type {Bag} */ f) => !f.gone), drawing = !files && /"atoms":\s*\[\s*\{/.test(NB.ket || "");
    try {
      if (files || drawing) localStorage.setItem(MARK, JSON.stringify({ at: Date.now(), what: files ? "files" : "drawing", hash: location.hash }));
      else localStorage.removeItem(MARK);
    } catch (_) { /* no storage: the button on the start page stays */ }
  }
  const unmark = () => { try { localStorage.removeItem(MARK); } catch (_) { /* optional */ } };

  /** Writes the notebook (integrations, notes, panels) and the mark. @returns {Promise<boolean>} false = the notebook did not reach the disk */
  async function keep() {
    mark();
    if (!nbEverLoaded) return true;                       // nothing was read, so nothing was changed
    uiSave(true); await nbSave(true);
    return JSON.stringify(NB) === nbLast;
  }

  /** The user asked for it: the question about unsaved work first, then the work is written. @returns {Promise<boolean>} false = the user stays */
  async function ready() {
    if (!(await (await import("./dirty-registry.js")).leave())) return false;
    await keep(); return true;
  }

  const cancel = () => { clearInterval(tm); tm = 0; };
  const TEXT = /** @type {Record<string, string>} */ ({ "": "update.ready.auto", hands: "update.ready.auto", jobs: "update.ready.jobs", unsaved: "update.ready.unsaved" });

  /** The new pages are in place: restarts as soon as nothing holds it.
   * @param {{ call: (cmd: string) => Promise<Bag | null>, show: (text: string, buttons: string[][]) => void, restart: () => void }} c */
  function auto(c) {
    cancel(); last = Date.now();
    let said = "", going = false;
    const later = ["close", I18N.t("selfupdate.auto.no")], now = ["restart", I18N.t("update.restart")];
    const say = (/** @type {string} */ k) => { if (k !== said) { said = k; c.show(EH(I18N.t(k)), k === "update.ready.jobs" ? [later] : [now, later]); } };
    const look = async () => {
      if (going) return;
      going = true;
      try {
        let why = await updHolds(c, last).catch(() => null);
        if (tm !== mine) return;                          // «Not now» meanwhile
        if (why === null) { cancel(); said = ""; say("update.ready"); return; }      // an older app: the click decides
        if (!why && !(await keep())) why = "unsaved";
        if (tm !== mine) { unmark(); return; }
        if (why) { unmark(); say(TEXT[why]); return; }
        cancel(); c.restart();
      } finally { going = false; }
    };
    const mine = tm = window.setInterval(look, 1000);
    look();                                               // the first words of the box are already the right ones
  }

  /** At the start that follows such a restart: the session, or the drawing of a run without files, comes back by itself. */
  async function reopen() {
    let /** @type {Bag | null} */ m = null; try { m = JSON.parse(localStorage.getItem(MARK) || "null"); } catch (_) { /* damaged: dropped below */ }
    if (!m || !(Date.now() - m.at < FRESH)) return unmark();
    const until = async (/** @type {() => any} */ f, /** @type {number} */ ms) => { for (const t0 = Date.now(); Date.now() - t0 < ms; await new Promise(r => setTimeout(r, 100))) { const v = f(); if (v) return v; } return null; };
    const button = () => /** @type {HTMLButtonElement | null} */ (document.querySelector(m?.what === "drawing" ? "#last-drawing" : "#last-session button:not(#last-drawing)"));
    // the page of a new run cleans up and loads again: only the page after it is ready
    if (!(await until(() => W.qqReady && !W.QQ_RESETTING && sessionStorage.getItem(NOMI.KEY("run")), 120000))) return;
    const old = button();
    window.dispatchEvent(new Event("focus"));             // the start page asks again: a button drawn before the engine was ready may be of an earlier session
    const b = await until(() => { const x = button(); return x !== old && x; }, 15000);
    unmark();
    if (!b || E.files.length || UPBUSY || S.view !== "data") return;      // the user, or a file opened with the app, was faster
    if (m.hash) history.replaceState(null, "", m.hash);   // the page the user was on: the click loads this address again
    b.click();
  }

  return { auto, cancel, ready, mark, unmark, reopen };
})();
