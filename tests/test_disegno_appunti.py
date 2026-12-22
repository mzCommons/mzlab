"""Draw, the internal clipboard keeps the KET of a copy in Firefox: in an older one the constructor of the clipboard item refuses the custom types of Ketcher (whichever of the
two reads of a copy ends last, the KET stays); Firefox 153 takes them, and Ketcher hands only the molfile to the system clipboard with writeText.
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
  const S = { clip: null, stamp: 0, begun: 0, lastWrite: 0, feeding: false, holdClick: 0 };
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


ACCEPTS = """
import assert from "node:assert/strict";
const { capture } = await import(process.argv[1]);
const later = ms => new Promise(r => setTimeout(r, ms));
class Item { constructor(data) { this.data = data; this.presentationStyle = "unspecified"; } get types() { return Object.keys(this.data); } async getType(t) { return this.data[t]; } }
const system = [];
const w = { ClipboardItem: Item, Blob, Response, addEventListener() {}, navigator: { clipboard: { async read() { return []; }, async writeText(s) { system.push(s); } } } };
const S = { clip: null, stamp: 0, begun: 0, lastWrite: 0, feeding: false, holdClick: 0 };
capture(w, S);
const all = { "text/plain": "mol", "web chemical/x-indigo-ket": "ket" };
const item = new w.ClipboardItem(Object.fromEntries(Object.entries(all).map(([k, v]) => [k, Promise.resolve(new Blob([v]))])));
assert.deepEqual(item.types, Object.keys(all));       // what the browser takes is not cut down
await w.navigator.clipboard.writeText("mol");
await later(60);
assert.deepEqual(S.clip, all);
assert.deepEqual(system, ["mol"]);
// two copies: the first is read last, and does not come back
const slow = (v, ms) => later(ms).then(() => new Blob([v]));
new w.ClipboardItem({ "text/plain": slow("first", 0), "web chemical/x-indigo-ket": slow("first ket", 40) });
await w.navigator.clipboard.writeText("first");
new w.ClipboardItem({ "text/plain": slow("second", 0), "web chemical/x-indigo-ket": slow("second ket", 5) });
await w.navigator.clipboard.writeText("second");
await later(90);
assert.deepEqual(S.clip, { "text/plain": "second", "web chemical/x-indigo-ket": "second ket" });
// our own paste builds an item too: it is not a new copy
const n = S.stamp; S.feeding = true;
assert.equal((await w.navigator.clipboard.read()).length, 1);
S.feeding = false; await later(60);
assert.equal(S.stamp, n);
"""


@pytest.mark.skipif(not shutil.which("node"), reason="needs node")
def test_the_ket_is_kept_when_the_browser_takes_the_types_and_only_the_text_is_written():
    module = (ROOT / "mzlab" / "web" / "disegno-appunti.js").as_uri()
    done = subprocess.run(["node", "--input-type=module", "-e", ACCEPTS, module], capture_output=True, text=True, timeout=60)
    assert done.returncode == 0, done.stderr[-1500:]
