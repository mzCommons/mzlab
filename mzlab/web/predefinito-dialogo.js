// @ts-strict
// @ts-check
// Lazy (loadScript("predefinito-dialogo.js")) from predefinito.js, desktop app only: the question «Open your data files with mzLab?». Yes asks the native side
// to do the setting (assoc_answer "si") and shows what it did; Not now and Don't ask again end the question. Esc is «Not now».
window.DESKDEFDLG = (() => {
  const T = () => window.__TAURI__;
  const os = () => /Windows/i.test(navigator.userAgent) ? "win" : /Mac/i.test(navigator.userAgent) ? "mac" : "linux";

  /** The steps of this system (Yes could not do it, or only part of it). */
  function steps(/** @type {HTMLElement} */ p) {
    p.append(I18N.t({ win: "predef.guide.win", mac: "predef.guide.mac", linux: "predef.guide.linux" }[os()]));
    if (os() === "linux") { const c = el("code", I18N.t("predef.guide.linux.cmd")); c.style.cssText = "display:block;margin-top:6px;-webkit-user-select:all;user-select:all;overflow-wrap:anywhere"; p.appendChild(c); }
  }

  const el = (/** @type {string} */ tag, /** @type {string} */ text = "") => { const e = document.createElement(tag); if (text) e.textContent = text; return e; };

  /** The dialog: Yes (does it, or says what the system needs), Not now, Don't ask again. */
  function ask() {
    if (!window.MZLAB_DESKTOP || !T() || !T().core) return;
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
  return { ask };
})();
