// @ts-check
// @ts-strict
// The worker of the readers modules (crates/mzlab-lettori-wasm, wasm-lettori/<family>/): opens the files of a family that the engine does not read and writes their mzML into OPFS (rust-opfs.js rawSink); an mzML becomes an mzPeak the same way (`valida`).
// An mzML with zstd arrays makes `aperti` load the module `zstd` (the decoder alone). The .wasm of a family is fetched on the first message that names it (never the others) and checked against its SHA-256 in wasm-lettori/manifest.json (carica-modulo.js), and loaded afresh after a wasm trap. Messages: probe, toMzml, cancel (the page also ends the worker, a running conversion cannot listen).
import { rawSink } from "./rust-opfs.js";
import { loadModulo as load, forgetIfTrapped, installZstd } from "./carica-modulo.js";

const PROOF = 512, PROVED = 8;
/** short blocks (start, middle, end) of the largest files, to compare after a conversion: a browser that does not refuse a file changed on the disk would mix old and new bytes */
function proof(/** @type {Blob[]} */ blobs, /** @type {(i: number, o: number, n: number) => Uint8Array} */ read) {
  const top = blobs.map((b, i) => ({ i, size: b.size })).sort((a, b) => b.size - a.size).slice(0, PROVED);
  return top.map(({ i, size }) => ({ i, bytes: [0, Math.floor(size / 2), Math.max(0, size - PROOF)].map(o => read(i, o, Math.min(PROOF, size - o)).join()).join() }));
}

/** `read(member, offset, length)` over some Blobs, as the bridge wants it; `told` gets the bytes read so far. `lost` = the member that could not be read (changed or gone since it was chosen), or -1:
 * a reader may go on after a failed read, so the caller asks it also when the conversion ends well */
function reader(/** @type {Blob[]} */ blobs, /** @type {(bytes: number) => void} */ told = () => {}) {
  const fr = new FileReaderSync(); let sum = 0;
  const raw = (/** @type {number} */ i, /** @type {number} */ o, /** @type {number} */ n) => {
    let a; try { a = new Uint8Array(fr.readAsArrayBuffer(blobs[i].slice(o, o + n))); } catch (e) { if (blobs[i]) read.lost = i; throw e; }
    if (a.length < Math.min(n, blobs[i].size - o)) read.lost = i;
    return a;
  };
  const read = Object.assign((/** @type {number} */ i, /** @type {number} */ o, /** @type {number} */ n) => { told(sum += n); return raw(i, o, n); }, { lost: -1, raw });
  return read;
}

/** the error as the page reads it: the JSON of the bridge, or the key of a module that did not load */
function errOf(/** @type {any} */ e, /** @type {string} */ fam) {
  try { const j = JSON.parse(String(e)); if (j && j.error_key) return j; } catch (_) { /* not JSON */ }
  return { error_key: "err.file.wiffLoad", params: { family: fam, detail: String(e && e.message || e) } };
}

/** @param {{ op: string, id: number, fam: string, members: { name: string, blob: Blob }[], c?: number, dest?: string, cap?: number, dad?: boolean, compression?: string, dadDelay?: string, zstdTried?: boolean, fmt?: string }} m */
async function run(m) {
  const post = (/** @type {any} */ x, /** @type {Transferable[]} */ t = []) => /** @type {any} */ (self).postMessage({ id: m.id, ...x }, t);
  let sink = null, read = /** @type {ReturnType<typeof reader> | null} */ (null);
  try {
    // a module that did not download (offline, network, a file missing on the server) is told as such, not as an engine that did not load
    const w = await load(m.fam).catch(e => { throw JSON.stringify({ error_key: "err.file.moduleLoad", params: { family: m.fam, detail: String(e && e.message || e) } }); }), names = m.members.map(x => x.name), sizes = Float64Array.from(m.members.map(x => x.blob.size));
    // before the first scan is written a reader reads its files at most about 2.6 times over (an mzXML: to find its scans, for their heads, for its SHA-1): minutes for several GB, so the row says how far it is
    const most = 2.6 * sizes.reduce((a, b) => a + b, 0); let opening = m.op === "toMzml", toldAt = performance.now();
    const blobs = m.members.map(x => x.blob), from = read = reader(blobs, bytes => {
      if (!opening) return;
      const t = performance.now(); if (t - toldAt < 250) return; toldAt = t;
      post({ progress: { opened: Math.min(99, Math.floor(100 * bytes / most)) } });
    });
    if (m.op === "valida") return post({ text: w.validate_mzml(names[0], sizes[0], from) });
    if (m.op === "mzpeak") {
      const s = sink = await rawSink(/** @type {string} */ (m.dest), m.cap || 0);
      // a full disk is told as such, not as a writer that failed
      const put = (/** @type {Uint8Array} */ p) => s.write(p), tell = (/** @type {number} */ pc) => post({ progress: { pc } });
      let said = ""; try { said = m.fmt === "mzml" ? w.write_mzml(sizes[0], from, put, tell) : m.fmt === "mgf" ? w.write_mgf(sizes[0], from, put, tell) : w.write_mzpeak(names[0], sizes[0], from, put, tell); } catch (e) { throw s.error() || e; }
      const r = await s.finish(); sink = null;
      return post({ ...r, lost: JSON.parse(said).lost || 0 });
    }
    if (m.op === "probe") return post({ info: JSON.parse(w.probe(names, sizes, from)) });
    sink = await rawSink(/** @type {string} */ (m.dest), m.cap || 0);
    const s = sink, before = proof(blobs, from.raw);
    let written = 0, last = 0, done = 0;
    const sinkOf = (/** @type {Uint8Array} */ p) => { written += p.length; s.write(p); }, tell = (/** @type {number} */ scans, /** @type {number} */ scansTotal) => {
      opening = false; done = scans; const t = performance.now(); if (t - last < 100 && scans < scansTotal) return; last = t;
      post({ progress: { scans, scansTotal, written } });
    };
    // with a compression: «Download .mzML» (`to_mzml_with`); without: the form of the loading
    const missing = m.compression ? w.to_mzml_with(names, sizes, from, m.c || 0, !!m.dad, m.compression, m.dadDelay || "", sinkOf, tell) : w.to_mzml(names, sizes, from, m.c || 0, sinkOf, tell);
    const q = s.error(); if (q) throw q;
    proof(blobs, from.raw).forEach((x, k) => { if (x.bytes !== before[k].bytes) from.lost = x.i; });
    if (from.lost >= 0) throw new Error("source changed");       // the mzML may mix two files or lack scans: it is not given
    const r = await s.finish(); sink = null;
    post(r.file ? { file: r.file, missing, done, report: w.last_report ? w.last_report() : "" } : { parts: r.parts, missing, done, report: w.last_report ? w.last_report() : "" });
  } catch (e) {
    if (sink) await sink.abort().catch(() => {});
    forgetIfTrapped(m.fam, e);                            // a trapped module is not used again: the next message loads a fresh one
    // the bridge gives a failed read as a wrong index: the file that changed is named here, as the CLI and the app do
    const err = read && read.lost >= 0 ? { error_key: "err.file.gone", params: { name: m.members[read.lost].name } } : errOf(e, m.fam);
    // an mzML with zstd arrays, an mzPeak with zstd pages, or an mzMLb with zstd chunks: `aperti` and `valida` have no decoder, the module `zstd` (the decoder alone) has; it is loaded, they call it through `mzlabZstd` and the file is read again from the start
    if ((m.fam === "aperti" || m.fam === "valida") && err.error_key === "error.zstdModule" && !m.zstdTried) {
      try { await installZstd(); } catch (e2) { const d = /** @type {any} */ (e2); post({ error: { error_key: "err.file.moduleLoad", params: { family: "zstd", detail: String(d && d.message || d) } } }); return; }
      return run({ ...m, zstdTried: true });         // once per request; the decoder may be there already (another request installed it)
    }
    post({ error: err });
  }
}

self.onmessage = e => { if (e.data && e.data.op !== "cancel") run(e.data); };
