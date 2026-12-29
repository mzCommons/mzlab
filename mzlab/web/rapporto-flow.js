// @ts-strict
// Report page of one Flow run (`run-report/2`, written by `mzlab-cli flow report`): lays out the numbers Rust made, in one column that prints well in black and white.
// English only (Flow/Tabui rule: no lang/ keys). Every figure has its data table right under it. Same JSON, same HTML: nothing here reads a clock or a random value.
window.RAPPORTO_FLOW = (() => {
  /** @typedef {{name:string,bytes:number,sha256:string,type:string}} RFFile */
  /** @typedef {{name:string,value:unknown,state:string,proof?:unknown}} RFParam */
  /** @typedef {{instance:string,step:string,algorithm?:string,preset?:string,status:string,error_key?:string,warnings?:string[],by_file?:Record<string,{file:string,value:unknown,proof?:unknown}[]>,ms:number,params_sha256:string,params:RFParam[]}} RFStep */
  /** @typedef {{schema:string,engine:Record<string,string>,plan_sha256?:string,inputs:RFFile[],lists:RFFile[],steps:RFStep[],total_ms:number,levels:{files:number,rows:number,auto:Record<string,number>,other:Record<string,number>},report?:any,regulatory?:any}} Corsa */

  const SECTIONS = [
    ["summary", "Summary"], ["inputs", "Inputs and lists"], ["plan", "Plan and parameters"],
    ["timing", "Timing"], ["counts", "Counts"], ["qc", "Quality control"], ["regulatory", "Regulatory lists"],
  ];
  const STYLE = `
.rf{max-width:60rem;margin:0 auto;padding:0 16px;color:var(--ink);font:14px/1.45 system-ui,sans-serif}
.rf h2{margin:1.4em 0 .4em;font-size:1.15em;border-bottom:1px solid var(--line)}
.rf h3{margin:1em 0 .3em;font-size:1em}
.rf table{border-collapse:collapse;width:100%;margin:.4em 0}
.rf th,.rf td{border:1px solid var(--line);padding:3px 6px;text-align:left;vertical-align:top}
.rf td{overflow-wrap:anywhere;min-width:5em}
.rf tbody th{overflow-wrap:anywhere;min-width:10em}
.rf td.n,.rf th.n{text-align:right;font-variant-numeric:tabular-nums}
.rf .h{font-family:ui-monospace,monospace;font-size:.85em;word-break:break-all}
.rf .bar{display:flex;flex-wrap:wrap;gap:6px 14px;align-items:center;padding:6px 0}
.rf fieldset{border:1px solid var(--line);padding:4px 10px}
.rf label{display:inline-flex;align-items:center;gap:4px;min-height:24px}
.rf button{min-height:24px;min-width:24px}
.rf svg{max-width:100%;height:auto}
.rf .bk{fill:var(--accent);stroke:var(--ink);stroke-width:1}
.rf .bk.err{fill:var(--bad);stroke-dasharray:4 2}
.rf .tx{fill:var(--ink);font-size:calc(11px*var(--tz,1))}
.rf [hidden]{display:none}
@media (forced-colors:active){.rf{--ink:CanvasText;--line:CanvasText;--accent:Highlight;--bad:Canvas}}
#rf-print{display:none}
@media print{.rf .bar{display:none}.rf{max-width:none;padding:0;color:#000}.rf h2,.rf h3,.rf h3+p,.rf caption{break-after:avoid}.rf tr,.rf svg{break-inside:avoid}.rf .bk{fill:#888}.rf .bk.err{fill:#fff}
html.rf-printing,html.rf-printing body{display:block!important;position:static!important;height:auto!important;margin:0!important;padding:0!important;overflow:visible!important;background:#fff!important}
html.rf-printing body>*{display:none!important}
html.rf-printing #rf-print{--ink:#000;--line:#999;display:block!important}}
`;

  /** @param {unknown} s */
  const esc = s => String(s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c] || c));
  /** @param {number} ms */
  const fmtMs = ms => (ms >= 1000 ? (ms / 1000).toFixed(2) + " s" : (Math.round(ms * 10) / 10).toFixed(1) + " ms");
  /** @param {number} b */
  const fmtBytes = b => (b >= 1048576 ? (b / 1048576).toFixed(1) + " MB" : b >= 1024 ? (b / 1024).toFixed(1) + " kB" : b + " B");
  /** @param {unknown} v */
  const val = v => (typeof v === "string" ? v : JSON.stringify(v));
  /** @param {unknown} v */
  const num = v => (typeof v === "number" && isFinite(v) ? String(Math.round(v * 1e4) / 1e4) : "–");
  /** @param {string[]} head @param {string[][]} rows @param {string} caption @param {number[]=} right */
  const table = (head, rows, caption, right = []) =>
    `<table><caption>${esc(caption)}</caption><thead><tr>${head.map((h, i) => `<th scope="col"${right.includes(i) ? ' class="n"' : ""}>${esc(h)}</th>`).join("")}</tr></thead><tbody>${
      rows.map(r => `<tr>${r.map((c, i) => (i === 0 ? `<th scope="row">${c}</th>` : `<td${right.includes(i) ? ' class="n"' : ""}>${c}</td>`)).join("")}</tr>`).join("")}</tbody></table>`;
  /** @param {RFFile[]} list @param {string} caption */
  const files = (list, caption) => (list.length
    ? table(["Name", "Type", "Size", "SHA-256"], list.map(f => [esc(f.name), esc(f.type), fmtBytes(f.bytes), `<span class="h">${esc(f.sha256)}</span>`]), caption, [2])
    : `<p>No ${esc(caption.toLowerCase())}.</p>`);

  /** @param {Corsa} c */
  function summary(c) {
    const by = /** @type {Record<string,number>} */ ({});
    for (const s of c.steps) by[s.status] = (by[s.status] || 0) + 1;
    const ok = Object.keys(by).sort().map(k => `${by[k]} ${esc(k)}`).join(", ") || "none";
    const eng = Object.keys(c.engine).map(k => `${esc(k)} ${esc(val(c.engine[k]))}`).join(" · ");
    return table(["Item", "Value"], [
      ["Engine", esc(eng)], ["Plan SHA-256", c.plan_sha256 ? `<span class="h">${esc(c.plan_sha256)}</span>` : "not recorded"],
      ["Input files", String(c.inputs.length)], ["Lists", String(c.lists.length)], ["Steps", `${c.steps.length} (${ok})`], ["Total time", fmtMs(c.total_ms)],
      ["Annotated rows", `${c.levels.rows} in ${c.levels.files} file(s)`],
    ], "Summary of the run");
  }

  /** @param {Corsa} c */
  function plan(c) {
    return c.steps.map(s => {
      const head = `${esc(s.instance)} — ${esc(s.step)}${s.algorithm ? " · " + esc(s.algorithm) : ""}${s.preset ? " · preset " + esc(s.preset) : ""}`;
      const rows = s.params.map(p => [esc(p.name), `<code>${esc(val(p.value))}</code>`, p.state === "estimated" ? "estimated" : "fixed", p.proof === undefined ? "" : `<code>${esc(val(p.proof))}</code>`]);
      // where the files of a per-file step used different values, one row per file (never one value that stands for the series)
      const each = [];
      for (const name of Object.keys(s.by_file || {})) for (const e of /** @type {NonNullable<RFStep["by_file"]>} */ (s.by_file)[name]) each.push([esc(name), esc(e.file), `<code>${esc(val(e.value))}</code>`, e.proof === undefined ? "" : `<code>${esc(val(e.proof))}</code>`]);
      return `<h3>${head}</h3><p>Status ${esc(s.status)}${s.error_key ? " (" + esc(s.error_key) + ")" : ""}${s.warnings && s.warnings.length ? ", warnings " + s.warnings.map(esc).join(", ") : ""} · parameters SHA-256 <span class="h">${esc(s.params_sha256)}</span></p>` +
        (rows.length ? table(["Parameter", "Value", "State", "Proof of the estimate"], rows, "Parameters of " + s.instance) : "<p>No parameters.</p>") +
        (each.length ? table(["Parameter", "File", "Value used", "Proof of the estimate"], each, "Values each file of " + s.instance + " used") : "");
    }).join("") || "<p>No steps.</p>";
  }

  /** @param {Corsa} c */
  function timing(c) {
    // No numeri.js here (this file is loaded alone, lazily): a plain loop, no spread into Math.max.
    let max = 1; for (const s of c.steps) if (s.ms > max) max = s.ms;
    const row = 22, left = Math.max(150, c.steps.reduce((n, s) => Math.max(n, s.instance.length), 0) * 7 + 12), w = left + 370;      // the longest name fits
    const bars = c.steps.map((s, i) => {
      const bw = Math.max(1, Math.round((s.ms / max) * (w - left - 70)));
      return `<text class="tx" x="${left - 6}" y="${i * row + 15}" text-anchor="end">${esc(s.instance)}</text><rect class="bk${s.status === "error" ? " err" : ""}" x="${left}" y="${i * row + 3}" width="${bw}" height="${row - 8}"/>` +
        `<text class="tx" x="${left + bw + 4}" y="${i * row + 15}">${esc(fmtMs(s.ms))}</text>`;
    }).join("");
    const fig = c.steps.length ? `<svg role="img" aria-label="Time of each step; the same numbers are in the table below" viewBox="0 0 ${w} ${c.steps.length * row + 4}" width="${w}">${bars}</svg>` : "";
    const rows = c.steps.map(s => [esc(s.instance), esc(s.step), esc(s.status), fmtMs(s.ms), c.total_ms > 0 ? (100 * s.ms / c.total_ms).toFixed(1) + " %" : "–"]);
    return fig + (rows.length ? table(["Instance", "Step", "Status", "Time", "Share"], rows, "Time of each step", [3, 4]) : "<p>No steps.</p>");
  }

  /** @param {Corsa} c */
  function counts(c) {
    const levels = [...new Set([...Object.keys(c.levels.auto), ...Object.keys(c.levels.other)])].sort();
    const lv = levels.length
      ? table(["Level", "auto", "Other"], levels.map(l => [esc(l), String(c.levels.auto[l] || 0), String(c.levels.other[l] || 0)]), "Rows per identification level (auto = given by the program, not confirmed)", [1, 2])
      : "<p>No annotated rows in this run.</p>";
    const st = /** @type {Record<string,number>} */ ({});
    for (const s of c.steps) st[s.status] = (st[s.status] || 0) + 1;
    return lv + table(["Status", "Steps"], Object.keys(st).sort().map(k => [esc(k), String(st[k])]), "Steps per status", [1]);
  }

  /** @param {any} r */
  function qc(r) {
    if (!r || !r.qc) return "<p>This run has no table report.</p>";
    const q = r.qc, cells = r.cells || {};
    let h = table(["Item", "Value"], [["Rows", String(r.rows ?? "–")], ["Files", String(r.file ?? "–")], ["Detected cells", num(cells.detected)], ["Targeted cells", num(cells.targeted)],
      ["Filled cells", num(cells.filled)], ["Absent cells", num(cells.absent)]], "Table report");
    const f = q.file || [];
    if (f.length) h += table(["File", "Detected", "Targeted", "Filled", "Absent", "Total area"], f.map((/** @type {any} */ x) => [esc(x.file), num(x.detected), num(x.targeted), num(x.filled), num(x.absent), num(x.total_area)]), "Cells per file", [1, 2, 3, 4, 5]);
    const g = q.groups || [];
    if (g.length) h += table(["Type", "Group", "Time (min)", "Files", "Rows", "Median CV"], g.map((/** @type {any} */ x) => [esc(x.kind), esc(x.group), num(x.time_min), num(x.file), num(x.rows), num(x.median_cv)]), "Replicate variation per condition", [2, 3, 4, 5]);
    if (q.standard_cv != null) h += `<p>Standard CV: ${num(q.standard_cv)}</p>`;
    const sc = q.discarded || [];
    if (sc.length) h += table(["Rule", "Rows"], sc.map((/** @type {any} */ x) => [esc(x.rule), num(x.rows)]), "Rows dropped by each rule", [1]);
    return h;
  }

  // The words are Rust's (`run_report_reg.rs`, study §7): this only lays them out. A row is a candidate with its evidence, never a finding about the sample.
  /** @param {any} g */
  function regulatory(g) {
    let h = `<p>${esc(g.header)}</p><ul>${(g.coverage || []).map((/** @type {string} */ x) => `<li>${esc(x)}</li>`).join("")}</ul>${g.blanks_note ? `<p>${esc(g.blanks_note)}</p>` : ""}`;
    const blanks = g.blanks_column ? [g.blanks_column] : [];
    const rows = (g.rows || []).map((/** @type {any} */ r) => [esc(val(r.feature)), esc(r.formula || ""), num(r.delta_ppm), esc(r.level ?? "–"), ...blanks.map(() => esc(r.blanks || "–")), esc(r.listed_in),
      (r.candidates || []).map((/** @type {any} */ c) => `${esc(c.name)} <span class="h">${esc(c.inchikey)}</span><ul>${(c.memberships || []).map((/** @type {string} */ m) => `<li>${esc(m)}</li>`).join("")}</ul>`).join("")]);
    h += rows.length ? table(["Feature", "Candidate formula", "Δ ppm", "Level", ...blanks, g.column, "Candidates and lists"], rows, g.title, [2]) : "<p>No candidate of this run is named by these lists.</p>";
    return h + `<p><em>${esc(g.disclaimer)}</em></p>`;
  }

  /** @param {Corsa} c */
  const bodies = c => ({ summary: summary(c), inputs: files(c.inputs, "Input files") + files(c.lists, "Lists"), plan: plan(c), timing: timing(c), counts: counts(c), qc: qc(c.report), regulatory: c.regulatory ? regulatory(c.regulatory) : "" });

  /**
   * Draws the report into `el`. `opts.sections` turns a section off (all on by default); the checkboxes of the toolbar do the same by hand.
   * @param {HTMLElement} el @param {Corsa} corsa @param {{sections?:Record<string,boolean>}=} opts
   */
  function render(el, corsa, opts = {}) {
    if (!document.getElementById("rf-style")) {
      const st = document.createElement("style"); st.id = "rf-style"; st.textContent = STYLE; document.head.appendChild(st);
    }
    const on = (/** @type {string} */ k) => !opts.sections || opts.sections[k] !== false;
    const b = bodies(corsa);
    const secs = SECTIONS.filter(([k]) => k !== "regulatory" || corsa.regulatory);
    // every piece is escaped by esc() where it is built (this module also runs alone, without html-sicuro.js)
    const html = `<article class="rf"><h1>Flow run report</h1><div class="bar"><fieldset><legend>Sections</legend>${
      secs.map(([k, t]) => `<label><input type="checkbox" data-sec="${k}"${on(k) ? " checked" : ""}> ${esc(t)}</label>`).join(" ")}</fieldset>` +
      `<button type="button" data-rf="json">Download JSON</button><button type="button" data-rf="print">Print</button></div>` +
      secs.map(([k, t]) => `<section id="rf-${k}" aria-labelledby="rf-${k}-h"${on(k) ? "" : " hidden"}><h2 id="rf-${k}-h">${esc(t)}</h2>${b[/** @type {keyof typeof b} */ (k)]}</section>`).join("") + `</article>`;
    el.innerHTML = html;
    for (const cb of el.querySelectorAll("input[data-sec]")) {
      cb.addEventListener("change", () => { const s = el.querySelector("#rf-" + /** @type {HTMLElement} */ (cb).dataset.sec); if (s) /** @type {HTMLElement} */ (s).hidden = !/** @type {HTMLInputElement} */ (cb).checked; });
    }
    const btn = (/** @type {string} */ k) => /** @type {HTMLButtonElement|null} */ (el.querySelector(`[data-rf="${k}"]`));
    btn("json")?.addEventListener("click", () => download(corsa));
    btn("print")?.addEventListener("click", () => window.print());
  }

  // A print, from the button or from the browser, holds the whole report and nothing else: the page around it (sidebar, scrolling boxes, dark theme) would cut or hide it.
  addEventListener("beforeprint", () => {
    const art = [...document.querySelectorAll(".rf")].find(e => /** @type {HTMLElement} */ (e).offsetWidth);
    if (!art || document.getElementById("rf-print")) return;
    const copy = document.createElement("div"); copy.id = "rf-print"; copy.append(art.cloneNode(true));
    for (const e of copy.querySelectorAll("[id]")) e.removeAttribute("id");
    document.body.append(copy); document.documentElement.classList.add("rf-printing");
  });
  addEventListener("afterprint", () => { document.getElementById("rf-print")?.remove(); document.documentElement.classList.remove("rf-printing"); });

  /** @param {Corsa} corsa */
  function download(corsa) {
    saveBlob(new Blob([JSON.stringify(corsa, null, 1) + "\n"], { type: "application/json" }), "report.json");
  }

  return { render, SECTIONS: SECTIONS.map(s => s[0]) };
})();
