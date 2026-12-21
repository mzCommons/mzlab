"""Linked chromatogram, Full Scan, and child row share only the edges that touch."""
from pathlib import Path
import shutil
import subprocess

import pytest


@pytest.mark.skipif(not shutil.which("node"), reason="node not available")
def test_trio_edges_and_shared_rows():
    web = Path(__file__).resolve().parents[1] / "mzlab" / "web"
    source = "\n".join((web / name).read_text(encoding="utf-8") for name in ("layout.js", "dda.js"))
    subprocess.run(["node"], check=True, text=True, input=r"""
const assert = require("node:assert/strict");
const window = {}, document = {createElement: () => ({}), head: {appendChild() {}}};
const I18N = {t: key => key}, apply = () => {};
const E = {files: [{file:"a#full", polarity:"+"}, {file:"a#ms2", polarity:"+"}, {file:"b"}]};
let width = 1024;
const hostWidth = () => width;
""" + source + r"""
function panel(id, options) {
  const classList = new Set();
  classList.toggle = (name, on) => on ? classList.add(name) : classList.delete(name);
  return {id, el:{classList}, x:0, y:0, w:width, h:120, type:"spec", tab:"full", full:true, ...options};
}
const c = panel(1, {type:"chrom"}), s = panel(2, {k:0, link:1, duo:3});
const child = panel(3, {k:1, dda:2, dock:2}), extra = panel(4, {k:1, extra:true, dda:2, dock:2});
const other = panel(5);
function layout(...panels) {
  E.panels = panels;
  const stack = panels.filter(p => !DDA.docked(p));
  const {pos} = LAYOUT.colloca(stack, width, 6, () => 440, (a,b) => DDA.joined(a,b) ? 0 : 6);
  stack.forEach(p => Object.assign(p, pos.get(p)));
  DDA.sync();
}
const edges = p => ["jb","jt"].filter(name => p.el.classList.has(name));
layout(c,s,child,extra);
assert.deepEqual([c.y,s.y,child.y,extra.y], [0,120,240,240]);
assert.deepEqual([c,s,child,extra].map(edges), [["jt"], ["jb","jt"], ["jb"], ["jb"]]);
assert.equal(child.w + extra.w, width);
assert.equal(extra.x, child.w);
child.y += 8;
DDA.sync();
assert.deepEqual([s,child,extra].map(edges), [["jb"], [], []]);

c.type = "xic";
layout(c,s,other,child);
assert.deepEqual([c,s,child].map(edges), [["jt"], ["jb"], []]);
assert.equal(child.y, 372);
s.link = null;
layout(c,s,child);
assert.deepEqual([c,s,child].map(edges), [[], ["jt"], ["jb"]]);
assert.equal(s.y, 126);
s.link = c.id;
child.k = 2;
layout(c,s,child);
assert.equal(child.y, 246);
child.k = 1;
E.files[1].polarity = "-";
layout(c,s,child);
assert.equal(child.y, 246);
E.files[1].polarity = "+";

other.riga = s.riga;
layout(c,other,s,child);
assert.deepEqual([c,s,child].map(edges), [[], [], []]);
assert.equal(s.x, 515);
assert.equal(s.w, 509);
width = 768;
layout(c,other,s,child);
assert.deepEqual([s.y,child.y], [252,378]);
assert.equal(s.w, width);
s.duo = null;
layout(c,s);
assert.deepEqual([edges(c),edges(s),s.y], [[],[],126]);
s.duo = child.id;
layout(c,s,child);
assert.deepEqual([s.y,child.y], [120,240]);
""")
