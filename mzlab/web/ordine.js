// @ts-check
// @ts-strict
"use strict";
// Order and unit of the file times: pure functions, also run by node in tests/test_ordine.py. Times are always stored in MINUTES; the unit
// (min, h, d) only changes what is shown and typed. The order of the files has ONE rule, here: by time if the names give a time, else standards
// by growing concentration, else natural alphabetical order (file2 before file10).

// the extensions of the files a run is read from: the list of `runname.rs` in the engine (tests/test_ordine.py compares them)
const RUN_EXT = "mzidx|mzml|mzxml|mzdata\\.xml|mzdata|mzmlb|mz5|imzml|mzpeak|mzfeatf|mgf|ms1|ms2|dta|pkl|xy|raw|wiff|wiff2|dam|d|cdf|nc|lcd|qgd|uimf|mbi|h5|t2d|jpf|jsp|jdx|jcamp|spc|gaml|animl|mea|qmp|ffc|mzdb|run|peg|smp|uep|xms|sms|itmx|itm|itax|ita|epos|pos|rhit|mcd|im|sac|datx|icp|op|gcd|unt|u2|arw|cmbx|ch|uv|dx|prm|dat|asc|res|result|dxf|cf|did|caf|scn|iarc|gz";
const RUN_END = new RegExp(`(.)\\.(${RUN_EXT})(\\.gz)?$`, "i"), RUN_ENDS = new RegExp(`(.)(\\.(${RUN_EXT}))+$`, "i");
/** The name of a run as its file gives it, lower case: no folder, no part tag (`#MS2`), no extension; `T5.wiff.mzML` is `t5.wiff`. @param {unknown} name */
const runLabel = name => (String(name || "").split(/[\\/]/).pop() || "").replace(/#.*$/, "").trim().replace(RUN_END, "$1").toLowerCase();

const TIME_UNITS = { s: 1 / 60, min: 1, h: 60, d: 1440 };
// concentration units, letters only -> factor to mg/L (UNITS_MGL of mzlab/project.py: the keys the engine reads in the file names)
const CONC_MGL = /** @type {Record<string, number>} */ ({ ppm: 1, ppb: 1e-3, ppt: 1e-6, gl: 1e3, mgl: 1, ugl: 1e-3, ngl: 1e-6, pgl: 1e-9, gml: 1e6, mgml: 1e3, ugml: 1, ngml: 1e-3, pgml: 1e-6, gul: 1e9, mgul: 1e6, ugul: 1e3, ngul: 1, pgul: 1e-3 });
// labels of the unit menus
const CONC_UNITS = ["mg/L", "µg/L", "ng/L", "g/L", "nM", "µM", "mM"];

/** A unit as a key: lower case, letters only (`ng mL-1` = `ngml`). @param {unknown} unit */
const unitKey = unit => String(unit ?? "").toLowerCase().replace(/[µμ]/g, "u").replace(/(\^?-1|⁻¹)$/, "").replace(/[\s/_.·-]+/g, "").replace(/^mcg/, "ug");
/** Factor to mg/L of a unit as people write it (`ng/mL`, `ug L-1`, `ppb`) or of a key; null when the program does not know it. @param {unknown} unit @returns {number | null} */
function concFactor(unit) {
  const k = unitKey(unit);
  return Object.hasOwn(CONC_MGL, k) ? CONC_MGL[k] : null;
}
/** Factor to mol/L of an amount concentration (`nM`, `µmol/L`, `nmol mL-1`), null for the rest: the rule of `molar_factor` in the engine (samples/variable_classes.rs).
 *  The capital M is needed (`nm` is a length). @param {unknown} unit @returns {number | null} */
function molarFactor(unit) {
  const u = String(unit ?? "").trim(), m = u.endsWith("M") ? [u, u.slice(0, -1).replace(/[µμ]/g, "u"), "l"] : /^(.*?)mol(l|ml|ul)$/.exec(unitKey(u));
  const p = m ? ["", "m", "u", "n", "p", "f"].indexOf(m[1]) : -1;
  return m && p >= 0 ? Number(`1e${-3 * p + ["l", "ml", "ul"].indexOf(m[2]) * 3}`) : null;
}
/** `conc` of unit `from` in the unit `to`; null when one is not known, or one is a mass and the other an amount: that takes the molar mass of the compound.
 *  @param {number} conc @param {unknown} from @param {unknown} to @returns {number | null} */
function concIn(conc, from, to) {
  if (from === to) return conc;
  const a = concFactor(from), b = concFactor(to), c = molarFactor(from), d = molarFactor(to);
  return a != null && b != null ? +(conc * a / b).toPrecision(12) : c != null && d != null ? +(conc * c / d).toPrecision(12) : null;
}
/** A concentration read from a file with its unit, in a unit of the menus (`10 ng/mL` = 10 µg/L, `10 nmol/L` = 10 nM). A unit the program does not know stays as written: never mg/L. @param {number | null | undefined} conc @param {unknown} unit */
function concRead(conc, unit) {
  if (conc == null || !unit) return { conc: conc ?? null, cunit: null };
  const f = concFactor(unit), m = molarFactor(unit);
  if (f == null && m == null) return { conc, cunit: String(unit) };
  const cunit = f == null ? (Number(m) >= 1e-3 ? "mM" : Number(m) >= 1e-6 ? "µM" : "nM") : f >= 1e3 ? "g/L" : f >= 1 ? "mg/L" : f >= 1e-3 ? "µg/L" : "ng/L";
  return { conc: Number(concIn(conc, unit, cunit)), cunit };
}

// natural comparison of two strings: digit runs compare as numbers, the rest case-insensitively by code point (no locale: same order everywhere)
function naturalCmp(a, b) {
  const sa = String(a).toLowerCase().match(/\d+|\D+/g) || [], sb = String(b).toLowerCase().match(/\d+|\D+/g) || [];
  for (let i = 0; i < Math.min(sa.length, sb.length); i++) {
    const x = sa[i], y = sb[i], dx = /^\d/.test(x), dy = /^\d/.test(y);
    if (dx && dy) { const d = Number(x) - Number(y); if (d) return d < 0 ? -1 : 1; if (x.length !== y.length) return x.length < y.length ? -1 : 1; }
    else if (x !== y) return x < y ? -1 : 1;
  }
  return sa.length === sb.length ? 0 : sa.length < sb.length ? -1 : 1;
}

// concentration of a file in mg/L (null if none, or if its unit is not known); no unit = mg/L
function concMgL(f) {
  const fac = f.cunit ? concFactor(f.cunit) : 1;
  return f.conc == null || fac == null ? null : f.conc * fac;
}
// the same in mol/L, for the files with a molar unit
const concMol = f => { const fac = f.conc == null ? null : molarFactor(f.cunit); return fac == null ? null : f.conc * fac; };

// comparator for the files of a list: the rule is decided on the whole list, so the order is the same whatever the order they arrive in
// (a list with masses has the scale of the masses, one with only molar units that of the amounts)
function fileComparator(list, conc = list.some(f => concMgL(f) != null) ? concMgL : concMol) {
  const byTime = list.some(f => f.time != null), byConc = !byTime && list.some(f => conc(f) != null);
  const key = f => byTime ? f.time : byConc ? conc(f) : null, big = Infinity;
  return (a, b) => {
    const ka = key(a), kb = key(b);
    if (ka !== kb) return (ka ?? big) < (kb ?? big) ? -1 : (ka ?? big) > (kb ?? big) ? 1 : 0;
    return naturalCmp(a.name ?? a.label ?? a.file ?? "", b.name ?? b.label ?? b.file ?? "");
  };
}
// a sorted copy (stable; the input is not changed)
function orderFiles(list) { const c = fileComparator(list); return list.map((f, i) => [f, i]).sort((x, y) => c(x[0], y[0]) || x[1] - y[1]).map(x => x[0]); }

// acquisition mode of a file, the group it takes in the file list (one place): the engine's `mode` (same word for every maker: full, sim, dda, dia, prm,
// mrm, ms2, scan, msn, infusion, uv, analog, empty); the kind the student set by hand wins, an infusion stays one, and a session saved before
// `mode` existed falls back to its kind (a DDA file is `dda`)
function modeOf(f) {
  if (f.manual) return f.kind;
  if (f.infusion) return "infusion";
  return f.mode || (f.dda ? "dda" : (f.kindAuto || f.kind) === "pda" ? "uv" : f.kind === "trace" ? "analog" : f.kind);
}
// the acquisition modes of the engine (`info.mode`) are also the groups of the file list: their labels, "hr.<mode>" keys and the levels of the product-ion one
const MODES = ["full", "sim", "dda", "dia", "prm", "mrm", "ms2", "scan", "msn", "infusion", "uv", "analog", "empty"];
const msLv = (/** @type {any[]} */ fs) => [...new Set(fs.map(f => "MS" + (f.lv || 2)))].sort().join("/");
const modeLabel = (/** @type {string} */ m, /** @type {any[]} */ fs = []) => m === "ms2" ? I18N.t("files.group.ms2", { ms: msLv(fs) }) : I18N.t(`files.mode.${m}`);
const GRP_HR = /** @type {Record<string, (fs: any[]) => string>} */ (Object.fromEntries(MODES.map(m => ["hr." + m, (/** @type {any[]} */ fs) => modeLabel(m, fs)])));
const grpLabel = (/** @type {string} */ g, /** @type {any[]} */ fs = []) => g.startsWith("u:") ? g.slice(2) : /^(m|hr)\./.test(g) ? modeLabel(g.replace(/^(m|hr)\./, ""), fs) : ["standard", "sample", "blank"].includes(g) ? I18N.t(`files.group.${g}`) : g; // group of a high-resolution file in the file list: its user group, else its acquisition mode
function hrGroup(f) { return f.ugrp ? "u:" + f.ugrp : modeOf(f); }
// the physical file of an entry of the session ("x.mzML#MS2" is a part of "x.mzML")
const fileBase = name => String(name).split("#")[0];
// files whose MS1 and MS2 parts open and move together (the trio of dda.js: DDA, and DIA windows fragmented every cycle) are ONE row: the first part of each file in a group; a PRM keeps its two, its MS2 panel does not follow the Full Scan
const oneRow = (/** @type {any} */ f) => !!f.dda || !!ESP.voce(f.kind)?.spettri && Array.isArray(f.acq) && f.acq.includes("DIA");
const rowsOf = (/** @type {any[]} */ fs) => { const seen = new Set(); return fs.filter(f => { if (!oneRow(f)) return true; const b = fileBase(f.file); return !seen.has(b) && !!seen.add(b); }); };
// the folder a file was picked, dropped or pointed from («Group by» → Folder), by file name, saved with the session. Site only: the app reads it from the disk (folder_facts.rs)
const FOLDERS = { m: /** @type {Record<string, string>} */ ({}),
  of(/** @type {any} */ f) { const x = (f.mzlabNat || f.mzlabModulo)?.members[0].blob || f, d = CartCarica.dir(f) || CartCarica.dir(x), P = typeof CartPP === "undefined" ? null : CartPP.S;
    return d || (P?.items.some((/** @type {any} */ i) => !i.dir && i.name === x.name) ? P.name : ""); },      // a file of the pointed folder itself has no folder of its own
  note(/** @type {any} */ f) { if (window.MZLAB_DESKTOP) return; const d = this.of(f); if (d) this.m[f.name] = d; else delete this.m[f.name]; },
  saved() { const e = E.files.map(f => fileBase(f.file)).filter(n => this.m[n]).map(n => [n, this.m[n]]); return e.length ? Object.fromEntries(e) : undefined; },
  load(/** @type {any} */ m) { Object.assign(this.m, m); } };

// time in minutes <-> value shown in a unit
const timeShown = (min, unit) => min == null ? null : +(min / (Object.hasOwn(TIME_UNITS, unit) ? TIME_UNITS[unit] : 1)).toPrecision(6);
const timeStored = (val, unit) => val == null ? null : +(val * (Object.hasOwn(TIME_UNITS, unit) ? TIME_UNITS[unit] : 1)).toPrecision(12);
// download a Blob as a file (the object URL is released after `wait` ms)
function saveBlob(blob, name, wait = 4000) {
  const a = document.createElement("a"), u = URL.createObjectURL(blob);
  a.href = u; a.download = name; document.body.appendChild(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(u), wait);
}
// decimal text typed by the student ("0,5" or "0.5") -> finite number | NaN; lenient like parseFloat (a trailing unit is ignored), never Infinity (1e999)
const numIt = t => { const v = parseFloat(String(t).replace(",", ".")); return isFinite(v) ? v : NaN; };
// text typed in the time field: "", "12", "0,5", "1.25" -> number | null (empty) | NaN (not a number); no exponent; a sign ("-30", "−30") only with `signed` (the dark)
function parseDecimal(text, signed = false) {
  const s = String(text ?? "").trim().replace(",", ".");
  if (s === "") return null;
  const m = signed === true ? /^([-\u2212]?)(.*)$/.exec(s) : null, neg = !!(m && m[1]), body = m ? m[2] : s;
  return /^\d+(\.\d*)?$|^\.\d+$/.test(body) ? (neg ? -Number(body) : Number(body)) : NaN;
}
// the time of a dark is the minutes of darkness BEFORE the time zero: always <= 0 (a positive number typed or read is taken as its negative)
const darkTime = v => (v == null || Number.isNaN(v) || v === 0 ? v : -Math.abs(v));

// the unit chosen by the student (localStorage "qqq.tunit"; in memory if the storage is not available); a time is shown only when the file name gave one
let _tunit = "min";
function tunitGet() {
  try { const u = localStorage.getItem(NOMI.KEY("tunit")); if (u && Object.hasOwn(TIME_UNITS, u)) _tunit = u; } catch (_) { /* no storage */ }
  return _tunit;
}
function tunitSet(u) {
  if (!Object.hasOwn(TIME_UNITS, u)) return;
  _tunit = u;
  try { localStorage.setItem(NOMI.KEY("tunit"), u); } catch (_) { /* no storage */ }
}
// "30 min", "0.5 h", "2 d" for a time in minutes
const tunitLabel = u => typeof I18N !== "undefined" ? { s: I18N.t("unit.t.s"), min: I18N.t("unit.t.min"), h: I18N.t("unit.t.h"), d: I18N.t("unit.t.d") }[u] : u;
const fmtTime = min => min == null ? "" : timeShown(min, tunitGet()) + " " + tunitLabel(tunitGet());
// side-list rows: with the table unit in minutes, an exact multiple of 60 (> 0) reads in hours ("3h", "3 h"); any other time, and any other unit, stays as chosen
const listUnit = min => tunitGet() === "min" && min > 0 && min % TIME_UNITS.h === 0 ? "h" : tunitGet();
// the time point of a file as a compact tag («t0», «30s», «90min», «3h», «2d»): the largest unit that gives a whole number, independent of the unit chosen for the table
function timeTag(min) {
  if (min == null || !(min >= 0)) return "";
  if (min === 0) return I18N.t("files.time.zero");
  const num = v => String(+v.toFixed(2));
  for (const u of ["d", "h", "min"]) if (min >= TIME_UNITS[u] && Number.isInteger(+(min / TIME_UNITS[u]).toFixed(6))) return num(min / TIME_UNITS[u]) + tunitLabel(u);
  return min < 1 && Number.isInteger(+(min * 60).toFixed(6)) ? num(min * 60) + tunitLabel("s") : num(min) + tunitLabel("min");
}

const fmtTimeList = min => min == null ? "" : timeShown(min, listUnit(min)) + " " + tunitLabel(listUnit(min));

if (typeof module !== "undefined") module.exports = { TIME_UNITS, naturalCmp, concFactor, molarFactor, concIn, concRead, concMgL, concMol, fileComparator, orderFiles, modeOf, hrGroup, fileBase, oneRow, rowsOf, FOLDERS, timeShown, timeStored, parseDecimal, tunitGet, tunitSet, tunitLabel, fmtTime, fmtTimeList, timeTag, RUN_EXT, runLabel, matchTableFiles };

/** The cells of a line of a CSV or TSV: a field may be in double quotes (`""` is a quote), and the ' that mzLab puts before a name a spreadsheet would run as a formula
 * is taken off. @param {string} line @param {string} sep @returns {string[]} */
function tableCells(line, sep) {
  const /** @type {string[]} */ out = []; let cur = "", quoted = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === '"' && quoted && line[i + 1] === '"') { cur += c; i++; }
    else if (c === '"' && (quoted || !cur)) quoted = !quoted;
    else if (c === sep && !quoted) { out.push(cur); cur = ""; }
    else cur += c;
  }
  return [...out, cur].map(v => v.replace(/^'(?=[=+@\t\r-])/, ""));
}

// Match complete names before paths or extensions are removed. Keep duplicates visible.
/** @param {string[]} files @param {string[]} columns */
function matchTableFiles(files, columns) {
  const leaf = (/** @type {string} */ name) => name.split(/[\\/]/).pop() || "";
  const stem = (/** @type {string} */ name) => leaf(name).trim().replace(/#.*$/, "").replace(RUN_ENDS, "$1").toLowerCase();
  const names = [files, columns];
  const keys = [(/** @type {string} */ name) => name, leaf, (/** @type {string} */ name) => leaf(name).trim(), stem];
  const indexes = keys.map(key => names.map(list => {
    const /** @type {Map<string, number[]>} */ groups = new Map();
    list.forEach((name, i) => {
      const k = key(name);
      const group = groups.get(k);
      if (group) group.push(i); else groups.set(k, [i]);
    });
    return groups;
  }));
  const /** @type {Set<string>} */ ambiguous = new Set();
  const matches = columns.map(name => {
    for (const [pass, [open, source]] of indexes.entries()) {
      const k = keys[pass](name), hits = open.get(k);
      if (!hits) continue;
      const rows = source.get(k) || [];
      if (hits.length === 1 && rows.length === 1) return hits[0];
      for (const i of hits) ambiguous.add(files[i]);
      for (const i of rows) ambiguous.add(columns[i]);
      break;
    }
    return -1;
  });
  return { matches, ambiguous: [...ambiguous] };
}
