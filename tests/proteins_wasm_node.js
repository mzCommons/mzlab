// Prints the answer of a study of proteins by the `proteins` .wasm (wasm-bindgen --target nodejs): `json`, `mzid`, `mztab`, or the table `proteins` or `ions` made from
// the answer; see tests/test_proteins_wasm.py. The runs are pairs NAME=INDEX. An error: its JSON on stderr, exit 1.
const fs = require("fs"), path = require("path");
const [dir, fasta, query, what, ...runs] = process.argv.slice(2);
const w = require(path.join(dir, "mzlab_proteins_wasm.js"));
try {
  const study = new w.ProteinStudy(query, path.basename(fasta), new Uint8Array(fs.readFileSync(fasta)));
  for (const pair of runs) {
    const at = pair.indexOf("="), bytes = fs.readFileSync(pair.slice(at + 1)), steps = [];
    study.add(pair.slice(0, at), bytes.length, (from, n) => new Uint8Array(bytes.subarray(from, from + n)), (done, all) => { steps.push([done, all]); });
    const [done, all] = steps.at(-1);
    if (done !== all || !all) throw new Error("steps " + JSON.stringify(steps));
  }
  const found = study.finish(), whole = name => { const parts = []; found[name](b => parts.push(b)); return Buffer.concat(parts).toString("utf8"); };
  process.stdout.write(what === "json" ? found.json() : what.startsWith("mz") ? whole(what) : w.protein_csv(found.json(), what));
} catch (e) { process.stderr.write(String(e)); process.exit(1); }
