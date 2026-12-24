// @ts-strict
// Helpers of the supervisor of the Rust engine (rust-bridge.js).

// The .wasm of the engine compiled once per page: `compileOnce(url)()` gives the same promise of a WebAssembly.Module every time, from every caller that asks for the same `url.href`
// (null when it cannot be compiled here: the worker then compiles it by itself). A failure drops the entry, so the next call tries again.
// On WebKit (Safari, every browser of iPadOS) nothing is shared: always null, so each worker compiles its own module. Workers on one module share its compiled functions, and WebKit
// sometimes ends the page while it installs the faster version of one (#6893).
export const SHARES_MODULE = !/AppleWebKit(?!.*Chrom)/.test((typeof navigator !== "undefined" && navigator.userAgent) || "");
const DESKTOP = /** @type {any} */ (globalThis).MZLAB_DESKTOP === true;      // the app (desktop-shim.js) has no static/wasm/
const compiled = /** @type {Map<string, Promise<WebAssembly.Module | null>>} */ (new Map());
export function compileOnce(/** @type {URL} */ url) {
  const key = url.href;
  // the app has no static/wasm/ (its engine is the native one of desktop-worker.js): without this every caller would fetch a file that is not there and get index.html (#7557)
  if (!SHARES_MODULE || DESKTOP) return () => Promise.resolve(null);
  return () => {
    let p = compiled.get(key);
    if (!p) {
      p = (async () => {
        try { return await WebAssembly.compileStreaming(fetch(url)); }
        catch (_) { try { return await WebAssembly.compile(await (await fetch(url)).arrayBuffer()); } catch (e) { if (compiled.get(key) === p) compiled.delete(key); return null; } }
      })();
      compiled.set(key, p);
    }
    return p;
  };
}

// A death with the signature of a lack of memory: a trap or `rust_oom` after the memory had grown past 64 MB (`peak` = the largest memory the worker reported):
// the file is too big for the budget, not a fault to retry as it is.
export function oomSign(/** @type {{ panic?: string | null, text?: string, mem?: number } | undefined} */ info, /** @type {number} */ peak) {
  return /unreachable|rust_oom|out of memory|memory access|memoryBudget/i.test(String((info && (info.panic || info.text)) || "")) && Math.max(peak, (info && info.mem) || 0) > 64 * 1048576;
}

// Orders the messages to a worker: the compiled module goes first (null = it compiles by itself), then (once the growth probe is known) the policy of the memory budget (what the engine decides it from),
// then the budget when the supervisor lowered it (the level of the session), then the step down after a death by lack of memory (`down()`: {current, strikes} or null,
// asked once from Rust's `budget_down`), then everything else in the order sent. `ready` resolves when the growth probe is known, so the policy carries it.
export function ordered(/** @type {any} */ w, /** @type {() => Promise<WebAssembly.Module | null>} */ compile, /** @type {() => number} */ budget, /** @type {() => number} */ nextId, /** @type {() => object | null} */ policy = () => null, /** @type {() => Promise<unknown>} */ ready = () => Promise.resolve(), /** @type {() => object | null} */ down = () => null) {
  let sent = false;
  // The module is posted as soon as it is compiled so the worker instantiates the .wasm while the probe runs; only the policy (which carries the probe) waits for `ready`.
  const first = compile().then(module => { w.postMessage({ op: "module", module }); return ready(); }).then(() => {
    const p = policy(); if (p) w.postMessage({ op: "policy", ...p });
    if (budget()) w.postMessage({ op: "budget", mb: budget(), id: nextId() });
    const d = down(); if (d) w.postMessage({ op: "down", ...d });
    sent = true;
  });
  return (/** @type {any} */ msg, /** @type {Transferable[] | undefined} */ transfer) => { if (sent) w.postMessage(msg, transfer); else first.then(() => w.postMessage(msg, transfer)); };
}

// What to do after a death of the worker. With the signature of a lack of memory: "down" (the first and the second within a minute: the engine restarts one level lower, the
// level comes from Rust's `budget_down`) or "oom" (the third: off with error.memoryBudget, no loop of restarts). Another kind of death: "restart" (the first in a minute) or
// "fault" (the second: off, the page asks to reload). `state.restarts` and `state.ooms` = the times of the deaths; `api.strikes` = the deaths for memory in the last minute.
export function judgeDeath(/** @type {any} */ state, /** @type {any} */ info, /** @type {number} */ peak) {
  const { api, stats } = state, now = Date.now(), recent = (/** @type {number[]} */ l) => l.filter(t => now - t < 60000);
  if (info && info.panic) api.lastPanic = String(info.panic);
  state.restarts = recent(state.restarts); state.restarts.push(now); stats.restarts++;
  if (!oomSign(info, peak)) return state.restarts.length < 2 ? "restart" : "fault";
  state.ooms = recent(state.ooms || []); state.ooms.push(now); api.strikes = state.ooms.length;
  return api.strikes >= 3 ? "oom" : "down";
}

// The step down after a death for lack of memory: the new worker is asked once for the level below (`budget_down` in Rust) before it opens the files.
export function stepDown(/** @type {any} */ api) { api.pendingDown = { current: api.budgetMb || (api.choice && api.choice.mb) || 0, strikes: api.strikes }; }
export function takeDown(/** @type {any} */ api) { const d = api.pendingDown; api.pendingDown = null; return d; }

// Rust's answer to the step down (`m.mb`, 0 = there is no level below): the engine works at that level (true), or there is none (false: the engine is off).
export function lowerTo(/** @type {any} */ api, /** @type {any} */ stats, /** @type {{ mb: number }} */ m, /** @type {(api: any) => void} */ onLowered) {
  if (!(m.mb > 0)) return false;
  api.budgetMb = m.mb; stats.lowered = (stats.lowered || 0) + 1; onLowered(api);
  return true;
}

// Test hook: the count of deaths and the lowered budget start again.
export function forgetFaults(/** @type {any} */ state) {
  const { api, stats } = state; state.restarts = []; state.ooms = []; stats.restarts = 0; stats.lowered = 0; api.strikes = 0; api.pendingDown = null; api.budgetMb = 0; api.disabled = false; api.lastPanic = null;
}

// The engine stops for good: every file is marked bad and the page is told why (`key`).
export function off(/** @type {any} */ api, /** @type {any[]} */ slots, /** @type {(key: string) => void} */ notify, /** @type {string} */ key) {
  api.disabled = true; api.offKey = key; slots.forEach(s => { if (s) s.bad = true; }); notify(key);
}

// Cancel of ONE job of the worker: only the request of the job (`dest` = its output file) ends as cancelled; the opens of the slots (respawn() redoes them) and
// the other jobs end as dead, as a restart always did; the plain reads that shared the worker are asked again of the new one under the same id.
export function cancelJob(/** @type {any} */ w, /** @type {string} */ dest, /** @type {{ pending: Map<number, any>, api: any, respawn: () => void, current: () => any, drop: () => void }} */ h) {
  const redo = [];
  for (const [id, p] of h.pending) {
    if (p.worker !== w) continue;
    const m = p.msg || {};
    if (m.dest || m.op === "open" || m.op === "idxopen") { h.pending.delete(id); p.res(m.dest === dest ? { dead: true, cancelled: true } : { dead: true }); }
    else redo.push(id);
  }
  w.terminate(); h.drop();
  if (h.api.disabled) { for (const id of redo) { const p = h.pending.get(id); h.pending.delete(id); p.res({ dead: true }); } return; }
  h.respawn();
  const nw = h.current();
  for (const id of redo) { const p = h.pending.get(id); p.worker = nw; nw.send({ ...p.msg, id }); }
}
