// @ts-strict
"use strict";
// Search: every setting of the settings panel found by its name or a keyword (lazy, loadScript("ricerca-impostazioni.js") from ricerca.js). Typing `dark` shows
// «Theme: Dark» (now: System); Enter applies it through the same undoable action as the panel (`uipDo`). A choice with several values lists them all when the text
// names only the setting. The numbers (tolerance, decimals) open the panel on their field. Names and values are the keys of the panel; words are `pal.set.kw.<id>`.
const RICSET = (() => {
  /** @typedef {{id: string, name: string, kind: "choice" | "toggle" | "open", get: () => string, vals?: string[][], set?: (v: string) => void, field?: string}} Def */
  const T = (/** @type {string} */ k, /** @type {Record<string, string>} */ p = {}) => I18N.t(k, p);
  /** The accessibility object of the panel, changed and written as one undoable action. */
  const a11y = (/** @type {string} */ key, /** @type {string} */ v) => { const c = QA11Y.read(); c[key] = v; uipDo(() => QA11Y.write(c)); if (key === "size" && typeof redrawAll === "function") { redrawAll(); window.dispatchEvent(new Event("resize")); } };
  /** @type {Def[]} */
  const defs = [
    { id: "theme", name: "settings.theme", kind: "choice", get: () => UIP.theme, vals: [["auto", "settings.theme.auto"], ["light", "settings.theme.light"], ["dark", "settings.theme.dark"]],
      set: v => { uipDo(() => { UIP.theme = v; }); uipSave(); TEMASOFT.run(uipApply); } },
    { id: "tone", name: "settings.tone", kind: "choice", get: () => UIP.tone, vals: UIP_TONES.map(t => [t, `settings.tone.${t}`]),
      set: v => { uipDo(() => { UIP.tone = v; }); uipSave(); TEMASOFT.run(uipApply); } },
    { id: "font", name: "settings.font.label", kind: "choice", get: () => QA11Y.read().font || "", vals: [["", "settings.font.default"], ["atkinson", "settings.font.atkinson"], ["dyslexic", "settings.font.dyslexic"]], set: v => a11y("font", v) },
    { id: "size", name: "settings.size.label", kind: "choice", get: () => QA11Y.read().size || "", vals: [["sm", "settings.size.sm"], ["", "settings.size.default"], ["lg", "settings.size.lg"], ["xl", "settings.size.xl"]], set: v => a11y("size", v) },
    { id: "hc", name: "settings.hc.label", kind: "toggle", get: () => (QA11Y.read().bg === "hc" ? "1" : "0"), set: v => a11y("bg", v === "1" ? "hc" : "") },
    { id: "opening", name: "settings.opening.label", kind: "toggle", get: () => (uipOpeningAnimation ? "1" : "0"), set: v => { uipDo(() => { uipSetOpening(v === "1"); }); uipSave(); } },
    { id: "ppm", name: "settings.hrPpm", kind: "open", get: () => String(UIP.hrPpm), field: "uip-ppm" },
    { id: "dec", name: "settings.hrDec", kind: "open", get: () => String(UIP.hrDec), field: "uip-hdec" }
  ];
  const words = (/** @type {string} */ s) => s.toLowerCase().split(/[^a-z0-9±]+/).filter(Boolean);
  /** Every typed word starts a word of the haystack. */
  const hit = (/** @type {string[]} */ q, /** @type {string} */ hay) => { const h = words(hay); return q.length > 0 && q.every(w => h.some(x => x.startsWith(w))); };
  /** Opens the settings panel and puts the focus on a field. */
  function openAt(/** @type {string} */ field) {
    const btn = document.querySelector("#np-set");
    if (!document.querySelector("#uipset") && btn && typeof uipOpen === "function") uipOpen(/** @type {HTMLElement} */ (btn));
    setTimeout(() => { const el = /** @type {HTMLElement | null} */ (document.getElementById(field)); if (el) { el.scrollIntoView({ block: "center" }); el.focus(); } }, 200);
  }
  /** @param {string} q  @param {(s: string) => string} esc  @param {string} chip  @param {string} icon  @returns {{ic: string, chip: string, html: string, detail: string, run: () => void}[]} */
  function rows(q, esc, chip, icon) {
    const w = words(q), out = [];
    if (w.join("").length < 3) return [];
    for (const d of defs) {
      const name = T(d.name), now = d.get();
      const base = `${name} ${I18N.t(`pal.set.kw.${d.id}`)}`;
      const mk = (/** @type {string} */ text, /** @type {() => void} */ run) => ({ ic: icon, chip, html: `<span class="pal-d">${esc(text)}</span>`, detail: "", run });
      if (d.kind === "choice" && d.vals && d.set) {
        const set = d.set, show = hit(w, base) ? d.vals : d.vals.filter(([, k]) => hit(w, `${base} ${T(k)}`));
        const cur = d.vals.find(([v]) => v === now), nowT = cur ? T(cur[1]) : "";
        for (const [v, k] of show) out.push(mk(T("pal.set.choice", { name, value: T(k), now: nowT }), () => { if (v !== now) set(v); }));
      } else if (d.kind === "toggle" && d.set && hit(w, base)) {
        const set = d.set, on = now === "1";
        out.push(mk(T(on ? "pal.set.off" : "pal.set.on", { name }), () => set(on ? "0" : "1")));
      } else if (d.kind === "open" && d.field && hit(w, base)) {
        const field = d.field;
        out.push(mk(T("pal.set.open", { name, value: now }), () => openAt(field)));
      }
    }
    return out;
  }
  return { rows, defs };
})();
if (typeof window !== "undefined") window.RICSET = RICSET;
