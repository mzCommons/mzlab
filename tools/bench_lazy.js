// Times the calls of the `libraries` or `interp` .wasm (wasm-bindgen --target nodejs) on invented data; see tools/bench_lazy.py, which makes the inputs.
// usage: node bench_lazy.js libraries <pkg> <reps> <file.msp>
//        node bench_lazy.js interp <pkg> <reps> <hr pkg> <run dir of a flow run> <name>...
// Prints one JSON line {paths: {name: [ms...]}, sha: {name: sha256 of the output}}.
const fs = require("fs");
const path = require("path");
const crypto = require("crypto");
const [kind, pkg, reps, ...rest] = process.argv.slice(2);
const sha = parts => { const h = crypto.createHash("sha256"); for (const p of parts) h.update(p); return h.digest("hex"); };
const sink = () => {
  let b = Buffer.alloc(1 << 16), n = 0;
  return {
    write: (off, bytes) => {
      const end = off + bytes.length;
      if (end > b.length) { const c = Buffer.alloc(Math.max(end, b.length * 2)); b.copy(c, 0, 0, n); b = c; }
      b.set(bytes, off); n = Math.max(n, end);
    },
    read: (off, len) => new Uint8Array(b.subarray(off, off + len)),
    bytes: () => b.subarray(0, n),
  };
};

function libraries() {
  const w = require(path.join(pkg, "mzlab_lib_wasm.js"));
  const text = fs.readFileSync(rest[0]);
  const build = () => {
    const scratch = sink(), out = sink();
    const imp = new w.Importer("bench.msp", text.subarray(0, 4096), scratch.read, scratch.write);
    imp.scanChunk(text); imp.finishScan(); imp.push(text);
    imp.finish(out.write); imp.free();
    return Buffer.from(out.bytes());
  };
  const mzlib = build();
  const read = (off, len) => new Uint8Array(mzlib.subarray(off, off + len));
  // queries: every 97th spectrum of the file, as it was written
  const queries = text.toString("utf8").split("\n\n").filter((s, i) => s && i % 97 === 0).map(s => {
    const lines = s.split("\n"), at = lines.findIndex(l => l.startsWith("Num Peaks:"));
    const peaks = lines.slice(at + 1).map(l => l.split(" ").map(Number));
    return { prec: Number(lines.find(l => l.startsWith("PrecursorMZ:")).split(" ")[1]), mz: Float64Array.from(peaks, p => p[0]), it: Float64Array.from(peaks, p => p[1]) };
  });
  const window = new Float64Array(0);
  const search = call => () => { const l = w.Lib.open(read, mzlib.length, 1 << 22), out = queries.map(q => call(l, q)); l.free(); return out; };
  return {
    import: () => [build()],
    identity: search((l, q) => l.identity(q.prec, 1, q.mz, q.it, 10, true, 0.01, 10, 0, undefined, window)),
    analogs: search((l, q) => l.analogs(q.prec, 1, q.mz, q.it, 0.01, 100, 10, undefined, window)),
  };
}

function interp() {
  const [hrPkg, dir, ...names] = rest;
  const hr = require(path.join(hrPkg, "mzlab_feat_wasm.js"));
  const ip = require(path.join(pkg, "mzlab_feat_wasm.js"));
  const read = f => fs.readFileSync(path.join(dir, f)), str = f => read(f).toString("utf8");
  const rules = fs.readFileSync(path.join(__dirname, "..", "TP_Mine", "data", "regole_tp_3.json"));
  const parent = str("parent.json");
  const registry = hr.tp_generate(rules, parent, "", "{}", [str("out.csv"), str("mine.csv")], []);
  const idx = names.map(n => read(path.join("work", "idx-" + n + ".mzidx")));
  const peaks = names.map(n => new Uint8Array(read(path.join("work", "det-" + n + ".mzfeatf"))));
  const indexRead = (k, off, len) => new Uint8Array(idx[k].subarray(off, off + len)), sizes = Float64Array.from(idx, b => b.length);
  const ev = hr.tp_link_evidence(rules, parent, "", registry, read(path.join("work", "gap.mzfeat")), str("samples.json"), JSON.stringify({ layers: [] }), NaN, NaN, NaN, NaN, new Uint8Array(0), 0, peaks, indexRead, sizes);
  const [table, par, reg, pol, inf, qc] = [ev.table(), ev.parent(), ev.registry(), ev.polarity(), ev.infusion(), ev.qc()];
  let tp;
  const link = () => { const out = sink(); ip.tp_link_interp(table, par, reg, pol, "{}", indexRead, sizes, inf, qc, out.write); tp = Buffer.from(out.bytes()); return [tp]; };
  link();
  return {
    link_interp: link,
    refilter: () => [ip.tp_refilter(tp, registry, "{}")],
  };
}

const paths = kind === "libraries" ? libraries() : interp();
const out = { paths: {}, sha: {} };
for (const [name, call] of Object.entries(paths)) {
  call();                                          // one warm-up run, not timed
  out.paths[name] = [];
  for (let i = 0; i < Number(reps); i++) {
    const t = process.hrtime.bigint(), res = call();
    out.paths[name].push(Number(process.hrtime.bigint() - t) / 1e6);
    out.sha[name] = sha(res.map(x => Buffer.from(x)));
  }
}
console.log(JSON.stringify(out));
