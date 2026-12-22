"""Draw, the internal clipboard in a browser that refuses the custom types of Ketcher (Firefox): whichever of the two reads of a copy ends last, the KET stays.
Runs `capture` of mzlab/web/disegno-appunti.js in Node with a stand-in window."""
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]

SCRIPT = """
import assert from "node:assert/strict";
const { capture } = await import(process.argv[1]);
const later = ms => new Promise(r => setTimeout(r, ms));
for (const [slowPlain, slowAll] of [[0, 30], [30, 0]]) {
  class Item {
    constructor(data) { if (Object.keys(data).some(t => t.startsWith("web "))) throw new TypeError("refused"); this.data = data; }
    get types() { return Object.keys(this.data); }
    async getType(t) { await later(slowPlain); return this.data[t]; }
  }
  const system = [];
  const w = { ClipboardItem: Item, Blob, addEventListener() {}, navigator: { clipboard: { async write(items) { system.push(items); } } },
    Response: class { constructor(b) { this.b = b; } async text() { await later(slowAll); return this.b.text(); } } };
  const S = { clip: null, stamp: 0, lastWrite: 0, feeding: false, holdClick: 0 };
  capture(w, S);
  const item = new w.ClipboardItem({ "text/plain": new Blob(["mol"]), "web chemical/x-indigo-ket": new Blob(["ket"]) });
  await w.navigator.clipboard.write([item]);
  await later(60);
  assert.deepEqual(S.clip, { "text/plain": "mol", "web chemical/x-indigo-ket": "ket" }, `plain ${slowPlain} ms, all ${slowAll} ms`);
  assert.deepEqual(system[0][0].types, ["text/plain"]);
}
"""


@pytest.mark.skipif(not shutil.which("node"), reason="needs node")
def test_a_late_plain_text_never_takes_the_place_of_the_ket():
    module = (ROOT / "mzlab" / "web" / "disegno-appunti.js").as_uri()
    done = subprocess.run(["node", "--input-type=module", "-e", SCRIPT, module], capture_output=True, text=True, timeout=60)
    assert done.returncode == 0, done.stderr[-1500:]
