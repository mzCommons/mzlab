// The alignment step of the pool of feat-worker.js (both sides). The gap filling of a series is its longest part and reads one file at a time, so it is
// shared: the worker that aligns leaves the table before the filling, every free worker finds the cells of whole files, the first applies them in file
// order. The bytes of the table are those of one worker (`align_series_begin`, `align_fill_cells`, `AlignHeld.finish` of the .wasm).

/** `pool.align`. `helpers()`: how many workers beside the one of the job may fill (0 = the whole step in one call)
 * @param {{ submit: any, call: any, copy: any, budget: () => number, weak: WeakMap<Uint8Array, Uint8Array>, opts: any, helpers: () => number }} pool */
export function alignOps({ submit, call, copy, budget, weak, opts, helpers }) {
  /** every file once, by the worker of the job and by the free ones @param {any} slot @param {Uint8Array} context @param {string[]} paths @param {(n: number) => void} step */
  async function fill(slot, context, paths, step) {
    const n = paths.length, cells = new Array(n), running = [];
    let next = 0, done = 0;
    const one = async (s, k) => { cells[k] = (await call(s, { op: "align_fill", context, k, path: paths[k] })).cells; step(++done); };
    const take = async s => { while (next < n) await one(s, next++); };
    for (let i = Math.min(helpers(), n - 1); i > 0; i--) {
      submit((s, load) => { if (next >= n) return null; const p = load("feat").then(() => take(s)); running.push(p); return p; }, undefined, [], true).catch(() => {});   // a helper that fails leaves its file to the loop below
    }
    try {
      await take(slot);
      await Promise.allSettled(running);
      for (let k = 0; k < n; k++) if (!cells[k]) await one(slot, k);
    } finally { next = n; }
    return cells;
  }
  return {
    // L4-L6: alignment and gap filling of the series. `stored`: .mzfeatf bytes in the order of `paths`. Resolves with the .mzfeat bytes.
    align(stored, paths, recipe, id, recycle) {
      return submit(async (slot, load) => {
        await load("feat");
        if (recycle) slot.recycle = true;
        const t0 = performance.now(), held = stored.map(b => weak.get(b) || null);
        let last = [0, 0];
        const tell = (d, t) => opts.onProgress?.({ phase: "align", done: d, total: t });
        const msg = { op: "align", files: copy(stored), paths, recipe, budgetMb: budget(), weak: held.some(Boolean) ? held : undefined, split: paths.length > 1 && helpers() > 0 };
        let r = await call(slot, msg, undefined, (d, t) => tell(...(last = [d, t])));   // the step: slabs and files of gap filling, at most once per 1 %
        if (r.context) {
          const cells = await fill(slot, r.context, paths, k => tell(last[0] + k, last[1]));
          r = await call(slot, { op: "align_finish", cells });
        }
        if (opts.onProgress) opts.onProgress({ phase: "align", done: 1, total: 1, ms: Math.round(performance.now() - t0), memMB: r.mem / 1048576 });
        return r.bytes;
      }, id, paths);
    },
  };
}

/** the side of a worker @param {{ mods: any, openAll: (paths: string[]) => Promise<any>, memSink: () => any, u8: (b: any) => Uint8Array }} worker */
export function alignHandlers({ mods, openAll, memSink, u8 }) {
  /** the alignment waiting for its cells */
  let held = /** @type {any} */ (null);
  const drop = () => { held?.free(); held = null; };
  return {
    async align(m) {
      drop();
      const f = await openAll(m.paths), out = memSink();
      try {
        const args = [m.files.map(u8), f.read, f.sizes, m.recipe, out.write, m.budgetMb || 0, m.samples || undefined, m.weak ? m.weak.map(w => (w ? u8(w) : null)) : undefined, (d, t) => self.postMessage({ id: m.id, progress: [d, t] })];
        if (m.split) held = mods.feat.align_series_begin(...args) || null; else mods.feat.align_series_to(...args);
        return held ? { context: held.context() } : { bytes: out.bytes() };
      } finally { f.close(); }
    },
    async align_fill(m) {
      const f = await openAll([m.path]);
      try { return { cells: mods.feat.align_fill_cells(m.context, m.k, f.read, f.sizes[0]) }; } finally { f.close(); }
    },
    async align_finish(m) {
      if (!held) throw new Error("error.featWorker");
      const out = memSink();
      try { held.finish(m.cells, out.write); return { bytes: out.bytes() }; } finally { drop(); }
    },
  };
}
