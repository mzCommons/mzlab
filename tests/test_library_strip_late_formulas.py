"""The strip under the mirror of the library window (mzlab/web/libreria-fascia.js): the formulas of a loss that arrive after Escape do not bring the label back."""
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
pytestmark = pytest.mark.skipif(not shutil.which("node"), reason="node is not installed")

NODE = r"""
import assert from "node:assert/strict";
globalThis.I18N = { t: (k, a) => k + JSON.stringify(a || {}) };
const { wireStrip } = await import(process.argv[2]);
const el = () => ({ hidden: true, style: {}, dataset: {}, textContent: "", offsetWidth: 10, offsetHeight: 10 });
const on = {}, box = el(), pin = el(), tag = el();
const half = { mz: [100, 150], it: [1, 0.5], prec: 200, pairs: [] };
const cv = { _mg: { q: half, r: half, X: m => m, mid: 50, half: 40, lo: 0, hi: 500, W: 500 }, offsetHeight: 100,
  getBoundingClientRect: () => ({ left: 0, top: 0, width: 500, height: 100 }), addEventListener: (n, f) => { on[n] = f; } };
const key = k => on.keydown({ key: k, preventDefault() {}, stopPropagation() {} });
let answer; const asked = new Promise(r => { answer = r; });
wireStrip(cv, box, pin, () => null, () => asked, tag);
on.click({ clientX: 100, clientY: 10 });
assert.ok(!tag.hidden && !pin.hidden, "a click pins the peak");
key("Escape");
assert.ok(tag.hidden && pin.hidden, "Escape clears the pin");
answer("CH4"); await asked; await new Promise(r => setTimeout(r));
assert.ok(tag.hidden && pin.hidden && box.textContent === "", "a late answer does not bring it back");
on.click({ clientX: 100, clientY: 10 }); await new Promise(r => setTimeout(r));
assert.ok(!tag.hidden && tag.textContent.includes("CH4"), "the same peak pinned again has its formula");
"""


def test_formulas_that_arrive_after_escape_are_dropped(tmp_path):
    script = tmp_path / "strip.mjs"
    script.write_text(NODE, encoding="utf-8")
    r = subprocess.run(["node", str(script), (ROOT / "mzlab/web/libreria-fascia.js").as_uri()], capture_output=True, encoding="utf-8", check=False)
    assert r.returncode == 0, r.stderr[-1500:]
