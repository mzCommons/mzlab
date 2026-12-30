"""«Identify all the MS2»: rows of one compound at several retention times fold into one row (LIB-ALL-GROUP). Synthetic names only."""
from pathlib import Path
import subprocess

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"

CODE = """
const fs = require("node:fs"), assert = require("node:assert/strict"), os = require("node:os"), path = require("node:path");
globalThis.window = globalThis; globalThis.I18N = {t: (k, a) => k + (a ? JSON.stringify(a) : "")};
globalThis.EH = s => String(s); globalThis.fmtFormula = s => s;
globalThis.raw = s => s; globalThis.h = (s, ...v) => s.reduce((o, x, i) => o + x + (i < v.length ? v[i] : ""), "");
globalThis.LIBALL = {fInt: v => String(v)}; globalThis.LIVELLI = {shown: () => 0, cls: () => "c", sentence: () => "s", tag: () => "t"};
const tmp = path.join(os.tmpdir(), "ident-fold-" + process.pid + ".mjs");
const here = require("node:url").pathToFileURL(process.cwd() + "/").href;      // the copy is in the temporary folder, what it imports is not
fs.writeFileSync(tmp, fs.readFileSync("libreria-tutti-riga.js", "utf8").replaceAll('from "./', 'from "' + here));
import(require("node:url").pathToFileURL(tmp).href).then(({ foldRows, allRow }) => {
  const mk = (rt, name, ik) => ({ g: { rt, prec: 200.1, n: 1, best: { name, ik } }, v: {}, int: null });
  const rows = [mk(1, "Alpha [M+H]+", "AAAAAAAAAAAAAA-X"), mk(2, "Beta", ""), mk(3, "alpha", "AAAAAAAAAAAAAA-Y"), mk(4, "Alpha", ""), mk(5, "", "")];
  const open = new Set();
  let out = foldRows(rows, open);
  assert.deepEqual(out.map(x => x.g.rt), [1, 2, 5]);
  assert.equal(out[0].fold.n, 3); assert.equal(out[0].fold.rts, "1.00, 3.00, 4.00"); assert.equal(out[0].fold.follow, false);
  open.add(out[0].fold.key);
  out = foldRows(rows, open);
  assert.deepEqual(out.map(x => x.g.rt), [1, 3, 4, 2, 5]);
  assert.equal(out[1].fold.follow, true);
  const html = [0, 1].map(i => allRow(out[i], i, -1, 0, false, false));
  assert.ok(html[0].includes('class="lw-fold"') && html[0].includes('aria-expanded="true"'));
  assert.ok(!html[1].includes("lw-fold") && html[1].includes("lw-fw"));
  fs.unlinkSync(tmp);
}).catch(e => { console.error(e); process.exitCode = 1; });
"""


def test_rows_of_one_compound_fold_across_retention_time():
    subprocess.run(["node", "-"], cwd=WEB, input=CODE, text=True, check=True)
