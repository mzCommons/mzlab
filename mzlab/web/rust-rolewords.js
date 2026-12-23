// @ts-strict
// The role words of a lab (`sample table --role dark=dc,dk`) in the worker of the engine (rust-worker.js, op "lr_samples" with cop "model" and a `roles`
// key): the .wasm `search` of wasm-feat/manifest.json (crates/mzlab-search-wasm) is fetched on the first such request, and for the `pair` op (the check of
// `mzlab-cli sample pair --json`). `rotte` serves the other samples ops and stays as it is. Same bytes
// as the app (`model_route`, `pair_route`) and the CLI.

import { load } from "./rust-msngrafo.js";

/** `model`: `{"roles":{ROLE:[WORDS]}, "model"?, "files"|"samples"}`; `pair`: `{"samples": TEXT, "files": [NAMES], "roles"?}` → sample-pair/1
 * @param {string} body @param {string} [cop] */
export async function roleWords(body, cop = "model") {
  if (cop === "pair") return (await load("search")).samples_pair(body);
  if (cop !== "role_suggest" && cop !== "name_preview") return (await load("search")).samples_model(body);
  // suggestions are optional: a module that cannot be fetched, started or lacks the export gives a request-scoped error, never a worker fault
  const m = await load("search").catch(() => null);
  if (!m) throw JSON.stringify({ error_key: "error.unavailable", params: [] });
  const fn = cop === "name_preview" ? m.samples_preview : m.samples_suggest;
  if (typeof fn !== "function") throw JSON.stringify({ error_key: "error.unavailable", params: [] });
  return fn.call(m, body);
}

/** Whether a samples request goes to the lazy `search`: the `model` op with a `roles` key, `role_suggest`, `name_preview` or `pair`. @param {string} cop @param {string} body */
export const hasRoles = (cop, body) => cop === "pair" || cop === "role_suggest" || cop === "name_preview" || (cop === "model" && /"roles"\s*:/.test(body));
