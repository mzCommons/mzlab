// @ts-check
// TPMINE-PRIVATE  Known background ions in the Feature table (window.PIPEBG): the column «Background», the tab in the open row and the chip «Known background ions».
// The verdict is the `background/1` of table.background (same bytes on site, app and CLI); the page only draws it. Nothing is deleted: the chip hides the rows that are
// likely background or whose spectrum matches, keeps the possible ones, and the count of hidden rows stays under the table.
// The verdict can come after the table: a row that is open at that moment stays until it is closed. The chip is grey with its reason until the verdict is read.
// `bg` (made by FLOW.bgTag): { state(): "busy" | "ready" | "off", why(): string, entry(id): background/1 row | null, listen(fn) }.
(() => {
  "use strict";
  const G = /** @type {any} */ (window);
  const css = `.ft-bar .tpt-chip[aria-disabled="true"]{opacity:.55;cursor:not-allowed}.ft-bg{white-space:nowrap}@media (pointer:coarse){.ft-bar .tpt-chip{min-height:44px}}`;
  const esc = (/** @type {any} */ s) => String(s ?? "").replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  /** the order of the levels, weakest first; a cell is empty when no ion of the lists matches */
  const RANK = /** @type {Record<string, number>} */ ({ "": 0, none: 1, possible: 2, likely: 3, spectrum: 4 });
  /** the levels the chip hides (the possible ones stay) */
  const HIDES = new Set(["likely", "spectrum"]);
  /** the catalog key of the label of each level */
  const KEY = /** @type {Record<string, string>} */ ({ possible: "bg.lvl.possible", likely: "bg.lvl.likely", spectrum: "bg.lvl.spectrum", none: "bg.lvl.none" });
  /** the level the table shows for a row of `background/1`: possible (m/z only), likely (blank fold or series), spectrum (MS2 matches), none (unit resolution, no verdict) @param {any} e */
  const levelOf = e => (!e ? "" : /spectrum/.test(e.bg_level) ? "spectrum" : e.bg_level === "mass" ? "possible" : e.bg_level ? "likely" : "none");
  /** a text broken into lines of at most `n` characters @param {string} s @param {number} n */
  const wrap = (s, n) => { const out = []; let line = ""; for (const w of String(s).split(/\s+/)) { if (line && line.length + 1 + w.length > n) { out.push(line); line = w; } else line = line ? line + " " + w : w; } if (line) out.push(line); return out; };
  /** the tooltip of a cell: class and ion, list and error, then the reason (lines of at most 60 characters) @param {(k: string, p?: any) => string} gt @param {any} e */
  const tip = (gt, e) => [gt("bg.tip.ion", { cls: e.bg_class, ion: e.bg_ion }), gt("bg.tip.err", { list: e.bg_list, ppm: e.bg_ppm }), ...(e.bg_predicted ? [gt("bg.tip.predicted")] : []), ...wrap(e.bg_reason, 60)].flatMap(l => wrap(l, 60)).join("\n");

  /** the column and the tab for PIPET.mount (`extraCols`, `extraTabs`) @param {any} bg @param {(k: string, p?: any) => string} gt */
  function hooks(bg, gt) {
    const label = (/** @type {any} */ r) => { const k = levelOf(bg.entry(r.id)); return k ? gt(KEY[k]) : ""; };
    return {
      extraCols: [{ key: "bg", label: gt("bg.col"), sort: (/** @type {any} */ r) => RANK[levelOf(bg.entry(r.id))], text: label,
        cell: (/** @type {any} */ r) => { const e = bg.entry(r.id), k = levelOf(e); return k ? `<span class="ft-bg" data-bg="${k}" title="${esc(tip(gt, e))}">${esc(label(r))}</span>` : ""; } }],
      extraTabs: [{ key: "bg", label: gt("bg.tab"), fill: (/** @type {HTMLElement} */ panel, /** @type {any} */ r) => {
        const e = bg.entry(r.id), line = (/** @type {string} */ t) => { const p = document.createElement("p"); p.textContent = t; panel.append(p); };
        if (!e) { line(gt("bg.tab.none")); return; }
        line(gt("bg.tab.level", { level: label(r) })); line(gt("bg.tab.ion", { ion: e.bg_ion, cls: e.bg_class })); line(gt("bg.tab.list", { list: e.bg_list })); if (e.bg_predicted) line(gt("bg.tab.predicted"));
        line(gt("bg.tab.err", { ppm: e.bg_ppm, da: e.bg_da })); line(gt("bg.tab.reason", { reason: e.bg_reason }));
      } }],
    };
  }

  /** the chip of the filter bar; `chips` is the set of the table (the key «kbg» says the chip is on), `show()` draws the rows again.
   * Returns { hides(row), note(rows), filtered(rows) } for the table, or null without `o.bg` @param {HTMLElement} box @param {any} o @param {Set<string>} chips @param {() => void} show @param {() => number | null} openId the row that is open */
  function mount(box, o, chips, show, openId) {
    const bg = o.bg, bar = box.querySelector(".ft-bar"); if (!bg || !bar) return null;
    if (!document.getElementById("ft-bg-css")) { const s = document.createElement("style"); s.id = "ft-bg-css"; s.textContent = css; document.head.append(s); }
    const gt = /** @type {(k: string, p?: any) => string} */ (o.gt), b = document.createElement("button");
    b.type = "button"; b.className = "tpt-chip"; b.dataset.kbg = "1"; b.textContent = gt("bg.chip"); bar.insertAdjacentElement("afterbegin", b);
    // the switch is the one of the map options (`featF.kbg`, on unless it was turned off)
    const pref = () => (G.MAPPA && G.MAPPA.prefs && G.MAPPA.prefs.featF) || {};
    let kept = /** @type {number | null} */ (null);      // the row that was open when the verdict came
    const ready = () => bg.state() === "ready", hidden = (/** @type {any} */ r) => HIDES.has(levelOf(bg.entry(r.id)));
    const hides = (/** @type {any} */ r) => ready() && chips.has("kbg") && hidden(r) && !(r.id === kept && r.id === openId());
    const sync = () => {
      if (pref().kbg === false) chips.delete("kbg"); else chips.add("kbg");
      b.setAttribute("aria-pressed", String(ready() && chips.has("kbg"))); b.setAttribute("aria-disabled", String(!ready()));
      b.title = ready() ? gt("bg.chip.title") : bg.state() === "busy" ? gt("bg.busy") : gt("bg.off", { why: bg.why() });
    };
    b.addEventListener("click", () => {
      if (!ready()) return;
      if (G.MAPPA) { G.MAPPA.prefs.featF = { ...pref(), kbg: !chips.has("kbg") }; G.MAPPA.prefSave(); } else if (chips.has("kbg")) chips.delete("kbg"); else chips.add("kbg");
      again();
    });
    /** @param {any} [id] the row to keep; an event (the switch in the map options) keeps none */
    const again = id => { kept = typeof id === "number" ? id : null; if (!box.isConnected) { removeEventListener("featmap:kbg", again); return; } sync(); show(); };
    addEventListener("featmap:kbg", again); bg.listen(() => again(openId())); sync();
    return {
      hides,
      filtered: (/** @type {any[]} */ rows) => { const n = rows.filter(hides).length; return n ? [gt("bg.note.hidden", { n: n.toLocaleString("en") })] : []; },
      note: (/** @type {any[]} */ rows) => (ready() ? " · " + gt(chips.has("kbg") ? "bg.note.hidden" : "bg.note.shown", { n: rows.filter(chips.has("kbg") ? hides : hidden).length.toLocaleString("en") }) : ""),
    };
  }

  G.PIPEBG = { hooks, mount, levelOf };
})();
