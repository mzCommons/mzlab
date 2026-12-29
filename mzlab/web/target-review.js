// @ts-check
// Review a target list from the keyboard (issue #5718). The CSV is read by the engine (`reflist/1` with `review: true`, the same bytes as
// `mzlab-cli db ref-list --set review=1`): RT unit, polarity, adduct and charge are checked before an m/z is derived, row ids are kept and
// every wrong row is listed. Here: the table, the arrow keys, the decisions (accepted / uncertain / rejected, never a confidence level),
// the local save and the round-trip export. Moving to a row shows its XIC and its isotope pattern and tells the other panels
// (event «mzlab:target-select»); a quick second move cancels the first one, so a stale answer is never left on screen.
const T = (/** @type {string} */ k, /** @type {any} */ o = undefined) => I18N.t(k, o);
const KEY = "mzlab.target.review.v1.";
export const DECISIONS = /** @type {const} */ (["accepted", "uncertain", "rejected"]);
const SHORTCUT = /** @type {Record<string, string>} */ ({ a: "accepted", u: "uncertain", r: "rejected" });
const COLUMNS = ["id", "name", "formula", "mz", "rt_min", "rt_unit", "polarity", "adduct", "charge", "decision", "note", "file", "scan"];

/** A CSV cell: quoted when needed; a text that a spreadsheet would run as a formula gets a leading apostrophe (the engine takes it off again). @param {any} v */
function cell(v) {
  let s = v == null ? "" : String(v);
  if (typeof v === "string" && /^(?:[=@]|[+-].)/.test(s)) s = "'" + s;
  return /[",;\t\r\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s;
}

/** The table of the review as CSV that this module reads back as it is: ids, derived m/z, RT in minutes, decisions and where they were made.
 *  @param {any[]} items rows of `reflist/1` @param {Record<string, string>} decisions id -> decision @param {{ list: string, sha256: string }} meta @param {Record<string, { file: string, scan: string, note: string }>} [evidence] id -> where it was looked at */
export function exportCsv(items, decisions, meta, evidence = {}) {
  const head = [`# mzlab target-review/1 list=${meta.list} sha256=${meta.sha256}`, "# rt_min is minutes; decision is the analyst's call, not an identification level", COLUMNS.join(",")];
  const lines = items.map(r => {
    const d = decisions[r.id] || "";
    const ev = (d && evidence[r.id]) || null;   // where the call was made: the file and scan of the MS2 shown, else what the CSV already held
    const row = { ...r, polarity: r.pol > 0 ? "+" : r.pol < 0 ? "-" : "", decision: d, file: ev ? ev.file : r.file, scan: ev ? ev.scan : r.scan, note: ev && ev.note ? [r.note, ev.note].filter(Boolean).join("; ") : r.note };
    return COLUMNS.map(c => cell(/** @type {any} */ (row)[c])).join(",");
  });
  return head.join("\n") + "\n" + lines.join("\n") + "\n";
}

/** @param {string} text */
async function sha256(text) {
  const d = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)));
  return Array.from(d, x => x.toString(16).padStart(2, "0")).join("");
}

/** @param {{ text: string, name: string }} src */
export async function openTargetReview(src) {
  const r = await fetch("api/reflist", { method: "POST", body: JSON.stringify({ csv: src.text, name: src.name, review: true }) });
  const j = await r.json();
  if (!j || j.error || !Array.isArray(j.items)) throw Object.assign(new Error("reflist"), { key: (j && j.error && j.error.key) || "err.reflist.request" });
  const digest = await sha256(src.text), key = KEY + digest;
  /** @type {Record<string, string>} */ const decisions = {};
  for (const it of j.items) if (it.decision) decisions[it.id] = it.decision;
  try { Object.assign(decisions, JSON.parse(localStorage.getItem(key) || "{}").decisions || {}); } catch { /* nothing saved, or not readable */ }
  review(j, decisions, key, digest, src.name);
}

/** The window: heading, summary, wrong rows, the table (one row per target, the last cell is the decision), help, buttons. @param {any} j @param {string} name */
function buildDialog(j, name) {
  const dlg = document.createElement("dialog");
  dlg.className = "exdlg";
  dlg.style.width = "min(760px, 94vw)";
  dlg.setAttribute("aria-label", T("tr.title"));
  const heads = [T("tr.col.id"), T("tr.col.name"), T("tr.col.mz"), T("tr.col.rt"), T("tr.col.pol"), T("tr.col.adduct"), T("tr.col.decision")];
  dlg.innerHTML = h`<h3>${T("tr.title")}</h3><p class="muted" data-sum></p><details data-bad hidden><summary></summary><ul></ul></details>
    <div style="max-height:50vh;overflow:auto"><table role="grid" style="width:100%" aria-label="${T("tr.title")}"><thead><tr>${raw(heads.map(x => h`<th>${x}</th>`).join(""))}</tr></thead><tbody></tbody></table></div>
    <p class="muted sm">${T("tr.keys")}</p><p role="status" aria-live="polite" data-say></p><p class="sm" data-ctx></p>
    <button type="button" data-undo>${T("tr.undo")}</button> <button type="button" data-export>${T("tr.export")}</button> <button type="button" data-close>${T("tr.close")}</button>`;
  const q = (/** @type {string} */ s) => /** @type {HTMLElement} */ (dlg.querySelector(s));
  q("[data-sum]").textContent = T("tr.sum", { n: j.items.length, bad: j.errors.length, name });
  if (j.errors.length) {
    const det = q("[data-bad]"); det.hidden = false;
    /** @type {HTMLElement} */ (det.querySelector("summary")).textContent = T("tr.bad", { n: j.errors.length });
    const li = (/** @type {any} */ e) => Object.assign(document.createElement("li"), { textContent: T("tr.badRow", { line: e.line, id: e.id || "", text: T(e.key, { value: e.value }) }) });
    /** @type {HTMLElement} */ (det.querySelector("ul")).append(...j.errors.map(li));
  }
  return { dlg, q };
}

/** The table rows (the last cell is the decision). @param {HTMLTableSectionElement} body @param {any[]} items */
function buildRows(body, items) {
  return items.map(it => {
    const tr = document.createElement("tr"); tr.tabIndex = -1; tr.dataset.id = it.id;
    const rt = it.rt_min == null ? "" : it.rt_min.toFixed(2);
    for (const t of [it.id, it.name, it.mz.toFixed(4), rt, it.pol > 0 ? "+" : it.pol < 0 ? "−" : "", it.adduct, ""]) tr.append(Object.assign(document.createElement("td"), { textContent: t }));
    body.append(tr); return tr;
  });
}

/** What the page shows for the row in focus. A newer move bumps `seq()`: whatever an older one still had to do stops, and what it drew is replaced.
 *  @param {any[]} items @param {() => number} seq @param {(s: string) => void} say */
function follower(items, seq, say) {
  const w = /** @type {any} */ (window);
  /** @type {any} */ let panel = null;                             // the XIC panel and the MS2 panel the rows share
  /** @type {any} */ let ms2 = null;
  /** @type {Record<string, { file: string, scan: string, note: string }>} */ const evidence = {};   // where each row was looked at
  let blankPick = 0;                                             // 0 = first blank, then the next ones, then none (key B)
  /** The window in every compatible file and one blank over it (xic-bianco.js), kept while the rows change. @param {string[]} notes @param {number} mine */
  async function followBlank(notes, mine) {
    await loadScript("m:xic-bianco.js"); if (mine !== seq()) return;
    const blanks = E.files.filter((/** @type {any} */ f) => f && !f.gone && w.SAMPLES_DOC.kindOf(f) === "blank");
    w.XICBIANCO.extractAll(panel);
    if (!blanks.length) { notes.push(T("tr.noBlank")); return; }
    const b = blanks[blankPick % (blanks.length + 1)] || null;      // the last turn of B is «no blank»
    w.XICBIANCO.overlay(panel, b ? b.k : null);
    notes.push(b ? T("tr.blank", { name: b.label }) : T("tr.blankOff"));
  }
  /** The MS2 of the ion around the row's RT, in one panel that every row reuses: the library window opens from it (key L). @param {any} it @param {string[]} notes @param {number} mine */
  async function followMs2(it, notes, mine) {
    delete evidence[it.id];
    if (it.rt_min == null) { notes.push(T("tr.noRt")); return; }
    // a file that holds an MS2 of this precursor (the file's own list, as the MS2 panels use it): none, no panel is opened for nothing
    const f = E.files.find((/** @type {any} */ x) => x && !x.gone && x.vis && x.ms2 && w.SAMPLES_DOC.kindOf(x) !== "blank" && (x.precursors || []).some((/** @type {number} */ v) => Math.abs(v - it.mz) < 0.6));
    if (!f || typeof w.addPanel !== "function") { notes.push(T("tr.noMs2")); return; }
    const d = 0.1, win = { r0: it.rt_min - d, r1: it.rt_min + d };
    if (ms2 && E.panels.includes(ms2)) Object.assign(ms2, { k: f.k, prec: it.mz, sid: null, ...win });
    else ms2 = w.addPanel("spec", { k: f.k, level: 2, prec: it.mz, title: "MS2", tab: f.kind, ...win });
    await w.draw(ms2); if (mine !== seq()) return;
    const got = ms2._a && ms2._a.data && ms2._a.data[0] && ms2._a.data[0].d;
    if (!got || !got.mz || !got.mz.length) { notes.push(T("tr.noMs2")); return; }
    const sid = got.scan && got.scan.sid != null ? String(got.scan.sid) : "";
    evidence[it.id] = { file: f.name || f.label || "", scan: sid, note: sid ? "" : `MS2 averaged over RT ${win.r0.toFixed(2)}-${win.r1.toFixed(2)} min` };
    notes.push(T("tr.ms2", { n: got.mz.length }));
  }
  /** The isotope pattern of the formula over the first MS1 spectrum panel; a row without formula takes an old pattern off. @param {any} it @param {string[]} notes @param {number} mine */
  async function followIso(it, notes, mine) {
    const sp = E.panels.find((/** @type {any} */ p) => p.type === "spec" && !(p.level > 1));
    if (!sp) { notes.push(T("tr.noSpec")); return; }
    try {
      if (it.formula) { await loadScript("iso-overlay.js"); if (mine !== seq()) return; await w.ISOOVER.set(sp, { formula: it.formula, ad: it.adduct || (it.pol < 0 ? "[M-H]-" : "[M+H]+") }); }
      else if (sp.iso) { await loadScript("iso-overlay.js"); w.ISOOVER.clear(sp); notes.push(T("tr.noFormula")); }   // an old pattern would belong to another row
    } catch { notes.push(T("tr.isoFail")); }
  }
  /** @param {number} i @param {HTMLElement} ctx @param {number} mine */
  async function show(i, ctx, mine) {
    const it = items[i];
    ctx.textContent = T("tr.loading", { name: it.name });
    document.dispatchEvent(new CustomEvent("mzlab:target-select", { detail: { ...it, seq: mine } }));
    await new Promise(res => setTimeout(res, 120));
    if (mine !== seq()) return;                                     // moved on: nothing of this row is drawn
    const notes = [];
    if (typeof w.xicDirect === "function") {
      const old = panel && E.panels.includes(panel) ? panel : null;
      if (old) old.traces.length = 0;                               // the previous row's trace goes: one trace, the one of this row
      panel = w.xicDirect(it.mz, null, old);
    } else notes.push(T("tr.noXic"));
    if (panel) await followBlank(notes, mine);
    await followMs2(it, notes, mine);
    await followIso(it, notes, mine);
    if (mine === seq()) ctx.textContent = [`${it.name} · m/z ${it.mz.toFixed(4)}` + (it.rt_min == null ? "" : ` · RT ${it.rt_min.toFixed(2)} min`), ...notes].join(" · ");
  }
  /** The library mirror of the row's MS2 (a modal window: it opens when asked, never on every arrow press). @param {number} i */
  async function openMirror(i) {
    if (!ms2 || !evidence[items[i].id]) { say(T("tr.noMs2")); return; }
    await loadScript("m:libreria-finestra.js"); w.LIBWIN.whatIs(ms2);
  }
  return { show, openMirror, evidence, nextBlank: () => { blankPick++; } };
}

/** @param {any} j @param {Record<string, string>} decisions @param {string} key @param {string} digest @param {string} name */
function review(j, decisions, key, digest, name) {
  /** @type {any[]} */ const items = j.items;
  const { dlg, q } = buildDialog(j, name);
  const body = /** @type {HTMLTableSectionElement} */ (dlg.querySelector("tbody")), say = q("[data-say]"), ctx = q("[data-ctx]");
  const rows = buildRows(body, items);
  const NAMES = /** @type {Record<string, string>} */ ({ accepted: T("tr.dec.accepted"), uncertain: T("tr.dec.uncertain"), rejected: T("tr.dec.rejected") });
  const label = (/** @type {string} */ d) => NAMES[d] || "–";
  const paint = (/** @type {number} */ i) => { const c = /** @type {HTMLElement} */ (rows[i].lastElementChild); c.textContent = label(decisions[items[i].id]); rows[i].dataset.decision = decisions[items[i].id] || ""; };
  items.forEach((_, i) => paint(i));
  const save = () => { try { localStorage.setItem(key, JSON.stringify({ decisions, updated: new Date().toISOString() })); } catch { say.textContent = T("lw.review.error"); } };
  let cur = -1, seq = 0;
  /** @type {{ id: string, prev: string }[]} */ const history = [];
  const view = follower(items, () => seq, s => { say.textContent = s; });
  const go = (/** @type {number} */ i) => {
    if (!rows.length) return;
    if (cur >= 0) rows[cur].tabIndex = -1;
    cur = Math.max(0, Math.min(rows.length - 1, i)); rows[cur].tabIndex = 0; rows[cur].focus(); rows[cur].scrollIntoView({ block: "nearest" });
    view.show(cur, ctx, ++seq);
  };
  /** @param {number} i @param {string} d */
  const decide = (i, d) => {
    const id = items[i].id, prev = decisions[id] || "";
    const next = d === prev ? "" : d;                               // the same key again takes the call back
    history.push({ id, prev });
    if (next) decisions[id] = next; else delete decisions[id];
    paint(i); save(); say.textContent = T("tr.said", { name: items[i].name, d: label(next) });
  };
  const undo = () => {
    const h = history.pop(); if (!h) return;
    if (h.prev) decisions[h.id] = h.prev; else delete decisions[h.id];
    const i = items.findIndex(x => x.id === h.id); paint(i); save(); say.textContent = T("tr.undone", { name: items[i].name });
  };
  body.onkeydown = e => {
    const k = (e.key || "").toLowerCase();
    if (e.ctrlKey || e.metaKey) { if (k === "z") { e.preventDefault(); undo(); } return; }
    if (e.altKey) return;
    if (k === "arrowdown" || k === "arrowup") { e.preventDefault(); go(cur + (k === "arrowdown" ? 1 : -1)); }
    else if (k === "home" || k === "end") { e.preventDefault(); go(k === "home" ? 0 : rows.length); }
    else if (k === "b") { e.preventDefault(); view.nextBlank(); if (cur >= 0) go(cur); }
    else if (k === "l" && cur >= 0) { e.preventDefault(); view.openMirror(cur); }
    else if (cur >= 0 && SHORTCUT[k]) { e.preventDefault(); decide(cur, SHORTCUT[k]); }
    else if (cur >= 0 && (k === "backspace" || k === "delete")) { e.preventDefault(); if (decisions[items[cur].id]) decide(cur, decisions[items[cur].id]); }
  };
  body.onclick = e => { const tr = /** @type {HTMLElement} */ (e.target).closest("tr"); if (tr) go(rows.indexOf(/** @type {HTMLTableRowElement} */ (tr))); };
  q("[data-undo]").onclick = undo;
  q("[data-export]").onclick = () => {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([exportCsv(items, decisions, { list: name, sha256: digest }, view.evidence)], { type: "text/csv" }));
    a.download = "target-review.csv"; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 30000);
  };
  q("[data-close]").onclick = () => dlg.close();
  dlg.onclose = () => { seq++; dlg.remove(); };
  document.body.append(dlg);
  dlg.showModal();
  if (rows.length) go(0);
}

// A check never imports the table into a list or writes decisions.
export function openAssignmentCheck() {
  const dlg = document.createElement("dialog");
  dlg.className = "exdlg";
  dlg.style.width = "900px";
  dlg.style.maxWidth = "94vw";
  dlg.setAttribute("aria-label", T("ac.title"));
  dlg.innerHTML = h`<h3>${T("ac.title")}</h3>
    <label>${T("ac.input")}<textarea rows="4" autofocus style="display:block;width:100%;box-sizing:border-box"></textarea></label>
    <input type="file" accept=".csv,.tsv,.txt" aria-label="${T("ac.input")}" style="max-width:100%">
    <button type="button" data-check disabled>${T("ac.check")}</button>
    <button type="button" data-close>${T("tr.close")}</button>
    <p role="status"></p><button type="button" data-save hidden>${T("ac.download")}</button>
    <div style="max-height:42vh;overflow:auto" tabindex="0" role="region" aria-label="${T("ac.issues")}" hidden></div>`;
  if (matchMedia("(pointer: coarse)").matches) {
    dlg.querySelectorAll("button,input").forEach(el => { /** @type {HTMLElement} */ (el).style.minHeight = "44px"; });
  }
  const text = /** @type {HTMLTextAreaElement} */ (dlg.querySelector("textarea"));
  const file = /** @type {HTMLInputElement} */ (dlg.querySelector("input"));
  const check = /** @type {HTMLButtonElement} */ (dlg.querySelector("[data-check]"));
  const save = /** @type {HTMLButtonElement} */ (dlg.querySelector("[data-save]"));
  const report = /** @type {HTMLElement} */ (dlg.querySelector('[role="region"]'));
  const status = /** @type {HTMLElement} */ (dlg.querySelector('[role="status"]'));
  let revision = 0;
  function reset() {
    save.hidden = report.hidden = true;
    save.onclick = null;
    report.replaceChildren();
    status.textContent = "";
    check.disabled = !text.value.trim();
    return ++revision;
  }
  text.oninput = () => { file.value = ""; reset(); };
  file.onchange = async () => {
    const f = file.files?.[0];
    if (!f) return;
    text.value = "";
    const id = reset();
    try {
      const csv = await FILESICURI.readText(f);
      if (id === revision) { text.value = csv; reset(); }
    } catch { if (id === revision) status.textContent = T("ac.failed"); }
  };
  check.onclick = async () => {
    const id = reset();
    check.disabled = true;
    try {
      const res = await fetch("api/molecules/check_assignments", { method: "POST", body: JSON.stringify({ csv: text.value }) });
      const rawReport = await res.text(), data = JSON.parse(rawReport);
      if (id !== revision) return;
      if (!res.ok || !Array.isArray(data.rows)) throw new Error("assignments");
      const table = assignmentRows(data);
      report.append(table);
      status.textContent = [T("ac.summary"), data.rows.length, "·", T("ac.tolerance"), data.tolerance_ppm].join(" ");
      save.hidden = report.hidden = false;
      save.onclick = () => {
        const a = document.createElement("a");
        a.href = URL.createObjectURL(new Blob([rawReport], { type: "application/json" }));
        a.download = "assignments.json"; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 30000);
      };
    } catch { if (id === revision) status.textContent = T("ac.failed"); }
    finally { if (id === revision) check.disabled = false; }
  };
  /** @type {HTMLElement} */ (dlg.querySelector("[data-close]")).onclick = () => dlg.close();
  dlg.onclose = () => { revision++; dlg.remove(); };
  document.body.append(dlg);
  dlg.showModal();
}

/** @param {any} data */
function assignmentRows(data) {
  const table = document.createElement("table");
  const header = table.createTHead().insertRow();
  for (const title of [T("ac.line"), T("ac.issues"), T("ac.calc") + " " + T("tr.col.mz"), T("ac.error"), T("ac.hint"), ...data.header]) {
    const th = document.createElement("th");
    th.scope = "col"; th.textContent = title; header.append(th);
  }
  /** @type {Record<string, string>} */
  const messages = {
    missing_name: T("ac.issue.missing.name"),
    invalid_smiles: T("ac.issue.invalid.smiles"),
    invalid_mz: T("ac.issue.invalid.mz"),
    invalid_ion: T("ac.issue.invalid.ion"),
    invalid_formula: T("ac.issue.invalid.formula"),
    formula_mismatch: T("ac.issue.formula.mismatch"),
    impossible_ion: T("ac.issue.impossible.ion"),
    mass_error: T("ac.issue.mass.error"),
    unexplained_fragments: T("ac.issue.unexplained.fragments"),
    column_count: T("ac.issue.column.count"),
    invalid_rt: T("ac.issue.invalid.rt"),
  };
  const body = table.createTBody();
  for (const row of data.rows) {
    const tr = body.insertRow();
    const findings = row.findings.map((/** @type {string} */ code) =>
      code === "duplicate_ion_rt" ? T("ac.duplicate") + " " + row.duplicate_line : messages[code] || code);
    if (row.unexplained_count) findings.push(row.unexplained.join(", "));
    if (row.smiles_formula && row.findings.includes("formula_mismatch")) findings.push(row.smiles_formula);
    for (const v of [row.line, findings.join(", ") || T("ac.clear"), row.calculated_mz, row.error_ppm, row.hint, ...row.cells])
      tr.insertCell().textContent = String(v ?? "–");
  }
  return table;
}
