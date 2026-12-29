// @ts-strict
// @ts-check
// Lazy (loadScript("predefinito-dialogo.js")) from predefinito.js, desktop app only: the window «Open data files with mzLab». A row for each maker with its file
// types, the program that opens them now and a switch; one button turns all on. The native side does it (assoc_get, assoc_answer: assoc_os.rs) and
// answers with the new table: the switches always show what the system says. As a question at a start of the app it also has Not now and Don't ask again; Esc is «Not now».
/** @typedef {{id: string, kinds: string[], on: number, by: string[]}} DefGroup */
/** @typedef {{system: string, groups: DefGroup[], left: string[]}} DefTable */
window.DESKDEFDLG = (() => {
  const T = () => window.__TAURI__;
  const call = (/** @type {string} */ c, /** @type {any} */ a = undefined) => T().core.invoke(c, a);
  const NAMES = /** @type {Record<string, string>} */ ({ open: "predef.g.open", thermo: "predef.g.thermo", sciex: "predef.g.sciex", shimadzu: "predef.g.shimadzu", bruker: "predef.g.bruker", other: "predef.g.other" });
  const name = (/** @type {DefGroup} */ g) => NAMES[g.id] ? I18N.t(NAMES[g.id]) : g.id;
  const full = (/** @type {DefGroup} */ g) => g.on === g.kinds.length;
  const el = (/** @type {string} */ tag, /** @type {string} */ css = "", /** @type {string} */ text = "") => { const e = document.createElement(tag); e.style.cssText = css; e.textContent = text; return e; };
  const SMALL = "font-size:calc(13px*var(--tz,1));color:var(--muted)";

  /** The line of the settings under the button: the makers whose files all open with mzLab. */
  const status = (/** @type {DefTable} */ t) => { const on = t.groups.filter(full); return !on.length ? "" : on.length === t.groups.length ? I18N.t("predef.settings.all") : I18N.t("predef.settings.on", { groups: on.map(name).join(", ") }); };

  const button = (/** @type {string} */ key, /** @type {() => void} */ fn) => { const b = /** @type {HTMLButtonElement} */ (el("button", `min-height:${matchMedia("(pointer: coarse)").matches ? 44 : 32}px`, I18N.t(key))); b.type = "button"; b.dataset.k = key; b.onclick = fn; return b; };

  /** The table of the system; an older app has none. */
  async function table() { const t = await call("assoc_get"); if (!t || !t.groups) throw "old"; return /** @type {DefTable} */ (t); }

  /** A row: the maker, its types, who opens them now, the switch. */
  function line(/** @type {DefGroup} */ g) {
    const row = el("label", "min-height:44px;border-top:1px solid var(--line);padding:4px 0"); row.className = "swrow";
    const text = el("span", "min-width:0"), note = el("span", "display:block;" + SMALL);
    const box = /** @type {HTMLInputElement} */ (el("input")); box.type = "checkbox"; box.setAttribute("role", "switch"); box.dataset.g = g.id;
    text.append(el("b", "font-weight:600;margin-right:8px", name(g)), el("span", SMALL, g.kinds.join(" ")), note); row.append(text, box);
    return { row, box, note };
  }

  /** What the row says under its types. */
  const noteOf = (/** @type {DefTable} */ t, /** @type {DefGroup} */ g) => [g.on > 0 && !full(g) ? I18N.t("predef.some", { n: g.on, total: g.kinds.length }) : "", !full(g) && g.by.length ? I18N.t("predef.now", { app: g.by.join(", ") }) : "",
    g.id === "thermo" && t.system !== "linux" ? I18N.t("predef.photo") : ""].filter(Boolean).join(" ");

  /** What the system did not do, and why. */
  const leftText = (/** @type {DefTable} */ t, /** @type {boolean} */ on) => I18N.t(t.system === "win" ? (on ? "predef.left.win" : "predef.left.win.off") : t.system === "mac" ? (on ? "predef.left.mac" : "predef.left.mac.off") : on ? "predef.left.linux" : "predef.left.off", { types: t.left.join(", ") });
  const errorText = (/** @type {string} */ e) => e === "old" ? I18N.t("predef.old") : /mzlab\.desktop/.test(e) ? I18N.t("predef.cannot") : I18N.t("predef.error", { detail: e });

  /** The window; `question`: the app asks, the user did not open it. */
  async function ask(question = false) {
    if (!window.MZLAB_DESKTOP || !T() || !T().core) return;
    /** @type {DefTable | null} */ let t = null;
    let why = "";
    try { t = await table(); } catch (e) { why = String(e); }
    if (!t && question) return;                                     // nothing to choose here: no question
    document.getElementById("predefdlg")?.remove();
    const back = /** @type {HTMLElement | null} */ (document.activeElement);
    const d = /** @type {HTMLDialogElement} */ (el("dialog", "box-sizing:border-box;width:min(480px,94vw);max-width:none;border-radius:14px;padding:16px 18px;overscroll-behavior:contain"));
    d.id = "predefdlg"; d.setAttribute("aria-labelledby", "predef-t"); d.setAttribute("aria-describedby", "predef-d");
    const h = el("h3", "margin:0 32px 4px 0", I18N.t("predef.title")); h.id = "predef-t";
    const p = el("p", "margin:0 0 6px;" + SMALL, I18N.t("predef.text")); p.id = "predef-d";
    const rows = el("div"); rows.className = "impset";
    const msg = el("div", "margin-top:8px;overflow-wrap:anywhere"); msg.id = "predef-msg"; msg.setAttribute("role", "status");
    const bar = el("div", "justify-content:flex-end;margin-top:14px"); bar.className = "row";
    const say = (/** @type {string} */ text, /** @type {HTMLElement | null} */ more = null) => { msg.textContent = text; if (more) { more.style.marginTop = "8px"; more.style.display = "block"; msg.append(more); } };
    const failed = (/** @type {string} */ e) => say(errorText(e));

    /** @type {{ids: string[], on: boolean} | null} */ let last = null;       // what the user asked and the system has not done yet
    let busy = false;
    const boxes = new Map();
    function draw() {
      if (!t) return;
      for (const g of t.groups) {
        const r = boxes.get(g.id);
        if (r) { r.box.checked = full(g); r.note.textContent = noteOf(t, g); }
      }
      const waits = last ? last.ids : [];                          // asked already: only the system can finish those
      all.hidden = t.groups.every(g => full(g) || waits.includes(g.id));
    }
    function left() {
      if (!t || !last) return say("");
      if (!t.left.length) { last = null; return say(""); }
      const b = t.system === "win" ? button("predef.win.open", () => { call("assoc_answer", { answer: "settings" }).catch((/** @type {any} */ e) => failed(String(e))); }) : null;
      if (b) b.classList.add("go");
      say(leftText(t, last.on), b);
    }
    async function set(/** @type {string[]} */ ids, /** @type {boolean} */ on) {
      if (busy) return;
      busy = true; d.setAttribute("aria-busy", "true");
      try { t = await call("assoc_answer", { answer: on ? "on" : "off", ids }); last = { ids, on }; left(); chosen(); }
      catch (e) { try { t = await table(); } catch (_) { /* the old table stays */ } failed(String(e)); }
      busy = false; d.removeAttribute("aria-busy"); draw();
      if (all.hidden && document.activeElement === document.body) done.focus();
    }
    const all = button("predef.all", () => { if (t) set(t.groups.filter(g => !full(g)).map(g => g.id), true); }); all.classList.add("go");
    const done = button("predef.done", () => d.close());
    const answer = (/** @type {string} */ a) => { try { Promise.resolve(call("assoc_answer", { answer: a })).catch(() => {}); } catch (_) { /* asked again later */ } };
    const later = button("predef.later", () => { answer("no"); d.close(); }), never = button("predef.never", () => { answer("mai"); d.close(); });
    /** After a choice there is nothing more to answer: the question becomes the window of the settings. */
    function chosen() { if (question) { question = false; bar.replaceChildren(all, done); if (document.activeElement === document.body) done.focus(); } }

    for (const g of t ? t.groups : []) {
      const r = line(g);
      r.box.onclick = e => { if (busy) e.preventDefault(); };
      r.box.onchange = () => set([g.id], r.box.checked);
      rows.append(r.row); boxes.set(g.id, r);
    }
    if (t) { rows.append(el("p", "margin:0;padding-top:8px;border-top:1px solid var(--line);" + SMALL, I18N.t("predef.folders"))); bar.append(...question ? [never, later, all] : [all, done]); draw(); }
    else { p.hidden = true; failed(why); bar.append(done); }
    d.append(h, p, rows, msg, bar);
    // the user comes back from the settings of the system: the switches show what changed there
    const fresh = async () => {
      if (busy || !t) return;
      try { t = await table(); } catch (_) { return; }
      const l = last;
      if (l && t && t.groups.filter(g => l.ids.includes(g.id)).every(g => l.on ? full(g) : !g.on)) { last = null; say(""); }
      draw();
    };
    addEventListener("focus", fresh);
    d.addEventListener("cancel", () => { if (question) answer("no"); });            // Esc
    d.addEventListener("close", () => { removeEventListener("focus", fresh); d.remove(); if (back && back.isConnected) back.focus(); });
    document.body.appendChild(d);
    d.showModal(); (t && !all.hidden ? all : done).focus();
  }
  return { ask, status };
})();
