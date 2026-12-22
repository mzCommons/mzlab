// @ts-strict
// Recycling of the worker of the Rust engine: the memory of a WASM instance is never given back, so a worker whose linear memory has grown past the safe budget and
// (the budget in use, never under 192) and that has been idle for IDLE_MS (or whose page went to the background) is closed and a new one takes its place. The files of the session are opened again as after
// a fault, but nothing is counted as a fault and the page is not told. Once half of the files or more are gone (all of them: an empty session) what they filled is freed
// but not given back, so the limit is FREED_MB instead of the budget. `seen(bytes)` is called with the memory the worker reports with each answer.
export const MIN_RECYCLE_MB = 192, IDLE_MS = 30000, FREED_MB = 96;

export function makeRecycler({ pending, worker, recycleNow, disabled, limitMb = () => MIN_RECYCLE_MB, files = () => 1 }) {
  let mem = 0, most = 0, timer = null;
  const limit = () => { const n = files(); most = Math.max(most, n); return most && n * 2 <= most ? FREED_MB : Math.max(limitMb(), MIN_RECYCLE_MB); };
  const now = () => { clearTimeout(timer); timer = null; if (!worker() || disabled() || pending.size) return; mem = 0; most = files(); recycleNow(); };
  const check = force => {
    clearTimeout(timer); timer = null;
    if (!worker() || disabled() || mem <= limit() * 1048576 || pending.size) return;
    if (force || (typeof document !== "undefined" && document.hidden)) return now();
    timer = setTimeout(() => { if (!pending.size) now(); }, IDLE_MS);
  };
  if (typeof document !== "undefined") document.addEventListener("visibilitychange", () => { if (document.hidden) check(true); });
  return { seen(bytes) { if (typeof bytes === "number") { mem = bytes; check(false); } }, check: () => check(false), now };
}
