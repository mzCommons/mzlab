// Runs the table bridge of mzFinder (crates/mzlab-feat-table-wasm, wasm-bindgen --target nodejs) and prints what the native example `table` prints: the
// SHA-256 of every file written (see tests/test_feat_table_wasm.py). The reads come from files, as the worker's come from OPFS.
// usage: node feat_table_node.js <pkg dir> <out dir> <table.mzfeat> <samples.json> <spec.json|-> <polarity> [file.mzidx...]
const fs = require("fs");
const path = require("path");
const crypto = require("crypto");
const [pkg, out, table, samplesPath, specPath, polarity, ...idx] = process.argv.slice(2);
const w = require(path.join(pkg, "mzlab_feat_table_wasm.js"));
const bytes = fs.readFileSync(table);
const samples = fs.readFileSync(samplesPath, "utf8");
const spec = specPath === "-" ? "" : fs.readFileSync(specPath, "utf8");
const sha = crypto.createHash("sha256").update(bytes).digest("hex");
const readTable = (_, off, len) => new Uint8Array(bytes.subarray(off, off + len));
const fds = idx.map(f => fs.openSync(f, "r"));
const sizes = Float64Array.from(idx, f => fs.statSync(f).size);
const readIdx = (k, off, len) => { const b = new Uint8Array(len); fs.readSync(fds[k], b, 0, len, off); return b; };
const put = (name, text) => {
  fs.writeFileSync(path.join(out, name), text);
  console.log(`${name} ${crypto.createHash("sha256").update(text).digest("hex")}`);
};
const pol = Number(polarity);
// the exports write at offset to a sink and answer {bytes, sha256}: the pieces must be in order, and the answer must be the hash of the bytes written
const sink = () => { const parts = []; let at = 0; return { write: (off, b) => { if (off !== at) throw new Error(`write at ${off}, expected ${at}`); parts.push(Buffer.from(b)); at += b.length; }, done: s => { const buf = Buffer.concat(parts), r = JSON.parse(s); if (r.bytes !== buf.length || r.sha256 !== crypto.createHash("sha256").update(buf).digest("hex")) throw new Error(`summary ${s} does not match the ${buf.length} bytes written`); return buf; } }; };
const putFile = (name, call) => { const k = sink(); put(name, k.done(call(k.write)).toString("utf8")); };
put("view.json", w.table_view(readTable, bytes.length, samples, spec));
put("report.json", w.table_report(readTable, bytes.length, samples, spec, sha));
put("qc.json", w.table_qc(readTable, bytes.length, samples, spec));
put("check.json", w.table_check(readTable, bytes.length, samples, spec, pol, ""));
put("series_qc.json", w.table_series_qc(readTable, bytes.length, samples, spec, '{"control":1,"control_change":0.3}'));
put("plausible.json", w.table_plausible(readTable, bytes.length, ""));
for (const [name, kind] of [["full.csv", "full"], ["full_mzmine.csv", "full_mzmine"], ["full_na.csv", "full_na"], ["full_mzmine_na.csv", "full_mzmine_na"], ["full_fold.csv", "full_fold"], ["full_qc.csv", "full_qc"], ["quant.csv", "quant"], ["features.csv", "csv_semicolon"], ["features.rows.json", "xlsx_rows"], ["features.rows_qc.json", "xlsx_rows_qc"]])
  putFile(name, write => w.export_table(readTable, bytes.length, samples, spec, sha, pol, kind, write));
if (process.env.MZLAB_TABLES_ONLY) process.exit(0); // no index files: stop before the MS2 and trace files
put("row_evidence.json", w.table_row_evidence(readTable, bytes.length, samples, '{"ids":[3,1],"candidates":[{"name":"c","doc":{"format":"candidates/1","hits":[{"query":"3","name":"Alpha","formula":"C10H12","score":0.5}]}}]}'));
for (const [name, kind] of [["ms2.mgf", "mgf"], ["sirius.ms", "sirius"]])
  putFile(name, write => w.export_ms2(readTable, bytes.length, samples, spec, sha, pol, kind, readIdx, sizes, write));
put("entry.json", w.table_entry(readTable, bytes.length, "series.mzfeat", '{"instance":"series","step":"features.gapfill@1","status":"ok","ms":12.34,"warnings":0,"final":true}'));
const rowId = Number(process.env.MZLAB_ROW_ID || 3); // the row of row.json and row_traces.json; a window of 0 is the one of the table
put("row.json", w.table_row(readTable, bytes.length, samples, rowId));
put("row_traces.json", w.table_row_traces(readTable, bytes.length, samples, rowId, readIdx, sizes, 0.0));
put("row_traces_set.mztraces", w.table_row_traces_set(readTable, bytes.length, samples, new Uint32Array([3, 1, 2]), readIdx, sizes, 0.0));
put("row_traces_all.mztraces", w.table_row_traces_set(readTable, bytes.length, samples, new Uint32Array([]), readIdx, sizes, 0.0));
put("row_iso_spectra.json", w.table_row_iso_spectra(readTable, bytes.length, samples, new Uint32Array([3, 1, 2]), readIdx, sizes));
