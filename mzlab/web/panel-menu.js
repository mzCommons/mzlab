// @ts-check
// The right-click menu of a panel kind, built from the actions/1 registry (azioni.js): point actions, a separator, then panel actions with their key,
// the same commands as the panel bar (#pbar); at most 12 rows at the top level, the tail in ONE submenu. Lazy (loadScript("panel-menu.js")): azioni-barra.js asks
// for it when the page is idle after start-up; a right click that comes first waits for it (ctxFor in eventi.js, the map menu in mappa.js), one tick later.
/** @typedef {{ view: string, [k: string]: any }} Ctx */
window.PANELMENU = (() => {
  const MAX_ROWS = 12;
  // A live tab can have an older spectrum script when this lazy menu arrives.
  const ms2 = (/** @type {Ctx} */ c) => c?.view === "spec" && c.p?.level === 2 && !c.p.uv && typeof ms2MenuRows === "function";
  /** the bar tools the menu repeats (one registry, two views): [short menu label, icon]; the ones that open a popover on their own button stay in the bar */
  const MENU = /** @type {Record<string, [string, string]>} */ ({
    izoom: ["ctx.panel.izoom", "fit"], iauto: ["ctx.panel.iauto", "area"], iman: ["ctx.panel.iman", "measure"], idel: ["ctx.panel.idel", "trash"], tlink: ["ctx.panel.tlink", "link"],
    smooth: ["ctx.panel.smooth", "filter"], log: ["ctx.panel.log", "gauge"], rul: ["ctx.panel.rul", "measure"], rel: ["ctx.panel.rel", "flag"], lock: ["ctx.panel.lock", "lock"],
    tabp: ["ctx.panel.tabp", "list"], dl: ["ctx.panel.dl", "save"], ms2tri: ["ctx.panel.ms2tri", "ms2"], area: ["ctx.panel.area", "area"] });
  const T = (/** @type {string} */ k) => I18N.t(k), A = /** @type {any} */ (AZIONI);
  /** the download menu opens where the right click was; run from the menu it is deferred (the click on the entry would close it at once) @param {any} c */
  const dlAt = c => { const e = c.e; if (e && e.type === "click") return dlMenu(c.p, e); setTimeout(() => dlMenu(c.p, /** @type {any} */ ({ preventDefault() {}, stopPropagation() {}, clientX: e ? e.clientX : 0, clientY: e ? e.clientY : 0, kbd: !!(e && e.kbd) })), 0); };
  /** scope "point" (under the pointer, the default) or "panel" (the whole panel); a bar tool listed in MENU also gets its place in the menu @param {any} a */
  const decorate = a => {
    if (!["point", "panel"].includes(a.scope ||= "point")) throw new Error("AZIONI: unknown scope " + a.scope + " of " + a.id);
    const m = a.id.startsWith("panel.") && MENU[a.id.slice(6)];
    if (!m) return;
    const lab = (/** @type {Ctx} */ c) => T(a.id === "panel.dl" && ms2(c) ? "ctx.spec.export" : m[0]);
    Object.assign(a, { menu: true, menuLabel: lab, aria: lab, tip: () => T(a.ti), iconKey: m[1] });
    if (a.id === "panel.dl") a.run = dlAt;
  };
  A.actions.forEach(decorate);
  const register = A.register;
  A.register = (/** @type {any} */ a) => { decorate(a); return register(a); };
  /** block of an action in the menu: 0 = point actions, 1 = panel commands of the menu, 2 = panel commands that come from the bar @param {any} a */
  const block = a => (a.scope === "panel" ? (a.barra ? 2 : 1) : 0);
  /** @param {any} it an entry, or the icon row of several @returns {any[]} */
  const parts = it => it.fila || [it];
  const forContext = A.forContext;
  A.forContext = (/** @type {Ctx} */ c) => {
    const rows = forContext(c).filter((/** @type {any} */ it) => it !== "-" &&
      (!c.panelOnly || parts(it).every(e => A.get(e.id)?.scope === "panel"))).map((/** @type {any} */ it) => {
      const a = A.get(parts(it)[0].id);
      parts(it).forEach((/** @type {any} */ e) => { e.scope = a.scope; if (a.shortcut) e.key = A.keyText(a.shortcut); });
      return { it, sec: block(a) + a.group, b: block(a) };
    }).sort((x, y) => x.b - y.b);
    const out = /** @type {any[]} */ ([]);
    rows.forEach((r, i) => { if (i && r.sec !== rows[i - 1].sec) out.push("-"); out.push(r.it); });
    return !c.panelOnly && ms2(c) ? ms2MenuRows(out, c.has ? c.lab : "") : out;
  };
  const clean = A.clean;
  A.clean = (/** @type {any[]} */ items) => {
    let out = clean(items);
    const keeps = (/** @type {any} */ it) => it !== "-" && !!it.fila && parts(it)[0].id.startsWith("disp.");      // Move up / Move down: one compact icon row with no other keyboard place; it stays on the top level and does not count
    const rows = out.filter(it => it !== "-" && !keeps(it)).length;
    // only a menu built from the registry (its entries carry a `scope`) is capped: the menu of the drawing has its own rows
    if (rows <= MAX_ROWS || !out.some(it => it !== "-" && parts(it)[0].scope)) return out;
    // first what the files cannot do (grey with its reason: useless now, so it leaves the top level before a usable entry), then plain entries from the end;
    // an entry that already has a submenu, another grey row or the readout row stays
    const move = new Set(), need = rows - (MAX_ROWS - 1);
    for (const it of out) if (move.size < need && it !== "-" && !it.sub && it.dim && it.tip && it.fn) move.add(it);
    for (let i = out.length - 1; i >= 0 && move.size < need; i--) { const it = out[i]; if (it !== "-" && !it.sub && !it.dim && (it.fn || it.fila) && !keeps(it)) move.add(it); }
    if (move.size < 2) return out;
    // On a precursor flag the first DDA command averages the ion's scans.
    // Prefer it over glycan search without changing the row budget.
    const dda = out.find(it => it.id === "spec.dda");
    const glycan = out.find(it => it.id === "spec.glycan");
    if (dda && move.has(dda) && glycan && !move.has(glycan)) {
      move.delete(dda);
      move.add(glycan);
    }
    const sub = /** @type {any[]} */ ([]), rest = /** @type {any[]} */ ([]), name = T("ctx.more");
    for (const it of out) if (move.has(it)) sub.push(it); else rest.push(it);
    // «More» is always the last row: a grey row moved from the top must not push it above the usable entries
    rest.push("-", { id: "menu.more", scope: "panel", label: name, aria: name, icon: AZIONI_ICONE.svg("list"), check: null, dim: false, off: false, fn: () => {}, sub: () => sub.flatMap(m => parts(m).map(x => ({ id: x.id, name: x.label, aria: x.aria, tip: x.tip, dis: x.dim ? x.tip : "", ...(x.check == null ? {} : { check: x.check }), key: x.key, run: () => x.fn() }))) });
    return clean(rest);
  };
  // Display only. Keep this out of the panel data saved with the session.
  const levels = new WeakMap();
  const traceKey = (/** @type {any} */ s) => s.tid == null ? s.key : JSON.stringify([s.k, s.tid]);
  const opacity = (/** @type {any} */ p, /** @type {any} */ s) => EXPORTING || p._exp ? 1 : (levels.get(p)?.get(traceKey(s)) ?? 1);
  // Stage the panel's supported layouts without changing the chart until Apply.
  function layoutChoice(/** @type {HTMLElement} */ panel, /** @type {HTMLElement | null} */ footer) {
    const source = panel.querySelector('select[data-o="mode"]:enabled:not([hidden])');
    if (!footer || !(source instanceof HTMLSelectElement)) return;
    const label = document.createElement("label"), choice = document.createElement("select");
    label.append(T("ctl.mode.aria"), choice);
    for (const option of Array.from(source.options)) choice.append(option.cloneNode(true));
    choice.value = source.value;
    footer.before(label);
    return () => {
      if (!source.isConnected || source.disabled || source.value === choice.value) return false;
      source.value = choice.value;
      source.dispatchEvent(new Event("change", {bubbles:true}));
      return true; // The panel change handler redraws the plot.
    };
  }
  function editOpacity(/** @type {Ctx} */ c) {
    const p = c.p, traces = p._a?.sr;
    if (!traces?.length) return;
    const origin = /** @type {any} */ (document.getElementById("ctx"))?._from;
    const dialog = document.createElement("dialog");
    dialog.className = "trace-opacity";
    dialog.setAttribute("aria-labelledby", "trace-opacity-title");
    dialog.innerHTML = h`<form method="dialog">
      <strong id="trace-opacity-title">${T("ctx.panel.opacity")}</strong>
      <label>${T("ctx.panel.trace")}<select></select></label>
      <div><label for="trace-level">${T("ctx.panel.level")}</label><output for="trace-level"></output></div>
      <input id="trace-level" type="range" min="10" max="100" step="5">
      <footer><button type="button">${T("common.cancel")}</button><button class="go" value="apply">${T("cx.apply")}</button></footer>
    </form>`;
    const select = dialog.querySelector("select"), slider = dialog.querySelector("input"), value = dialog.querySelector("output");
    if (!select || !slider || !value) return;
    const applyLayout = traces.length > 1 ? layoutChoice(p.el, dialog.querySelector("footer")) : null;
    for (const s of traces) select.add(new Option(s.name));
    select.selectedIndex = Math.max(0, traces.findIndex((/** @type {any} */ s) => s.k === (c.k ?? E.cur)));
    const selected = () => traces[select.selectedIndex];
    const show = () => {
      value.value = slider.value + "%";
      slider.setAttribute("aria-valuetext", value.value);
    };
    const sync = () => { slider.valueAsNumber = Math.round(100 * opacity(p, selected())); show(); };
    dialog.querySelector("button").onclick = () => dialog.close();
    select.onchange = sync;
    slider.oninput = show;
    sync();
    dialog.onclose = () => {
      if (dialog.returnValue === "apply") {
        if (!levels.has(p)) levels.set(p, new Map());
        levels.get(p).set(traceKey(selected()), slider.valueAsNumber / 100);
        if (!applyLayout?.()) draw(p);
      }
      dialog.remove();
      (origin?.isConnected && origin !== document.body ? origin : p.cv).focus({ preventScroll: true });
    };
    document.body.append(dialog);
    dialog.showModal();
    (traces.length > 1 ? select : slider).focus();
  }
  return { MENU, MAX_ROWS, opacity, editOpacity };
})();
