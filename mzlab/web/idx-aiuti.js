// @ts-check
// The helper workers of one index build (idx-worker.js): they decode the arrays of the spectra (base64 + zlib) while the builder reads the file, then put in order
// the rounds of peaks of the index (`rounds`: mzidx/rounds.rs).
// The builder's courier (crates/mzlab-wasm/src/courier.rs) calls send(seq, job, bound) and take(seq) synchronously; each job has a slot, a
// SharedArrayBuffer [state, job bytes, answer bytes, -, data...] shared with the helper, which answers in place and wakes the builder with
// Atomics.notify. Only with cross-origin isolation (capacita.js «indiceParallelo»); without it the builder decodes alone, with the same bytes.

const HEAD = 16;
// a helper that does not answer in this time is given up: the builder decodes everything from then on
const WAIT_MS = 20000;
// a helper not ready in this time is not used
const READY_MS = 15000;

/** `n` helper workers told `msg`, once they answer that they are ready (those that do not, or not in time, are ended). @param {number} n @param {object} msg */
export async function avvia(n, msg) {
  const url = new URL("./idx-aiuto.js", import.meta.url);
  /** @type {Promise<Worker | null>[]} */ const starting = [];
  for (let i = 0; i < n; i++) {
    try {
      const w = new Worker(url, { type: "module" });
      starting.push(new Promise(res => {
        const t = setTimeout(() => { w.terminate(); res(null); }, READY_MS);
        w.onmessage = e => { clearTimeout(t); if (e.data && e.data.ok) res(w); else { w.terminate(); res(null); } };
        w.onerror = () => { clearTimeout(t); w.terminate(); res(null); };
      }));
      w.postMessage(msg);
    } catch (_) { break; }
  }
  return /** @type {Worker[]} */ ((await Promise.all(starting)).filter(Boolean));
}

/**
 * Starts `n` helpers (n > 0) with the engine's compiled module (or null: each compiles it) and resolves once they are ready.
 * @param {number} n
 * @param {WebAssembly.Module | null} module
 */
export async function creaAiuti(n, module) {
  const workers = await avvia(n, { op: "module", module });
  let dead = workers.length === 0, rounds = 0;
  /** the two calls of the builder for the jobs `op`, at most `window` of them out @param {string} op @param {number} window */
  const line = (op, window) => {
    /** @type {Array<{ sab: SharedArrayBuffer, i32: Int32Array, u8: Uint8Array } | undefined>} */ const slots = [];
    return {
      window,
      /** @type {(seq: number, job: Uint8Array, bound: number) => boolean} */
      send(seq, job, bound) {
        if (dead) return false;
        const i = seq % window, need = HEAD + Math.max(job.length, bound);
        let s = slots[i];
        if (!s || s.sab.byteLength < need) {
          const sab = new SharedArrayBuffer(Math.ceil(need * 1.25 / 4096) * 4096);
          s = slots[i] = { sab, i32: new Int32Array(sab, 0, 4), u8: new Uint8Array(sab) };
        }
        s.u8.set(job, HEAD);
        Atomics.store(s.i32, 1, job.length);
        Atomics.store(s.i32, 0, 0);
        workers[seq % workers.length].postMessage({ op, sab: s.sab });
        return true;
      },
      /** @type {(seq: number) => Uint8Array | undefined} */
      take(seq) {
        const s = slots[seq % window];
        if (!s) return undefined;
        while (Atomics.load(s.i32, 0) === 0) {
          if (dead || Atomics.wait(s.i32, 0, 0, WAIT_MS) === "timed-out") { dead = true; return undefined; }
        }
        if (Atomics.load(s.i32, 0) !== 1) return undefined;
        if (op === "round") rounds++;
        return new Uint8Array(s.sab, HEAD, Atomics.load(s.i32, 2));
      },
    };
  };
  return {
    // four jobs out per helper keep them busy while the builder waits for the oldest
    ...line("job", 4 * workers.length),
    // the rounds of the index, tens of MB each: one for each helper
    rounds: line("round", workers.length),
    // the helpers themselves, for the scans decoded ahead (idx-scansioni.js)
    workers,
    /** ends the helpers; returns the rounds they ordered */
    chiudi() { dead = true; for (const w of workers) w.terminate(); return rounds; },
  };
}

// The first TIC of an mzML that the index builder is about to read: the MS1 rt/tic of the scan table that `prepare_upload` made (the eight inputs of
// `build_mzidx`), as the page draws it before the index exists. Used by idx-worker.js, which prepares the table itself.
/**
 * @param {Uint8Array[]|null|undefined} inputs the eight inputs of the builder (levels, polarities, rt, tic, ...)
 * @param {(k: number) => { buf: ArrayBuffer, child: ArrayBuffer | null } | undefined} [readApex] physical row of the first highest MS1, before filtering: its scan and the first MS2 of it
 * @returns {{ rt: number[], tic: number[], y: number[], apex?: { rt: number, k: number, buf: ArrayBuffer, child: ArrayBuffer | null } }|null}
 */
export function earlyTicInputs(inputs, readApex) {
  if (!inputs || !inputs[2] || !inputs[3]) return null;
  const lv = inputs[0] ? new Uint8Array(inputs[0].buffer, inputs[0].byteOffset, inputs[0].byteLength) : null;
  const ra = new Float64Array(inputs[2].buffer, inputs[2].byteOffset, inputs[2].byteLength / 8);
  const ta = new Float64Array(inputs[3].buffer, inputs[3].byteOffset, inputs[3].byteLength / 8);
  if (!lv || !lv.some(x => x === 1)) return { rt: Array.from(ra), tic: Array.from(ta), y: Array.from(ta) };
  const rt = [], tic = [];
  let best = -1;
  for (let i = 0; i < lv.length; i++) if (lv[i] === 1) {
    rt.push(ra[i]); tic.push(ta[i]);
    if (best < 0 || ta[i] > ta[best]) best = i;
  }
  if (readApex && rt.length > 1 && Number.isFinite(ra[best]) && Number.isFinite(ta[best]) && ta[best] > 0) {
    const got = readApex(best);
    if (got?.buf.byteLength) return { rt, tic, y: tic, apex: { rt: ra[best], k: best, ...got } };
  }
  return { rt, tic, y: tic };
}
