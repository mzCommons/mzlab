// @ts-strict
// @ts-noany
// Integration history for the Data view. The host supplies completed engine
// records, a data fingerprint and picchi.js's intClash. It commits returned
// records in one undo step. No trace, panel or engine call belongs in a snapshot.
/** @typedef {Record<string, any>} Bag */
/** @typedef {(panel: Bag, key: string, a: number, b: number, skip?: Bag) => unknown} Clash */

const controls = ["a", "b", "base", "bl", "bm", "snap", "my", "zero", "lvl", "st", "splits", "nz"];
const traceKeys = new Set(["x", "y", "ys", "yraw"]);
/** @param {Bag} it */
const valid = it => !!it && Number.isSafeInteger(it.id) && Number.isSafeInteger(it.k) &&
  typeof it.key === "string" && !!it.key && typeof it.ion === "string" && !it.fol && !it.none &&
  Number.isFinite(it.a) && Number.isFinite(it.b) && it.a < it.b;
/** @param {Bag} a @param {Bag} b */
const sameTrace = (a, b) => a.k === b.k && a.key === b.key && a.ion === b.ion;
/** @param {Bag} it */
const forced = it => !!it.click?.forced || it.gate?.state === "forced";
/** @param {Bag} it @param {string} route */
function automatic(it, route) {
  if (!valid(it) || it.wait || it.zero || !Number.isFinite(it.area) || Object.hasOwn(it, "peakHistory")) return false;
  switch (route) {
    case "lr": return !!it.auto;
    case "hr": return Array.isArray(it.base) && it.base.length === 4;
    case "files": return it.org === "auto" || it.org === "unmatched";
    case "click": return !!it.click;
    default: return false;
  }
}

// JSON is the notebook and undo wire format. Reject pending NaNs, sparse
// arrays and non-JSON data before cloning so a save cannot change the result.
/** @param {any} value @param {Set<object>} [path] @returns {boolean} */
function portable(value, path = new Set()) {
  if (typeof value === "number") return Number.isFinite(value) && !Object.is(value, -0);
  if (value === null || typeof value === "string" || typeof value === "boolean") return true;
  if (typeof value !== "object" || path.has(value)) return false;
  const array = Array.isArray(value);
  if (!array && Object.getPrototypeOf(value) !== Object.prototype && Object.getPrototypeOf(value) !== null) return false;
  const keys = Object.keys(value);
  if (array && (keys.length !== value.length || keys.some((k, i) => k !== String(i)))) return false;
  if (Reflect.ownKeys(value).length !== keys.length + Number(array)) return false;
  path.add(value);
  const ok = keys.every(k => !(traceKeys.has(k) && Array.isArray(value[k])) && portable(value[k], path));
  path.delete(value);
  return ok;
}

/** @param {Bag} value */
function copy(value) {
  if (!portable(value)) throw new TypeError("Invalid integration snapshot");
  return structuredClone(value);
}

/** @param {Bag} value */
function freeze(value) {
  for (const child of Object.values(value)) if (child && typeof child === "object") freeze(child);
  return Object.freeze(value);
}

/** @param {Bag} record @param {Bag} history */
function attach(record, history) {
  return { ...record, peakHistory: freeze(history) };
}

/** @param {string} action @param {Bag} details */
const event = (action, details) => ({ action, at: new Date().toISOString(), details: copy(details) });

/** What sets the area of a window: its ends, its line and its splits. "Integrate all files" keeps it (`found`), so a later change by the user shows.
 * @param {Bag} it */
export const shapeOf = it => JSON.stringify([it.a, it.b, it.bm, it.bl ?? null, it.splits?.length ? it.splits : null]);
/** Changed by the user since then: the row says Drawn, no longer Automatic. A peak with no counterpart keeps that word: the calibration leaves it out by it. @param {Bag} it */
export const edited = it => it.org === "auto" && !!it.found && it.found !== shapeOf(it);

/** Only for a newly inserted automatic result, once its baseline and area are final.
 * Metadata comes from the caller (engine/version, resolved method, sample indices,
 * search window, noise definition, units and any evidence absent from the record).
 * @param {Bag} it @param {string} route @param {string} source @param {Bag} [metadata] */
export function captureAuto(it, route, source, metadata = {}) {
  if (!automatic(it, route) || typeof source !== "string" || !source.trim()) throw new TypeError("Unknown automatic origin");
  return attach(it, { version: 1, source, route, original: copy(it), metadata: copy(metadata), revisions: [event("auto", {})] });
}

/** Attach a completed lr_auto_integrate result to a new window before the
 * first redraw. The live plot will measure its own area asynchronously.
 * A missing fingerprint or incomplete reply leaves the ordinary window intact.
 * @param {Bag} it @param {Bag} peak @param {string} source @param {Bag} metadata */
export function captureLr(it, peak, source, metadata) {
  if (!source || !/^[a-f0-9]{64}$/i.test(source) || !Number.isSafeInteger(peak.lo) || !Number.isSafeInteger(peak.hi)) return;
  // The positive area stays in it.auto.area. Only the engine knows the signed area.
  const result = { ...it, area: peak.area_signed, below: peak.below, rt: peak.rt, height: peak.height };
  const info = { ...metadata, indices: [peak.lo, peak.hi], state: peak.state, checks: peak.shape_checks ?? [] };
  if (!automatic(result, "lr") || !portable(result) || !portable(info)) return;
  it.peakHistory = captureAuto(result, "lr", source, info).peakHistory;
}

/** @param {Bag} it @param {string} source @returns {Bag | null} */
function historyOf(it, source) {
  const h = it.peakHistory, o = h?.original;
  if (!valid(it) || h?.version !== 1 || typeof source !== "string" || !source.trim() || h.source !== source ||
      !automatic(o, h.route) || !sameTrace(o, it) || o.id !== it.id || !Array.isArray(h.revisions) ||
      h.revisions[0]?.action !== "auto" || !portable(h)) return null;
  return freeze(h); // Undo and reopening materialize writable objects from JSON.
}

/** @param {Bag} it @param {string} source @returns {Bag | null} */
export function originalOf(it, source) {
  return historyOf(it, source)?.original ?? null;
}

/** The complete edited window comes from the host. Keep org and grp on
 * multi-file records: removing org would turn one into a follower template.
 * @param {Bag} before @param {Bag} draft @param {string} source @param {Bag} [details] */
export function commitEdit(before, draft, source, details = {}) {
  if (!valid(before) || !valid(draft) || before.id !== draft.id || !sameTrace(before, draft) ||
      draft.wait || !Number.isFinite(draft.area) || !source.trim()) throw new TypeError("Invalid integration edit");
  const { peakHistory: previous, ...prior } = before;
  const h = historyOf(before, source);
  if (!h && previous && (previous.version !== 1 || previous.source !== source || previous.original !== null ||
      !Array.isArray(previous.revisions) || !portable(previous))) throw new TypeError("Invalid integration history");
  const history = h || previous || { version: 1, source, original: null, legacy: copy(prior), revisions: [] };
  const { peakHistory, ...record } = draft;
  for (const key of ["org", "grp"]) if (Object.hasOwn(before, key)) record[key] = before[key];
  for (const key of ["auto", "click", "gate", "sn"]) delete record[key];
  const revision = { ...event("manual", details), result: copy(record) };
  return attach(record, { ...history, revisions: [...history.revisions, revision] });
}

/** Protect explicit edits and in-place changes to handles or per-file noise regions.
 * @param {Bag} it @param {string} source */
export function protectedPeak(it, source) {
  const h = historyOf(it, source);
  if (!h || forced(it) || forced(h.original)) return true;
  const last = h.revisions.at(-1);
  if (!["auto", "restore", "recalculate"].includes(last?.action)) return true;
  const reference = last.action === "recalculate" ? last.result : h.original;
  return !reference || controls.some(k => JSON.stringify(it[k]) !== JSON.stringify(reference[k]));
}

/** @param {Bag} p @param {Bag} it @param {Bag} candidate @param {Bag} history
 * @param {string} action @param {Clash} intClash @param {Bag} details */
function replace(p, it, candidate, history, action, intClash, details) {
  if (!p.ints.includes(it) || p.ints.some((/** @type {Bag} */ x) => x !== it && x.id === it.id)) return { status: "stale" };
  if (intClash(p, candidate.key, candidate.a, candidate.b, it)) return { status: "clash" };
  /** @type {Bag} */ const next = { ...candidate, id: it.id };
  // Sample names are annotations, independent of the measured result.
  for (const key of ["nm", "fn"]) {
    if (Object.hasOwn(it, key)) next[key] = it[key];
    else delete next[key];
  }
  const revision = { ...event(action, details), ...(action === "recalculate" && { result: copy(next) }) };
  const record = attach(copy(next), { ...history, revisions: [...history.revisions, revision] });
  return { status: "ok", record };
}

/** @param {Bag} p @param {Bag} it @param {string} source @param {Clash} intClash @param {Bag} [details] */
export function restoreAuto(p, it, source, intClash, details = {}) {
  const h = historyOf(it, source);
  if (!h) return { status: "unavailable" };
  return replace(p, it, h.original, h, "restore", intClash, details);
}

/** The engine supplies all matches for one peak. Never choose by RT.
 * @param {Bag} p @param {Bag} it @param {Bag[]} matches @param {string} source @param {Clash} intClash @param {Bag} [details] */
export function recalculate(p, it, matches, source, intClash, details = {}) {
  const h = historyOf(it, source);
  if (!h || protectedPeak(it, source)) return { status: "protected" };
  if (matches.length !== 1) return { status: matches.length ? "ambiguous" : "missing" };
  const candidate = matches[0];
  if (!automatic(candidate, h.route) || !sameTrace(candidate, it) || !portable(candidate) || forced(candidate)) return { status: "review" };
  if (isExcluded(p, candidate, source, intClash)) return { status: "excluded" };
  return replace(p, it, candidate, h, "recalculate", intClash, details);
}

/** Save outside p.ints so excluded peaks never become visible rows.
 * @param {Bag} it @param {string} source @param {Bag} [details] */
export function exclusion(it, source, details = {}) {
  const o = originalOf(it, source);
  if (!valid(it) || !source.trim() || (it.peakHistory && it.peakHistory.source !== source)) throw new TypeError("Invalid exclusion");
  const win = (/** @type {Bag} */ r) => ({ id: r.id, k: r.k, key: r.key, ion: r.ion, a: r.a, b: r.b });
  return { ...event("exclude", details), source, windows: [win(it), ...(o ? [win(o)] : [])] };
}

/** @param {Bag} p @param {Bag} candidate @param {string} source @param {Clash} intClash */
export function isExcluded(p, candidate, source, intClash) {
  return (p.intExclusions || []).some((/** @type {Bag} */ e) => e.source === source &&
    !!intClash({ ints: e.windows.filter((/** @type {Bag} */ w) => sameTrace(w, candidate)) }, candidate.key, candidate.a, candidate.b));
}

if (typeof window !== "undefined") {
  /** @type {any} */ (window).INTORIGINAL = { captureAuto, commitEdit, originalOf, protectedPeak, restoreAuto, recalculate, exclusion, isExcluded };
}
