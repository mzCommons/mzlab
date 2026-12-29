// @ts-check
// «Group by ▾» of the side list header: the menu (None, the ranked variables of the names with a preview, Then by…, Token position…, Contains…, Custom) and the two
// dialogs of the manual rules. Lazy (loadScript("groups-for.js") from lista-file.js); the engine's answer and the writer are in groups.js, nothing here splits a name.
window.GROUPSFOR = (() => {
  const t = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
  // the button the menu hangs from: the side list's, or another one given to open() (the table's «Group by»)
  let anchor = "sb-by";
  const btn = () => /** @type {HTMLButtonElement} */ (document.getElementById(anchor) || document.getElementById("sb-by"));
  /** @type {HTMLElement | null} */ let box = null;
  let view = "main";
  const close = (/** @type {boolean} */ focus = true) => {
    box?.remove(); box = null; view = "main"; btn().setAttribute("aria-expanded", "false");
    document.removeEventListener("pointerdown", away, true);
    window.removeEventListener("keydown", escapeMenu, true);
    window.removeEventListener("resize", place);
    if (focus) btn().focus();
  };
  const away = (/** @type {Event} */ e) => { if (box && !box.contains(/** @type {Node} */ (e.target)) && !btn().contains(/** @type {Node} */ (e.target))) close(false); };
  /** «MQ 20 · TW 9», cut at three values and «…». @param {any} v */
  const preview = v => v.values.slice(0, 3).map((/** @type {any} */ x) => x.label + " " + x.files.length).join(" · ") + (v.values.length > 3 ? " …" : "");
  /** @typedef {{ label: string, sub?: string, checked?: boolean, disabled?: boolean, why?: string, fn: () => void }} Item */
  /** Read from the files, not from their names: always in the menu, grey with the reason when no file tells it. */
  const FACTS = ["instrument", "folder"], whyNot = (/** @type {string} */ id) => t(id === "instrument" ? "groups.why.instrument" : window.MZLAB_DESKTOP ? "groups.why.folder.app" : "groups.why.folder");
  function items(/** @type {any} */ ans) {
    const ub = E.ugBy, vs = ans ? ans.variables : [], list = /** @type {Item[]} */ ([]);
    const name = (/** @type {any} */ v) => t(`groups.var.${v.id}`);
    if (view === "then") {
      list.push({ label: "‹ " + t("groups.back"), fn: () => draw("main") });
      vs.filter((/** @type {any} */ v) => v.id !== ub?.by).forEach((/** @type {any} */ v) => list.push({ label: name(v), sub: preview(v), checked: ub?.then === v.id, fn: () => pick({ by: ub.by, then: ub.then === v.id ? undefined : v.id, manual: ub.manual }) }));
      return list;
    }
    if (anchor === "sb-by") {
      list.push({ label: t("groups.type"), checked: !ub && !GROUPS.has(), fn: () => pick(null) });
      list.push({ label: t("groups.none"), checked: ub?.by === "flat", fn: () => pick({ by: "flat" }) });
    } else list.push({ label: t("groups.none"), checked: !ub && !GROUPS.has(), fn: () => pick(null) });
    if (ans) FACTS.forEach(id => {
      const v = vs.find((/** @type {any} */ x) => x.id === id), why = v ? "" : whyNot(id);
      list.push({ label: t("groups.var." + id), sub: v ? preview(v) : why, why, checked: ub?.by === id, fn: () => { if (v) pick({ by: id }); } });
    });
    vs.filter((/** @type {any} */ v) => !FACTS.includes(v.id)).forEach((/** @type {any} */ v) => list.push({ label: name(v), sub: preview(v), checked: ub?.by === v.id, fn: () => pick({ by: v.id }) }));
    if (ub && ub.by !== "custom" && ub.by !== "flat" && ub.by !== "manual" && vs.length > 1) list.push({ label: t("groups.then"), sub: ub.then ? t(`groups.var.${ub.then}`) : "", fn: () => draw("then") });
    list.push({ label: t("groups.pos"), checked: ub?.by === "manual" && !!ub.manual?.pos, fn: () => { close(false); dialogPos(); } });
    list.push({ label: t("groups.has"), checked: ub?.by === "manual" && !!ub.manual?.has, fn: () => { close(false); dialogHas(); } });
    list.push({ label: t("groups.custom"), checked: ub?.by === "custom", disabled: true, fn: () => { /* shown only: set by a manual edit */ } });
    return list;
  }
  async function pick(/** @type {any} */ spec) { close(); if (!(await GROUPS.by(spec))) directNote("groups.error"); }
  /** @param {string} v */
  async function draw(v) {
    view = v;
    const current = box, ans = await GROUPS.vars();
    if (!box || current !== box || view !== v) return;
    box.replaceChildren();
    if (ans && ans.common && view === "main") { const n = document.createElement("div"); n.className = "gby-note"; n.setAttribute("role", "presentation"); n.textContent = t("groups.common", { text: ans.common }); box.append(n); }
    if (!GROUPS.names().length) { const n = document.createElement("div"); n.className = "gby-note"; n.setAttribute("role", "presentation"); n.textContent = t("groups.noFiles"); box.append(n); }
    items(ans).forEach(it => {
      const d = document.createElement("div");
      d.setAttribute("role", "menuitemradio"); d.setAttribute("aria-checked", String(!!it.checked)); d.tabIndex = -1;
      if (it.disabled || it.why) d.setAttribute("aria-disabled", "true");
      if (it.why) { d.dataset.why = it.why; d.title = it.why; }
      const lab = document.createElement("span"); lab.textContent = it.label; d.append(lab);
      if (it.sub) { const s = document.createElement("small"); s.textContent = it.sub; d.append(s); d.setAttribute("aria-label", it.label + " — " + it.sub); }
      if (!it.disabled && !it.why) d.onclick = () => it.fn();
      box?.append(d);
    });
    place();
    /** @type {HTMLElement | null} */ (box.querySelector("[role=menuitemradio]:not([aria-disabled])"))?.focus();
  }
  function place() {
    if (!box) return;
    const r = btn().getBoundingClientRect();
    PLACE.at(box, r.left, r.bottom + 2, r.top - 2, 8);
  }
  // The Files sheet handles Escape in document capture. Dismiss only its innermost menu first.
  function escapeMenu(/** @type {KeyboardEvent} */ e) {
    if (e.key !== "Escape" || e.defaultPrevented || e.isComposing || !box || !(e.target instanceof Node)) return;
    if (!box.contains(e.target) && e.target !== btn()) return;
    e.preventDefault(); e.stopPropagation();
    if (view === "then") draw("main"); else close();
  }
  /** @param {string} [from] id of the button to hang from */
  function open(from = "sb-by") {
    if (box) { const same = anchor === from; close(); if (same) return; }
    anchor = from;
    box = document.createElement("div"); box.className = "gby-menu"; box.setAttribute("role", "menu"); box.setAttribute("aria-label", t("groups.menu"));
    window.addEventListener("keydown", escapeMenu, true);
    window.addEventListener("resize", place);
    document.body.append(box); window.CLOSABLE?.add(box, () => close(), btn(), { x: false });
    btn().setAttribute("aria-expanded", "true");
    document.addEventListener("pointerdown", away, true);
    box.onkeydown = e => {
      const all = /** @type {HTMLElement[]} */ ([...box?.querySelectorAll("[role=menuitemradio]:not([aria-disabled]), [role=menuitemradio][data-why]") ?? []]), i = all.indexOf(/** @type {HTMLElement} */ (document.activeElement));
      const go = (/** @type {number} */ j) => { e.preventDefault(); all[(j + all.length) % all.length]?.focus(); };
      if (e.key === "ArrowDown") go(i + 1); else if (e.key === "ArrowUp") go(i - 1); else if (e.key === "Home") go(0); else if (e.key === "End") go(-1);
      else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); /** @type {HTMLElement} */ (document.activeElement).click(); }
      else if (e.key === "Tab") close();
    };
    draw("main");
  }
  /** A small dialog: title, a body built by `fill(body, refresh)`, a preview list and Apply / Cancel; `spec()` = the rule to ask the engine about (null = not ready). @param {string} title @param {(body: HTMLElement, refresh: () => void) => void} fill @param {() => any} spec @param {(ans: any) => any[]} rows @param {(spec: any) => any} apply */
  function dialog(title, fill, spec, rows, apply) {
    const d = document.createElement("dialog"), id = "gby-t" + Date.now();
    d.setAttribute("aria-labelledby", id); d.className = "gby-dlg";
    const h = document.createElement("h2"); h.id = id; h.textContent = t(title);
    const body = document.createElement("div"), pv = document.createElement("ul"), warn = document.createElement("p");
    pv.className = "gby-prev"; pv.setAttribute("aria-label", t("groups.preview")); pv.setAttribute("role", "list"); warn.className = "muted sm"; warn.setAttribute("role", "status");
    const ok = document.createElement("button"), no = document.createElement("button"), row = document.createElement("div");
    ok.type = no.type = "button"; ok.textContent = t("groups.apply"); no.textContent = t("groups.cancel"); no.className = "sec"; row.className = "row"; row.append(no, ok);
    d.append(h, body, pv, warn, row);
    let tick = 0;
    const refresh = () => {
      const s = spec(), my = ++tick; ok.disabled = true; if (!s) { pv.replaceChildren(); warn.textContent = ""; return; }
      GROUPS.vars(s).then(ans => {
        if (my !== tick) return;
        const man = ans?.manual, shown = man ? rows(man) : [];
        pv.replaceChildren(...shown.map(t => { const li = document.createElement("li"); li.textContent = t; return li; }));
        if (!shown.length) { const li = document.createElement("li"); li.textContent = t("groups.preview.none"); pv.append(li); }
        warn.textContent = man?.multiple?.length ? t("groups.has.multi", { n: man.multiple.length }) : "";
        ok.disabled = !man || !man.values.length;
      });
    };
    fill(body, refresh);
    no.onclick = () => d.close();
    ok.onclick = async () => { const s = spec(); d.close(); if (s && !(await GROUPS.by(apply(s)))) directNote("groups.error"); };
    d.onclose = () => { d.remove(); btn().focus(); };
    document.body.append(d); d.showModal(); refresh();
    /** @type {HTMLElement | null} */ (d.querySelector("input"))?.focus();
  }
  const labeled = (/** @type {string} */ key, /** @type {HTMLElement} */ field) => { const l = document.createElement("label"); l.className = "gby-f"; const s = document.createElement("span"); s.textContent = t(key); l.append(s, field); return l; };
  const rowsOf = (/** @type {any} */ man) => [...man.values.map((/** @type {any} */ v) => v.label + " · " + v.files.length), ...(man.without?.length ? [t("groups.other") + " · " + man.without.length] : [])];
  function dialogPos() {
    const SEP = /** @type {[string, string][]} */ ([["_", "groups.sep.us"], ["-", "groups.sep.hy"], [".", "groups.sep.dot"], [" ", "groups.sep.sp"]]);
    /** @type {HTMLInputElement[]} */ let boxes = []; /** @type {HTMLInputElement} */ let n;
    dialog("groups.pos.title", (body, refresh) => {
      const fs = document.createElement("fieldset"), lg = document.createElement("legend"); lg.textContent = t("groups.pos.sep"); fs.append(lg);
      boxes = SEP.map(([c, k]) => { const i = document.createElement("input"); i.type = "checkbox"; i.checked = true; i.value = c; i.onchange = refresh; const l = document.createElement("label"); l.className = "gby-c"; l.append(i, " " + t(k)); fs.append(l); return i; });
      n = document.createElement("input"); n.type = "number"; n.value = "1"; n.step = "1"; n.oninput = refresh;
      body.append(fs, labeled("groups.pos.n", n));
    }, () => { const p = Number(n.value); return Number.isInteger(p) && p !== 0 ? { pos: p, sep: boxes.filter(b => b.checked).map(b => b.value).join("") || "_-. " } : null; }, rowsOf, m => ({ by: "manual", manual: m }));
  }
  function dialogHas() {
    /** @type {HTMLInputElement} */ let terms; /** @type {HTMLInputElement} */ let sub;
    dialog("groups.has.title", (body, refresh) => {
      terms = document.createElement("input"); terms.type = "text"; terms.oninput = refresh;
      sub = document.createElement("input"); sub.type = "checkbox"; sub.onchange = refresh;
      const l = document.createElement("label"); l.className = "gby-c"; l.append(sub, " " + t("groups.has.sub"));
      body.append(labeled("groups.has.terms", terms), l);
    }, () => { const has = terms.value.split(",").map(x => x.trim()).filter(Boolean); return has.length ? { has, substring: sub.checked } : null; }, rowsOf, m => ({ by: "manual", manual: m }));
  }
  return { open, close };
})();
