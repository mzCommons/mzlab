// @ts-strict
"use strict";
// Lazy (loadScript("update-restart.js")) from aggiorna.js and aggiorna-app.js, desktop app only: the restart after an update, always on a click (owner, 28 Dec 2026).
// The question about unsaved work comes first and running jobs end; the work is saved and a mark tells the next start to press «Reopen last session» by itself
// (shim/session-last.js): the app comes back as it was left. A click on «Reopen» stays needed after any other start.
/** Would a restart cut a job? null = this copy cannot tell @param {Bag} c @returns {Promise<boolean | null>} */
async function updJobs(c) {
  const W = /** @type {any} */ (window), j = await c.call("selfupdate_busy");
  if (!j || typeof j.total !== "number") return null;
  if (j.total || LAVORI.jobs().total || UPBUSY || OPENNOW.busy() || S.opening || S.adding || E.pending?.length || W.MZLAB_RUST?.waiting?.()) return true;
  // a panel at work on the screen: an export, a library package
  return [...document.querySelectorAll("[aria-busy=true],.avanza [data-r=bar]")].some(x => x.getClientRects().length);
}

const DESKRESTART = (() => {
  const W = /** @type {any} */ (window);
  const MARK = NOMI.KEY("upd.reopen");      // under `upd.`: the clean start of the app keeps it (KEEP_LS of reset.js)
  const FRESH = 15 * 60e3;                  // an older mark is of a restart that never came
  let tm = 0;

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

  /** «Install and relaunch» for the pages alone: asks about unsaved work, waits for the jobs, restarts. «Keep working» stops the wait.
   * @param {{ call: (cmd: string) => Promise<Bag | null>, show: (text: string, buttons: string[][]) => void, restart: () => void }} c */
  async function asked(c) {
    cancel();
    if (!(await ready())) return;
    if (!(await updJobs(c))) { c.restart(); return; }
    unmark(); c.show(EH(I18N.t("update.ready.jobs")), [["close", I18N.t("update.panel.keep")]]);
    let going = false;
    const mine = tm = window.setInterval(async () => {
      if (going) return;
      going = true;
      try {
        if (await updJobs(c) || tm !== mine) return;
        cancel();
        if (await ready()) c.restart(); else c.show(EH(I18N.t("update.ready")), [["restart", I18N.t("selfupdate.install")], ["close", I18N.t("update.panel.keep")]]);
      } finally { going = false; }
    }, 1000);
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

  return { asked, cancel, ready, mark, unmark, reopen };
})();
