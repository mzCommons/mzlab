// @ts-strict
// @ts-check
// Desktop app only (window.MZLAB_DESKTOP): files opened from outside the window (double click in the file manager, «Open with», a second launch while the app
// is open) and the question «Open your data files with mzLab?». The native side keeps the queue, the counters and the answer (crates/mzlab-desktop/src/opening.rs,
// config.json in the app data folder) and does the setting for the system after Yes (assoc_os.rs); this file takes the files into the Data view and shows the dialog.
// The question comes after a file opened from outside, and at the second and the eighth start. In a browser nothing here runs (the site cannot register itself).
window.DESKDEF = (() => {
  const T = () => window.__TAURI__;
  const live = () => !!(window.MZLAB_DESKTOP && T() && T().core);
  const os = () => /Windows/i.test(navigator.userAgent) ? "win" : /Mac/i.test(navigator.userAgent) ? "mac" : "linux";

  /** Empties the native queue into the Data view; the dialog follows when the native counter says it is due. True when files arrived. */
  async function take() {
    if (!live() || window.QQ_RESETTING) return false;                       // a cold start reloads the page: the files wait in the queue
    let r;
    try { r = await T().core.invoke("take_opened"); } catch (_) { return false; }       // a binary without the command: nothing arrives
    const files = (r && r.files) || [], drawings = (r && r.drawings) || [];
    if (drawings.length) await loadScript("predefinito-disegno.js").then(() => window.DESKDEFKET.open(drawings[drawings.length - 1]), () => {});   // lazy: rare
    if (files.length && typeof window.MZLAB_TOFILE === "function") {
      for (let i = 0; i < 300 && typeof window.upload !== "function"; i++) await new Promise(ok => setTimeout(ok, 100));
      if (typeof window.upload === "function") window.upload(files.map(window.MZLAB_TOFILE), "data");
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
    if (due && !document.getElementById("predefdlg") && !document.querySelector("dialog[open]")) ask();
  }

  /** The steps of this system (Yes could not do it, or only part of it). */
  function steps(/** @type {HTMLElement} */ p) {
    p.append(I18N.t({ win: "predef.guide.win", mac: "predef.guide.mac", linux: "predef.guide.linux" }[os()]));
    if (os() === "linux") { const c = el("code", I18N.t("predef.guide.linux.cmd")); c.style.cssText = "display:block;margin-top:6px;-webkit-user-select:all;user-select:all;overflow-wrap:anywhere"; p.appendChild(c); }
  }

  const el = (/** @type {string} */ tag, /** @type {string} */ text = "") => { const e = document.createElement(tag); if (text) e.textContent = text; return e; };

  /** The dialog: Yes (does it, or says what the system needs), Not now, Don't ask again. Esc is «Not now». */
  function ask() {
    if (!live()) return;
    document.getElementById("predefdlg")?.remove();
    const back = /** @type {HTMLElement | null} */ (document.activeElement);
    const d = /** @type {HTMLDialogElement} */ (el("dialog"));
    d.id = "predefdlg"; d.setAttribute("aria-labelledby", "predef-t"); d.setAttribute("aria-describedby", "predef-d");
    d.style.cssText = "max-width:440px;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;padding:14px 16px;overscroll-behavior:contain";
    const h = el("h3", I18N.t("predef.title")); h.id = "predef-t"; h.style.margin = "0 0 8px";
    const p = el("p", I18N.t("predef.text")); p.id = "predef-d"; p.style.margin = "0 0 12px"; p.setAttribute("aria-live", "polite");
    const bar = el("div"); bar.style.cssText = "display:flex;flex-wrap:wrap;gap:8px;justify-content:flex-end";
    d.append(h, p, bar);
    const btn = (/** @type {string} */ key, /** @type {() => void} */ fn) => {
      const b = /** @type {HTMLButtonElement} */ (el("button", I18N.t(key))); b.type = "button"; b.style.minHeight = matchMedia("(pointer: coarse)").matches ? "44px" : "32px"; b.style.touchAction = "manipulation"; b.onclick = fn; bar.appendChild(b); return b;
    };
    const answer = (/** @type {string} */ a) => { try { return Promise.resolve(T().core.invoke("assoc_answer", { answer: a })).catch(() => ({ outcome: "steps" })); } catch (_) { return Promise.resolve({ outcome: "steps" }); } };
    const end = () => { d.close(); };
    const yes = btn("predef.yes", async () => {
      yes.disabled = true;
      /** @type {{outcome?: string, done?: string[], skipped?: string[]}} */
      const r = (await answer("si")) || { outcome: "steps" };       // Yes ends the question and does the setting; the answer says what was done
      const part = r.outcome === "partial", all = r.outcome === "done", win = r.outcome === "settings";
      h.textContent = I18N.t(all || win ? "predef.applied.title" : part ? "predef.applied.partial.title" : "predef.guide.title");
      p.replaceChildren();
      if (all) p.append(I18N.t("predef.applied.done"));
      else if (win) p.append(I18N.t("predef.applied.settings"));
      else {
        if (part) p.append(I18N.t("predef.applied.partial", { done: (r.done || []).join(", "), skipped: (r.skipped || []).join(", ") }));
        const q = el("p"); q.style.margin = "8px 0 12px"; steps(q); p.after(q);     // the steps in a paragraph of their own
      }
      bar.replaceChildren();
      btn("predef.done", end).focus();
    });
    btn("predef.later", async () => { await answer("no"); end(); });
    btn("predef.never", async () => { await answer("mai"); end(); });
    d.addEventListener("cancel", () => { answer("no"); });            // Esc
    d.addEventListener("close", () => { d.remove(); if (back && back.isConnected) back.focus(); });
    document.body.appendChild(d);
    d.showModal(); yes.focus();
  }

  // row of the settings popup (only in the desktop app): forgets the old answer and asks the question again, so it can be answered and done from here
  const row = () => live() ? `<div class="imp-fld" title="${I18N.t("predef.settings.title")}"><span>${I18N.t("predef.settings.label")}</span><button id="uip-predef" type="button">${I18N.t("predef.settings.button")}</button></div><div class="hint" id="uip-predef-st" role="status"></div>` : "";
  const bind = (/** @type {HTMLElement} */ s) => {
    const b = /** @type {HTMLButtonElement | null} */ (s.querySelector("#uip-predef"));
    if (b) b.onclick = async () => { s.remove(); try { await T().core.invoke("assoc_reset"); } catch (_) { return; } ask(); };
    const st = s.querySelector("#uip-predef-st");
    if (st) T().core.invoke("assoc_get").then((/** @type {any} */ g) => { if (g && g.standing === "default") st.textContent = I18N.t("predef.settings.state.default"); }, () => {});
  };

  if (live()) {
    addEventListener("load", () => setTimeout(async () => { const opened = await take(); if (!opened) setTimeout(start, 3000); }, 0));
    if (T().event) T().event.listen("mzlab-open", () => { take(); });
  }
  return { row, bind, ask, take, start };
})();
