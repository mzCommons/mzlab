// @ts-check
// The one switch of the public site: what is shown to visitors. The value is off for the live site; the desktop app and its releases
// stay in the code and come back by turning it on. Classic script, loaded in the head. Tests turn it on with ?sito=app, ?sito=docs (the Documentation links, hidden for now: queue row DOCS-UNHIDE) or ?sito=tutto.
(function () {
  const w = /** @type {any} */ (window);
  if (!w.SITO_PUBBLICO) {
    const SITO = { scaricaApp: false, docs: false };
    const q = /[?&]sito=([\w,]+)/.exec(location.search);
    if (q) { SITO.scaricaApp = /tutto|app/.test(q[1]); SITO.docs = /tutto|docs/.test(q[1]); }
    w.SITO_PUBBLICO = Object.freeze(SITO);
  }
  // the landing links that this build drops (help.js removes them later) are hidden from the first paint, so the row of buttons never jumps (app.css)
  const R = document.documentElement;
  // An explicit choice in the URL takes precedence over a saved developer preference.
  const flow = new URLSearchParams(location.search).get("flow");
  let hideFlow = flow === "0";
  if (flow === null) {
    try { hideFlow = localStorage.getItem("mzlab.dev.flow") === "0"; } catch (_) { /* storage unavailable: keep Flow visible */ }
  }
  R.classList.toggle("sito-noflow", hideFlow);
  if (!w.SITO_PUBBLICO.docs) R.classList.add("sito-nodocs");
  if (w.MZLAB_DESKTOP || w.MZLAB_LAB || (w.__TAURI__ && w.__TAURI__.core)) R.classList.add("sito-nodl");
  // the retired Teoria addresses (#/theory, #/practice) go back to the main page before the shell reads the hash
  if (/^#\/(theory|practice)(\/|$)/.test(location.hash)) history.replaceState(null, "", location.pathname + location.search);
})();
