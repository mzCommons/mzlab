// Runs file unzip on the .wasm `zip` (crates/mzlab-pack-wasm, wasm-bindgen --target nodejs) with plain files standing in for OPFS, and prints the answer.
// See tests/test_parita_zip.py. usage: node zip_wasm_node.js <pkg dir> <job.json>
// job: {zip, out, max_bytes, force, dry_run}; the answer is {doc} or {error}.
const fs = require("fs");
const path = require("path");
const mod = require(path.join(process.argv[2], "mzlab_pack_wasm.js"));
const job = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
const fd = fs.openSync(job.zip, "r"), len = fs.fstatSync(fd).size;
const read = (off, n) => { const b = Buffer.alloc(n); const k = fs.readSync(fd, b, 0, n, off); return new Uint8Array(b.subarray(0, k)); };
let cur = null;
const sink = {
  exists: p => fs.existsSync(path.join(job.out, p)),
  begin: p => { const to = path.join(job.out, p); fs.mkdirSync(path.dirname(to), { recursive: true }); cur = { to, fd: fs.openSync(to, "w") }; },
  write: b => fs.writeSync(cur.fd, b),
  end: keep => { fs.closeSync(cur.fd); if (!keep) fs.unlinkSync(cur.to); cur = null; },
};
const out = {};
try { out.doc = mod.unzip(len, path.basename(job.zip), read, sink, job.max_bytes ?? 2 ** 40, !!job.force, !!job.dry_run); } catch (e) { out.error = typeof e === "string" ? e : String(e && e.message || e); }
process.stdout.write(JSON.stringify(out));
