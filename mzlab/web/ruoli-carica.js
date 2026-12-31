// @ts-strict
"use strict";
// Roles and times in the loading table (`samples/1`, the Rust of mzlab-core). The proposals from the file names (`propose`) come from the engine through `api/samples/<op>`;
// nothing is decided here. The time is optional and written in the table: the files open as soon as they are read, and the table writes through to them (OPENNOW).
// An entry of ST.files keeps `type` (the base type the other routes know: sample | blank | standard) and, for this table, `role` (samples/1 `kind`), `prop` (the proposal was asked), `ed` (the student chose the role: a late proposal does not overwrite it), `gR` / `gT` (role / time from a proposal, untouched: yellow `guess` cells). The time `f.time` is in minutes. A sample at time 0 is the t0 (no role of its own); the time of a dark is negative (minutes before the time zero).
// The cells are in ruoli-celle.js (it adds its functions to RUOLI).
const RUOLI = /** @type {any} */ ((() => {
  /** @type {(k: string, p?: any) => string} */
  const t = (k, p) => I18N.t(k, p);
  const OPTS = ["sample", "blank", "dark", "infusion", "std", "qc"];
  const MENU = ["sample", "t0", "blank", "dark", "infusion", "std", "qc"];      // the roles a person picks: a time zero is written as a sample at 0
  const BASE = /** @type {Record<string, string>} */ ({ sample: "sample", blank: "blank", dark: "sample", infusion: "sample", std: "standard", qc: "sample" });
  const TIMED = new Set(["sample", "dark"]);        // roles with a time to write
  const eh = (/** @type {any} */ s) => EH(s == null ? "" : s);
  const post = (/** @type {string} */ op, /** @type {any} */ body) => fetch("api/samples/" + op, { method: "POST", body: JSON.stringify(body) }).then(r => r.json());

  /** the value of the role select of an entry: sample, blank, dark, infusion, std, qc (the old `t0` is a sample) */
  const val = (/** @type {Voce} */ f) => f.role === "calibration" ? "std" : f.role === "t0" ? "sample" : f.role || (f.type === "standard" ? "std" : f.type || "sample");
  const roleOf = val;
  /** the option of the menu for an entry (a row of the table or an open file) */
  const shown = (/** @type {any} */ f) => val(f) === "sample" && f.time === 0 ? "t0" : val(f);
  const timed = (/** @type {Voce} */ f) => TIMED.has(roleOf(f));
  const label = (/** @type {string} */ v) => t(`load.role.${v}`);
  const cellLabel = (/** @type {Voce} */ f, /** @type {string} */ col) => t("load.cell.of", { f: f.name, col });

  /** the role `v` for an entry (the student's choice or a proposal); the time follows the role */
  function setRole(/** @type {Voce} */ f, /** @type {string} */ v) {
    // the option of the select says «standard» (the value the rest of the program knows); `t0` = a sample at 0
    const was = roleOf(f), r = v === "standard" ? "std" : v === "t0" ? "sample" : v;
    f.role = r; f.type = BASE[r] || "sample";
    // a role without a time keeps the one it had: back to «sample», the time is there again
    if (TIMED.has(was) && !TIMED.has(r)) f.kept = f.time;
    if (v === "t0") f.time = 0;
    else if (r === "sample" && f.time === 0) f.time = null;      // no longer the time zero
    else if (r === "sample" && !TIMED.has(was) && f.time == null && (f.kept ?? -1) > 0) f.time = f.kept ?? null;
    else if (!TIMED.has(r)) f.time = null;
    else if (r === "dark") f.time = darkTime(f.time ?? null);
    else if (was === "dark" && f.time != null && f.time < 0) f.time = null;
  }

  /** a role or a time (minutes) chosen on another page (Flow), written as an edit of the row of the table: one step to undo. False without a row
   * @param {string} name @param {{ role?: string, time?: number | null }} what */
  function edit(name, what) {
    const f = /** @type {any} */ (ST.files.find((/** @type {Voce} */ x) => x.name === name));
    if (!f) return false;
    if (what.role) { f.ed = 1; f.gR = false; setRole(f, what.role); }
    if (what.time !== undefined) { f.time = what.time; f.gT = false; f.tc = 1; }
    OPENNOW.edit(f); sortFiles(); renderFiles();
    return true;
  }

  let busy = 0;   // proposals under way (the tests wait for 0)
  /** proposals from the names for the entries not asked yet; true when something changed */
  async function propose(/** @type {() => Voce[]} */ get) {
    // the list is rebuilt while the answer travels: entries are looked up again by name
    const all = get(), todo = all.filter(f => !f.prop);
    if (!todo.length) return false;
    const fresh = new Set(todo.map(f => f.name));
    todo.forEach(f => { f.prop = 1; });
    let doc;
    busy++;
    try { doc = await post("propose_explained", { files: all.map(f => ({ name: f.name, sha256: "", kind: f.kind || "" })) }); } catch (_) { return false; } finally { busy--; }
    let changed = false;
    // `propose_explained` wraps the samples/1 table: its `samples` beside the `positions` read in each name
    for (const [i, c] of (doc?.samples?.samples || []).entries()) {
      const f = get().find(x => x.name === c.file);
      if (f && byName(f, c, fresh.has(f.name))) changed = true;
      // the series (the experiment) is read from all the names, so a row already listed gets it too, whatever its role
      if (f && c.series && !(/** @type {any} */ (f)).sed && /** @type {any} */ (f).ser !== c.series) { /** @type {any} */ (f).ser = c.series; changed = true; }
      // the matrix and the replicate written in the name, as `sample table` gives them
      if (f && readOfName(f, c.matrix || undefined, doc.positions?.[i]?.some((/** @type {any} */ q) => q.field === "replicate") ? c.replicate : undefined)) changed = true;
      if (!f || f.ed) continue;
      // the whole list is asked, because a series is read from all its names: an older row only takes a time it did not have
      if (!fresh.has(f.name) && (f.time != null || (/** @type {any} */ (f)).tc || roleOf(f) !== "sample" || c.time_min == null || !["sample", "t0"].includes(c.kind))) continue;
      const r = c.kind === "calibration" ? "std" : c.kind === "t0" ? "sample" : c.kind;
      setRole(f, r); f.gR = true;
      if (TIMED.has(r) && c.time_min != null) { f.time = r === "dark" ? darkTime(c.time_min) : c.time_min; f.gT = true; }
      changed = true;
    }
    if (moved.size) OPENNOW.idle().then(() => toOpen(get()));
    return changed;
  }
  function readOfName(/** @type {any} */ f, /** @type {string | undefined} */ mtx, /** @type {number | undefined} */ nrep) {
    if (f.mtx === mtx && f.nrep === nrep) return false;
    f.mtx = mtx;
    f.nrep = nrep;
    return true;
  }
  // A concentration read from one name follows its series, known once all its names are here (Cal1_10ppb, Cal2_50ppb: 10 and 50, not 1.1 and 2.5). Only a
  // value nobody edited moves: `read` = the mg/L last written from the name; `moved` = what the open files still have to take ({ was, now } in mg/L).
  const read = /** @type {Map<string, number>} */ (new Map()), moved = /** @type {Map<string, { was: number, now: number }>} */ (new Map());
  const near = (/** @type {number} */ a, /** @type {number} */ b) => Math.abs(a - b) <= 1e-5 * Math.abs(b);
  const mgL = (/** @type {any} */ v, /** @type {any} */ unit) => v == null ? NaN : v * (concFactor(unit) ?? NaN);
  function byName(/** @type {any} */ f, /** @type {any} */ c, /** @type {boolean} */ first) {
    if (!f.gC || c.concentration == null) return false;
    const cur = f.conc == null && f.alt ? mgL(f.alt[0], f.alt[1]) : mgL(f.conc, CU[ST.unit][0]), now = c.concentration_unit ? mgL(c.concentration, c.concentration_unit) : cur;
    if (first) read.set(f.name, cur);
    const was = read.get(f.name);
    if (was == null || !(now >= 0) || !near(cur, was) || near(now, was)) return false;
    read.set(f.name, now); moved.set(f.name, { was, now }); rowConc(f, now, "mg/L");
    return true;
  }
  /** once the files are open, the ones that still hold the value of the name alone take the one of the series */
  function toOpen(/** @type {any[]} */ rows) {
    const open = SAMPLES.files().filter((/** @type {any} */ g) => { const m = moved.get(g.file); return m && near(mgL(g.conc, g.cunit), m.was); });
    const es = open.map((/** @type {any} */ g) => { const now = moved.get(g.file)?.now ?? 0, conc = inTableUnit(now, "mg/L"); return { file: g.file, conc: conc ?? now, cunit: conc == null ? "mg/L" : CU[ST.unit][0] }; });
    moved.clear();
    if (!es.length) return;
    SAMPLES.apply(es);
    for (const e of es) { const f = rows.find(x => x.name === e.file); if (f) rowConc(f, e.conc, e.cunit); }
    sortFiles(); renderFiles();
  }
  /** the roles and times of the table go to the files just opened (SAMPLES.apply is the only writer) */
  function commit(/** @type {Voce[]} */ F) {
    SAMPLES.apply(F.filter(f => f.use).map(f => { const r = roleOf(f), e = /** @type {any} */ ({ file: f.name, role: r, series: /** @type {any} */ (f).ser, sed: /** @type {any} */ (f).sed, matrix: /** @type {any} */ (f).mtx, nrep: /** @type {any} */ (f).nrep }), open = E.files.find((/** @type {FileAperto} */ g) => g.file.split("#")[0] === f.name);
      if (TIMED.has(r) && (open?.time ?? null) !== (f.time ?? null)) { e.time = f.time ?? null; e.tconf = true; } return e; }), true);
  }
  /** Repaints and proposals for a table fed by many merges. `soon()` asks one repaint per animation frame (a hidden tab has no frame: `flush()` paints it); `flush(force)` paints now and asks
   *  the proposals once for every entry merged since (only when something was merged, unless `force`). `raf`/`caf` default to FRAME.next/FRAME.cancel. The table of a loading repaints per frame and asks the proposals once when the loading flushes; a merge outside a loading flushes at once.
   *  After a repaint that cost c ms the next one of `soon()` waits GAP×c: a big table (200 rows ≈ 30 ms) then takes at most about a ninth of the main thread while files arrive, a small one still repaints every frame. `now` is the clock (tests). */
  const GAP = 8;
  function coalesce(/** @type {() => void} */ paint, /** @type {() => unknown} */ propose, /** @type {any} */ raf, /** @type {any} */ caf, /** @type {() => number} */ now = () => performance.now()) {
    const ask = raf || ((/** @type {() => void} */ f) => FRAME.next(f)), drop = caf || ((/** @type {any} */ h) => FRAME.cancel(h));
    let h = /** @type {any} */ (null), tm = /** @type {any} */ (null), dirty = false, next = 0;
    const run = () => { h = null; const t0 = now(); paint(); const t1 = now(); next = t1 + GAP * (t1 - t0); };
    return {
      soon() { dirty = true; if (h != null || tm != null) return; const w = next - now(); if (w > 0) tm = setTimeout(() => { tm = null; h = ask(run); }, w); else h = ask(run); },
      flush(/** @type {boolean} */ force = false) {
        if (h != null) { drop(h); h = null; }
        if (tm != null) { clearTimeout(tm); tm = null; }
        if (!dirty && !force) return undefined;
        dirty = false; paint();
        return propose();
      },
    };
  }
  return { commit, coalesce, t, eh, post, OPTS, MENU, shown, BASE, TIMED, val, roleOf, timed, label, cellLabel, setRole, edit, propose, busy: () => busy };
})());
