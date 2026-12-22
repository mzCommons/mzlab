// @ts-strict
// Fitted backgrounds of a chromatogram trace: the polynomial (engine `Fondo::Poly`, QUALITA.fondo mode 5) and arPLS (`Fondo::Arpls`, mode 6). For both: the menu entry,
// the chip with its fields, the «show fit» view and the fitted line. State: p.fondo = { mode: "poly", order, below, tol, show?, w, ib: null } or { mode: "arpls", lam, ratio, show?, w, ib: null }.
// With «show fit» the trace stays raw and the fitted line is drawn over it (s.fit = raw - corrected, set in corrected() of grafici.js). Classic script, loaded after fondo-piatto.js.
const FONDOPOLY = (() => {
  /** @typedef {{ k: string, ib: string, def: number, num: string, step: string, w: number, lo: number, hi?: number, int?: boolean, label: () => string, title: () => string, after?: boolean }} Campo  a field: state key, data-ib, engine default, rule of campi.js, limits (lo excluded when 0 and num is ">0"), text before or after the input */
  /** The kinds of fit: fields with the defaults and the limits the engine checks, texts, icon. @type {Record<string, { fields: Campo[], name: () => string, desc: () => string, chip: () => string, aria: () => string, note: () => string, text: (fo: any) => string, icon: string }>} */
  const KIND = {
    poly: {
      fields: [
        { k: "order", ib: "po", def: 3, num: "i", step: "1", w: 4.6, lo: 1, hi: 8, int: true, label: () => I18N.t("fondo.poly.order"), title: () => I18N.t("fondo.poly.order.title") },
        { k: "below", ib: "pb", def: 10, num: "0:100", step: "1", w: 4.6, lo: 0, hi: 100, after: true, label: () => I18N.t("fondo.poly.below"), title: () => I18N.t("fondo.poly.below.title") },
        { k: "tol", ib: "pt", def: 0.001, num: ">0", step: "any", w: 6.4, lo: 0, label: () => I18N.t("fondo.poly.tol"), title: () => I18N.t("fondo.poly.tol.title") }],
      name: () => I18N.t("corr.poly"), desc: () => I18N.t("corr.poly.desc"), chip: () => I18N.t("fondo.poly.chip"), aria: () => I18N.t("fondo.poly.aria"), note: () => I18N.t("corr.note.poly"),
      text: fo => I18N.t("fondo.poly.text", fo), icon: '<path d="M2 12c3-6 5-6 7-3s4 3 7-3"/><path d="M2 15.5h14" stroke-width="2.2"/><path d="M5 14v3M13 14v3"/>',
    },
    arpls: {
      fields: [
        { k: "lam", ib: "al", def: 1e5, num: ">0", step: "any", w: 7.4, lo: 0, label: () => I18N.t("fondo.arpls.lam"), title: () => I18N.t("fondo.arpls.lam.title") },
        { k: "ratio", ib: "ar", def: 1e-6, num: ">0", step: "any", w: 6.4, lo: 0, label: () => I18N.t("fondo.arpls.ratio"), title: () => I18N.t("fondo.arpls.ratio.title") }],
      name: () => I18N.t("corr.arpls"), desc: () => I18N.t("corr.arpls.desc"), chip: () => I18N.t("fondo.arpls.chip"), aria: () => I18N.t("fondo.arpls.aria"), note: () => I18N.t("corr.note.arpls"),
      text: fo => I18N.t("fondo.arpls.text", fo), icon: '<path d="M2 13c4 0 5-1 7-2s4-3 7-3"/><path d="M4 13l2-8 2 7M11 10l1.5-6L14 8.5"/>',
    },
  };
  /** Is `m` the name of a fitted background? @param {any} m */
  const has = m => typeof m === "string" && Object.hasOwn(KIND, m);
  /** @param {any} fo */
  const is = fo => !!fo && has(fo.mode);
  /** The saved fields of a state, each one brought into its range. @param {any} f */
  const fields = f => {
    /** @type {Record<string, number | boolean>} */ const o = {};
    for (const c of KIND[f.mode].fields) {
      const v = f[c.k] == null || f[c.k] === "" ? NaN : +f[c.k], ok = Number.isFinite(v) && (c.num !== ">0" || v > 0) && !(c.int && v === 0), x = ok ? Math.min(c.hi ?? Infinity, Math.max(c.lo, v)) : c.def;
      o[c.k] = c.int ? Math.round(x) : x;
    }
    if (f.show) o.show = true;
    return o;
  };
  /** Entries of the «Background» menu, after the flat window. @param {any} o @returns {any[]} */
  function item(o) {
    if (!o.parts) return [];
    return Object.keys(KIND).filter(m => o.parts.includes(m)).map(m => { /** @type {any} */ (CIC)[m] ??= ICN(KIND[m].icon); return [m, m, KIND[m].name(), KIND[m].desc()]; });
  }
  /** Switches the background to a fitted one, keeping the fields of an earlier choice. @param {any} p @param {string} m */
  function on(p, m) {
    pushFields(p, "history.background"); p.fondo = { ...p.fondo, mode: m, ...fields({ ...p.fondo, mode: m }), ib: null };
  }
  /** One field changed: one undo step, then redraw. @param {any} p @param {string} k @param {number} v */
  function set(p, k, v) { pushFields(p, "history.background"); p.fondo = { ...p.fondo, ...fields({ ...p.fondo, [k]: v }) }; draw(p); uiSave(); }
  /** Number input of the chip; data-num makes the field refuse a value out of range with a message (campi.js), so only a valid value reaches the state. @param {Campo} c @param {number} v */
  const num = (c, v) => raw(h`<input type="number" data-ib="${c.ib}" data-num="${c.num}" value="${v}" step="${c.step}" min="${c.lo}" ${c.hi == null ? "" : raw(`max="${c.hi}"`)} style="width:${c.w}em">`);
  /** The chip above the plot: sentence, fields, «show fit», remove. @param {any} p @param {HTMLElement} h0 where the chip goes (command bar of the panel) */
  function mount(p, h0) {
    const fo = p.fondo, K = KIND[fo.mode], chip = document.createElement("span"); chip.className = "ibk ibkp"; chip.setAttribute("role", "group"); chip.setAttribute("aria-label", K.aria());
    const row = K.fields.map(c => h`<label title="${c.title()}">${raw(c.after ? h`${num(c, fo[c.k])} ${c.label()}` : h`${c.label()} ${num(c, fo[c.k])}`)}</label> `).join("");
    chip.innerHTML = h`${raw(K.chip())} ${raw(row)}<label title="${I18N.t("fondo.poly.show.title")}"><input type="checkbox" data-ib="ps" ${fo.show ? "checked" : ""}> ${I18N.t("fondo.poly.show")}</label> <button type="button" data-ib="off" title="${I18N.t("ibk.off.title")}">${I18N.t("ibk.off")}</button>`;
    const q = (/** @type {string} */ o) => /** @type {HTMLInputElement} */ (chip.querySelector(`[data-ib=${o}]`));
    for (const c of K.fields) q(c.ib).onchange = e => set(p, c.k, +(/** @type {HTMLInputElement} */ (e.target)).value);
    q("ps").onchange = e => { pushFields(p, "history.background"); p.fondo = { ...fo, show: (/** @type {HTMLInputElement} */ (e.target)).checked }; draw(p); uiSave(); };
    q("off").onclick = () => setFondo(p, "");
    h0.querySelector(".ibk")?.remove(); h0.appendChild(chip);
  }
  /** The fitted line over the raw trace (only with «show fit»): solid and thinner, in the colour of the trace. @param {CanvasRenderingContext2D} g @param {any[]} sr @param {(t: number) => number} X @param {(v: number) => number} Y @param {(s: any, v: number) => number} U @param {number} x0 @param {number} x1 */
  function drawFit(g, sr, X, Y, U, x0, x1) {
    for (const s of sr) {
      if (!s.fit) continue;
      g.save(); g.strokeStyle = s.color; g.lineWidth = 1.1 * lwk(); g.globalAlpha = 0.8; g.beginPath(); let up = false;
      const step = Math.max(1, Math.floor(s.x.length / 2000));   // one vertex per pixel column is enough for a smooth curve
      for (let i = 0; i < s.x.length; i += step) {
        if (s.x[i] < x0 || s.x[i] > x1) continue;
        const px = X(s.x[i]), py = Y(U(s, s.fit[i])); if (up) g.lineTo(px, py); else { g.moveTo(px, py); up = true; }
      }
      g.stroke(); g.restore();
    }
  }
  /** Sentence for exports and the record of a state; note of the legend after a trace name. @param {any} fo */
  const text = fo => KIND[fo.mode].text(fo), note = (/** @type {any} */ fo) => KIND[fo.mode].note();
  /** The notes of every kind (the legend strips them: the chip already says which one is on). */
  const notes = () => Object.values(KIND).map(k => k.note());
  return { is, has, item, on, set, mount, drawFit, fields, text, note, notes };
})();
