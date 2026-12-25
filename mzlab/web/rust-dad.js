// @ts-strict
// The DAD analysis in the worker of the engine (rust-worker-lab.js, ops "lr_pda_sub", "lr_pda_uv", "lr_pda_purity"): the .wasm of the key `dad` of wasm-feat/manifest.json
// (crates/mzlab-raw-wasm) is fetched on the first UV analysis. The engine keeps the views of the optical matrix and hands the matrix over as bytes
// (`item_pda_matrix`), so the answers are those of the app and the CLI. Most sessions never ask for one.

import { load } from "./rust-msngrafo.js";

/** The module; a failure of its routes is thrown as the JSON string `{error_key, params}`. */
export const dadModule = () => load("dad");

/** `/api/uvpurity`. @param {Uint8Array} a the matrix @param {{rt0: number, rt1: number, nm0: number, nm1: number, set?: string}} m */
export async function dadPurity(a, m) {
  return (await dadModule()).dad_purity(a, m.rt0, m.rt1, m.nm0, m.nm1, m.set || "");
}

/** `/api/pdasub`. @param {Uint8Array} a @param {Uint8Array} b the matrix of the reference @param {{view: string, a: number, b: number, scale: string, shift: number, auto?: boolean}} m */
export async function dadSubtract(a, b, m) {
  return (await dadModule()).dad_subtract(a, b, m.view, m.a, m.b, m.scale, m.shift, !!m.auto);
}

/** The UV-Vis slot of a feature. @param {Uint8Array} a @param {Uint8Array} blank empty: none @param {string} query @param {number} delay NaN: the estimate of `delayAnswer` @param {string} delayAnswer */
export async function dadUv(a, blank, query, delay, delayAnswer) {
  return (await dadModule()).dad_uv(a, blank, query, delay, delayAnswer);
}
