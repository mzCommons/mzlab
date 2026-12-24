// @ts-check
// @ts-strict
// @ts-noany
"use strict";
// The network half of a library download (libreria-scarica.js has the rest): the pieces of one package, asked by the library worker. Node loads it in tests/test_libreria_scarica.py.
// - The bytes are counted as they arrive, so the bar moves inside a 4 MiB piece too.
// - A line that drops, or that gives no byte for `idle` ms, is asked again after `waits` and continues from the bytes already here (`Range`). Only waits without a new byte count.
// - One piece at a time on a slow line: a closed page then loses at most the piece in progress. `lanes` at a time once the line has shown `fast` bytes a second, where the pauses
//   between the pieces are the larger part (published site, 23 Dec 2026, 14.6 MB: 1.0 s one at a time, 0.3 s four at a time).
// The app does the same in Rust (crates/mzlab-desktop/src/download/transport.rs).
const LIBNET = (() => {
  const TRIES = 2, SET = { lanes: 4, fast: 2e6, idle: 20000, waits: [500, 1500, 4000, 8000] };      // the tests shorten the waits
  const err = /** @type {(key: string, params?: Record<string, unknown>) => LibErr} */ ((key, params) => Object.assign(new Error(key), { key, params: params || {} }));
  const sha256 = async (/** @type {Uint8Array<ArrayBuffer>} */ u8) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", u8))].map(x => x.toString(16).padStart(2, "0")).join("");
  const stopped = (/** @type {AbortSignal | undefined} */ s) => !!(s && s.aborted);
  // waits `ms`, or less when the user cancels
  const pause = (/** @type {number} */ ms, /** @type {AbortSignal | undefined} */ s) => new Promise(ok => { const t = setTimeout(end, ms); function end() { clearTimeout(t); if (s) s.removeEventListener("abort", end); ok(undefined); } if (s) s.addEventListener("abort", end); });

  // One request, from byte `at` of the piece on: fills `buf` and gives the bytes now in it. `here(n)` is called at each arrival.
  async function pull(/** @type {LibFetch} */ fetchFn, /** @type {string} */ url, /** @type {Uint8Array<ArrayBuffer>} */ buf, /** @type {number} */ at, /** @type {(n: number) => void} */ here, /** @type {AbortSignal | undefined} */ signal) {
    const ctl = new AbortController(), stop = () => ctl.abort(); let idle = setTimeout(stop, SET.idle);
    if (signal) signal.addEventListener("abort", stop);
    const alive = () => { clearTimeout(idle); idle = setTimeout(stop, SET.idle); };
    try {
      const res = await fetchFn(url, { cache: "no-store", signal: ctl.signal, ...(at ? { headers: { Range: `bytes=${at}-` } } : {}) });
      if (!res.ok) throw err("lib.dl.err.http", { status: res.status });
      if (at && !(res.status === 206 && (res.headers.get("content-range") || "").startsWith(`bytes ${at}-`))) at = 0;      // the server sent the whole piece again
      alive();
      const take = (/** @type {Uint8Array} */ b) => { if (at + b.length > buf.length) { at = buf.length + 1; return; } buf.set(b, at); at += b.length; here(at); };
      if (!res.body) { take(new Uint8Array(await res.arrayBuffer())); return at; }
      for (const r = res.body.getReader(); ;) { const x = await r.read(); if (x.done) return at; alive(); take(x.value); if (at > buf.length) { stop(); return at; } }
    } finally { clearTimeout(idle); if (signal) signal.removeEventListener("abort", stop); }
  }

  // One piece, checked (size and SHA-256); a wrong one is asked once more from its first byte.
  async function fetchPiece(/** @type {LibFetch} */ fetchFn, /** @type {string} */ url, /** @type {LibPiece} */ pc, /** @type {AbortSignal | undefined} */ signal, /** @type {(n: number, waiting?: boolean) => void} */ onBytes = () => {}) {
    const buf = new Uint8Array(pc.size); let at = 0, best = 0, waits = 0, wrong = 0;
    const here = (/** @type {number} */ n) => { at = n; onBytes(n); };
    for (;;) {
      /** @type {unknown} */ let lost = "short answer";
      try {
        const n = await pull(fetchFn, url, buf, at, here, signal);
        if (n >= pc.size) {
          if (n === pc.size && (await sha256(buf)) === pc.sha256) return buf;
          if (++wrong >= TRIES) throw err("lib.dl.err.hash", { what: pc.file });
          at = best = 0; onBytes(0); continue;
        }
        at = n;
      } catch (e_) {
        const e = /** @type {LibErr} */ (e_), busy = e.key === "lib.dl.err.http" && (Number(e.params.status) >= 500 || e.params.status === 429);      // a server too busy for now is a lost line
        if (stopped(signal)) throw err("lib.dl.err.cancelled");
        if (e.key && !busy) throw e;
        if (busy && waits >= SET.waits.length) throw e;
        lost = e.message || e;
      }
      if (at > best) { best = at; waits = 0; }
      if (waits >= SET.waits.length) throw err("lib.dl.err.offline", { detail: String(lost) });
      onBytes(at, true); await pause(SET.waits[waits++], signal);
      if (stopped(signal)) throw err("lib.dl.err.cancelled");
    }
  }

  // Every piece of `list`: `kept(i)` says that it is already here, `save(i, bytes)` keeps it. `onBytes(bytes, pieces done, waiting)` counts them all. After a failure no other piece
  // starts, and the ones on their way are finished and kept for the next try.
  async function fetchAll(/** @type {LibNetJob} */ o) {
    const got = o.list.map(() => 0), t0 = Date.now(); let next = 0, done = 0, came = 0; const /** @type {unknown[]} */ failed = [];
    const wait = new Set(), /** @type {Set<Promise<void>>} */ going = new Set();
    const say = () => o.onBytes(got.reduce((a, b) => a + b, 0), done, wait.size > 0 && wait.size === going.size);
    const lanes = () => { const ms = Date.now() - t0; return came > 262144 && came / Math.max(ms, 1) * 1000 >= SET.fast ? SET.lanes : 1; };
    const one = async (/** @type {number} */ i) => {
      const pc = o.list[i];
      if (!(await o.kept(i))) await o.save(i, await fetchPiece(o.fetchFn, o.base + pc.file, pc, o.signal, (n, waiting) => {
        if (waiting) wait.add(i); else wait.delete(i);
        came += Math.max(0, n - got[i]); got[i] = n; say(); start();
      }));
      got[i] = pc.size; done++; say();
    };
    const start = () => {
      while (!failed.length && !stopped(o.signal) && next < o.list.length && going.size < lanes()) {
        const i = next++, p = one(i).catch(e => { failed.push(e); }).finally(() => { wait.delete(i); going.delete(p); });
        going.add(p);
      }
    };
    say(); for (start(); going.size; start()) await Promise.race(going);
    if (failed.length) throw failed[0];
    if (stopped(o.signal)) throw err("lib.dl.err.cancelled");
  }
  return { fetchPiece, fetchAll, sha256, SET };
})();
if (typeof module !== "undefined") module.exports = LIBNET;
