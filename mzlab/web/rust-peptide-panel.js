// @ts-strict
// The peptide panel in the worker of the engine (rust-worker-lab.js, op "lr_peptide_panel", route api/peptide_panel = `mzlab-cli quant peptides`): the engine reads the
// traces of each run (`target_traces`), the lazy .wasm `peppanel` (crates/mzlab-peppanel-wasm) measures them. The files are those of the session, by name.

import { load } from "./rust-msngrafo.js";

/** @param {string} body `{panel, standards?, set?, format?, files}` @param {any} engine @param {(m: {name: string}) => Promise<{slot: number, f: Blob, rd: any}>} open */
export async function peptidePanel(body, engine, open) {
  const session = new (await load("peppanel")).PeptidePanel(body);
  try {
    const ask = session.request();
    for (const name of JSON.parse(body).files || []) {
      const o = await open({ name });
      session.add(name, engine.target_traces(o.slot, o.f.size, o.rd, ask));
    }
    return session.answer();
  } finally { session.free(); }
}
