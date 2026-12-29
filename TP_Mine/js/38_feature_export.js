// @ts-check
// TPMINE-PRIVATE  Step «Export and report» of the Feature table (window.PIPEX): buttons that download the files the engine writes for the view of the table chosen in the step Table
// (CSV for mzmine, CSV with the estimated cells, Excel, CSV with `;`, FBMN zip, SIRIUS) and the printable report (with the products and the provenance, 39_tp_report.js). Every file and every number comes from the .wasm of the table
// (PIPEQC session: `file`, `report`; the MS2 files through the pool, which reads the .mzidx); this page only asks, lays out the report (HTML) and downloads. Texts in English.
(() => {
  "use strict";
  const G = /** @type {any} */ (window);
  const esc = (/** @type {any} */ s) => String(s ?? "").replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const TXT = "text/plain;charset=utf-8";
  /** [id, label, title] of the buttons; the order is the order on the page */
  const BUTTONS = [
    ["mzmine", "CSV for mzmine", "Feature table in the format of mzmine; filled and targeted cells in the words of mzmine."],
    ["full", "CSV (estimated cells marked)", "The same table with the origin of every cell (detected, targeted, filled)."],
    ["xlsx", "Excel (.xlsx)", "The rows of the view as one sheet."],
    ["semi", "CSV (;)", "Text with ';' as separator, UTF-8 with BOM, for Excel in Italian."],
    ["fbmn", "GNPS2 (FBMN)", "Quantification table + MS2 (.mgf) in a .zip"],
    ["sirius", "SIRIUS (.ms)", "MS2 of the rows of the view for SIRIUS 6"],
    ["send", "Send to SIRIUS", "Adds the rows of the view to the SIRIUS open on this computer; start the search there"],
    ["report", "Report (HTML)", "A page to print or save as PDF: the series, the view and the quality control."],
  ];
  /** SIRIUS takes spectra only from programs of the same computer, never from a web page @type {(id: string) => string} */
  const off = id => (id === "send" && !G.MZLAB_DESKTOP ? "Only in the desktop app: SIRIUS does not take spectra from a web page" : "");
  const css = `#pipe .px-bar{display:flex;gap:8px;flex-wrap:wrap;margin:6px 0}#pipe .px-bar button{min-height:32px}@media print{#pipe .px-bar{display:none}}`;
  const html = () => `<details open><summary>Export and report</summary><p class="mut">Files of the rows kept by the filters of the step Table, with the areas normalised as chosen there.</p>
    <div class="px-bar">${BUTTONS.map(b => `<button type="button" id="px-${b[0]}" title="${esc(off(b[0]) || b[2])}"${off(b[0]) ? " disabled" : ""}>${esc(b[1])}</button>`).join("")}</div><div id="px-msg" class="mut" role="status"></div></details>`;

  /** the report as a page: all the numbers are those of `report/2` */
  function reportHtml(/** @type {any} */ r, /** @type {string[]} */ names, /** @type {{ tp?: any, provenance?: any }} */ more = {}) {
    const row = (/** @type {any[]} */ c, /** @type {string} */ t = "td") => `<tr>${c.map(x => `<${t}${t === "th" ? ' scope="col"' : ""}>${esc(x)}</${t}>`).join("")}</tr>`, f = G.PIPEQC.fmt, q = r.qc, cl = r.cells, v = r.view;
    return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Tabui report</title><style>:root{color-scheme:light;--ink:#111;--bg:#fff;--line:#767676;--c1:#0072B2;--c2:#D55E00}body{font:14px/1.45 system-ui,sans-serif;max-width:900px;margin:24px auto;padding:0 16px;color:var(--ink);background:var(--bg)}p,li,td:first-child,th[scope=row]{overflow-wrap:anywhere}table{border-collapse:collapse;margin:8px 0}td,th{border:1px solid var(--line);padding:3px 8px;text-align:left}td:first-child{min-width:3em}th[scope=row]{min-width:9em}code{word-break:break-all}caption{text-align:left;font-size:12px}tr{break-inside:avoid}h2,h3{break-after:avoid}figure{margin:12px 0;break-inside:avoid}figcaption{font-weight:600}@media print{body{max-width:none;margin:0;padding:0;font-size:11px}td,th{padding:2px 4px}}</style></head><body>
<h1>Tabui feature table</h1>${G.TPREPORT ? G.TPREPORT.provenance(r, more.provenance) : `<p>mzlab-feat ${esc(r.crate)}<br>Table SHA-256 <code>${esc(r.table_sha256)}</code><br>Samples SHA-256 <code>${esc(r.samples_sha256)}</code></p>`}
<h2>Series</h2><p>${r.rows} rows, ${r.file} files: ${names.map(esc).join(", ")}.</p>
<table>${row(["Detected cells", "Targeted", "Filled", "Absent"], "th")}${row([cl.detected, cl.targeted, cl.filled, cl.absent])}</table>
<h2>View</h2>${v ? `<p>${v.counts.kept} of ${v.counts.rows} rows kept.</p><p>Parameters: <code>${esc(JSON.stringify(v.params))}</code></p>` : "<p>No filter or normalisation: the whole table, areas as measured.</p>"}
<h2>Quality control</h2><table>${row(["File", "Detected", "Targeted", "Filled", "Absent", "Total area"], "th")}${q.file.map((/** @type {any} */ x) => row([x.file, x.detected, x.targeted, x.filled, x.absent, f(x.total_area)])).join("")}</table>
${q.groups.length ? `<table>${row(["Type", "Group", "Time (min)", "Files", "Rows", "Median CV"], "th")}${q.groups.map((/** @type {any} */ g) => row([g.kind, g.group, f(g.time_min), g.file, g.rows, f(g.median_cv)])).join("")}</table>` : "<p>No condition has two or more replicates.</p>"}
<p>Stability of the internal standard (CV of its area): ${q.standard_cv == null ? "no standard chosen" : f(q.standard_cv)}.</p>
${G.TPREPORT ? G.TPREPORT.section(more.tp) : ""}</body></html>`;
  }

  /** mounts the step in `box`. o = { session (PIPEQC), spec() (JSON of the view), names, pool(), pol, say, stem, provenance() (optional: { profile, recipe_sha256, rules, inputs }), tpInfo(id) (optional: { level, pred }) } */
  function mount(/** @type {HTMLElement} */ box, /** @type {any} */ o) {
    box.innerHTML = html();
    const msg = (/** @type {string} */ t) => { const e = /** @type {HTMLElement} */ (box.querySelector("#px-msg")); e.textContent = t; };
    const btn = (/** @type {string} */ id) => /** @type {HTMLButtonElement} */ (box.querySelector("#px-" + id));
    const stem = o.stem || "tabui";
    /** the MS2 text of the engine (the pool reads the .mzidx of the files that hold the best MS2 of each row) */
    const ms2 = async (/** @type {string} */ kind) => (await o.pool()).ms2File({ table: o.session.bytes, samples: o.session.samples, spec: o.spec(), sha: o.session.sha, pol: o.pol, kind, paths: o.names.map((/** @type {string} */ n) => "mzlab/idx/" + n + ".mzidx") });
    /** @type {(v: Src) => Promise<string>} */
    const textOf = async v => (typeof v === "string" ? v : (await blobOf(v)).text());
    const enc = new TextEncoder();
    /** an export as bytes for the zip: a string (MS2 in the app), a Blob (the site) or the pieces the app wrote @type {(x: Promise<Src>) => Promise<Uint8Array>} */
    const bytes = async x => { const v = await x; return typeof v === "string" ? enc.encode(v) : new Uint8Array(await (await blobOf(v)).arrayBuffer()); };
    /** the BOM before the pieces, still piece by piece @type {(v: Blob | AsyncIterable<Uint8Array>) => Blob | AsyncGenerator<string | Uint8Array>} */
    const bom = v => (v instanceof Blob ? new Blob(["\ufeff", v]) : (async function* () { yield "\ufeff"; yield* v; })());
    /** @type {any} the answer of the last delivery to SIRIUS (`sirius-send/1`) */
    let sent = null;
    /** @type {Record<string, () => Promise<void> | void>} */
    const act = {
      mzmine: async () => G.dl(stem + "_mzmine.csv", await o.session.file(o.spec(), "full_mzmine"), "text/csv;charset=utf-8", false),
      full: async () => G.dl(stem + "_cells.csv", await o.session.file(o.spec(), "full"), "text/csv;charset=utf-8", false),
      xlsx: async () => { const rows = await o.session.rows(o.spec()); await G.dlx(stem + ".xlsx", [{ name: "Features", head: rows[0], rows: rows.slice(1) }], false); },
      semi: async () => G.dl(stem + ".csv", bom(await o.session.file(o.spec(), "csv_semicolon")), "text/csv;charset=utf-8", false),
      fbmn: async () => (G.loadScript && await G.loadScript("xlsx.js"), G.dl("gnps2_" + stem + ".zip", await G.zipPack([["quant.csv", await bytes(o.session.file(o.spec(), "quant"))], ["ms2.mgf", await bytes(ms2("mgf"))]]), "application/zip")),
      sirius: async () => G.dl("sirius_" + stem + ".ms", await ms2("sirius"), TXT),
      send: async () => { await G.loadScript("m:fair.js"); sent = await FAIR.toSirius(await textOf(await ms2("sirius"))); },
      report: async () => G.dl(stem + "_report.html", reportHtml(await o.session.report(o.spec()), o.names, { tp: G.TPREPORT ? await G.TPREPORT.collect(o) : null, provenance: o.provenance ? await o.provenance() : null }), "text/html;charset=utf-8"),
    };
    for (const b of BUTTONS) btn(b[0]).onclick = async () => {
      btn(b[0]).disabled = true; msg("");
      try { await act[b[0]](); msg(b[0] === "send" ? `${sent.features.length} compounds sent to SIRIUS, project ${sent.project}${sent.skipped.length ? `; ${sent.skipped.length} it cannot read left out` : ""}. Start the search there.` : `${b[1]}: done.`); } catch (/** @type {any} */ e) { msg(o.say ? o.say(e) : String(e.message || e)); }
      btn(b[0]).disabled = false;
    };
    return { act };
  }

  /** @typedef {string | Blob | AsyncIterable<Uint8Array>} Src a table file: a Blob on the site, the pieces the app wrote */
  /** the pieces of a file as one Blob (the zip and the Excel rows need it whole) @param {Blob | AsyncIterable<Uint8Array>} v */
  async function blobOf(v) {
    if (v instanceof Blob) return v;
    const parts = /** @type {BlobPart[]} */ ([]);
    for await (const p of v) parts.push(/** @type {BlobPart} */ (p));
    return new Blob(parts);
  }

  G.PIPEX = { mount, reportHtml, BUTTONS, css, blobOf };
})();
