// @ts-check
// Worker of the Fukui indices of Draw (docs/agenti/reactivity.md): loads the .wasm «molkit» (the 3D gate) and «chem» (the GFN2-xTB points) of wasm-feat/manifest.json, both SHA-256
// checked, runs a built-in test on a water geometry before the first answer, and answers one request at a time. Started by reactivity.js on the first request, never at page load.
// Messages in: { id, base, source, water, volume } (source: { drawn } or { molfile }). Out: { id, ok: true, text, version } (`fukui-view/1`) or { id, ok: false, key, params }.
// Fail closed: a module that does not pass the test gives `error.fukui.selfTest`, never a number.
import { featModule } from "./feat-manifesto.js";

/** invented water geometry (angstrom), V2000 */
const WATER = "w\n  x\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.1193 O   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000    0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000   -0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0\n  1  3  1  0\nM  END\n";
/** the xTB 6.7.1 reference of that water in the gas phase: charge of O and total energy of the neutral, with the room the 4-decimal file allows */
const REF = { q: -0.5611, energy: -5.0702, tol: 0.005 };
const MODULES = { molkit: "molkit/3", chem: "mzlab-chem/1" };

/** @type {Promise<{ molkit: any, chem: any }> | null} */ let loaded = null;

/** an error thrown by a module (a JSON string `{error_key, params}`, or an Error) as `{ key, params }` @param {unknown} e */
function keyed(e) {
  if (e && typeof e === "object" && "key" in e) return { key: String(e.key), params: /** @type {any} */ (e).params || {} };
  try {
    const j = JSON.parse(String(e));
    if (j && j.error_key) return { key: String(j.error_key), params: j.params || {} };
  } catch (_) { /* not JSON */ }
  return { key: "error.featFailed", params: {} };
}

/** the gate, then the shape of a drawing, the three single points and the maps @param {{ molkit: any, chem: any }} m @param {{ drawn?: string, molfile?: string }} source @param {boolean} water @param {{step:number} | undefined} volume */
function compute(m, source, water, volume) {
  const gate = JSON.parse(m.molkit.fukui_gate(JSON.stringify(source)));
  return m.chem.fukui_view(JSON.stringify({ water, volume, ...gate }));
}

/** @param {{ molkit: any, chem: any }} m */
function selfTest(m) {
  /** @param {string} reason */ const fail = reason => Object.assign(new Error("selfTest"), { key: "error.fukui.selfTest", params: { reason } });
  let r;
  try {
    const gate = JSON.parse(m.molkit.fukui_gate(JSON.stringify({ molfile: WATER })));
    r = JSON.parse(m.chem.fukui_fixed(Uint8Array.from(gate.el), Float64Array.from(gate.xyz), false));
  } catch (e) { throw fail(keyed(e).key); }
  const sum = (/** @type {string} */ k) => r.atoms.reduce((/** @type {number} */ s, /** @type {any} */ a) => s + a[k], 0);
  if (r.schema !== "fukui-fixed/1" || r.atoms.length !== 3) throw fail("answer");
  if (Math.abs(r.atoms[0].q[0] - REF.q) > REF.tol || Math.abs(r.energy_eh[0] - REF.energy) > REF.tol) throw fail("reference");
  if (["f_plus", "f_zero", "f_minus"].some(k => Math.abs(sum(k) - 1) > 1e-3)) throw fail("sum");
}

/** both modules, loaded once and tested once; a failure is not remembered, so the next request tries again @param {string} base */
function load(base) {
  if (!loaded) {
    const q = (async () => {
      const dir = new URL(base);
      const [molkit, chem] = await Promise.all([featModule(dir, "molkit"), featModule(dir, "chem")]);
      if (molkit.version() !== MODULES.molkit || chem.version() !== MODULES.chem) throw Object.assign(new Error("version"), { key: "error.featWasmHash", params: {} });
      selfTest({ molkit, chem });
      return { molkit, chem };
    })();
    loaded = q;
    q.catch(() => { if (loaded === q) loaded = null; });
  }
  return loaded;
}

self.onmessage = async (/** @type {MessageEvent<any>} */ ev) => {
  const { id, base, source, water, volume } = ev.data;
  try {
    const m = await load(base);
    self.postMessage({ id, ok: true, text: compute(m, source, !!water, volume), version: MODULES.chem });
  } catch (e) {
    self.postMessage({ id, ok: false, ...keyed(e) });
  }
};
