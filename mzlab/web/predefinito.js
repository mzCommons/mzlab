// @ts-strict
// @ts-check
// Desktop app only (window.MZLAB_DESKTOP): files opened from outside the window (double click in the file manager, «Open with», a second launch while the app
// is open) and the question «Open your data files with mzLab?». The native side keeps the queue, the counters and the answer (crates/mzlab-desktop/src/opening.rs,
// config.json in the app data folder) and does the setting for the system after Yes (assoc_os.rs); this file takes the files into the Data view; the dialog is in predefinito-dialogo.js, loaded when it is shown.
// The question comes after a file opened from outside, and at the second and the eighth start. In a browser nothing here runs (the site cannot register itself).
window.DESKDEF = (() => {
  const T = () => window.__TAURI__;
  const live = () => !!(window.MZLAB_DESKTOP && T() && T().core);

  /** Empties the native queue into the Data view; the dialog follows when the native counter says it is due. True when files arrived. */
  async function take() {
    if (!live() || window.QQ_RESETTING) return false;                       // a cold start reloads the page: the files wait in the queue
    let r;
    try { r = await T().core.invoke("take_opened"); } catch (_) { return false; }       // a binary without the command: nothing arrives
    const files = (r && r.files) || [], drawings = (r && r.drawings) || [];
    if (drawings.length) await loadScript("predefinito-disegno.js").then(() => window.DESKDEFKET.open(drawings[drawings.length - 1]), () => {});   // lazy: rare
    if (files.length && typeof window.MZLAB_TOFILE === "function") {
      for (let i = 0; i < 300 && typeof window.upload !== "function"; i++) await new Promise(ok => setTimeout(ok, 100));
      if (typeof window.upload === "function") CartCarica.give(files.map(window.MZLAB_TOFILE), "data");
    }
    if ((r && r.refused || []).length) alert(I18N.t("predef.scan.needs.wiff"));     // once per batch, nothing was opened for them
    if (r.ask && (files.length || drawings.length)) ask();
    return !!(files.length || drawings.length);
  }

  /** The question at a start of the app (second and eighth), a little after the page is up and never over a dialog or a file just opened. */
  async function start() {
    if (!live()) return;
    let due = false;
    try { due = !!((await T().core.invoke("assoc_get", { start: true })) || {}).due; } catch (_) { return; }
    if (due && !document.getElementById("predefdlg") && !document.querySelector("dialog[open]:not([data-page])")) ask();
  }

  /** The dialog (lazy: `predefinito-dialogo.js`, shown rarely): Yes does the setting, Not now, Don't ask again. */
  const ask = () => live() ? loadScript("predefinito-dialogo.js").then(() => window.DESKDEFDLG.ask(), () => {}) : Promise.resolve();

  // row of the settings popup (only in the desktop app): forgets the old answer and asks the question again, so it can be answered and done from here
  const row = () => live() ? `<div class="imp-fld" title="${I18N.t("predef.settings.title")}"><span>${I18N.t("predef.settings.label")}</span><button id="uip-predef" type="button">${I18N.t("predef.settings.button")}</button></div><div class="hint" id="uip-predef-st" role="status"></div>` : "";
  const bind = (/** @type {HTMLElement} */ s) => {
    const b = /** @type {HTMLButtonElement | null} */ (s.querySelector("#uip-predef"));
    if (b) b.onclick = async () => { s.remove(); try { await T().core.invoke("assoc_reset"); } catch (_) { return; } ask(); };
    const st = s.querySelector("#uip-predef-st");
    if (st) T().core.invoke("assoc_get").then((/** @type {any} */ g) => { if (g && g.standing === "default") st.textContent = I18N.t("predef.settings.state.default"); }, () => {});
  };

  if (live()) {
    // carica.js puts its tags in by slices: in the app's own webview the load event can come before this script, and the files stayed in the queue
    const first = () => setTimeout(async () => { const opened = await take(); if (!opened) setTimeout(start, 3000); }, 0);
    if (document.readyState === "complete") first(); else addEventListener("load", first, { once: true });
    if (T().event) T().event.listen("mzlab-open", () => { take(); });
  }
  return { row, bind, ask, take, start };
})();
