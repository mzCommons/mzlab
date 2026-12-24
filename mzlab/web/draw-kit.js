// @ts-strict
// The molecule kit of Draw on the site: the .wasm `molkit` of wasm-feat/manifest.json (crates/mzlab-mol-wasm: checks, labels, cuts, drawings, parent card),
// one instance for every part of Draw (disegno-verifica.js, disegno-frammenti.js), fetched at the first request. The app asks `feat/grafo` instead.
// A trap leaves the instance broken, so the next request gets a fresh one: a drawing that stops one function does not stop the others.
import { featModule } from "./feat-manifesto.js";

/** Bridge version of the .wasm this page was built with (`BRIDGE` of crates/mzlab-mol-wasm). */
const VERSION = "molkit/3";

/** @type {Promise<any> | null} */ let kit = null;
let fresh = 0;

/** `f` that forgets the instance when it traps; the error goes on as it was @param {Function} f */
const guard = f => (/** @type {any[]} */ ...a) => {
  try { return f(...a); } catch (e) { if (e instanceof WebAssembly.RuntimeError) { kit = null; fresh += 1; } throw e; }
};

/** the functions of `molkit`; it rejects, and may be asked again, when the module cannot be had @returns {Promise<any>} */
export function molkit() {
  if (kit) return kit;
  const asked = kit = (async () => {
    const mod = await featModule(new URL("./wasm-feat/", import.meta.url), "molkit", fresh);
    if (mod.version() !== VERSION) throw new Error("molkit version");
    return Object.fromEntries(Object.entries(mod).filter(([, f]) => typeof f === "function").map(([name, f]) => [name, guard(f)]));
  })();
  asked.catch(() => { if (kit === asked) kit = null; });
  return asked;
}
