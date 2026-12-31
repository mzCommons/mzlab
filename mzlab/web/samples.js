// @ts-strict
"use strict";
// Sample metadata («Statistica» panel, first section): one row per file with the fields of the mzmine metadata table
//   filename, sample_type (sample | blank | qc | standard | dark | infusion), time + time_unit, concentration + concentration_unit, replicate (a dark has a negative time: the minutes before the time zero).
// The values are the ones the file name gave (project.py, read at loading) and can be edited here; the table is the only place that
// writes them after loading (`apply`, the only writer): f.role / f.type / f.time (minutes) / f.tconf / f.conc / f.cunit / f.rep of E.files,
// the server copy (/api/meta), the notebook (uiSave: NB.session in the format samples/1, samples-doc.js) and the .mzflow file (operation
// `samples`). Export and import of the table as TSV (mzmine column names, the columns of samples/1 at the end).
// The pure functions at the top (TSV, replicate groups, time scale) are also run by node in tests/test_samples.py.
/** A notice for 20 s with its X (explore.js avvisoAuto): #err is emptied when the start of the page ends, where the saved roles are read. @param {string} key @param {string[]} names */
function sampleFileWarning(key, names) {
  let host = document.getElementById("toast-container");
  if (!host) {
    // Later confirmations reuse this container, just as when toast() runs first.
    host = document.createElement("div");
    host.id = host.className = "toast-container";
    host.setAttribute("role", "status");
    host.setAttribute("aria-live", "polite");
    document.body.appendChild(host);
  }
  const box = document.createElement("div"), text = document.createElement("span"), more = names.length - 5;
  box.className = "toast-msg show"; box.setAttribute("role", "alert"); box.style.pointerEvents = "auto";
  text.textContent = I18N.t(key, { list: names.slice(0, 5).join(", ") + (more > 0 ? ` (+${more})` : "") });
  box.append(text); host.appendChild(box); window.avvisoAuto(box);
}

const unitAsked = /** @type {Set<string>} */ (new Set()); let unitTimer = 0;
/** One notice, once the files are open, for the standards whose name gives a concentration in a unit the program does not convert and that still have none. @param {any[]} rows new rows of the loading table */
function askUnits(rows) {
  rows.forEach(f => { if (f.cunit === "?") unitAsked.add(f.name); });
  if (!unitAsked.size) return;
  clearTimeout(unitTimer);
  unitTimer = window.setTimeout(() => {
    if (UPBUSY > 0 || OPENNOW.busy() > 0) return askUnits([]);
    const left = ST.files.filter((/** @type {any} */ f) => unitAsked.has(f.name) && isCal(f) && f.conc == null).map((/** @type {any} */ f) => f.name);
    unitAsked.clear();
    if (left.length) sampleFileWarning("load.unit.none", left);
  }, 800);
}

/** Resolve every edit before writing any. The name of a container gives its first part, as in the load table; only files with the same full name cannot be told apart.
 * @param {any[]} open @param {any[]} entries */
function sampleEditTargets(open, entries) {
  const exact = new Map(), containers = new Map();
  for (const f of open) {
    const same = exact.get(f.file), base = f.file.split("#")[0];
    if (same) same.push(f); else exact.set(f.file, [f]);
    if (!containers.has(base)) containers.set(base, [f]);
  }
  const targets = entries.map(e => exact.get(e.file) || containers.get(e.file) || []);
  const conflicts = targets.filter(group => group.length > 1).flat();
  if (!conflicts.length) return targets;
  sampleFileWarning("err.file.ambiguousTable", conflicts.map(f => f.file));
  return null;
}

// saved entries already named in a notice: a file that comes back later does not repeat it
const samplesTold = new WeakSet();
/** The saved entry of each open file, by the rule of the engine (samples/relink.rs): the content first (the same name preferred among copies), then the name, only when it is
 *  unique and one side has no SHA-256. Two known hashes that differ are a replaced file, but for a maker's file in a work of 1.2
 *  (`oldId`): that version hashed what it had converted or the folder as the disk listed it, so its hash cannot be made again, and the name decides as it did there. The parts of a file ("x.mzML#MS1") have its hash: the part counts too.
 * @param {any[]} open @param {any[]} saved @returns {{ pairs: Map<any, any>, refused: any[] }} */
function matchSavedSamples(open, saved) {
  const hash = (/** @type {any} */ f) => String(f.sha256 || "").toLowerCase();
  const same = (/** @type {any} */ f) => hash(f) && hash(f) + "#" + (f.file.split("#")[1] || ""), named = (/** @type {any} */ f) => f.file;
  const pairs = new Map(), left = new Set(saved.filter(e => e && e.file && e.kind));
  const group = (/** @type {(x: any) => string} */ key) => {
    const m = new Map();
    for (const e of left) { const k = key(e); if (k) m.set(k, [...(m.get(k) || []), e]); }
    return m;
  };
  const free = () => open.filter(f => !pairs.has(f)), take = (/** @type {any} */ f, /** @type {any} */ e) => { if (e) { pairs.set(f, e); left.delete(e); } };
  let by = group(same);
  for (const f of free()) take(f, by.get(same(f))?.find((/** @type {any} */ e) => left.has(e) && e.file === f.file));
  by = group(same);
  for (const f of free()) take(f, by.get(same(f))?.find((/** @type {any} */ e) => left.has(e)));
  by = group(named);
  const twins = new Map(); for (const f of free()) twins.set(f.file, (twins.get(f.file) || 0) + 1);
  const maker = (/** @type {any} */ f) => !!(/** @type {any} */ (globalThis).MZLAB_LR?.sourceOf?.(f.file));
  for (const f of free()) {
    const rows = by.get(f.file);
    if (rows?.length === 1 && twins.get(f.file) === 1 && (!(hash(f) && hash(rows[0])) || rows[0].oldId && maker(f))) take(f, rows[0]);
  }
  // left without its file although the name is open: the name belongs to another content, or to two files
  const names = new Set(open.map(named));
  // a second entry with the name and the content of one that found its file says nothing new (a work saved while a file came back can hold two)
  const twice = new Set([...pairs.values()].filter(hash).map(e => e.file + "|" + hash(e)));
  return { pairs, refused: [...left].filter(e => names.has(e.file) && !twice.has(e.file + "|" + hash(e))) };
}

/** The table lists a file once: its MSn parts ("x.mzML#MS2") take what its first listed part says. @param {any} f @param {any[]} listed @returns {any[]} the parts changed */
function partsFollow(f, listed) {
  const src = (/** @type {any} */ x) => x.file.split("#")[0], all = typeof E === "undefined" ? [] : E.files;
  if (listed.find(x => src(x) === src(f)) !== f) return [];
  const parts = all.filter((/** @type {any} */ x) => !x.gone && (x.lv || 1) > 1 && src(x) === src(f));
  for (const x of parts) for (const k of ["role", "type", "time", "tconf", "conc", "cunit", "rep", "kept"]) x[k] = f[k];
  return parts;
}

/** The copy of the engine session (api/meta). @param {any[]} files */
function sendSamples(files) {
  const rows = files.map(f => ({ file: f.file, type: f.type, role: SAMPLES_DOC.kindOf(f), tconf: f.tconf !== false, time: f.time ?? null, conc: f.conc ?? null, cunit: f.cunit ?? null, rep: f.rep || null }));
  fetch("api/meta", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ files: rows }) }).catch(() => {});
}

/** Concentration of a row of the loading table; what its unit cannot say (5 mg/L in a table in nM) stays in `alt` as it was given, and the cell shows it as a hint.
 * @param {any} row @param {number} conc @param {any} unit */
function rowConc(row, conc, unit) {
  row.conc = inTableUnit(conc, unit); row.alt = row.conc == null ? [conc, unit] : null;
}
/** `alt` of a new row: the mass read from its name, in a table in a molar unit. @param {any} f @returns {[number, string] | null} */
function altFrom(f) {
  if (!concNamed(f) || concFactor(f.cunit) == null || inTableUnit(f.conc, f.cunit) != null) return null;
  const r = concRead(f.conc, f.cunit); return [r.conc, String(r.cunit)];
}
/** The person picked the unit of the table and the open files still have only values it cannot say: it stays, although they all have one other unit.
 * @param {Map<string, any>} open */
const unitKept = open => !!ST.picked && ST.files.every((/** @type {any} */ f) => open.get(f.name)?.conc == null || (f.conc == null && f.alt));
/** The loading table in another concentration unit. Between a mass and a molar unit nothing is converted: with `chosen` (the menu of the table) the typed numbers
 *  take the unit chosen, as in Sample metadata; a value read from a file name keeps its own. @param {string} k @param {boolean} [chosen] */
function unitTo(k, chosen = false) {
  const was = CU[ST.unit][0]; ST.unit = k;
  for (const f of ST.files) {
    if (f.conc == null ? !f.alt : chosen && !f.gC && inTableUnit(f.conc, was) == null) continue;
    if (f.conc == null) rowConc(f, f.alt[0], f.alt[1]); else rowConc(f, f.conc, was);
  }
}

/** The row of the loading table says the saved values: OPENNOW writes the row on a file it has just opened. @param {any} row @param {any} x the fields of the saved entry */
function savedRow(row, x) {
  Object.assign(row, { role: x.role, type: x.type, time: x.time, conc: null, alt: null, ed: 1, gR: false, gT: false, gC: false });
  if (x.conc != null) { rowConc(row, x.conc, x.cunit || "mg/L"); ST.picked = 0; }
}

/** Role, subtype, confirmation and the fields the table does not edit; a file the engine opened as a new one (its name was another) also takes type, time and
 *  concentration, and the engine is told. Returns the entries that found their file. @param {any[]} open @param {any[]} saved @returns {Set<any>} */
function restoreSamples(open, saved) {
  const { pairs, refused } = matchSavedSamples(open, saved), moved = [], rowOf = (/** @type {any} */ f) => typeof ST === "undefined" ? null : ST.files.find((/** @type {any} */ r) => r.name === f.file.split("#")[0]);
  const chosen = new Set([...pairs.keys()].map(rowOf).filter(r => r?.ed));      // the person chose in the loading table before the file opened
  for (const [f, e] of pairs) {
    const x = SAMPLES_DOC.fields(e), row = rowOf(f);
    if (chosen.has(row)) continue;
    const stale = f.type !== x.type || (f.conc ?? null) !== x.conc || (f.time ?? null) !== x.time;
    if (row) savedRow(row, x);
    f.role = x.role; f.time = x.time; f.tconf = x.tconf; f.cx = x.cx; f.oldId = e.oldId && f.sha256 === e.sha256 ? 1 : undefined; if (x.rep) f.rep = x.rep;
    if (stale) { f.type = x.type; f.conc = x.conc; f.cunit = x.cunit; f.rep = x.rep; }
    const parts = partsFollow(f, open); if (stale) moved.push(f, ...parts);
  }
  if (moved.length) sendSamples(moved);
  const fresh = refused.filter(e => !samplesTold.has(e)); fresh.forEach(e => samplesTold.add(e));
  if (fresh.length) sampleFileWarning("session.unmatchedRoles", [...new Set(fresh.map(e => e.file))]);
  return new Set(pairs.values());
}

/** Show the original text, including separators typed in a name. @param {string} key */
function sampleRepLabel(key) {
  const [series, kind, ...parts] = JSON.parse(key);
  return (series ? series + " · " : "") + (kind === "file" ? "#" : "") + parts.join(" ");
}

// TSV (or CSV with ; or ,) -> {rows: [{filename, type, time (minutes), badTime (unknown time unit), conc, cunit, bad (unknown concentration unit), rep}], cols: [names in the header], warnings: [text]}
function parseSampleTable(text, types) {
  const lines = String(text || "").replace(/^\uFEFF/, "").split(/\r?\n/);
  const skip = (/** @type {string} */ l) => !l.trim() || l.startsWith("#") || /^sep=[,;\t]\s*$/.test(l);
  const warn = [];
  const first = lines.findIndex(l => !skip(l));
  if (first < 0) return { rows: [], cols: [], warnings: ["empty"] };
  const header = lines[first];
  const sep = header.includes("\t") ? "\t" : header.includes(";") ? ";" : ",";
  const head = tableCells(header, sep).map(h => h.trim().toLowerCase().replace(/[\s-]+/g, "_"));
  // Never turn a keyed import into a name-only match.
  if (!head.includes("sha256") && !head.includes("sub_sample")) {
    for (const [i, h] of head.entries()) if (h === "file" || h === "file_name") head[i] = "filename";
  }
  const seen = new Map();
  for (const [i, name] of head.entries()) {
    if (!name || seen.has(name)) {
      const columns = name ? [seen.get(name), i + 1] : [i + 1];
      return { rows: [], cols: head, warnings: [], headerError: columns.join(", ") };
    }
    seen.set(name, i + 1);
  }
  const col = n => head.indexOf(n);
  if (col("filename") < 0) return { rows: [], cols: head, warnings: ["filename"] };
  const num = (s, signed = false) => { const v = parseDecimal(s, signed); return v == null || Number.isNaN(v) ? null : v; };
  const rows = [];
  // Only skip comments and blank lines between records, never inside a quoted field.
  const records = [];
  let start = first + 1, quoted = false;
  for (let i = start; i < lines.length; i++) {
    const line = lines[i];
    if (!quoted && skip(line)) { start = i + 1; continue; }
    let fieldStart = !quoted;
    for (let j = 0; j < line.length; j++) {
      if (line[j] === '"' && (quoted || fieldStart)) {
        if (quoted && line[j + 1] === '"') j++;
        else quoted = !quoted;
      }
      fieldStart = !quoted && line[j] === sep;
    }
    if (!quoted) {
      records.push(tableCells(lines.slice(start, i + 1).join("\n"), sep));
      start = i + 1;
    }
  }
  if (quoted) return { rows: [], cols: head, warnings: [], widthError: records.length + 1 };
  const broken = records.findIndex(cells => cells.length !== head.length);
  if (broken >= 0) return { rows: [], cols: head, warnings: [], widthError: broken + 1 };
  records.forEach((raw, i) => {
    const c = raw.map(s => s.trim()), g = n => (col(n) < 0 ? "" : c[col(n)] || "");
    if (!g("filename")) return;
    const ty = g("sample_type").toLowerCase();
    let type = null;
    if (ty === "t0") type = "sample";
    else if (ty) { if (types.includes(ty)) type = ty; else warn.push(`${g("filename")}: ${ty}`); }
    const tu = g("time_unit").toLowerCase() || "min";
    let time = num(g("time"), type === "dark");
    if (ty === "t0" && time == null) time = 0;
    const badTime = time != null && !Object.hasOwn(TIME_UNITS, tu);
    if (badTime) { warn.push(`${g("filename")}: ${tu}`); time = null; }
    else if (time != null) time = timeStored(time, tu);
    const cu = g("concentration_unit"), cc = concRead(num(g("concentration")), cu), bad = cc.conc != null && cu && concFactor(cu) == null && molarFactor(cu) == null;
    if (bad) warn.push(`${g("filename")}: ${cc.conc} ${cu}`);
    const tc = g("time_confirmed").toLowerCase();
    rows.push({ filename: raw[col("filename")], type, time, badTime, conc: bad ? null : cc.conc, cunit: bad ? null : cc.cunit, bad: !!bad, rep: g("replicate") || null, tconf: ["yes", "no"].includes(tc) ? tc === "yes" : null, line: i + 2 });
  });
  return { rows, cols: head, warnings: warn };
}

const SAMPLES = (() => {
  // sample_type of the table (an old export may say «t0»: a sample at 0 minutes)
  const TYPES = ["sample", "blank", "qc", "standard", "dark", "infusion"];
  // sample_type -> role of samples/1 (the others are the same word)
  const KIND = { standard: "std", calibration: "std" };
  // role of samples/1 -> sample_type
  const WORD = { std: "standard", calibration: "standard" };
  // an old export has a «blank_type» column too: ignored
  const COLS = ["filename", "sample_type", "time", "time_unit", "concentration", "concentration_unit", "replicate", "time_confirmed"];

  // ---------------------------------------------------------------- pure functions
  // text of the table, tab separated; `rows`: [{filename, type, time (in `tunit`), conc, cunit, rep}]
  function toTsv(rows, tunit = "min") {
    const clean = v => String(v == null ? "" : v).replace(/[\t\r\n]+/g, " ");
    const out = [COLS.join("\t")];
    rows.forEach(r => out.push([r.filename, r.type, r.time ?? "", r.time == null ? "" : tunit, r.conc ?? "", r.conc == null ? "" : (r.cunit || ""), r.rep || "", r.time == null || r.tconf == null ? "" : r.tconf ? "yes" : "no"].map(clean).join("\t")));
    return out.join("\n") + "\n";
  }
  const parseTsv = text => parseSampleTable(text, TYPES);
  // name of a file without folder and extension, lower case: how the table and the files are matched
  const baseName = runLabel;
  // replicate group of a file: the one typed, else files of the same type, time and concentration (a file with neither is alone)
  function repKey(f, role) {
    const series = f.cx?.series || "";
    if (f.rep) return JSON.stringify([series, "manual", String(f.rep)]);
    if (f.time == null && f.conc == null) return JSON.stringify([series, "file", f.file || f.label || ""]);
    return JSON.stringify([series, "auto", role, f.time ?? "", f.conc ?? "", ...(f.conc != null ? [f.cunit || ""] : [])]);
  }
  // [{key, files: [f...]}] in the order of the first appearance of each group
  function groups(list, roleOf) {
    const m = new Map();
    list.forEach(f => { const k = repKey(f, roleOf(f)); if (!m.has(k)) m.set(k, []); m.get(k).push(f); });
    return [...m].map(([key, files]) => ({ key, files }));
  }
  // position 0..1 of a time in the scale of a list of times (null when there is no scale)
  function timeFrac(t, times) {
    const v = times.filter(x => x != null);
    if (t == null || !v.length) return null;
    const lo = Math.min(...v), hi = Math.max(...v);
    return hi > lo ? (t - lo) / (hi - lo) : 0.5;
  }

  // ---------------------------------------------------------------- the files of the table
  const t = (k, p) => I18N.t(k, p);
  const eh = s => EH(s == null ? "" : s);
  const files = () => (typeof E !== "undefined" && E.files ? E.files : []).filter(f => !f.gone && (f.lv || 1) === 1 && f.kind !== "empty");
  // role of the QA/QC (sample | blank | qc | standard | dark), for the statistics
  const roleOf = f => (window.QAQC ? QAQC.roleOf(f) : f.type || "sample");
  const kindOf = f => SAMPLES_DOC.kindOf(f);                                              // role of samples/1
  const roleName = r => t("qaqc.role." + r);
  const repOf = f => repKey(f, roleOf(f));
  const shownRep = f => (f.rep ? f.rep : f.time == null && f.conc == null ? "" : sampleRepLabel(repOf(f)));
  /** value of the role select of a file: sample, blank, dark, infusion, std, qc */
  const selVal = f => kindOf(f);

  function setKind(f, k) {
    const was = kindOf(f);
    // the old role: a sample at 0 minutes
    if (k === "t0") { k = "sample"; if (!(f.time === 0)) { f.time = 0; f.tconf = true; } }
    f.role = k; f.type = SAMPLES_DOC.BASE[k] || "sample";
    if (was !== k && !SAMPLES_DOC.TIMED.has(k)) { if (SAMPLES_DOC.TIMED.has(was)) f.kept = f.time; f.time = null; f.tconf = true; }
    // back to «sample»: the time it had before (ruoli-carica.js does the same for the rows of the table)
    else if (k === "sample" && !SAMPLES_DOC.TIMED.has(was) && f.time == null && f.kept >= 0) { f.time = f.kept; f.tconf = true; }
    // a negative time belongs to the dark only
    else if (was === "dark" && k !== "dark" && f.time != null && f.time < 0) { f.time = null; f.tconf = true; }
  }
  // apply the edits {file, role? (or type: the sample_type of the table), time? (minutes), tconf?, conc?, cunit?, rep?} to the open files and tell everyone
  // (`quiet`: the views are not redrawn, for the loading of files). The only writer of roles, subtypes, times and their confirmation.
  function apply(entries, quiet = false) {
    const srv = [], targets = sampleEditTargets(files(), entries); let n = 0;
    if (!targets) return 0;
    entries.forEach((e, i) => {
      const f = targets[i][0]; if (!f) return;
      const rt = e.role || e.type, k = Object.hasOwn(KIND, rt) ? KIND[rt] : rt;
      if (k && SAMPLES_DOC.known(k)) setKind(f, k);
      if ("time" in e) { f.time = e.time; f.tconf = e.tconf !== false; } else if ("tconf" in e) f.tconf = !!e.tconf;
      // minutes of darkness before the time zero: never positive
      if (kindOf(f) === "dark") f.time = darkTime(f.time);
      if ("conc" in e) { f.conc = e.conc; if (e.conc == null) f.cunit = null; }
      if ("cunit" in e) f.cunit = e.cunit;
      if (e.phaseInfo || (e.phaseInfo === null && f.cx?.phaseInfo)) f.cx = { ...f.cx, phaseInfo: e.phaseInfo || undefined };      // null = no phase (undo of a first assignment)
      if (e.sed || (e.series && !f.cx?.series)) f.cx = { ...f.cx, series: e.series || "" };      // a series already saved stays, unless the student writes another
      if (e.matrix || e.nrep) f.cx = { ...f.cx, matrix: e.matrix || f.cx?.matrix, nrep: e.nrep };      // read from the name
      if ("rep" in e) f.rep = e.rep || undefined;
      n++; srv.push(f, ...partsFollow(f, files()));
    });
    if (!srv.length) return 0;
    sendSamples(srv);
    if (!quiet) {
      if (typeof paintFiles === "function") paintFiles();
      if (typeof renderFileList === "function") renderFileList();
      if (typeof redrawAll === "function") redrawAll();
    }
    if (typeof uiSave === "function") uiSave();
    document.dispatchEvent(new CustomEvent("samples"));
    return n;
  }
  function rows() {
    const u = tunitGet();
    return files().map(f => { const k = kindOf(f); return { filename: f.file, type: Object.hasOwn(WORD, k) ? WORD[k] : k, time: timeShown(f.time, u), conc: f.conc ?? null, cunit: f.cunit || (f.conc != null ? "mg/L" : ""), rep: f.rep || "", tconf: f.time == null ? null : f.tconf !== false }; });
  }
  // table imported from TSV -> the open files; returns {changed, unknown: [filenames without a file], warnings, bare: [units given to numbers without one]}. A concentration with a unit the program does not know is left out. An empty cell empties its field, a column the table does not have leaves it alone
  function importTsv(text) {
    const p = parseTsv(text);
    if (p.headerError || p.widthError) return { changed: 0, unknown: [], bare: [], ...p };
    const open = files();
    const { matches, ambiguous } = matchTableFiles(open.map(f => f.file), p.rows.map(r => r.filename));
    if (ambiguous.length) return { changed: 0, unknown: [], warnings: p.warnings, ambiguous };
    const entries = [], unknown = [], bare = new Set();
    p.rows.forEach((r, i) => {
      const f = open[matches[i]];
      if (!f) { unknown.push(r.filename); return; }
      const e = { file: f.file };
      if (!r.badTime && (p.cols.includes("time") || r.time != null)) e.time = r.time;      // «t0» has a time without the column
      if (p.cols.includes("concentration") && !r.bad) e.conc = r.conc;
      if (p.cols.includes("replicate")) e.rep = r.rep;
      if (r.type) e.role = r.type;
      if (r.time != null && r.tconf === false) e.tconf = false;
      if (r.conc != null) { e.cunit = r.cunit || f.cunit || "mg/L"; if (!r.cunit) bare.add(e.cunit); }
      entries.push(e);
    });
    return { changed: apply(entries), unknown, warnings: p.warnings, bare: [...bare] };
  }

  // ---------------------------------------------------------------- the legend of the time gradient (also used by the other sections)
  // colour bar from the first to the last time of the files that have one; "" when no file has a time
  function gradientLegend(fs) {
    // the dark (negative time) is not a point of the gradient
    const tm = (fs || files()).filter(f => f.time != null && f.type === "sample" && kindOf(f) !== "dark");
    if (tm.length < 2) return "";
    const lo = Math.min(...tm.map(f => f.time)), hi = Math.max(...tm.map(f => f.time));
    if (!(hi > lo)) return "";
    const stops = Array.from({ length: 6 }, (_, i) => `${typeof seqColor === "function" ? seqColor(i / 5) : "#888"} ${i * 20}%`).join(",");
    return `<span class="cmp-grad" role="img" aria-label="${eh(t("meta.grad.aria", { a: fmtTime(lo), b: fmtTime(hi) }))}"><span>${eh(fmtTime(lo))}</span><i style="background:linear-gradient(90deg,${stops})"></i><span>${eh(fmtTime(hi))}</span></span>`;
  }

  // ---------------------------------------------------------------- workflow file
  const exportState = () => files().map(f => ({ name: f.file, role: kindOf(f), concentration: f.conc ?? null, conc_unit: f.cunit ?? null, replicate: f.rep || null }));
  function importState(list) {
    if (!Array.isArray(list)) return 0;
    const ent = [];
    list.forEach(x => { if (x && x.name) { const e = { file: x.name }; const r = Object.hasOwn(KIND, x.role) ? KIND[x.role] : x.role; if (SAMPLES_DOC.known(r)) e.role = r; if ("concentration" in x) Object.assign(e, concRead(Number.isFinite(x.concentration) ? x.concentration : null, x.conc_unit)); if ("replicate" in x) e.rep = x.replicate || ""; ent.push(e); } });
    return apply(ent);
  }
  /** the document samples/1 of the open files (entries of NB.session plus `rep`, the keys of the schema in the order of the Rust) */
  const docNow = () => SAMPLES_DOC.doc(files());
  /** the entries of a samples/1 document (the operation `samples` of a .mzflow, or NB.session) applied to the open files; returns how many */
  function importDoc(d) {
    const list = d && Array.isArray(d.samples) ? d.samples : [];
    return apply(list.filter(e => e && e.file && SAMPLES_DOC.known(e.kind)).map(e => { const x = SAMPLES_DOC.fields(e); const o = { file: e.file, role: x.role, time: x.time, tconf: x.tconf, conc: x.conc, rep: x.rep || "" }; if (x.conc != null) o.cunit = x.cunit; return o; }), true);
  }
  /** the fields of the entries of NB.session set on the files just built (first loading); returns the entries that found their file */
  const restore = list => restoreSamples(files(), Array.isArray(list) ? list : []);
  /** what a file keeps when the list is rebuilt (a file added later) */
  const keep = old => (old ? { role: old.role, tconf: old.tconf, cx: old.cx, oldId: old.oldId, ugrp: old.ugrp, place: old.place, ...(old.colorSet ? { color: old.color, colorSet: true } : {}) } : {});

  return { TYPES, COLS, KIND, toTsv, parseTsv, baseName, repKey, repLabel: sampleRepLabel, groups, timeFrac, files, roleOf, kindOf, roleName, repOf, rows, apply, importTsv, gradientLegend, selVal, shownRep, exportState, importState, docNow, importDoc, restore, keep };
})();
if (typeof window !== "undefined") window.SAMPLES = SAMPLES;
if (typeof module !== "undefined") module.exports = SAMPLES;
