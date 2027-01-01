// @ts-check
// TPMINE-PRIVATE  Step «Table» of the Feature table (window.PIPET): normalisation and filters as a view of the table (the engine counts «N of M rows» and the rows), and the rows of the view
// in a TPTAB (`#ft-t`): few columns, the first two fixed, one row open at a time with TPRIGA (head, Overview, Samples, Identity, Quality). The open row asks the engine for `session.row(id)`
// (`row/2`) and `session.traces(id, ppm)` (`row_traces/2`, XIC and spectra from the `.mzidx` of the series, not from the file open in Data). Nothing is computed here: the page builds the
// parameters of the view, formats and draws. Texts in English (mzFinder convention); the helps are keys of the catalogue of Tabui.
(() => {
  "use strict";
  const G = /** @type {any} */ (window);
  /** the ratio over the blank of the chip «Not in blank» (the same number as the field «Blank ratio») */
  const BLANK_CHIP = 3, DETECTED_CHIP = 2;
  /** the states of the sheet of the engine, as TPTAB names them */
  const STATE = /** @type {Record<string, string>} */ ({ DETECTED: "detected", FILLED: "filled", TARGETED: "targeted", UNKNOWN: "absent" });
  const css = `#pipe .ft-bar{display:flex;gap:6px 10px;align-items:center;flex-wrap:wrap;margin:6px 0}#pipe .ft-bar label,#pipe .ft-more label{display:flex;flex-direction:column;gap:2px;font-size:12px}#pipe .ft-bar select{min-height:28px;box-sizing:border-box}
#pipe .ft-more{display:flex;gap:8px 10px;align-items:flex-end;flex-wrap:wrap;margin:0 0 6px}#pipe .ft-more[hidden]{display:none}#pipe .ft-more input{width:92px;min-height:28px;box-sizing:border-box}
#pipe .ft-bar .tpt-chip:disabled{opacity:.55;cursor:not-allowed}#pipe #ft-host .tpt-n{display:none}#pipe .ft-n{text-align:right}`;

  const num = (/** @type {HTMLInputElement} */ el) => (el.value.trim() === "" ? null : +el.value);
  // With no chips this is exactly the set of rules behind More filters, including explicit zero bounds.
  function numericRules(/** @type {(s: string) => HTMLInputElement} */ q, /** @type {Set<string>} */ chips = new Set()) {
    const filter = [], rule = (/** @type {any} */ o) => filter.push(o);
    const det = Math.max(num(q("#ft-det")) || 0, chips.has("det") ? DETECTED_CHIP : 0), area = num(q("#ft-area")), blank = num(q("#ft-blank")) || (chips.has("blank") ? BLANK_CHIP : null);
    const mz = [num(q("#ft-mz0")), num(q("#ft-mz1"))], rt = [num(q("#ft-rt0")), num(q("#ft-rt1"))];
    if (det) rule({ rule: "min_detected", value: det });
    if (area) rule({ rule: "min_area", value: area });
    if (blank) rule({ rule: "blank", value: blank });
    if (mz[0] != null || mz[1] != null) rule({ rule: "mz", from: mz[0] ?? 0, to: mz[1] ?? 1e9 });
    if (rt[0] != null || rt[1] != null) rule({ rule: "rt", from: rt[0] ?? 0, to: rt[1] ?? 1e9 });
    return filter;
  }
  /** the parameters of the view from the form and the chips (the text `normalize`/`filter` is the language of the engine) */
  function specOf(/** @type {(s: string) => HTMLInputElement} */ q, /** @type {Set<string>} */ chips = new Set(), /** @type {Record<string, string[]>} */ tags = {}, /** @type {any} */ mobility = null) {
    const filter = numericRules(q, chips), rule = (/** @type {any} */ o) => filter.push(o);
    if (chips.has("ms2")) rule({ rule: "ms2" });
    // the tags of the rows (PIPETAG) ride in the spec; the filter «with / without the tag» is the rule `tag`
    const tw = q("#ft-tagw"), th = q("#ft-tagh");
    if (tw && tw.value) rule({ rule: "tag", word: tw.value, has: !th || th.value !== "not" });
    return JSON.stringify({ normalize: { method: q("#ft-norm").value }, filter, ...(Object.keys(tags).length ? { tags } : {}), ...(mobility ? { mobility } : {}) });
  }
  /** the spec of the rows on screen: the ones detected in one file at the end, none removed; the exports keep the spec, and with it the order of the table @param {string} spec */
  const byEvidence = spec => JSON.stringify({ ...JSON.parse(spec), order: "evidence" });
  /** how many rows have a peak found in one file only; "" for a table of one file, where it says nothing @param {FtRow[]} rows @param {number} n */
  const singles = (rows, n) => {
    const k = n < 2 ? 0 : rows.filter(r => r.states.filter(s => s === "detected").length < 2).length;
    return k ? ` · ${k.toLocaleString("en")} detected in one file only, at the end` : "";
  };
  const html = () => `<details open><summary>Table</summary><div class="tp"><div class="ft-bar">
    <button type="button" class="tpt-chip" data-fc="blank" aria-pressed="false" data-tt="ft.chip.noblank">Not in blank</button><button type="button" class="tpt-chip" data-fc="det" aria-pressed="false" data-tt="ft.chip.det2">Detected in ≥ ${DETECTED_CHIP} files</button>
    <button type="button" class="tpt-chip" data-fc="ms2" aria-pressed="false" data-tt="ft.chip.ms2">With MS2</button><button type="button" class="tpt-chip" id="ft-moreb" aria-expanded="false" aria-controls="ft-more" data-tt="ft.more.filters" style="position:relative">More filters<span hidden aria-hidden="true" style="position:absolute;left:1px;top:50%;transform:translateY(-50%);line-height:0"><svg width="9" height="10" viewBox="0 0 9 10"><path d="M1 5l2.5 3L8 2" fill="none" stroke="currentColor" stroke-width="1.8"/></svg></span></button>
    <label data-tt="ft.norm">Normalisation<select id="ft-norm"><option value="none">none</option><option value="sum">sum of the areas</option><option value="median">median of the areas</option></select></label>${G.PIPETAG ? G.PIPETAG.barHtml() : ""}${G.PIPEDIFF ? G.PIPEDIFF.barHtml() : ""}${G.PIPEMOB ? G.PIPEMOB.barHtml() : ""}</div>
    <div class="ft-more" id="ft-more" hidden><label>Detected in at least (files)<input id="ft-det" type="number" min="0" step="1"></label><label>Area at least<input id="ft-area" type="number" min="0" step="any"></label>
    <label>Blank ratio (area over blank)<input id="ft-blank" type="number" min="0" step="any"></label><label><i>m/z</i> from<input id="ft-mz0" type="number" step="any"></label><label>to<input id="ft-mz1" type="number" step="any"></label>
    <label>RT from (min)<input id="ft-rt0" type="number" step="any"></label><label>to<input id="ft-rt1" type="number" step="any"></label></div>
    <div class="mut" id="ft-n" role="status"></div><div class="mut" id="ft-why"></div><div id="ft-host"></div></div></details>`;

  const f2 = (/** @type {any} */ v, /** @type {number} */ d) => (typeof v === "number" && Number.isFinite(v) ? v.toFixed(d) : "");
  const sci = (/** @type {number} */ v) => (v > 0 ? v.toExponential(1) : "");
  /** @typedef {{ id: number, mz: number, rt: number, lo: number | null, hi: number | null, charge: number | null, areas: number[], states: string[], tags: string, family: number | null, mob: (number | null)[] | null, cls?: string, grp?: number | null, ghead?: boolean, gsize?: number, gmembers?: number[], gcls?: string | null, fgrp?: number | null, fhead?: boolean, fsize?: number, fmembers?: FtRow[] | null, fdoc?: any, fshow?: boolean, qc: { area: number | null, height: number | null, norm: number | null, n: number } | null }} FtRow */
  /** a row of the sheet of the engine (`xlsx_rows`: id, mz, rt, rt_range min and max, charge, then area and state per file) @returns {FtRow} */
  function rowOf(/** @type {any[]} */ r, /** @type {number} */ n, /** @type {string[]} */ head = []) {
    const areas = [], states = [];
    for (let j = 0; j < n; j++) { areas.push(+r[6 + 2 * j] || 0); states.push(STATE[r[7 + 2 * j]] || "absent"); }
    // the QC RSD cells (`xlsx_rows_qc`), found by their header: the norm one exists only with a normalisation
    const at = head.indexOf("qc_rsd_area"), nm = head.indexOf("qc_rsd_norm");
    const qc = at < 0 ? null : { area: r[at] ?? null, height: r[at + 1] ?? null, norm: nm < 0 ? null : r[nm] ?? null, n: r[head.indexOf("qc_n")] ?? 0 };
    // the user tags (PIPETAG) come as the last column `tags`, words joined by `;`, only when the view has tags
    const tg = head.indexOf("tags"), fs = head.indexOf("family_size"), mb = head.findIndex(h => /^mobility_(k0|ms)$/.test(h));      // the mobility (PIPEMOB): its column, then width and CCS
    return { id: r[0], mz: r[1], rt: r[2], lo: r[3] ?? null, hi: r[4] ?? null, charge: r[5] ?? null, areas, states, tags: tg < 0 ? "" : String(r[tg] ?? ""), family: fs < 0 ? null : r[fs], mob: mb < 0 ? null : [r[mb] ?? null, r[mb + 1] ?? null, r[mb + 2] ?? null], qc };
  }

  /** the groups of rows of one RT from `roots` (row id -> the end of its chain of companion_of, F.rtGroups): each row of a group of two or more gets its number (by the RT of
   * its tallest ion), whether it is that tallest ion (largest area of any file), the size, the members and the class they share; returns how many groups @param {FtRow[]} rows @param {Map<number, number>} roots */
  function groupRows(rows, roots) {
    /** @type {Map<number, any[]>} */ const by = new Map(); const top = (/** @type {any} */ x) => Math.max(0, ...x.areas);
    for (const x of /** @type {any[]} */ (rows)) { x.grp = null; x.ghead = false; const r = roots.get(x.id); if (r == null) continue; const m = by.get(r); if (m) m.push(x); else by.set(r, [x]); }
    const gs = [...by.values()].filter(m => m.length > 1).map(m => ({ m, h: m.reduce((a, b) => (top(b) > top(a) ? b : a)) })).sort((a, b) => a.h.rt - b.h.rt);
    gs.forEach(({ m, h }, i) => { const cl = new Set(m.map(x => x.cls || "")); for (const x of m) Object.assign(x, { grp: i + 1, ghead: x === h, gsize: m.length, gmembers: m, gcls: cl.size === 1 ? [...cl][0] : null }); });
    return gs.length;
  }

  /** the formula groups of the engine (`formula_groups` of tptab/1: the shown product rows of one formula) over the rows of the view: each member row gets the group number, whether it is the tallest peak of the group
   * (the row that stands for it), the size, the members that are in the view and the group itself; no row is removed or changed; returns how many groups @param {FtRow[]} rows @param {any[]} groups */
  function fgroupRows(rows, groups) {
    const by = new Map(rows.map(x => [x.id, x])), top = (/** @type {FtRow} */ x) => Math.max(0, ...x.areas); let n = 0;
    for (const x of rows) { x.fgrp = null; x.fhead = false; x.fsize = 0; x.fmembers = null; x.fdoc = null; }
    for (const g of groups) {
      const m = /** @type {FtRow[]} */ (g.rows.map((/** @type {number} */ id) => by.get(id)).filter(Boolean));
      if (m.length < 2) continue;
      const h = m.reduce((a, b) => (top(b) > top(a) ? b : a)); n++;
      for (const x of m) Object.assign(x, { fgrp: g.id, fhead: x === h, fsize: m.length, fmembers: m, fdoc: g });
    }
    return n;
  }

  /** with the formula groups of tp_table (`o.fgroups`) the chip «One row per formula», on from the start; the rows of the view stay one per peak when it is off @param {any} o @param {HTMLElement} bar @param {Set<string>} chips */
  function formulaChip(o, bar, chips) {
    if (!o.fgroups || !o.fgroups.length) return;
    chips.add("fgrp");
    bar.insertAdjacentHTML("afterbegin", `<button type="button" class="tpt-chip" data-fc="fgrp" aria-pressed="true" title="${o.gt("flow.fgrp.chip.title")}">${o.gt("flow.fgrp.chip")}</button>`);
  }
  /** the rows of the view (`markers`: one per RT group and per formula group when their chips are on) and the rows with one per peak (`peaks`, what the export keeps) @param {FtRow[]} last @param {Set<string>} chips @param {Set<number> | null} only @param {((r: FtRow) => boolean) | null} hide */
  function pickRows(last, chips, only, hide) {
    const byFormula = chips.has("fgrp");
    for (const x of last) x.fshow = byFormula && !!x.fhead;
    return { markers: visibleRows(last, chips.has("grp"), only, hide, byFormula), peaks: new Set(visibleRows(last, chips.has("grp"), only, hide)) };
  }
  /** the formula groups over the rows just read, and the line that counts them (empty without groups) @param {any} o @param {FtRow[]} rows */
  function formulaNote(o, rows) {
    const n = o.fgroups ? fgroupRows(rows, o.fgroups) : 0;
    return n ? " · " + o.gt("flow.fgrp.count", { n, m: rows.filter(x => x.fgrp != null).length }) : "";
  }
  /** the rows of the view with the row of a formula group replaced by all its peaks that the view holds (the export keeps one row per peak) @param {FtRow[]} list @param {Set<FtRow>} peaks */
  function formulaPeaks(list, peaks) {
    return list.flatMap(r => (r.fshow && r.fmembers ? r.fmembers.filter(m => peaks.has(m)).sort((a, b) => a.rt - b.rt) : [r]));
  }

  /** the lines of the trend: for each series the places of its samples in time order, t0 first; a t0 without a series starts every line; one line when no sample has a series
   * @param {any[]} cs @returns {{ name: string, at: number[] }[]} */
  function trendLines(cs) {
    const timed = cs.map((c, i) => ({ i, s: c.series || "", t: c.kind === "t0" ? 0 : c.kind === "sample" ? c.time_min : null })).filter(x => x.t != null).sort((a, b) => a.t - b.t);
    const own = new Set(timed.filter(x => x.t > 0).map(x => x.s));
    const names = own.size > 1 ? [...own].sort() : [""], shared = (/** @type {any} */ x) => own.size < 2 || (x.t === 0 && !own.has(x.s));
    return names.map(name => ({ name, at: timed.filter(x => shared(x) || x.s === name).map(x => x.i) })).filter(l => l.at.length > 1);
  }

  /** the columns of the table and the two readers they share (identity text, level) */
  function columns(/** @type {any} */ o, /** @type {number} */ n, /** @type {(s: any) => string} */ esc) {
    const TT = G.TPTAB;
    const lines = trendLines(o.cs || []);
    const levelOf = (/** @type {FtRow} */ r) => (o.levels ? o.levels.get(r.id) : null);
    const best = (/** @type {FtRow} */ r) => Math.max(0, ...r.areas);
    const identText = (/** @type {FtRow} */ r) => { const iv = o.interpText ? o.interpText(r.id) : ""; if (iv) return iv; const x = (o.identsOf(r.id) || [])[0]; return x && x.formula ? x.formula : `m/z ${r.mz.toFixed(4)}`; };
    /** @type {any[]} */ const cols = [
      { key: "level", label: "Lvl", help: "ft.col.level", sticky: true, width: 60, sort: (/** @type {FtRow} */ r) => String(levelOf(r) || "z"), cell: (/** @type {FtRow} */ r) => (levelOf(r) ? TT.level(levelOf(r)) : ""), text: (/** @type {FtRow} */ r) => String(levelOf(r) || "") },
      { key: "identity", label: "Identity", help: "ft.col.identity", sticky: true, width: 200, sort: identText, cell: (/** @type {FtRow} */ r) => esc(identText(r)), text: identText },
      { key: "mz", label: "<i>m/z</i>", help: "ft.col.mz", num: true, sort: (/** @type {FtRow} */ r) => r.mz, cell: (/** @type {FtRow} */ r) => r.mz.toFixed(4), text: (/** @type {FtRow} */ r) => r.mz.toFixed(4) },
      { key: "rt", label: "RT", help: "ft.col.rt", num: true, sort: (/** @type {FtRow} */ r) => r.rt, cell: (/** @type {FtRow} */ r) => (r.fshow && r.fmembers ? [...r.fmembers].map(x => x.rt).sort((a, b) => a - b).map(t => t.toFixed(2)).join(", ") : r.rt.toFixed(2)), text: (/** @type {FtRow} */ r) => r.rt.toFixed(2) },
      { key: "trend", label: "Trend", help: "ft.col.trend", cell: (/** @type {FtRow} */ r) => (lines.length ? TT.spark(lines.map(l => ({ name: l.name, areas: l.at.map(i => r.areas[i]) })), "area") : ""), text: () => "" },
      { key: "cells", label: "Cells", help: "ft.col.cells", cell: (/** @type {FtRow} */ r) => TT.cells(r.states), text: (/** @type {FtRow} */ r) => r.states.join(" ") },
      { key: "max", label: "Max area", help: "ft.col.maxarea", num: true, sort: best, cell: (/** @type {FtRow} */ r) => sci(best(r)), text: (/** @type {FtRow} */ r) => String(best(r)) },
      { key: "id", label: "ID", help: "ft.col.id", num: true, off: true, sort: (/** @type {FtRow} */ r) => r.id, cell: (/** @type {FtRow} */ r) => String(r.id), text: (/** @type {FtRow} */ r) => String(r.id) },
      { key: "charge", label: "Charge", help: "ft.col.charge", num: true, off: true, sort: (/** @type {FtRow} */ r) => r.charge, cell: (/** @type {FtRow} */ r) => (r.charge == null ? "" : String(r.charge)), text: (/** @type {FtRow} */ r) => (r.charge == null ? "" : String(r.charge)) },
      { key: "detn", label: "Detected in", help: "ft.col.detn", num: true, off: true, sort: (/** @type {FtRow} */ r) => r.states.filter(s => s === "detected").length,
        cell: (/** @type {FtRow} */ r) => `${r.states.filter(s => s === "detected").length} of ${n}`, text: (/** @type {FtRow} */ r) => `${r.states.filter(s => s === "detected").length} of ${n}` },
      { key: "qcrsd", label: "QC RSD (%)", help: "ft.col.qcrsd", num: true, off: true, sort: (/** @type {FtRow} */ r) => (r.qc && r.qc.area != null ? r.qc.area : null), cell: (/** @type {FtRow} */ r) => f2(r.qc && r.qc.area, 1), text: (/** @type {FtRow} */ r) => f2(r.qc && r.qc.area, 1) },
      { key: "qcrsdn", label: "QC RSD norm (%)", help: "ft.col.qcrsdn", num: true, off: true, sort: (/** @type {FtRow} */ r) => (r.qc && r.qc.norm != null ? r.qc.norm : null), cell: (/** @type {FtRow} */ r) => f2(r.qc && r.qc.norm, 1), text: (/** @type {FtRow} */ r) => f2(r.qc && r.qc.norm, 1) },
      { key: "qcn", label: "QC files", help: "ft.col.qcn", num: true, off: true, sort: (/** @type {FtRow} */ r) => (r.qc ? r.qc.n : null), cell: (/** @type {FtRow} */ r) => (r.qc ? String(r.qc.n) : ""), text: (/** @type {FtRow} */ r) => (r.qc ? String(r.qc.n) : "") },
      { key: "tags", label: "Tags", help: "ft.col.tags", off: true, sort: (/** @type {FtRow} */ r) => r.tags, cell: (/** @type {FtRow} */ r) => esc(r.tags.split(";").join(" · ")), text: (/** @type {FtRow} */ r) => r.tags },
      ...[["mobility", "Mobility", 4], ["mobwidth", "Mobility width", 4], ["ccs", "CCS (Å²)", 1]].map(([key, label, d], i) => { const v = (/** @type {FtRow} */ r) => (r.mob ? r.mob[i] : null), text = (/** @type {FtRow} */ r) => f2(v(r), +d);
        return { key, label, help: "ft.col." + key, num: true, off: true, sort: v, text, cell: (/** @type {FtRow} */ r) => (i === 2 && r.mob && v(r) == null && o.mobWhy && o.mobWhy(r.id) ? `<span title="${esc(o.mobWhy(r.id))}">–</span>` : text(r)) }; }),
      { key: "edges", label: "Peak edges", help: "ft.peak.borders", num: true, off: true, sort: (/** @type {FtRow} */ r) => r.lo, cell: (/** @type {FtRow} */ r) => (r.lo == null || r.hi == null ? "" : `${r.lo.toFixed(2)}–${r.hi.toFixed(2)}`), text: (/** @type {FtRow} */ r) => (r.lo == null || r.hi == null ? "" : `${r.lo.toFixed(2)}-${r.hi.toFixed(2)}`) },
    ];

    // columns added by the caller (`o.extraCols`, same shape as the ones above: key, label, cell(row), optional sort/text/num/off), after the built-in ones
    if (o.extraCols) cols.push(...o.extraCols);
    return { cols, identText, levelOf };
  }

  /** the decisions of the chemist for this table (TPDEC, 45_tabui_decisioni.js): the series of the run, the key of a row, its proposed level; null without TPDEC @param {any} o @param {(r: FtRow) => any} levelOf */
  function decisions(o, levelOf) {
    if (!G.TPDEC) return null;
    return { series: () => ({ files: o.names, formula: o.formula || "" }), key: (/** @type {FtRow} */ r) => G.TPDEC.rowKey(r.mz, r.rt, true), level: levelOf };
  }
  /** the open row: `row/2` and `row_traces/2` once per row (cache) and the model TpRiga built from them */
  function rowModels(/** @type {any} */ o, /** @type {any} */ cols, /** @type {(r: FtRow) => string} */ identText, /** @type {(r: FtRow) => any} */ levelOf, /** @type {(t: string) => void} */ warn) {
    /** @type {Map<number, { row?: any, rowErr?: string, interp?: any, interpErr?: string, tr?: any, trErr?: string, slots?: any, slotsErr?: string, rowP?: Promise<void>, trP?: Promise<void>, slP?: Promise<void> }>} */ const cache = new Map();
    const entry = (/** @type {number} */ id) => { let e = cache.get(id); if (!e) cache.set(id, e = {}); return e; };
    const msg = (/** @type {any} */ e) => (o.say ? o.say(e) : String((e && e.message) || e));
    const loadRow = (/** @type {number} */ id) => { const e = entry(id); return e.rowP || (e.rowP = Promise.all([Promise.resolve(o.session.row(id)).then((/** @type {any} */ v) => { e.row = v; }, (/** @type {any} */ x) => { e.rowErr = msg(x); }), loadInterp(e, id)]).then(() => undefined)); };
    /** the `interp/1` row of the series (`session.interp`, when the series has the block); a failure leaves the tab with its reason */
    const loadInterp = (/** @type {any} */ e, /** @type {number} */ id) => (o.session.interp ? Promise.resolve(o.session.interp(id)).then((/** @type {any} */ v) => { e.interp = v; }, (/** @type {any} */ x) => { e.interpErr = msg(x); }) : Promise.resolve());
    const loadTr = (/** @type {number} */ id) => { const e = entry(id); return e.trP || (e.trP = Promise.resolve(o.session.traces(id, 0)).then((/** @type {any} */ v) => { e.tr = v; }, (/** @type {any} */ x) => { e.trErr = msg(x); e.trP = undefined; })); };   // a failed read (the index was busy) is asked again the next time the row opens
    /** the `feature-slots/1` of the row (`session.slots`): the states and sources are the engine's; a failure leaves the tab with its reason */
    const loadSlots = (/** @type {number} */ id) => { const e = entry(id); return e.slP || (e.slP = o.session.slots ? Promise.resolve(o.session.slots(id)).then(async (/** @type {any} */ v) => { const k = v.slots.find((/** @type {any} */ s) => s.slot === "kinetics"); if (k && k.state === "filled" && o.session.kinetics) v.kin = await o.session.kinetics(id); e.slots = v; }, (/** @type {any} */ x) => { e.slotsErr = msg(x); }) : Promise.resolve()); };
    /** the cells of the row (typed and timed) by file @param {FtRow} r @param {any} e */
    const sampleOf = (r, e, j) => { const c = e.row && e.row.cells && e.row.cells[j]; return { file: o.names[j], type: c ? c.type : (o.cs && o.cs[j] ? o.cs[j].kind : undefined), time: c ? c.time : (o.cs && o.cs[j] ? o.cs[j].time_min : null), area: c ? c.area : r.areas[j] || null, state: c ? c.state : r.states[j],
      apexRt: c ? c.apex_rt : null, lo: null, hi: null }; };
    const dec = decisions(o, levelOf);
    const model = (/** @type {FtRow} */ r) => {
      const e = entry(r.id), w = e.row, t = e.tr, idents = o.identsOf(r.id) || [], ii = w && w.ident;
      const missing = /** @type {Record<string, string>} */ ({});
      if (!w) { const why = e.rowErr || "reading the row"; missing.quality = missing.identity = why; }
      if (!o.session.interp) missing.structure = "the interpretation of the series is not built"; else if (e.interpErr) missing.structure = e.interpErr;
      if (!t) missing.xic = missing.spectrum = e.trErr || "reading the .mzidx files";
      const samples = r.areas.map((_, j) => sampleOf(r, e, j));
      const best = r.areas.reduce((b, a, j) => (a > (r.areas[b] || 0) ? j : b), 0);
      const sources = ii && ii.sources && ii.sources.length ? "Found by " + ii.sources.join(", ") : "";
      const m = {
        polpair: window.PIPEPOL ? window.PIPEPOL.rows(r.id) : undefined,
        interp: e.interp, title: identText(r), level: levelOf(r) || undefined, missing, samples, decide: dec ? { series: dec.series(), key: dec.key(r), level: dec.level(r) } : undefined,
        summary: [{ label: "Identity", value: identText(r), help: "ft.col.identity" }, { label: "m/z", value: r.mz.toFixed(4), help: "ft.col.mz" }, { label: "RT", value: r.rt == null ? "" : (+r.rt).toFixed(2) + " min", help: "ft.col.rt" }, { label: "Found by", value: sources.replace(/^Found by /, "") }],
        open: { xic: () => showInData(o.names[best], r.mz) },
        ...(t ? G.PIPEQC.traceModel(t, samples, r.mz) : { xic: [], spectrum: null, spectrum2: null }),
        ...(w ? G.PIPEQC.peakOf(w) : { apexRt: r.rt, lo: r.lo, hi: r.hi }),
        composition: t && t.ms1 && t.ms1.mz.length && o.session.composition ? { run: () => o.session.composition(t.ms1.mz, t.ms1.y, r.mz, JSON.stringify({ ion: ii && ii.adduct ? ii.adduct : ((o.pol ? o.pol() : 1) < 0 ? "[M-H]-" : "[M+H]+"), tol_ppm: o.ppm() })) } : undefined,
        xicTip: w ? lineOf(w) : "",
        identity: w ? { neutral: ii ? ii.neutral : null, adduct: ii && ii.adduct ? ii.adduct : "", candidates: idents.map((/** @type {any} */ x) => ({ formula: x.formula, source: "hypothesis", level: x.level, proofs: (x.proofs || []).map((/** @type {any} */ p) => ({ ok: p.segno !== "against", text: `${p.tipo}: ${p.punti} points` })) })) } : null,
        quality: w ? { shape: w.quality ? w.quality.shape : null, snr: w.quality ? w.quality.snr : null, fwhm: w.quality ? w.quality.fwhm : null, flags: w.quality ? w.quality.flags : [], isoM1: w.iso_m1,
          blank: presence(w, ["blank", "dark"]), t0: presence(w, ["t0"]) } : null,
      };
      if (t && !m.spectrum) missing.spectrum = "no MS1 scan at the apex";
      if (t && !t.ms2) missing.ms2 = "no MS2";
      return m;
    };
    /** present in a group of controls: a flag read from the states of the cells (the ratios belong to the engine and are in the report) @param {any} w @param {string[]} types */
    function presence(w, types) {
      const cs = (w.cells || []).filter((/** @type {any} */ c) => types.includes(c.type));
      return cs.length ? { present: cs.some((/** @type {any} */ c) => c.state !== "absent") } : null;
    }
    function lineOf(/** @type {any} */ w) {
      const p = [`RT ${f2(w.rt, 2)} min${w.rt_lo != null && w.rt_hi != null ? ` (${f2(w.rt_lo, 2)}-${f2(w.rt_hi, 2)})` : ""}`];
      if (w.quality && w.quality.fwhm != null) p.push(`FWHM ${f2(w.quality.fwhm, 1)} scans`);
      if (w.charge != null) p.push(`charge ${w.charge}`);
      if (w.ms2) p.push(`MS2 from ${w.ms2.file}${w.ms2.purity != null ? ` (purity ${f2(w.ms2.purity, 2)})` : ""}`);
      return p.join(" · ");
    }
    /** opens the XIC of the row in Data, with the file of the highest area when it is open there (the page of Data does the drawing) */
    function showInData(/** @type {string} */ name, /** @type {number} */ mz) {
      const w = G;
      try {
        const d = document.getElementById("unt"); if (d && /** @type {any} */ (d).open && /** @type {any} */ (d).close) /** @type {any} */ (d).close();
        if (typeof w.openXic === "function") {
          w.openXic(null, { mz, diretto: true });
          const base = (/** @type {string} */ s) => String(s || "").replace(/\.(mzml|mzidx|raw|d)$/i, "").toLowerCase(), sel = /** @type {HTMLSelectElement | null} */ (document.getElementById("xic-file"));
          if (sel) { const op = [...sel.options].find(x => base(x.textContent || "") === base(name)); if (op) { sel.value = op.value; sel.dispatchEvent(new Event("change", { bubbles: true })); } }
        }
      } catch (/** @type {any} */ e) { warn(String(e.message || e)); }
    }

    return { model, loadRow, loadTr, loadSlots, slotsOf: (/** @type {number} */ id) => ({ doc: entry(id).slots, err: entry(id).slotsErr }) };
  }

  /** «Compare with library» under the MS2 of the open row: the search runs on request in the installed libraries (LIB, the same call as the untargeted detail), the best 5 are picked by a button group and drawn by LIB.mirror.
   * Only the drawing is here; the pairing of the peaks is the engine's. A mirror is not an identification and changes no level. `st` keeps the answer per row, as the tab is drawn again when the row data arrive
   * @param {HTMLElement} panel @param {FtRow} r @param {any} m the row model @param {any} o @param {Map<number, any>} cmp */
  function compare(panel, r, m, o, cmp) {
    if (!document.getElementById("ft-cmp-css")) { const c = document.createElement("style"); c.id = "ft-cmp-css"; c.textContent = `.ft-cmp{margin:8px 0;width:100%;box-sizing:border-box;min-width:0;display:flex;flex-direction:column;gap:6px}.ft-cmp[hidden],.ft-cmp button[hidden]{display:none}.ft-cmp button{min-height:28px;min-width:28px;align-self:flex-start;text-align:left}.ft-cmp-p{display:flex;gap:6px;flex-wrap:wrap}.ft-cmp-b[aria-pressed=true]{outline:2px solid var(--accent);font-weight:600}.ft-cmp canvas{max-width:100%}@media (pointer:coarse){.ft-cmp button{min-height:40px}}`; document.head.appendChild(c); }
    const sp = m.spectrum2, L = G.LIB;
    if (!L || !sp || sp.other || !sp.mz || !sp.mz.length) return;
    const box = document.createElement("div"); box.className = "ft-cmp"; panel.appendChild(box);
    const ccs = r.mob?.[2] ?? undefined, cached = cmp.get(r.id);
    const st = cached && cached.ccs === ccs ? cached : { sel: 0, ccs }; cmp.set(r.id, st);
    const delta = (/** @type {any} */ hit) => Number.isFinite(hit.ccs_delta_pct) ? ` · ΔCCS ${hit.ccs_delta_pct > 0 ? "+" : ""}${hit.ccs_delta_pct.toFixed(2)}%` : "";
    const say = (/** @type {string} */ t) => { const el = box.querySelector(".ft-cmp-m"); if (el) el.textContent = t; };
    const paint = () => {
      const R = st.res, cv = /** @type {HTMLCanvasElement} */ (box.querySelector("canvas")), pick = /** @type {HTMLElement} */ (box.querySelector(".ft-cmp-p"));
      if (!R || !R.results.length) { cv.hidden = true; pick.hidden = true; say("No library spectrum within the tolerances"); return; }
      const top = R.results.slice(0, 5), x = top[st.sel] || top[0];
      pick.hidden = false; pick.innerHTML = top.map((/** @type {any} */ q, /** @type {number} */ i) => `<button type="button" class="ft-cmp-b" data-i="${i}" aria-pressed="${i === st.sel}">${i + 1}. ${String(q.name || "").replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c])} · ${(+q.ent).toFixed(3)}${delta(q)}</button>`).join("");
      cv.hidden = false; L.mirror(cv, { mz: R.query.mz, it: R.query.it, hr: true, prec: r.mz, frag: 0.01 }, x);
      say(`${x.name} · entropy ${(+x.ent).toFixed(3)}${delta(x)} · ${x.shared} shared peaks`);
    };
    box.innerHTML = `<button type="button" class="ft-cmp-go" hidden>Compare with library</button><div class="ft-cmp-p" role="group" aria-label="Best library matches" hidden></div><canvas hidden style="width:100%;height:240px"></canvas><div class="ft-cmp-m mut" aria-live="polite"></div>`;
    const go = /** @type {HTMLButtonElement} */ (box.querySelector(".ft-cmp-go"));
    box.addEventListener("click", e => { const b = /** @type {HTMLElement} */ (e.target).closest(".ft-cmp-b"); if (b) { st.sel = +(/** @type {HTMLElement} */ (b).dataset.i || 0); paint(); const nb = box.querySelector(`.ft-cmp-b[data-i="${st.sel}"]`); if (nb) /** @type {HTMLElement} */ (nb).focus(); } });
    go.onclick = async () => {
      go.disabled = true; say("Searching the libraries...");
      try {
        const top = Math.max(...sp.y) || 1, peaks = sp.mz.map((/** @type {number} */ v, /** @type {number} */ j) => [v, sp.y[j] / top]).filter((/** @type {number[]} */ q) => q[1] > 0), pol = o.pol ? Math.sign(o.pol()) : 0;
        st.res = await L.call("search", { peaks, ccs, prec: r.mz, pol, tol: { v: o.ppm(), unit: "ppm" }, frag: 0.01 }); st.sel = 0;
      } catch (/** @type {any} */ e) { st.res = null; go.disabled = false; say(String((e && e.message) || e)); return; }
      go.disabled = false; paint();
    };
    // the button shows only with an installed library
    Promise.resolve(L.call("list")).then((/** @type {any} */ l) => { if (l && l.libs && l.libs.length) { go.hidden = false; if (st.res) paint(); } }, () => { /* no library module: no button */ });
  }

  function visibleRows(/** @type {FtRow[]} */ rows, /** @type {boolean} */ grouped, /** @type {Set<number> | null} */ ids, /** @type {((r: FtRow) => boolean) | null} */ hide = null, /** @type {boolean} */ byFormula = false) {
    const kept = hide ? rows.filter(x => !hide(x)) : rows, top = (/** @type {FtRow} */ x) => Math.max(0, ...x.areas);
    // one row per group: its tallest ion, or the tallest one left when that ion is hidden (a background ion must not take the rest of its group away)
    /** @param {"grp" | "fgrp"} key @param {"ghead" | "fhead"} head @returns {Map<number, FtRow>} */
    const leads = (key, head) => {
      /** @type {Map<number, FtRow>} */ const lead = new Map();
      for (const x of kept) { const k = x[key], l = k == null ? null : lead.get(k); if (k != null && (!l || x[head] || (!l[head] && top(x) > top(l)))) lead.set(k, x); }
      return lead;
    };
    const rt = grouped ? leads("grp", "ghead") : null, fm = byFormula ? leads("fgrp", "fhead") : null;
    const base = kept.filter(x => (!rt || x.grp == null || rt.get(x.grp) === x) && (!fm || x.fgrp == null || fm.get(x.fgrp) === x));
    return ids ? base.filter(r => ids.has(r.id)) : base;
  }

  /** @param {(s: string) => any} q */
  function bindAdvancedFilters(q) {
    const more = q("#ft-more"), trigger = q("#ft-moreb");
    const indicate = () => {
      const active = numericRules(q).length > 0;
      trigger.querySelector("span").hidden = !active;
      if (active) trigger.setAttribute("aria-label", "More filters, active");
      else trigger.removeAttribute("aria-label");
    };
    more.addEventListener("input", indicate);
    more.addEventListener("change", indicate);
    trigger.addEventListener("click", () => { more.hidden = !more.hidden; trigger.setAttribute("aria-expanded", String(!more.hidden)); });
  }

  /** what leaves rows out of the view, in the words of the controls: the chips that are on, «More filters», the tag filter and «Compare with table».
   * The chips the table draws itself are `filters:` of TPTAB; these are the ones around it, for the export @param {(s: string) => any} q @param {Set<string>} chips @param {boolean} compared @returns {string[]} */
  function hiddenBy(q, chips, compared) {
    const on = [.../** @type {NodeListOf<HTMLElement>} */ (q(".ft-bar").querySelectorAll('[data-fc="blank"], [data-fc="det"], [data-fc="ms2"], [data-fc="grp"], [data-kbg]'))]
      .filter(b => b.getAttribute("aria-pressed") === "true").map(b => (b.textContent || "").trim());
    const range = (/** @type {string} */ name, /** @type {string} */ a, /** @type {string} */ b) => {
      const x = num(q(a)), y = num(q(b));
      if (x != null || y != null) on.push(`${name} ${x ?? "start"} to ${y ?? "end"}`);
    };
    const over = (/** @type {string} */ name, /** @type {string} */ id) => { const v = num(q(id)); if (v) on.push(`${name} at least ${v}`); };
    over("files detected", "#ft-det"); over("area", "#ft-area"); over("area over blank", "#ft-blank");
    range("m/z", "#ft-mz0", "#ft-mz1"); range("RT (min)", "#ft-rt0", "#ft-rt1");
    const tw = q("#ft-tagw"), th = q("#ft-tagh");
    if (tw && tw.value) on.push(`${th && th.value === "not" ? "without" : "with"} tag "${tw.value}"`);
    if (compared) on.push("rows of the comparison");
    return on;
  }

  /** the way to open a row named outside the table; when «Not in blank» hides it, that filter goes off first. false: another filter hides the row
   * @param {any} T @param {(s: string) => any} q @param {Set<string>} chips @param {() => Promise<void>} update @returns {(id: number) => Promise<boolean>} */
  const opener = (T, q, chips, update) => async id => {
    if (T.open(id)) return true;
    if (chips.has("blank")) q('[data-fc="blank"]').click();
    await new Promise(done => setTimeout(done)); await update();      // after the update of the click, so this one is the last
    return T.open(id);
  };

  /** mounts the step in `box`. o = { extraCols (columns added after the built-in ones), extraTabs ([{key, label, fill(panel, row)}] tabs added to the open row; `redraw()` of the result draws the rows again), session (PIPEQC.open), names, gate, say, cs (samples/1 or null), ppm(), levels (Map id → level, or null), identsOf(id) → [identity of evid/1] } */
  function mount(/** @type {HTMLElement} */ box, /** @type {any} */ o) {
    box.innerHTML = html();
    const q = (/** @type {string} */ s) => /** @type {any} */ (box.querySelector(s)), chips = /** @type {Set<string>} */ (new Set()), n = o.names.length;
    const esc = (/** @type {any} */ s) => String(s ?? "").replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
    const hasBlank = !!(o.cs && o.cs.some((/** @type {any} */ c) => c.kind === "blank" || c.kind === "dark"));
    if (!hasBlank) { const b = q('[data-fc="blank"]'); b.disabled = true; b.setAttribute("aria-disabled", "true"); }
    const TT = G.TPTAB, { cols, identText, levelOf } = columns(o, n, esc);
    const { model, loadRow, loadTr, loadSlots, slotsOf } = rowModels(o, cols, identText, levelOf, t => { q("#ft-why").textContent = t; });
    // the «Slots» tab (after the built-in tabs and the ones of the caller): the fixed slots of `feature-slots/1`, drawn by TPSLOTS with the charts of TPRIGA
    const slotsTab = { key: "slots", label: "Slots", help: "ft.tab.slots", fill: (/** @type {HTMLElement} */ p, /** @type {FtRow} */ r) => {
      const { doc, err } = slotsOf(r.id);
      if (doc && G.TPSLOTS) G.TPSLOTS.fill(p, doc, model(r), o.session.uvQuery ? { query: () => o.session.uvQuery(r.id), files: o.names.map((/** @type {string} */ n) => n + ".mzML") } : null, o.session.card ? (/** @type {string} */ uv, /** @type {string} */ dec) => o.session.card(r.id, uv, dec) : null, o.session.cardDocs ? { docs: () => o.session.cardDocs(r.id), structure: o.session.structure } : null); else p.textContent = err || (o.session.slots ? "Reading the slots…" : "The slots are not available for this table.");
    } };
    const hook = G.TPRIGA.hook(model, [...(o.extraTabs || []), slotsTab]);
    /** @type {Map<number, any>} */ const cmp = new Map();
    /** @type {any} */ let T = null;
    /** @type {FtRow[]} */ let last = [];
    /** @type {FtRow[]} */ let markers = [];
    let shownId = /** @type {number | null} */ (null);
    const draw = (/** @type {FtRow} */ r, /** @type {() => void} */ again) => { loadRow(r.id).then(() => { if (T && T.openId === r.id) again(); }); };
    T = TT.mount(q("#ft-host"), {
      id: "ft-t", cols, rowId: (/** @type {FtRow} */ r) => r.id, name: (/** @type {FtRow} */ r) => identText(r), esc, label: "Feature table", columns: true, decide: decisions(o, levelOf) || undefined, exportName: "feature_table_view", virtual: 300, height: 520,
      filters: () => hiddenBy(q, chips, !!only), tabs: hook.tabs, exportRows: (/** @type {FtRow[]} */ list) => formulaPeaks(list, peaks),
      head: (/** @type {FtRow} */ r, /** @type {HTMLElement} */ box) => { hook.head(r, box); draw(r, () => hook.head(r, box)); },
      onOpen: (/** @type {FtRow} */ r, /** @type {HTMLElement} */ p, /** @type {string} */ tab) => {
        if (tg) tg.openRow(r.id);
        if (r.id !== shownId) { shownId = r.id; window.dispatchEvent(new CustomEvent("featmap:open", { detail: r.id })); }
        const open = () => { hook.onOpen(r, p, tab); if (tab === "overview") compare(p, r, model(r), o, cmp); };
        open();
        const again = () => { if (T.openId === r.id && T.tab === tab && p.isConnected) open(); };
        loadRow(r.id).then(again); if (tab === "overview" || tab === "slots") loadTr(r.id).then(again);
        if (tab === "slots") loadSlots(r.id).then(again);
      },
    });
    q("#ft-host").insertAdjacentHTML("beforeend", TT.legend(["detected", "filled", "targeted", "absent"]));

    let timer = 0, seq = 0;
    // «Compare with table» (PIPEDIFF): the rows of one class only, inside the rows of the view
    /** @type {Set<number> | null} */ let only = null;
    let total = 0, groupNote = "", peaks = /** @type {Set<FtRow>} */ (new Set());
    const show = () => {
      ({ markers, peaks } = pickRows(last, chips, only, bg && bg.hides));
      T.setRows(markers);
      window.dispatchEvent(new Event("featmap"));
      q("#ft-n").textContent = `${markers.length.toLocaleString("en")} of ${total.toLocaleString("en")} rows` + singles(markers, n) + groupNote + (bg ? bg.note(last) : "");
    };
    const bg = G.PIPEBG ? G.PIPEBG.mount(box, o, chips, () => show(), () => T.openId) : null;      // the chip «Known background ions» and its count (37_feature_bg.js)
    if (G.PIPEDIFF) G.PIPEDIFF.mount(box, { session: o.session, say: (/** @type {any} */ e) => { q("#ft-why").textContent = o.say ? o.say(e) : String((e && e.message) || e); }, only: (/** @type {Set<number> | null} */ ids) => { only = ids; show(); } });
    const tg = G.PIPETAG ? G.PIPETAG.mount(box, { session: o.session, host: q("#ft-host"), openId: () => T.openId, say: (/** @type {any} */ e) => { q("#ft-why").textContent = o.say ? o.say(e) : String((e && e.message) || e); }, changed: () => { clearTimeout(timer); timer = window.setTimeout(update, 0); } }) : null;
    const mob = G.PIPEMOB ? G.PIPEMOB.mount(box, { session: o.session, names: o.names, host: q("#ft-host"), reopen: o.reopen, split: o.split, err: (/** @type {any} */ e) => String((e && e.message) || e), changed: () => { clearTimeout(timer); timer = window.setTimeout(update, 0); } }) : null;
    if (mob) o.mobWhy = mob.why;
    const spec = () => specOf(q, chips, tg ? tg.tags() : {}, mob ? mob.doc() : null);
    const update = async () => {
      const mine = ++seq;
      try {
        const s = spec(), v = await o.session.view(s), c = v.counts, rej = (await o.session.qc(s)).discarded, sheet = await o.session.rows(byEvidence(s)), rows = sheet.slice(1);
        if (mine !== seq) return;
        last = rows.map((/** @type {any[]} */ r) => rowOf(r, n, sheet[0]));
        if (o.kin) for (const x of last) x.cls = o.kin.cls(x.id);          // the class against time 0 (table.kinetic_class, columns on): the shape of the map marker
        const ng = o.groups ? groupRows(last, o.groups) : 0;             // the rows of one RT (features.companions): one shape on the map, one row per group on request
        total = c.rows;
        groupNote = (ng ? " · " + o.gt("flow.grp.count", { n: ng, m: last.filter(x => x.grp != null).length }) : "") + formulaNote(o, last);
        show();
        q("#ft-why").textContent = rej.length ? "Rejected by each filter, in order: " + rej.map((/** @type {any} */ r) => `${G.PIPEQC.WHY[r.rule] || r.rule} (${r.rows.toLocaleString("en")})`).join(", ") : "";
      } catch (/** @type {any} */ e) { if (mine !== seq) return; q("#ft-n").textContent = ""; q("#ft-why").textContent = o.say ? o.say(e) : String(e.message || e); }
    };
    // the file input of «Compare with table» is not a filter: a pick must not redraw the table
    box.addEventListener("input", e => { const t = /** @type {HTMLInputElement} */ (e.target); if (t.type !== "file" && !t.closest("#ft-host")) { clearTimeout(timer); timer = window.setTimeout(update, 250); } });
    box.addEventListener("change", e => { const t = /** @type {HTMLElement} */ (e.target); if (t.closest("#ft-more") || t.id === "ft-norm" || t.closest("#ft-tagf")) { clearTimeout(timer); timer = window.setTimeout(update, 0); } });
    // with the groups of features.companions: the chip «One row per group» (nothing is removed: the other rows come back when it is off)
    if (o.groups) q(".ft-bar").insertAdjacentHTML("afterbegin", `<button type="button" class="tpt-chip" data-fc="grp" aria-pressed="false" title="${o.gt("flow.grp.chip.title")}">${o.gt("flow.grp.chip")}</button>`); formulaChip(o, q(".ft-bar"), chips);
    box.querySelectorAll("[data-fc]").forEach(b => b.addEventListener("click", () => {
      const k = /** @type {string} */ (/** @type {HTMLElement} */ (b).dataset.fc), on = !chips.has(k); if (on) chips.add(k); else chips.delete(k);
      b.setAttribute("aria-pressed", String(on)); clearTimeout(timer); timer = window.setTimeout(update, 0);
    }));
    bindAdvancedFilters(q);
    // the 2D map of Data draws these rows as markers (mappa-feat.js) and chooses a row here when a marker is clicked
    G.FEATMAP = { names: o.names, roles: o.cs ? o.cs.map((/** @type {any} */ c) => (c ? c.kind : "")) : null, kin: o.kin ? { ref: o.kin.ref } : null, groups: !!o.groups, bg: o.bg ? { get ready() { return o.bg.state() === "ready"; } } : null, rows: () => markers, open: (/** @type {number} */ id) => T.open(id), openId: () => T.openId, alive: () => box.isConnected };
    update();
    return { update, spec, table: T, redraw: show, openRow: opener(T, q, chips, update) };
  }

  G.PIPET = { mount, specOf, css };
})();
