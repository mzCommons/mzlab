// @ts-strict
// «Integrate every peak shown» (the ▾ next to the automatic tool, and the menu of a trace): every visible trace of the panel, every peak with its apex in
// the stretch shown, in one undoable step. Low resolution: the engine's lr_auto_integrate (peakq_lrauto.rs, the bytes of `mzlab-cli peak auto-lr`), which
// finds the peaks on a smoothed copy, splits touching ones at the valley and integrates the raw trace above its baseline (ends never raised to zero, never above
// the trace); high resolution keeps autoAll (peakq_auto.rs). Every choice the engine made goes on each record (`auto`, areas in counts x s) and in the
// notice; the baseline is always the engine's line, never the dialog's baseline setting. Loaded by picchi.js (intAll); `runFiles` by the menu of the automatic tool.
import { captureLr, isExcluded, originalOf, protectedPeak, recalculate, shapeOf } from "./integra-originale.js";
/** @typedef {Record<string, any>} Bag */
const G = /** @type {any} */ (window);
const T = (/** @type {string} */ k, /** @type {Record<string, any>} */ v = {}) => I18N.t(k, v);

/** The shape gates of the dialog (ShapeGates: 0 = off); null while all three are off, so the engine gets the bytes it got before. @param {Bag} pk */
const gatesOf = pk => (pk.lrMinHalf || pk.lrMaxFwhm || pk.lrMaxAsym ? { min_half: pk.lrMinHalf || 0, max_fwhm: pk.lrMaxFwhm || 0, max_asym: pk.lrMaxAsym || 0 } : null);
/** The engine numbers of the dialog: lr_half is half the window (0 = from the peaks), the shape gates only when one is on. @param {Bag} pk */
export const engineParams = pk => ({ lrHalf: pk.lrSmooth ? (pk.lrSmooth - 1) / 2 : 0, lrValley: pk.lrValley, lrSn: pk.lrSn, lrSplit: pk.lrSplit, ...(gatesOf(pk) ? { gates: gatesOf(pk) } : {}) });
/** The words of an engine refusal (`{ error_key, params }`, "E" first or not), e.g. a gate out of range. @param {string} txt */
export const engErr = txt => { try { const e = JSON.parse(txt.replace(/^E/, "")); if (e.error_key) return T(e.error_key, e.params || {}); } catch (_) { /* not an engine error */ } return T("int.autoOff"); };
/** A peak that missed a shape gate (`state` forced): its failed checks in words, else "". @param {Bag} k the engine's peak or window */
const missed = k => (k.state === "forced" && k.shape_checks ? /** @type {Bag[]} */ (k.shape_checks).filter(c => !c.pass).map(c => I18N.t(`int.gate.${c.name}`, { v: c.value, lim: c.limit })).join(", ") : "");
/** The tail of a notice that names every forced peak with its failed checks ("" when none). @param {string[]} lines */
const forcedTail = lines => (lines.length ? ". " + T("int.gate.list", { n: lines.length, list: lines.join("; ") }) : "");

// A file hash alone cannot detect a change in blank subtraction or background correction.
// Hash the two equal-length Float64 vectors sent to the engine. Only the digest enters the notebook.
/** @param {Bag} s */
async function signalId(s) {
  const {x,y} = s;
  if (!globalThis.crypto?.subtle || !x?.length || x.length !== y?.length) return null;
  const samples = new Float64Array(2 * x.length);
  for (let i = 0; i < x.length; i++) {
    if (!Number.isFinite(x[i]) || !Number.isFinite(y[i]) || (i && x[i] <= x[i-1])) return null;
    samples[i] = x[i]; samples[x.length + i] = y[i];
  }
  try {
    const hash = await crypto.subtle.digest("SHA-256", samples);
    return Array.from(new Uint8Array(hash), b => b.toString(16).padStart(2, "0")).join("");
  } catch (_) { return null; } // Ordinary integration and exact restore still work without Web Crypto.
}

/** One record per peak of the engine's answer `r` ({ params, peaks }) on the trace s; the baseline is the engine's line (on SIM/MRM panels two manual anchors on it).
 * @param {Bag} p @param {Bag} s @param {Bag} r @param {number[]} search
 * @param {string|null} signal @param {{original: Bag, peak: Bag}} [replacement] */
function records(p, s, r, search, signal, replacement = undefined) {
  const mrm = ESP.mrm(p), q = r.params, f = E.files[s.k];
  const metadata = { engine: "lr_auto_integrate", version: G.MZLAB_VERSION ?? null, commit: G.MZLAB_COMMIT ?? null,
    file: f?.file, search, signal, method: q, unit: CANALI.areaUnitOf(p, s), noise: r.definitions?.sn ?? null };
  const peaks = replacement ? [replacement.peak] : r.peaks;
  return peaks.map((/** @type {Bag} */ k, /** @type {number} */ index) => {
    const i = replacement ? r.peaks.indexOf(k) : index;
    // Recalculating one MRM original never allocates a new ID or copies a pending live measurement.
    const it = replacement ? {...replacement.original, a:k.t0, b:k.t1} : intRec(p, s, k.t0, k.t1);
    if (mrm) { it.snap = { a: "man", b: "man" }; it.my = { a: k.b0, b: k.b1 }; snapBase(s, it); it.found = shapeOf(it); }
    else { delete it.zero; delete it.base; it.bm = "line"; it.bl = [k.t0, k.b0, k.t1, k.b1]; }
    const why = missed(k); if (why) it.gate = { state: k.state, checks: k.shape_checks, why, rt: I18N.num(k.rt, 2) };     // forced by a shape gate: drawn as forced (area-etichette.js), named in the notice
    it.auto = { half: q.half, half_auto: q.half_auto, valley: q.valley, sn_min: q.sn, split: q.split, baseline: q.baseline, noise: q.noise, sn: k.sn, end0: k.end0, end1: k.end1,
      b0: k.b0, b1: k.b1, clamp0: k.clamp0, clamp1: k.clamp1, area: k.area, below: k.below, area_zero: k.area_zero };       // the engine's areas, already counts x s (area_unit default)
    // The full peak can extend beyond the apex search. Save that flag with the original.
    if (iLo(it) < search[0] - 1e-9 || iHi(it) > search[1] + 1e-9) it.auto.tail = true;
    const neighbors = [r.peaks[i-1]?.rt, r.peaks[i+1]?.rt].filter(Number.isFinite);
    captureLr(it, k, f?.sha256, {...metadata, neighbors});
    return it;
  });
}

/** Resolve an exact, visible acquisition and transition, including after the worker returns.
 * @param {Bag} p @param {Bag} it */
function liveTrace(p, it) {
  if (!E.panels.includes(p) || !ESP.mrm(p) || p._cmp || p._split || !p.ints.includes(it) ||
      it.batch || it.wait || (p.intf && p.intf !== "all" && p.intf !== it.key)) return null;
  const f = E.files[it.k], hash = f?.sha256;
  if (f?.gone || f?.excluded || f?.vis === false || typeof hash !== "string" || !/^[a-f0-9]{64}$/i.test(hash) ||
      it.peakHistory?.source !== hash || E.files.filter((/** @type {Bag} */ q) => typeof q?.sha256 === "string" && q.sha256.toLowerCase() === hash.toLowerCase()).length !== 1) return null;
  const rows = p._a?.sr?.filter((/** @type {Bag} */ s) => s.k === it.k && s.key === it.key);
  const s = rows?.[0];
  return s && rows.length === 1 && (s.ion || s.name) === it.ion && !isHid(p,s) && !hrTrace(s) ? s : null;
}

/** The engine reports the top of the peak as an exact RT sample (an end included), and both inclusive end indices.
 * An edge shared with an adjacent peak is not an overlap.
 * @param {Bag} r @param {Bag} o @param {Bag} m @param {number[]} x */
function matchPeak(r, o, m, x) {
  const [lo,hi] = m.indices;
  if (!Array.isArray(r?.peaks) || !r.params || r.peaks.some((/** @type {Bag} */ k) =>
      !Number.isSafeInteger(k?.lo) || !Number.isSafeInteger(k.hi) || k.lo < 0 || k.hi >= x.length ||
      x[k.lo] !== k.t0 || x[k.hi] !== k.t1 || !(k.t0 <= k.rt && k.rt <= k.t1))) return {status:"review"};
  const hits = r.peaks.filter((/** @type {Bag} */ k) => k.lo < hi && k.hi > lo);
  if (!hits.length) return {status:"missing"};
  const k = hits[0];
  if (hits.length !== 1 || k.rt !== o.rt || m.neighbors.some((/** @type {number} */ t) => t >= k.t0 && t <= k.t1))
    return {status:"ambiguous"};
  if (k.state !== "detected" || ![k.b0,k.b1,k.area,k.area_signed,k.below,k.height].every(Number.isFinite) ||
      k.area < 0 || k.below < 0 || k.area_signed !== k.area - k.below) return {status:"review"};
  return {status:"ok", peak:k};
}

/** Run the current detection method in the original search interval, without changing the saved original.
 * @param {Bag} p @param {Bag} it @returns {Promise<string>} */
export async function recalculateLr(p, it) {
  const s = liveTrace(p,it), file = E.files[it.k], h = it.peakHistory;
  if (!s || h?.route !== "lr") return "stale";
  const o = originalOf(it,h.source), m = h.metadata;
  if (!o || protectedPeak(it,h.source)) return "protected";
  if (isExcluded(p,it,h.source,intClash) || isExcluded(p,o,h.source,intClash)) return "excluded";
  if (m?.engine !== "lr_auto_integrate" || m.unit !== "counts x s" || !m.signal ||
      !Array.isArray(m.search) || m.search.length !== 2 || !m.search.every(Number.isFinite) || !(m.search[0] < m.search[1]) ||
      !Array.isArray(m.indices) || m.indices.length !== 2 || !m.indices.every(Number.isSafeInteger) ||
      !Array.isArray(m.neighbors) || !m.neighbors.every(Number.isFinite)) return "review";
  const [lo,hi] = m.indices, [x0,x1] = m.search, {x,y} = s;
  if (!x || x[lo] !== o.a || x[hi] !== o.b || !(o.a <= o.rt && o.rt <= o.b) ||
      o.b < x0 || o.a > x1 || x.indexOf(o.rt,lo) === -1) return "review";
  const before = intSnap(p), ep = engineParams(PK);
  const current = () => E.files[it.k] === file && liveTrace(p,it) === s && it.peakHistory === h &&
    s.x === x && s.y === y && intSnap(p) === before && JSON.stringify(engineParams(PK)) === JSON.stringify(ep);
  if (await signalId(s) !== m.signal || !current()) return "stale";
  if (!G.QUALITA) return "unavailable";
  const txt = await QUALITA.lrAuto(x,y,x0,x1,ep);
  if (!current() || await signalId(s) !== m.signal || !current()) return "stale";
  if (!txt || txt[0] === "E") return "unavailable";
  let r;
  try { r = JSON.parse(txt); } catch (_) { return "review"; }
  const match = matchPeak(r,o,m,x);
  if (!match.peak) return match.status;
  const [candidate] = records(p,s,r,m.search,m.signal,{original:o, peak:match.peak});
  const result = candidate.peakHistory;
  if (!result) return "review";
  const {file: omitted, ...metadata} = result.metadata;
  const change = recalculate(p,it,[result.original],h.source,intClash,{metadata});
  if (!change.record) return change.status;
  pushIh(p,before);
  p.ints[p.ints.indexOf(it)] = change.record;
  draw(p); uiSave(); G.MANINT?.sync();
  return "ok";
}

/** Check all candidates against the live panel after the final await. A manual
 * window or exclusion can arrive while a different trace is being measured.
 * @param {Bag} p @param {Bag[]} staged */
function eligible(p, staged) {
  let skip = 0, excluded = 0;
  const add = staged.filter(it => {
    const source = E.files[it.k]?.sha256;
    if (source && isExcluded(p, it, source, intClash)) { excluded++; return false; }
    if (intClash(p, it.key, iLo(it), iHi(it))) { skip++; return false; }
    return true;
  });
  const note = excluded ? T("canali.batch.excluded") + ": " + excluded : "";
  if (!add.length) nearMsg(note || T(skip ? "int.clash" : "int.autoNone"));
  return {add, skip, note};
}

/** a file came or went while the peaks were being found: the result is dropped, and said */
const dropped = () => nearMsg(T("int.autoStale"));

/** Integrates every peak of the visible traces of p (or of the one chosen in the panel). @param {Bag} p @param {number[]} [range] the selection [from, to]: the peaks whose apex lies in it, each integrated over its own full width (the engine's ends are never cut at the selection); else the stretch shown */
export const run = (/** @type {Bag} */ p, /** @type {number[] | undefined} */ range = undefined, /** @type {"view" | "run" | "method"} */ scope = "view") => (typeof HISTORY !== "undefined" && HISTORY ? HISTORY.group(() => runAll(p, range, scope)) : runAll(p, range, scope));   // the high-resolution traces and the low-resolution batch are one undo step
// scope: "view" = the stretch shown (or the selection), "run" = the whole run on the traces shown, "method" = the whole run on every trace of the panel, hidden ones too.
async function runAll(/** @type {Bag} */ p, /** @type {number[] | undefined} */ range, /** @type {"view" | "run" | "method"} */ scope = "view") {
  if (!guardInt(p)) return;
  const a = p._a; if (!a || !a.sr) return;
  if (!G.QUALITA) { nearMsg(T("int.autoOff")); return; }
  const shown = scope === "method" ? a.sr.slice() : p.intf && p.intf !== "all" ? a.sr.filter((/** @type {Bag} */ s) => s.key === p.intf) : a.sr.filter((/** @type {Bag} */ s) => !isHid(p, s));
  const whole = scope !== "view" && a.full ? a.full : null, lo = whole ? whole[0] : a.x0, hi = whole ? whole[1] : a.x1;
  const lr = shown.filter((/** @type {Bag} */ s) => !hrTrace(s)), x0 = range ? Math.max(lo, range[0]) : lo, x1 = range ? Math.min(hi, range[1]) : hi, ep = engineParams(PK);
  if (!(x1 > x0)) { nearMsg(T("int.autoNone")); return; }
  const files = E.files, order = files.slice(), hashes = files.map(f => f?.sha256);
  for (const s of shown) if (hrTrace(s)) await autoAll(p, s);
  if (!lr.length) return;
  /** @type {Bag[]} */ const staged = [];
  let last = null;
  for (const s of lr) {
    const [signal, txt] = await Promise.all([ESP.mrm(p) ? signalId(s) : null, QUALITA.lrAuto(s.x, s.y, x0, x1, ep)]);
    if (txt == null || txt[0] === "E") { nearMsg(txt ? engErr(txt) : T("int.autoOff")); return; }
    const r = JSON.parse(txt); last = r.params;
    if (files !== E.files || files[s.k] !== order[s.k]) return dropped(); // A file index may now name another source.
    for (const it of records(p, s, r, [x0, x1], signal)) staged.push(it);
  }
  // Earlier results are still staged while later traces run. A reorder can invalidate any of them.
  if (order.length !== files.length || order.some((/** @type {Bag} */ f, /** @type {number} */ k) => files[k] !== f) ||
      lr.some((/** @type {Bag} */ s) => files[s.k]?.gone || files[s.k]?.sha256 !== hashes[s.k])) return dropped();
  const {add, skip, note} = eligible(p, staged);
  if (!add.length) return;
  pushIh(p);
  p.ints.push(...add);
  draw(p); uiSave();
  const n = (/** @type {number} */ v) => I18N.sciE(v), au = add.map(it => it.auto);
  const tails = au.filter(q => q.tail).length;
  const clamped = au.reduce((c, q) => c + (q.clamp0 !== "none" ? 1 : 0) + (q.clamp1 !== "none" ? 1 : 0), 0), below = au.reduce((c, q) => c + q.below, 0);
  nearMsg(T("int.lrAll.done", { n: add.length, w: 2 * last.half + 1, a: last.half_auto ? T("int.lrAll.auto") : "", v: Math.round(last.valley * 100), sn: last.sn, noise: n(last.noise),
    split: T(last.split === "valley" ? "pk.split.1" : "pk.split.0"), c: clamped, e: 2 * add.length, below: n(below) }) + (skip ? ". " + T("int.lrAll.skip", { n: skip }) : "") + (tails ? ". " + T("int.lrAll.tail", { n: tails }) : "")
    + (note ? ". " + note : "") + forcedTail(add.filter(it => it.gate).map(it => T("int.gate.peak", { rt: it.gate.rt, why: it.gate.why }))));
}

/** «Integrate peaks in all selected files»: the engine (api/manauto, manint_auto.rs, the bytes of `mzlab-cli peak table --auto`) finds every peak of the SIM/MRM
 * traces of the files shown and puts the peaks at the same time in different files into one group; each becomes a record (`grp` = the group's mean apex, `org` = auto |
 * unmatched, the engine's baseline line as two manual anchors) in one undoable step. The areas are the table's (api/manint), the labels the usual ones. Windows that overlap an
 * integration already there are left out and counted; the per-file log of the peaks found goes under the card and every number the engine used in the notice.
 * @param {Bag} p @param {Bag} [extra] engine numbers over the dialog's (`rt_tol_min`: how close two apexes are to be one peak, min) */
export async function runFiles(p, extra = {}) {
  if (!guardInt(p)) return;
  const a = p._a; if (!a || !a.sr || !ESP.mrm(p)) return;
  const shown = a.sr.filter((/** @type {Bag} */ s) => !isHid(p, s) && !hrTrace(s));
  const ks = /** @type {number[]} */ ([...new Set(shown.map((/** @type {Bag} */ s) => s.k))]).sort((x, y) => x - y);
  if (ks.length < 2) { nearMsg(T("canali.manint.auto.few")); return; }
  // manauto addresses a sample by its position in ks. Check the same sources
  // after both awaits, before resolving a transition or allocating record IDs.
  const files = E.files, sources = ks.map(k => ({ k, file: files[k], hash: files[k]?.sha256 }));
  const open = () => E.panels.some((/** @type {Bag} */ panel) => panel === p);      // a closed panel needs no notice
  const current = () => files === E.files && open() &&
    sources.every(({ k, file, hash }) => file && !file.gone && files[k] === file && file.sha256 === hash);
  if (!current()) return;
  const pk = engineParams(PK), q = { half: pk.lrHalf, valley: pk.lrValley, sn: pk.lrSn, split: pk.lrSplit ? "valley" : "drop", ...(pk.gates || {}), ...extra };
  let r, bad = ""; try { const res = await fetch(`api/manauto?k=${ks.join(",")}&p=${encodeURIComponent(JSON.stringify(q))}`), txt = await res.text(); if (res.ok) r = JSON.parse(txt); else bad = engErr(txt); } catch (_) { r = null; }
  if (!current()) return open() ? dropped() : undefined;
  if (!r) { nearMsg(bad || T("int.autoOff")); return; }
  const lists = await Promise.all(ks.map(k => getMrm(k))).catch(error => {
    if (!current()) return null;
    throw error;
  });
  if (!lists || !current()) return open() ? dropped() : undefined;
  const trace = (/** @type {number} */ file, /** @type {number} */ tr) => { const k = ks[file], id = lists[file][tr] && lists[file][tr].id; return shown.find((/** @type {Bag} */ s) => s.k === k && s.key === `m|${k}|${id}`); };
  /** @type {Bag[]} */ const staged = [];
  for (const w of r.windows) {
    const s = trace(w.file, w.tr); if (!s) continue;
    const it = intRec(p, s, w.a, w.b); it.snap = { a: "man", b: "man" }; it.my = { a: w.line[1], b: w.line[3] }; snapBase(s, it);
    it.grp = w.grp; it.org = w.origin; it.sn = w.sn; it.found = shapeOf(it);
    const why = missed(w); if (why) it.gate = { state: w.state, checks: w.shape_checks, why, rt: `${I18N.num(w.a, 2)}–${I18N.num(w.b, 2)}` };
    staged.push(it);
  }
  const {add, skip, note} = eligible(p, staged);
  if (!add.length) return;
  pushIh(p); p.ints.push(...add);
  const log = /** @type {Bag[]} */ (r.log).map(l => ({ s: trace(l.file, l.tr), peaks: l.peaks, split: l.split || [] })).filter(l => l.s).map(l => {
    const f = E.files[l.s.k], c = l.s.name;
    const min = (/** @type {number[]} */ v) => v.map(x => +x.toFixed(2)).join(", ");
    return !l.peaks.length ? T("canali.manint.log.none", { f: f.label, c })
      : T("canali.manint.log.line", { f: f.label, c, n: l.peaks.length, rt: min(l.peaks) }) + (l.split.length ? T("canali.manint.log.split", { rt: min(l.split) }) : ""); });
  const grp = new Set(add.map(it => it.key.replace(/^m\|\d+\|/, "") + "|" + it.grp)).size, un = add.filter(it => it.org === "unmatched").length;
  let msg = T("canali.manint.auto.done", { n: add.length, f: ks.length, g: grp, u: un, tol: I18N.num(r.tol, 2), v: pk.lrValley, sn: pk.lrSn,
    sm: pk.lrHalf ? T("canali.manint.auto.sm", { w: 2 * pk.lrHalf + 1 }) : T("int.lrAll.auto").replace(/^ \(|\)$/g, ""), split: T(pk.lrSplit ? "pk.split.1" : "pk.split.0") }) + (skip ? ". " + T("canali.manint.auto.skip", { n: skip }) : "")
    + (note ? ". " + note : "") + forcedTail(add.filter(it => it.gate).map(it => { const s = shown.find((/** @type {Bag} */ q) => q.key === it.key); return T("int.gate.peak", { rt: `${s ? E.files[s.k].label + " · " + s.name + " · " : ""}${it.gate.rt}`, why: it.gate.why }); }));
  const part = /** @type {Bag[]} */ (r.partial || []).map(x => E.files[ks[x.file]].label).join(", ");
  if (part) msg += ". " + T("canali.manint.auto.partial", { files: part });
  draw(p); uiSave();
  if (!G.MANINT) await loadScript("m:integrazioni-manuali.js");
  if (!current()) return;
  G.MANINT.report(msg, log); await G.MANINT.now();
  if (current()) nearMsg(msg);
}

G.INTTUTTI = { run, runFiles, engineParams, recalculateLr };
