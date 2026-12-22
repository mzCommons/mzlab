// @ts-strict
// The operations of rust-worker.js on `method/1` (the method of an item, docs/agenti/method.md): the document the mzML carries, the one of the .wiff it was made from, or the .dam preselected for it.
// A .wiff dropped without its .scan is only read for its method: its SHA-1 is looked for among the source files the open mzML files name (ProteoWizard writes it), and the document of the matching
// sample is kept for those files until the page is closed.
import { loadModulo } from "./carica-modulo.js";
import { load } from "./rust-msngrafo.js";

/** An Agilent method folder `*.m`: the .wasm `agilentm` (crates/mzlab-agilentm-wasm), fetched at the first folder. A module that cannot be fetched fails this request only, not the engine. */
async function agilentM() {
  try { return await load("agilentm"); } catch { throw JSON.stringify({ error_key: "errori.load", params: {} }); }
}

export function createMetodoOps({ engine, ARCH, readerFor, open, sync }) {
  const wiffDocs = new Map();               // mzML name -> { doc: method/1 JSON of the sample it was made from, sha: of the .wiff, sample }
  const base = n => String(n).split("#")[0];
  const madeFrom = (s, sha) => !!s.sample && s.sources.some(q => q.sha1 === sha);
  // the kept document of a file, only while the file still names that .wiff and sample: another file loaded under the same name must not show it
  function wiffDoc(o, name) {
    const w = wiffDocs.get(name);
    if (!w) return "";
    const s = JSON.parse(engine().mzml_sources(o.f.size, o.rd));
    return madeFrom(s, w.sha) && s.sample === w.sample ? w.doc : "";
  }
  async function register(m) {
    // the document of a sample comes from the `sciexmetodo` module (the extended metadata, as the CLI writes it); the engine .wasm has no room for it
    let sciex = null;                       // loaded when a sample matches, not before
    const e = engine(), f = m.blob, rd = readerFor(f), sha = e.sha1_file(f.size, rd), found = [];
    for (const x of (await ARCH.list("files")).filter(x => /\.mzml$/i.test(x.name) && !/\.part$/.test(x.name))) {
      const g = await ARCH.get("files", x.name);
      if (!g) continue;
      const s = JSON.parse(e.mzml_sources(g.size, readerFor(g)));
      if (!madeFrom(s, sha)) continue;
      sciex ??= await loadModulo("sciexmetodo");
      wiffDocs.set(x.name, { sha, sample: s.sample, doc: sciex.wiff_metodo(f.name, f.size, (/** @type {number} */ _i, /** @type {number} */ o, /** @type {number} */ n) => rd(o, n), s.sample, sha) });
      found.push({ name: x.name, sample: s.sample });
    }
    // no mzML matches: a SCIEX OS .wiff keeps its spectra in the .wiff2, and the page says so instead of waiting for a .scan
    let needs2 = false;
    if (!found.length) {
      const reader = await loadModulo("sciex");
      needs2 = reader.wiff_needs2(f.name, f.size, (/** @type {number} */ _i, /** @type {number} */ o, /** @type {number} */ n) => rd(o, n));
    }
    return { info: JSON.stringify({ sha1: sha, matched: found, needs2 }) };
  }
  return async function metodoOp(m) {
    switch (m.op) {
      case "lr_metodo_wiff": return register(m);
      // a *.m method folder: its files come in one buffer
      case "lr_metodo_m": return { info: (await agilentM()).agilent_m_metodo(m.name, m.names, m.lens, m.data) };
      // the rows of that folder against the method/1 of the open run (names and ions: agilent/quant_check.rs)
      case "lr_metodo_m_check": return { info: (await agilentM()).agilent_m_check(m.name, m.m_doc, m.run_doc) };
      case "lr_metodo": {                    // { source: "mzml" | "wiff" | "dam" | "none", method: {...} }
        await sync();
        const o = await open(m), e = engine();
        // a sample of a maker's file: from its reader
        let nat = e.native_metodo(o.slot);
        // the `sciex` module answers for a `.wiff` pair that the document is written by `sciexmetodo` (lettore-esterno.js): loaded now, at the first request, then asked again
        if (nat.startsWith('{"defer":"sciexmetodo"')) { await loadModulo("sciexmetodo"); nat = e.native_metodo(o.slot); }
        const emb = nat || e.mzml_metodo(o.f.size, o.rd);
        const wiff = emb ? "" : wiffDoc(o, base(m.name));
        let doc = emb || wiff || e.lab_metodo(o.slot, m.name, o.f.size, o.rd);
        let source = emb ? "mzml" : wiff ? "wiff" : doc ? "dam" : "none";
        // an mzML written by another program: its header (a part of a DDA file, «name#MS1», reads the header of its file)
        const file = String(m.name).split("#")[0];
        if (!doc && /\.mzml$/i.test(file)) { doc = e.mzml_head_metodo(file, o.f.size, o.rd); if (doc) source = "mzml"; }
        return { info: `{"source":"${source}","method":${doc || "null"}}` };
      }
    }
    return undefined;
  };
}
