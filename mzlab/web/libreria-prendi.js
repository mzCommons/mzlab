// @ts-strict
// The library packages without the window (LIB.offer, LIB.take): what the catalogue has for the open files, and the download of some packages. The assistant uses them
// (flow/lazy/flow-llm-libraries.js); the pick, the pieces and the checks are those of the window. The engine has one «cancel» for all its downloads, so one runs at a time (`turn`).
import { planOf } from "./libreria-pick.js";

/** @typedef {(cmd: string, p?: any, prog?: (m: any) => void) => Promise<any>} Call the worker of the libraries */
/** @typedef {{ invoke: (cmd: string, args?: any) => Promise<any> } | null} Native the app; null on the site */
/** @typedef {{ done: string[], failed: { id: string, key: string, params: any }[] }} Taken */

/** @type {Promise<unknown>} */ let last = Promise.resolve();
/** Runs `job` after the download that is going. @template T @param {() => Promise<T>} job @returns {Promise<T>} */
export function turn(job) {
  const mine = last.then(job, job);
  last = mine.catch(() => {});
  return mine;
}

/** A command of the app: its answer, or its error as an exception with `key` and `params`. @param {NonNullable<Native>} T @param {string} cmd @param {any} [args] */
async function native(T, cmd, args) {
  const j = JSON.parse(await T.invoke(cmd, args));
  if (j.status === "error") throw Object.assign(new Error(j.error_key), { key: j.error_key, params: { detail: j.detail } });
  return j;
}

/** The catalogue now, the pick of the engine for the open files (`lib-default/1`) and the libraries that are here. Without a connection the libraries that are here stay readable: `error` says why there is no catalogue.
 * @param {{ call: Call, T: Native }} o */
export async function offer({ call, T }) {
  let avail = null, error = null, plan = null;
  try {
    avail = T ? await call("catalog", { cat: (await native(T, "lib_catalog")).catalog }) : await call("catalog");
    plan = await planOf(avail, call);
  } catch (e_) { const e = /** @type {any} */ (e_); error = { key: e.key || "lib.dl.err.io", params: e.params || { detail: String(e?.message || e) } }; }
  return { avail, plan, error, installed: /** @type {any[]} */ ((await call("list")).libs || []) };
}

/** Downloads, checks and installs packages of the catalogue; `signal` stops it. A package that fails or is stopped is not installed, the ones before it are.
 * @param {string[]} ids @param {{ call: Call, T: Native, show?: (m: any) => void, signal?: AbortSignal }} o @returns {Promise<Taken>} */
export const take = (ids, { call, T, show = () => {}, signal }) => turn(async () => {
  const stopped = () => ({ done: [], failed: ids.map(id => ({ id, key: "lib.dl.err.cancelled", params: {} })) });
  if (signal?.aborted) return stopped();
  const cancel = () => { if (T) T.invoke("lib_cancel"); else call("cancel"); };
  let again = 0;
  const halt = () => { cancel(); again = window.setInterval(cancel, 500); };      // said again until the engine stops: a «cancel» that comes before the first piece is lost
  const bus = T && /** @type {any} */ (window).__TAURI__.event;
  const off = bus ? await bus.listen("lib-progress", (/** @type {{ payload: any }} */ e) => show(e.payload)) : null;
  signal?.addEventListener("abort", halt, { once: true });
  try {
    if (signal?.aborted) return stopped();
    if (!T) { const r = await call("download", { ids }, show); return { done: r.done, failed: r.failed }; }
    const r = await native(T, "lib_download", { ids });
    await call("catalog", { cached: true });      // the worker reads the folder again
    dispatchEvent(new Event("mzlab-libs"));
    return { done: r.done, failed: (r.failed || []).map((/** @type {any} */ f) => ({ id: f.id, key: f.error_key, params: { detail: f.detail } })) };
  } finally { signal?.removeEventListener("abort", halt); clearInterval(again); if (off) off(); }
});
