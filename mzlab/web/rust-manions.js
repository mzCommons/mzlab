// @ts-strict
// The ion scale of the integrations table (`peak table --ions`) in the worker of the engine (rust-worker.js, ops "manint" with `ions` and "manionchoices"): the .wasm
// `raw` of wasm-feat/manifest.json (crates/mzlab-raw-wasm) is fetched on the first request that asks for it. It writes the table of `manual_table` (module
// `rotte`) with the ion columns after the others, and what the request told the engine per sample; "E" + JSON = the user's error, as in `rotte`.

import { load } from "./rust-msngrafo.js";

/**
 * @param {{files: string, windows?: string, sums?: boolean, ions: string}} m  `files`/`windows` as api/mantraces takes them, `ions` = `{"samples":[{"scan_type"?, "scan_from"?, "fill_ms"?, "dwell_ms"?, "scan_s"?, "step_da"?, "mass_lo"?, "mass_hi"?, "traces"?}]}`
 * @param {boolean} choices  true: the per-sample log (`manint::choices_text`) instead of the table
 */
export async function manIons(m, choices) {
  const mod = await load("raw");
  return choices ? mod.manual_ion_choices(m.files, m.ions) : mod.manual_table_ions(m.files, m.windows || "[]", !!m.sums, m.ions);
}

/** api/manint and api/mantraces (op "manint"): the table of `rotte` (or of `raw` with the ion scale); with `rtref` (MZ@RT[:SPAN], peak table --rt-ref) the engine's
 * evidence moves each sample's windows first and adds the column rt_shift_min, and with `alkanes` (a `ri-ladder/1`) the last column ri is added: the calls of manint_rtref::table_any of the app. "E" + JSON = the user's error.
 * @param {any} m  @param {() => Promise<any>} rotte  @param {{manual_rtref: (f: string, s: string) => string, manual_rtref_windows: (w: string, e: string) => string, manual_rtref_column: (c: string, e: string) => string, manual_alkanes_column: (c: string, l: string) => string}} eng */
export async function manTable(m, rotte, eng) {
  const table = async (/** @type {string} */ w) => m.ions ? manIons({ ...m, windows: w }, false) : (await rotte()).manual_table(m.files, w, !!m.sums);
  const indexed = (/** @type {string} */ t) => !m.alkanes || t[0] === "E" ? t : eng.manual_alkanes_column(t, m.alkanes);
  if (!m.rtref) return indexed(await table(m.windows));
  const ev = eng.manual_rtref(m.files, m.rtref); if (ev[0] === "E") return ev;
  const w = eng.manual_rtref_windows(m.windows, ev); if (w[0] === "E") return w;
  const t = await table(w);
  return indexed(t[0] === "E" ? t : eng.manual_rtref_column(t, ev));
}
