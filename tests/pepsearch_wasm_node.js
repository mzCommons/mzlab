// Prints peptide_search(index, query, fasta) of the `pepsearch` .wasm (wasm-bindgen --target nodejs), or with a fourth argument the CSV of that table made from the answer;
// see tests/test_pepsearch_wasm.py. An error: its JSON on stderr, exit 1. The steps told while it runs must end at the number of spectra.
const fs = require("fs"), path = require("path");
const [dir, index, fasta, query, table] = process.argv.slice(2);
const w = require(path.join(dir, "mzlab_pepsearch_wasm.js"));
const bytes = fs.readFileSync(index), steps = [];
try {
  const read = (at, n) => new Uint8Array(bytes.subarray(at, at + n));
  const answer = w.peptide_search(bytes.length, read, query, path.basename(fasta), new Uint8Array(fs.readFileSync(fasta)), (done, all) => { steps.push([done, all]); });
  const [done, all] = steps.at(-1);
  if (steps[0][0] !== 0 || done !== all || !all) throw new Error("steps " + JSON.stringify(steps));
  process.stdout.write(table ? w.peptide_csv(answer, table) : answer);
} catch (e) { process.stderr.write(String(e)); process.exit(1); }
