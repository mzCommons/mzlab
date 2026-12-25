// @ts-strict
"use strict";
// «Show as ›» of the panel menu: the panel becomes a chromatogram, a spectrum or a map in the same place and size, with the same file and time range.
// The old panel closes and a new one opens in its place; the undo gives the old one back (one step: HISTORY.opened with both closures).
const PANELKIND = (() => {
  const KINDS = /** @type {Record<string, string>} */ ({ chrom: "chrom", xic: "chrom", spec: "spec", map: "map" });
  /** the file of the panel, else the first one shown @param {Pannello} p @returns {number} */
  const fileOf = p => {
    const k = p.type === "spec" || p.type === "map" ? p.k : p._a?.sr?.[0]?.k ?? p.ks?.[0];
    return typeof k === "number" && E.files[k] && !E.files[k].gone ? k : (scanFiles(tabFiles("full").filter((/** @type {FileAperto} */ f) => f.vis))[0] ?? scanFiles(tabFiles("full"))[0])?.k ?? 0;
  };
  /** the time range of the panel: the selection, the zoom, the averaged window, else none @param {Pannello} p @returns {[number, number] | null} */
  const rangeOf = p => {
    const r = p.type === "spec" ? (p.r0 != null && p.r1 != null && p.r0 < p.r1 ? [p.r0, p.r1] : null) : p.sel && p.sel[1] > p.sel[0] ? p.sel : p.zoom;
    return r ? [r[0], r[1]] : null;
  };
  /** @param {Pannello} p @param {string} to */
  function make(p, to) {
    const k = fileOf(p), r = rangeOf(p), f = E.files[k], keep = { x: p.x, y: p.y, w: p.w, h: p.h, full: p.full, riga: p.riga, quota: p.quota, tab: ({ mrm: "full" })[p.tab] ?? p.tab };
    const o = to === "spec" ? { ...keep, k, level: f?.lv || 1, r0: r ? r[0] : undefined, r1: r ? r[1] : undefined, link: null }
      : to === "map" ? { ...keep, k, zoom: r ? [r[0], r[1]] : null, tab: "full" }
      : { ...keep, kind: "tic", ks: [k], zoom: r };
    const q = addPanel(to, o);
    q.x = p.x; q.y = p.y - 0.5; q.w = p.w; q.h = panelRec(p).h;      // ahead of the panels that move up into its place (relayout sorts by y)
    return q;
  }
  /** @param {Pannello} p @param {string} to */
  function switchTo(p, to) {
    if (KINDS[p.type] === to || !E.panels.includes(p)) return null;
    const old = JSON.stringify(panelRec(p)), places = placesNow(), after = () => { relayout(); fitHost(); uiSave(); redrawAll(); };
    const shown = /** @type {Pannello} */ (make(p, to)), live = (/** @type {number} */ id) => E.panels.find((/** @type {Pannello} */ x) => x.id === id);
    let cur = shown.id, gone = p.id, now = "", shownAt = places;      // ids (a closed panel must not live as long as the stack): cur = the panel shown; gone = the old one (closed, or open again after the undo)
    closePanel(p); after(); setActive(shown);
    HISTORY?.opened({ what: I18N.t("history.panel"), tab: shown.tab, data: old,
      follows: (/** @type {Pannello} */ a, /** @type {Pannello} */ b) => { if (a.id === cur) cur = b.id; },
      undo: () => {
        const was = live(cur); if (!was) return;
        now = JSON.stringify(panelRec(was)); shownAt = placesNow(); closePanel(was);
        const q = reopenAs(gone, JSON.parse(old)); placesBack(places); gone = q.id; after(); ctl(q);
      },
      redo: () => {
        const was = live(gone); if (!was || !now) return;
        closePanel(was); const q = reopenAs(cur, JSON.parse(now)); placesBack(shownAt); cur = q.id; after(); ctl(q);
      } });
    return shown;
  }
  /** the rows of the submenu, a tick on the kind of now @param {Record<string, any>} c */
  const rows = c => (/** @type {[string, string][]} */ ([["chrom", "ctx.kind.chrom"], ["spec", "ctx.kind.spec"], ["map", "ctx.kind.map"]])).map(([k, key]) => ({
    name: I18N.t(key), aria: I18N.t(key), check: KINDS[c.p.type] === k, run: () => { switchTo(c.p, k); } }));
  if (typeof AZIONI !== "undefined") AZIONI.register({ id: "panel.kind", group: "view", scope: "panel", views: ["chrom", "xic", "spec", "map"], iconKey: "overlay", order: 4,
    name: () => I18N.t("ctx.kind.menu"), needs: "scans", visible: (/** @type {Record<string, any>} */ c) => !!c.p && !c.p.uv && !c.p._exp, submenu: rows });
  return { switchTo, rows };
})();
