// Runs `MatchSet.matchText` of the library .wasm (mzlab-lib-wasm, wasm-bindgen --target nodejs) on .mzlib files and one request; prints {s: text} or {e: error text}; see tests/test_libmatch_wasm.py.
// usage: node libmatch_wasm_node.js <pkg dir> <request.json file> <library.mzlib>...
const fs = require("fs");
const path = require("path");
const wasm = require(path.join(process.argv[2], "mzlab_lib_wasm.js"));
const { MatchSet } = wasm;

// Exercise the actual browser request builder as well as the direct binding.
async function worker(q, files) {
  const { runMatch } = await import("../mzlab/web/libreria-match.js");
  const ids = q.names;
  const message = { ...q, noCont: true, tol: { v: q.tol }, frag: q.frag_da,
    isolation: { acquisition: q.acquisition, lo: q.window_lo, hi: q.window_hi } };
  const result = await runMatch(message, {
    wasm: () => wasm, smallDevice: () => false, ppmOf: () => true,
    selection: () => ({ ids, wIds: ids, byId: new Map(ids.map(name => [name, { name }])) }),
    arrays: () => [q.mz, q.it], CARTELLA: { isFolderId: () => false },
    mzlibBlob: id => ({ bytes: files[ids.indexOf(id)], size: files[ids.indexOf(id)].length }),
    blobReader: b => (off, len) => new Uint8Array(b.bytes.subarray(off, off + len)),
  });
  return result.text;
}

async function main() {
  let out;
  try {
    const files = process.argv.slice(4).map(f => fs.readFileSync(f));
    const readers = files.map(b => (off, len) => new Uint8Array(b.subarray(off, off + len)));
    const set = MatchSet.open(readers, Float64Array.from(files, b => b.length), 1 << 24);
    const text = fs.readFileSync(process.argv[3], "utf8");
    out = { s: set.matchText(text) };
    set.free();
    const q = JSON.parse(text);
    if (q.coisolation && await worker(q, files) !== out.s) throw Error("worker survey output differs");
  } catch (x) { out = { e: String(x) }; }
  process.stdout.write(JSON.stringify(out));
}
main();
