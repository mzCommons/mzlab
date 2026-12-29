// @ts-strict
"use strict";
// Lazy (loadScript("aggiorna-auto.js")) from aggiorna-app.js, once a new version of the desktop app is downloaded and checked: with no file open and nobody
// at work the app relaunches by itself (owner, 23 Dec 2026). It says so for ten seconds, with «Keep working»; a click, a key, a file or another window stops the count
// and it waits longer before the next one. Jobs, downloads and a version already tried here are refused by the native side (selfupdate_wait.rs).
const DESKUPDAUTO = (() => {
  const COUNT = 10, STEPS = [10, 60, 600];      // seconds of the count; seconds of rest before the 1st, the 2nd and every later count
  const ACTS = ["pointerdown", "keydown", "wheel", "dragenter", "drop", "input"];
  let on = false, /** @type {() => void} */ cancel = () => {};

  // Nothing here that a relaunch would lose or interrupt. The Drawing page counts as in use once it was opened in this run.
  /** @returns {Promise<boolean>} */
  async function free() {
    const kf = document.getElementById("kframe"), box = document.getElementById("relbox"), web = document.getElementById("updbox"), at = document.activeElement;
    if (S.view !== "data" || S.opening || S.adding || E.pending?.length) return false;
    if (E.files.length ? E.files.some(f => !f.gone) : S.sess) return false;      // a file taken off the list stays there as `gone`; a session with no list yet is opening
    if (kf?.getAttribute("src") || document.querySelector("dialog[open]")) return false;
    if (web) return false;      // a check by hand is on the screen
    if (document.hidden || !document.hasFocus() || (at?.matches("input,textarea,select,[contenteditable]") && !box?.contains(at))) return false;
    // a text the user wrote and that is still on the screen
    for (const x of /** @type {NodeListOf<HTMLInputElement>} */ (document.querySelectorAll("textarea,input:not([type=checkbox],[type=radio],[type=range],[type=color],[type=file],[type=hidden])")))
      if (x.value !== x.defaultValue && x.getClientRects().length) return false;
    return !(await import("./dirty-registry.js")).dirtyIds().length;
  }

  /** @param {Bag} c the tools of aggiorna.js @param {string} version @param {() => void} chip shows the lasting chip
   * @param {(msg: HTMLElement, go: HTMLButtonElement) => void} install what a click on «Install and relaunch» does */
  function watch(c, version, chip, install) {
    if (on) return;
    on = true;
    let rest = Date.now(), tries = 0, tm = 0, going = false;
    let /** @type {(() => void) | null} */ stop = null;      // set while the count runs
    const act = (/** @type {Event} */ e) => {
      if (e.target instanceof Node && document.getElementById("relbox")?.contains(e.target)) return;
      rest = Date.now(); if (stop && e.type !== "pointermove") stop();
    };
    const all = (/** @type {"addEventListener" | "removeEventListener"} */ f) => [...ACTS, "pointermove"].forEach(n => window[f](n, act, { capture: true, passive: true }));
    const end = () => { on = false; stop = null; clearInterval(tm); all("removeEventListener"); };
    cancel = end;
    const wait = () => { stop = null; rest = Date.now(); document.getElementById("relbox")?.remove(); chip(); };

    async function go() {
      going = true;
      await c.pages();      // the same restart shows them
      if (!(await free())) { going = false; wait(); return; }      // somebody came back meanwhile
      const r = await c.call("selfupdate_install_alone", { version });
      if (r && r.status === "restarting") return end();
      going = false;
      wait();
      if (!r || r.status !== "held" || r.why === "tried" || r.why === "place") end();       // a failure is in the update log; the box still offers the click
    }
    function count() {
      document.getElementById("updchip")?.remove();
      const box = /** @type {HTMLElement} */ (c.corner("relbox", I18N.t("update.ready.auto"), "", "", "", (/** @type {string} */ by) => { if (by !== "time") { stop = null; end(); chip(); } }));
      const msg = /** @type {HTMLElement} */ (box.firstChild), bar = /** @type {HTMLElement} */ (box.lastChild), no = /** @type {HTMLButtonElement} */ (bar.lastChild);
      const n = document.createElement("span"), yes = document.createElement("button");
      let left = COUNT;
      n.setAttribute("aria-hidden", "true");      // the box is read out once, not at every second
      n.style.cssText = "margin-right:auto;color:var(--muted);font-variant-numeric:tabular-nums"; n.textContent = I18N.t("selfupdate.auto.left", { n: left });
      yes.type = "button"; yes.textContent = I18N.t("selfupdate.install"); no.textContent = I18N.t("update.panel.keep");
      yes.onclick = () => { stop = null; end(); n.remove(); install(msg, yes); };
      bar.prepend(n, yes);
      stop = () => { tries++; wait(); };
      return async () => {
        if (!(await free())) { stop?.(); return; }
        if (!stop || box.matches(":hover,:focus-within")) return;      // the pointer or the focus on the box: time to read and choose
        n.textContent = I18N.t("selfupdate.auto.left", { n: --left });
        if (left <= 0) { stop = null; bar.remove(); msg.textContent = I18N.t("selfupdate.restarting"); go(); }
      };
    }
    let /** @type {(() => Promise<void>) | null} */ step = null;
    all("addEventListener");
    tm = window.setInterval(async () => {
      if (going) return;
      if (stop && step) return step();
      if (document.getElementById("relbox")?.matches(":hover,:focus-within") || !(await free())) { rest = Date.now(); return; }
      if (on && !stop && Date.now() - rest >= STEPS[Math.min(tries, STEPS.length - 1)] * 1000) step = count();
    }, 1000);
  }
  return { watch, cancel: () => cancel() };      // cancel: the switch of the test builds changed what is on offer
})();
