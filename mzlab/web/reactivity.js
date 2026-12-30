// @ts-check
// Fukui indices of the structure of Draw (docs/agenti/reactivity.md): one lazy worker (reactivity-worker.js) on the site, the native engine in the app; the 3D gate runs first and refuses
// what it cannot take, the geometry is used as the user gave it. A newer request makes the one still running stale (its worker is stopped, its promise answers `stale`),
// `cancel` stops it for good, and the last answers are kept per (geometry, solvent, volume, charge, spin, method, version) so the same structure asks the engine once.

/** the method, charge and spin of the three single points: part of the cache key with the geometry and the engine version */
const METHOD = "GFN2-xTB|0|1";
const CACHE_MAX = 16;

/** @typedef {{ drawn?: string, molfile?: string }} Source */
/** @typedef {{ water: boolean, volume?: { step: number } }} ViewOptions */
/** @typedef {{ ok: true, text: string, cached: boolean } | { ok: false, key: string, params: Record<string, string> } | { stale: true }} Outcome */

/** @type {Map<string, string>} */ const cache = new Map();
let cacheVersion = "", volumeKey = "";
/** @type {Worker | null} */ let worker = null;
/** @type {{ id: number, done: (o: Outcome) => void } | null} */ let pending = null;
let counter = 0;

/** the module folder next to this script */
const base = () => new URL("./wasm-feat/", import.meta.url).href;

/** @param {string} key @param {string} text @param {ViewOptions} options */
function remember(key, text, options) {
  // Two signed fields can span a million grid points. Keep at most one such answer.
  if (options.volume) { cache.delete(volumeKey); volumeKey = key; }
  cache.delete(key);
  cache.set(key, text);
  while (cache.size > CACHE_MAX) cache.delete(/** @type {string} */ (cache.keys().next().value));
}

/** A running request ends with its worker; a worker at rest is kept for the next one. */
function stop() {
  if (!pending) return;
  if (worker) { worker.terminate(); worker = null; }
  pending.done({ stale: true }); pending = null;
}

/** @returns {Worker} */
function start() {
  const w = new Worker(new URL("reactivity-worker.js", import.meta.url), { type: "module" });
  w.onmessage = ev => {
    const m = ev.data;
    if (!pending || pending.id !== m.id) return;       // an answer of a request that is no longer the current one
    const p = pending;
    pending = null;
    if (!m.ok) { p.done({ ok: false, key: m.key, params: m.params || {} }); return; }
    if (m.version !== cacheVersion) { clearFukuiCache(); cacheVersion = m.version; }
    p.done({ ok: true, text: m.text, cached: false });
  };
  w.onerror = () => {
    if (pending) { pending.done({ ok: false, key: "error.featWorker", params: {} }); pending = null; }
    w.terminate();
    if (worker === w) worker = null;
  };
  return w;
}

/** The answer of the app's engine (`feat/grafo`) to a request body: a failure carries the engine's error key. @param {Record<string, unknown>} body */
async function rpc(body) {
  const host = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
  const r = await fetch(host + "rpc", { method: "POST", body: JSON.stringify({ op: "feat/grafo", ...body }) });
  const text = await r.text();
  if (r.status !== 200) {
    let j = null;
    try { j = JSON.parse(text); } catch (_) { /* a plain text */ }
    throw { key: (j && j.error_key) || "error.featFailed", params: (j && j.params) || {} };
  }
  return text;
}

/** @param {Source} source @param {ViewOptions} options */
async function nativeRun(source, options) {
  const gate = JSON.parse(await rpc({ kind: "fukui_gate", request: source }));
  return rpc({ kind: "fukui_view", request: { ...options, ...gate } });
}

/**
 * `fukui-view/1` (indices, density maps, 3D shape) of a flat drawing (`drawn`) or of a 3D molfile used as it is (`molfile`), or the key of the refusal
 * (`error.fukui.*`, `error.chem.*`). `stale`: a newer request or `cancel` came first.
 * @param {Source} source @param {{ water?: boolean, volume?: boolean }} [opts] @returns {Promise<Outcome>}
 */
export async function fukuiView(source, opts = {}) {
  const options = { water: !!opts.water, volume: opts.volume ? { step: 0.25 } : undefined };
  const key = JSON.stringify([METHOD, source, options]);
  stop();
  const hit = cache.get(key);
  if (hit !== undefined) { remember(key, hit, options); return { ok: true, text: hit, cached: true }; }
  if (/** @type {any} */ (window).MZLAB_DESKTOP) {
    const id = ++counter;
    pending = { id, done: () => {} };
    try {
      const text = await nativeRun(source, options);
      if (!pending || pending.id !== id) return { stale: true };
      pending = null;
      remember(key, text, options);
      return { ok: true, text, cached: false };
    } catch (e_) {
      const e = /** @type {any} */ (e_);
      if (!pending || pending.id !== id) return { stale: true };
      pending = null;
      return { ok: false, key: String(e && e.key || "error.featFailed"), params: e && e.params || {} };
    }
  }
  worker = worker || start();
  const id = ++counter;
  const answer = await new Promise(done => {
    pending = { id, done };
    /** @type {Worker} */ (worker).postMessage({ id, base: base(), source, ...options });
  });
  const o = /** @type {Outcome} */ (answer);
  if ("ok" in o && o.ok) remember(key, o.text, options);
  return o;
}

/** Stops the running request for good: its promise answers `stale` and its worker ends (the next request starts a new one). */
export function cancelFukui() { stop(); }

/** Cancels and gives back the memory of the modules (the tab was left). */
export function closeFukui() { stop(); if (worker) { worker.terminate(); worker = null; } }

/** Forgets the kept answers. */
export function clearFukuiCache() { cache.clear(); volumeKey = ""; }

/** the number of answers kept (for tests) */
export const fukuiCacheSize = () => cache.size;
