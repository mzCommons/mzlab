// @ts-strict
// The match of a number (`mz-match/1`, `api/ricerca`) and the lists of reference ions (`reflist/1`, `reflist-match/1`) in the worker of the engine (rust-worker.js, ops "lr_ricerca",
// "lr_reflist", "lr_reflist_match"): the .wasm `search` and `reflist` of wasm-feat/manifest.json are fetched on the first request. Same bytes as the app and `mzlab-cli`.

import { load } from "./rust-msngrafo.js";

/** the module `key`; one that cannot be fetched is an answer of this request, not a fault that restarts the engine @param {string} key */
async function mod(key) {
  try { return await load(key); } catch (e) { throw typeof e === "string" ? e : JSON.stringify({ error_key: "err.route.unavailable", params: {} }); }
}

/** the `lr_*` op with its request as JSON text → the answer as JSON text @param {string} op @param {string} body @returns {Promise<string>} */
export async function listsOp(op, body) {
  if (op === "lr_ricerca") return (await mod("search")).search_number(body);
  const m = await mod("reflist");
  return op === "lr_reflist" ? m.reflist_parse(body) : m.reflist_match(body);
}
