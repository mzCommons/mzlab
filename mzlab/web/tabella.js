// @ts-strict
// @ts-noany
"use strict";
// Feature table of the series (high resolution only; «Statistica» panel): the matrix features x files that the blank subtraction and the PCA
// work on. The program does not detect features: the table comes from the user, in one of three ways
//   - an mzmine feature table (CSV / TSV export: columns row ID, row m/z, row retention time and one area column per file),
//   - a list of «m/z; RT» lines typed or pasted: each ion is measured in every open file (the integration of the XIC panel, as the time profile),
//   - the table loaded in mzFinder, when there is one.
// The table lives in memory (it is rebuilt from the same list or file in a second); the pure parser is also run by node (tests/test_tabella.py).
/** @param {string[]} head @param {string[]} names @param {number[]} metadata */
function featureColumns(head, names, metadata) {
  const /** @type {number[]} */ indices = [];
  const /** @type {string[]} */ labels = [];
  head.forEach((h, i) => {
    if (!h.trim()) return;
    if (metadata.includes(i) || /(:|\s)height$/i.test(h)) return;
    indices.push(i);
    labels.push(h.replace(/^datafile:/i, "").replace(/:area$|\s+(peak )?area$/i, ""));
  });
  const { matches, ambiguous } = matchTableFiles(names, labels);
  const /** @type {[number, string][]} */ cols = [];
  matches.forEach((/** @type {number} */ k, /** @type {number} */ i) => { if (k >= 0) cols.push([indices[i], names[k]]); });
  return { cols, ambiguous };
}

// Sorting changes the visible rows only. Analysis and exports keep the source matrix.
const featurePreview = (() => {
  /** @param {string} k @param {Bag} [p] */
  const t = (k, p) => I18N.t(k, p);
  const eh = (/** @type {unknown} */ s) => EH(s == null ? "" : s);
  const fmt = (/** @type {number | null | undefined} */ v, d = 4) => I18N.dash(v, d);
  /** @param {Bag} tbl */
  function previewRows(tbl, column = -1, direction = 1) {
    // Keep the matrix in source order. Each sort starts there so ties stay stable in either direction.
    const features = /** @type {Bag[]} */ (tbl.features);
    const rows = (column < 0 ? features.slice(0, 15) : features).map(f => ({
      f, det: tbl.files.filter((/** @type {string} */ name) => f.areas[name] > 0).length
    }));
    if (column >= 0) {
      const ids = new Intl.Collator("en", { numeric: true });
      rows.sort((a, b) => direction * (column === 0 ? ids.compare(a.f.id, b.f.id)
        : column === 1 ? a.f.mz - b.f.mz : column === 2 ? a.f.rt - b.f.rt : a.det - b.det));
    }
    return rows.slice(0, 15).map(({ f, det }) => `<tr data-mz="${f.mz}" data-rt="${f.rt}" tabindex="0" role="button" aria-label="${eh(t("feat.row.aria", { mz: fmt(f.mz), rt: fmt(f.rt, 2) }))}"><td class="num">${eh(f.id)}</td><td class="num">${fmt(f.mz)}</td><td class="num">${fmt(f.rt, 2)}</td><td class="num">${det}/${tbl.files.length}</td></tr>`).join("");
  }
  /** @param {Bag} tbl @param {HTMLTableCellElement} th */
  function sort(tbl, th) {
    const table = th.closest("table");
    if (!table) return;
    const desc = th.getAttribute("aria-sort") === "ascending";
    table.querySelector("th[aria-sort]")?.removeAttribute("aria-sort");
    th.setAttribute("aria-sort", desc ? "descending" : "ascending");
    table.tBodies[0].innerHTML = previewRows(tbl, th.cellIndex, desc ? -1 : 1);
  }
  /** @param {Bag | null} tbl */
  function summary(tbl) {
    if (!tbl) return `<p class="sm">${t("feat.none")}</p>`;
    const heads = [t("tr.col.id"), t("tr.col.mz"), t("flow.course.rt"), t("feat.col.det")].map(column =>
      `<th scope="col"><button type="button" class="colsort" aria-description="${eh(t("slist.sort"))}" title="${eh(t("slist.sortBy", { column }))}">${eh(column)}<span aria-hidden="true"></span></button></th>`).join("");
    return `<div class="sm" role="status">${t("feat.sum", { n: tbl.features.length, m: tbl.files.length, src: tbl.source === "list" ? t("feat.src.list") : tbl.source === "mzfinder" ? t("feat.src.mzfinder") : t("feat.src.file") })}${TABELLA.leftOut().length ? " " + t("feat.unmatched", { list: eh(TABELLA.leftOut().join(", ")) }) : ""}</div>
<div class="qq-scroll"><table class="qq-tab" id="feat-tab" aria-label="${eh(t("feat.title"))}"><thead><tr>${heads}</tr></thead><tbody>${previewRows(tbl)}</tbody></table></div>${tbl.features.length > 15 ? `<p class="sm">${t("feat.more", { n: tbl.features.length - 15 })}</p>` : ""}`;
  }
  return { summary, sort };
})();

/** the columns the statistics use, with their roles and areas: a re-injection is not a replicate (the rule of `table.pca`, asked to the engine);
 *  `again` names the files left out for that
 * @param {Bag[]} all the files of the columns @param {(names: string[]) => number[][]} areas */
async function statColumns(all, areas) {
  let out = new Set();
  if (all.some((/** @type {Bag} */ f) => f.cx?.reinjection)) {
    const j = await fetch("api/stat/injections", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ samples: SAMPLES_DOC.doc(all).samples }) }).then(r => r.json());
    if (j.error) throw I18N.err(j);
    out = new Set(j.left_out);
  }
  const kept = all.filter((/** @type {Bag} */ _, /** @type {number} */ i) => !out.has(i));
  return { files: kept, roles: kept.map((/** @type {Bag} */ f) => SAMPLES.roleOf(f)), matrix: areas(kept.map((/** @type {Bag} */ f) => f.file)),
    again: all.filter((/** @type {Bag} */ _, /** @type {number} */ i) => out.has(i)).map((/** @type {Bag} */ f) => f.file) };
}
const againHtml = (/** @type {string[]} */ l) => (l.length ? `<p class="sm">${I18N.t("feat.reinjected", { list: EH(l.join(", ")) })}</p>` : "");

const TABELLA = (() => {
  const MAX_LIST = 300;                                        // ions of a typed list (each costs one XIC per file)
  /** @param {string} k @param {Bag} [p] */
  const t = (k, p) => I18N.t(k, p);
  const baseName = (/** @type {unknown} */ n) => (String(n || "").split(/[\\/]/).pop() || "").replace(/#.*$/, "").replace(new RegExp(`\\.(${RUN_EXT})\\b(\\.gz\\b)?`, "i"), "").toLowerCase().trim();

  // ---------------------------------------------------------------- pure functions
  // «m/z; RT» lines (separator: ; , tab or space; decimal comma accepted when the separator is not a comma) -> {rows: [{mz, rt}], bad: [line numbers]}
  function parseList(/** @type {unknown} */ text) {
    const /** @type {{ mz: number, rt: number }[]} */ rows = [], /** @type {number[]} */ bad = [];
    String(text || "").split(/\r?\n/).forEach((/** @type {string} */ ln, /** @type {number} */ i) => {
      const s = ln.trim();
      if (!s || s.startsWith("#")) return;
      const ws = s.split(/\s+/);
      // «212.5,3.25» (a CSV line): with dot decimals and no space the comma can only be the separator
      const parts = s.includes(";") || s.includes("\t") ? s.split(/[;\t]/) : s.includes(",") && (/,\s/.test(s) || (ws.length < 2 && s.includes("."))) ? s.split(/,\s*/) : ws;
      const mz = parseDecimal(parts[0]), rt = parseDecimal(parts[1]);
      if (mz == null || Number.isNaN(mz) || mz <= 0 || rt == null || Number.isNaN(rt)) bad.push(i + 1); else rows.push({ mz, rt });
    });
    return { rows, bad };
  }
  // CSV / TSV of an mzmine feature table -> {features: [{key, id, mz, rt, areas: {name: area}}], columns: [sample names found]}; `names` = the names of the open
  // files: a column is a sample when its header (without «datafile:», «:area», « Peak area», «.mzML») matches one of them
  function parseTable(/** @type {unknown} */ text, /** @type {string[]} */ names) {
    const lines = String(text || "").replace(/^﻿/, "").split(/\r?\n/).filter((/** @type {string} */ l) => l.trim() !== "" && !/^"?# mzLab /.test(l));
    if (lines.length < 2) return { features: [], columns: [], error: "empty" };
    const sep = lines[0].includes("\t") ? "\t" : lines[0].includes(";") ? ";" : ",";
    const split = (/** @type {string} */ l) => tableCells(l, sep);
    const head = split(lines[0]), low = head.map((/** @type {string} */ h) => h.trim().toLowerCase());
    const find = (/** @type {RegExp} */ re) => low.findIndex((/** @type {string} */ h) => re.test(h));
    const cMz = find(/^(row )?(m\/z|mz|average m\/z|row m\/z)$/), cRt = find(/^(row )?(retention time|rt|average rt|row retention time|average retention time)$/), cId = find(/^(row )?(id|row id|feature id)$/);
    if (cMz < 0 || cRt < 0) return { features: [], columns: [], error: "columns" };
    const { cols, ambiguous } = featureColumns(head, names, [cMz, cRt, cId]);
    if (ambiguous.length) return { features: [], columns: [], error: "ambiguous", ambiguous };
    const /** @type {Bag[]} */ features = [];
    lines.slice(1).forEach((/** @type {string} */ ln, /** @type {number} */ r) => {
      const c = split(ln), mz = parseDecimal(c[cMz]), rt = parseDecimal(c[cRt]);
      if (mz == null || Number.isNaN(mz) || rt == null || Number.isNaN(rt)) return;
      const /** @type {Record<string, number>} */ areas = {};
      cols.forEach(([i, n]) => { const v = parseDecimal(c[i]); areas[n] = v == null || Number.isNaN(v) ? 0 : v; });
      const id = cId >= 0 ? c[cId]?.trim() : String(r + 1);
      features.push({ key: id, id, mz, rt, areas });
    });
    return { features, columns: cols.map(x => x[1]) };
  }
  // the matrix features x files (areas, 0 where missing) in the order of `names`
  const toMatrix = (/** @type {Bag[]} */ features, /** @type {string[]} */ names) => features.map((/** @type {Bag} */ f) => names.map((/** @type {string} */ n) => (f.areas && f.areas[n]) || 0));

  // ---------------------------------------------------------------- the table of the page
  /** @type {Bag | null} */
  let tb = null;                                               // {source, features, files}
  const files = () => (window.SAMPLES ? SAMPLES.files() : []).filter((/** @type {Bag} */ f) => f.kind !== "mrm");
  // the files of the columns of the table, in its order
  const fileObjs = () => (tb ? tb.files : files().map((/** @type {Bag} */ f) => f.file)).map((/** @type {string} */ n) => files().find((/** @type {Bag} */ f) => f.file === n) || { file: n, type: "sample" });
  const roles = () => fileObjs().map((/** @type {Bag} */ f) => SAMPLES.roleOf(f));
  function setTable(/** @type {string} */ source, /** @type {Bag[]} */ features, /** @type {string[] | null} */ columns) {   // a file with no column has no area (not a zero): out of every count
    tb = { source, features, files: files().map((/** @type {Bag} */ f) => f.file).filter((/** @type {string} */ n) => !columns || columns.includes(n)) };
    document.dispatchEvent(new CustomEvent("tabella"));
    return tb;
  }
  const leftOut = () => (tb ? files().map((/** @type {Bag} */ f) => f.file).filter((/** @type {string} */ n) => !tb?.files.includes(n)) : []);
  const leftOutHtml = () => { const l = leftOut(); return l.length ? `<p class="sm">${t("feat.unmatched", { list: EH(l.join(", ")) })}</p>` : ""; };
  /** @param {string} text @param {(i: number, n: number) => void} [progress] */
  async function fromList(text, progress) {
    const p = parseList(text);
    if (p.bad.length) throw new Error(t("feat.err.lines", { n: p.bad.length, list: p.bad.slice(0, 6).join(", ") }));
    if (!p.rows.length) throw new Error(t("feat.err.empty"));
    if (p.rows.length > MAX_LIST) throw new Error(t("feat.err.many", { n: p.rows.length, max: MAX_LIST }));
    const fs = files(), /** @type {Bag[]} */ out = [];
    for (let i = 0; i < p.rows.length; i++) {
      const r = p.rows[i];
      const ms = await Promise.all(fs.map((/** @type {Bag} */ f) => PROFILO.measure(f, r.mz, r.rt)));
      const /** @type {Record<string, number>} */ areas = {}; fs.forEach((/** @type {Bag} */ f, /** @type {number} */ k) => { areas[f.file] = ms[k] ? ms[k].area : 0; });
      out.push({ key: String(i + 1), id: String(i + 1), mz: r.mz, rt: r.rt, areas });
      if (progress) progress(i + 1, p.rows.length);
    }
    return setTable("list", out, null);
  }
  function fromText(/** @type {string} */ text) {
    const r = parseTable(text, files().map((/** @type {Bag} */ f) => f.file));
    if (r.ambiguous) throw new Error(t("err.file.ambiguousTable", { list: r.ambiguous.join(", ") }));
    if (r.error === "columns") throw new Error(t("feat.err.columns"));
    if (!r.features.length) throw new Error(t("feat.err.empty"));
    if (!r.columns.length) throw new Error(t("feat.err.nofiles"));
    return setTable("file", r.features, r.columns);
  }
  function fromMzFinder() {
    const m = window.UNTUI && UNTUI.state && UNTUI.state.table;
    if (!m) throw new Error(t("feat.err.nomzf"));
    const names = (m.samples || []).map((/** @type {string | Bag} */ s) => (typeof s === "string" ? s : s.name));
    const open = files().map((/** @type {Bag} */ f) => f.file);
    const { matches, ambiguous } = matchTableFiles(open, names);
    if (ambiguous.length) throw new Error(t("err.file.ambiguousTable", { list: ambiguous.join(", ") }));
    if (!matches.some((/** @type {number} */ k) => k >= 0)) throw new Error(t("feat.err.nofiles"));
    const feats = m.features.map((/** @type {Bag} */ f) => { const /** @type {Record<string, number>} */ areas = {}; names.forEach((/** @type {string} */ n, /** @type {number} */ i) => { const k = matches[i]; if (k >= 0) areas[open[k]] = (f.areas && f.areas[n]) || 0; }); return { key: String(f.key), id: String(f.id ?? f.key), mz: f.mz, rt: f.rt, areas }; });
    return setTable("mzfinder", feats, open.filter((/** @type {string} */ _, /** @type {number} */ k) => matches.includes(k)));
  }
  const matrix = () => (tb ? toMatrix(tb.features, tb.files) : []);

  // ---------------------------------------------------------------- the section
  function paint(/** @type {HTMLElement} */ box) {
    const mzf = !!(window.UNTUI && UNTUI.state && UNTUI.state.table);
    box.innerHTML = `<p class="sm">${t("feat.intro")}</p>
<div class="qq-form"><label class="cmp-imp"><span>${t("feat.import")}</span><input type="file" id="feat-file" accept=".csv,.tsv,.txt"></label>${mzf ? `<button type="button" id="feat-mzf">${t("feat.mzf")}</button>` : ""}${tb ? `<button type="button" id="feat-clear">${t("feat.clear")}</button>` : ""}</div>
<label class="sm" for="feat-list">${t("feat.list")}</label><textarea id="feat-list" rows="4" spellcheck="false" placeholder="321.4567; 6.02&#10;250.0000; 4.01" style="width:100%;box-sizing:border-box"></textarea>
<div class="qq-form"><button type="button" id="feat-go">${t("feat.go")}</button></div>
<div id="feat-msg" class="sm bad" role="alert"></div><div id="feat-sum">${featurePreview.summary(tb)}</div>`;
  }
  function mount(/** @type {HTMLElement} */ box) {
    paint(box);
    const msg = (/** @type {string} */ s) => { const m = box.querySelector("#feat-msg"); if (m) m.textContent = s || ""; };
    box.onchange = (/** @type {Bag} */ e) => {
      if (e.target.id === "feat-file" && e.target.files[0]) {
        // the field is emptied at once: a corrected file at the same path then fires a new change event after an error
        const file = e.target.files[0]; e.target.value = ""; msg("");
        file.arrayBuffer().then((/** @type {ArrayBuffer} */ buf) => { const tx = FILESICURI.decode(new Uint8Array(buf)); try { fromText(tx); paint(box); } catch (err_) { const err = /** @type {Lanciato} */ (err_); msg(String(err.message || err)); } }).catch((/** @type {any} */ err) => msg(String(err && err.message || err)));
      }
    };
    box.onclick = async (/** @type {Bag} */ e) => {
      const sort = e.target.closest("#feat-tab th button");
      if (sort && tb) return featurePreview.sort(tb, sort.parentElement);
      if (e.target.id === "feat-go") {
        const b = e.target, held = document.activeElement === b;
        const field = /** @type {HTMLTextAreaElement} */ (box.querySelector("#feat-list"));
        b.disabled = true; msg("");
        try {
          await fromList(field.value, (i, n) => { msg(t("feat.progress", { i, n })); /** @type {HTMLElement} */ (box.querySelector("#feat-msg")).classList.remove("bad"); });
          paint(box);
        } catch (err_) {
          const err = /** @type {Lanciato} */ (err_);
          msg(String(err.message || err));
          /** @type {HTMLElement} */ (box.querySelector("#feat-msg")).classList.add("bad");
          if (held && (document.activeElement === document.body || document.activeElement === b)) field.focus();
        }
        b.disabled = false;
      } else if (e.target.id === "feat-mzf") { try { fromMzFinder(); paint(box); } catch (err_) { const err = /** @type {Lanciato} */ (err_); msg(String(err.message || err)); } }
      else if (e.target.id === "feat-clear") { tb = null; document.dispatchEvent(new CustomEvent("tabella")); paint(box); }
      const tr = e.target.closest("#feat-tab tbody tr");
      if (tr && window.PROFILO) PROFILO.show(tr.dataset.mz, tr.dataset.rt);
    };
    box.onkeydown = (/** @type {Bag} */ e) => { const tr = e.target.closest && e.target.closest("#feat-tab tbody tr"); if (tr && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); tr.click(); } };
  }
  if (typeof STAT !== "undefined") STAT.add({ id: "features", title: "feat.title", hr: true, visible: () => true, mount });
  return { parseList, parseTable, toMatrix, baseName, fromList, fromText, fromMzFinder, mount, matrix, roles, fileObjs, files, leftOut, leftOutHtml, used: () => statColumns(fileObjs(), (/** @type {string[]} */ names) => (tb ? toMatrix(tb.features, names) : [])), againHtml, get table() { return tb; } };
})();
if (typeof window !== "undefined") window.TABELLA = TABELLA;
if (typeof module !== "undefined") module.exports = TABELLA;
