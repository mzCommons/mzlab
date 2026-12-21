// @ts-check
// Acquisition evidence is scoped to the original event, independent of the selected library row.
// Reuse the DDA and XIC caches. Keep only one event per open review surface.
import { ask } from "./ident-controlli.js";

/** Signed minutes from the engine's spectrum record. Library display names need not be unique.
 * @param {{hint?: string, drt?: number | null}} row */
export function retentionDelta(row) {
  return row.hint === "comparable" && row.drt != null && Number.isFinite(row.drt) ? row.drt : null;
}

/** @param {number} k @param {number} rt @param {number|string|null} parent @param {()=>boolean} current */
async function survey(k, rt, parent, current) {
  /** @param {number|string} sid */
  async function read(sid) {
    const s = await J(`api/scan?k=${k}&sid=${encodeURIComponent(sid)}` + HR.q());
    if (s?.level !== 1 || s.sid !== sid || !Number.isFinite(s.rt) || !s.mz?.length || s.mz.length !== s.y?.length) return null;
    return { sid, rt: s.rt, offsetMin: s.rt - rt, mz: s.mz, y: s.y };
  }
  if (parent != null) {
    const linked = await read(parent).catch(() => null);
    if (linked) return { ...linked, source: "parent" };
  }
  if (!current()) return null;
  const nearest = await J(`api/nearest_scan?k=${k}&rt=${rt}&level=1`);
  if (!current() || nearest?.sid == null || nearest.sid === parent) return null;
  const fallback = await read(nearest.sid);
  return fallback && { ...fallback, source: "nearest" };
}

/** @typedef {{f:any, sid?:number|string|null, avg?:unknown[], camp?:boolean, dia?:boolean}} EventQuery */
/** @param {EventQuery} q @param {()=>boolean} current */
async function readEvent({ f, sid }, current) {
  const k = f.k, d = await DDA.get(k), i = d.idx.get(sid);
  if (!current() || i == null || d.lev[i] !== 2 || !Number.isFinite(d.rt[i])) return null;
  const rt = d.rt[i], prec = d.prec[i], center = d.tgt[i], lo = d.lo[i], hi = d.hi[i];
  const bounds = Number.isFinite(lo) && Number.isFinite(hi) && lo < hi ? { lo, hi } : null;
  // Never substitute the typed search mass or the midpoint of the isolation window for a missing selected ion.
  const hasIon = Number.isFinite(prec) && prec > 0;
  const tol = hasIon ? HR.tolDa(f, prec, 1) ?? HR.prof(f, 1).tol : null;
  const [ms1, trace, checks] = await Promise.all([
    survey(k, rt, d.parent[i], current).catch(() => null),
    hasIon && tol > 0 ? getXic(k, prec, tol, 1).catch(() => null) : null,
    hasIon ? ask({ f, prec, rt }, HR.isHr(f, 2)) : null
  ]);
  const xic = trace?.rt?.length && trace.rt.length === trace.y?.length
    ? { mz: prec, toleranceDa: tol, rt: trace.rt, y: trace.y } : null;
  // rawchecks uses surveys in an RT interval. Even one usable survey is not necessarily the linked parent.
  const aggregate = checks && checks.n_purity > 0 && checks.purity != null ? {
    share: checks.purity, scans: checks.n_purity, chimeric: checks.n_chimeric,
    assumed: checks.window_assumed ?? null, low: checks.purity < 0.8
  } : null;
  return { sid, rt, precursor: hasIon ? prec : null, center: center ?? null, bounds, ms1, xic, aggregate };
}

/** One instance per view. Pass the acquired scan (never a candidate) and clear on close.
 * A superseded request cannot call the renderer. Missing evidence is reported as null. */
export function acquisitionContext() {
  /** @type {{file:any, key:string, pending:ReturnType<typeof readEvent>} | null} */
  let active = null;
  let generation = 0;
  function clear() { active = null; generation++; }
  /** @param {EventQuery} q @param {(value:Awaited<ReturnType<typeof readEvent>>)=>void} present */
  async function load(q, present) {
    const file = q?.f, k = file?.k, token = ++generation;
    const available = () => file && !file.gone && Number.isInteger(k) && E.files[k] === file;
    if (!available() || q.sid == null || q.avg?.length || q.camp || q.dia || file.acq?.includes("DIA")) {
      clear(); present(null); return;
    }
    const key = JSON.stringify([k, q.sid, HR.q(), HR.prof(file, 1).tol]);
    if (active?.file !== file || active.key !== key) {
      /** @returns {boolean} */
      const current = () => active === request && available();
      const request = { file, key, pending: readEvent(q, current).catch(() => null) };
      active = request;
    }
    const result = await active.pending;
    if (token !== generation || !available()) return;
    if (!result) active = null;
    present(result);
  }
  return { load, clear };
}
