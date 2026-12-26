"""The vendored Ketcher loads its rare parts on their first use (tools/ketcher_on_demand.py); the tool finds its places once and does nothing twice."""
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import ketcher_on_demand as tool  # noqa: E402
import site_packs  # noqa: E402

TEXT = tool.bundle().read_bytes().decode("utf8")


def test_the_vendored_bundle_is_changed_and_stays_so():
    assert tool.patched(TEXT) == TEXT
    for part in ('addEventListener("mzlab-monomers"', "children:mzM[0]&&", "window.mzlabMonomers=-1", 'window.mzlabViewer=new URL("./index.modern-', "closeMonomerCreationWizard(!0)"):
        assert TEXT.count(part) >= 1, part
    assert TEXT.count(tool.NOTE) == 2, "one message for the monomer window, one for the 3D viewer"


def test_a_bundle_without_the_places_is_an_error():
    with pytest.raises(ValueError):
        tool.patched("var a=1;")


def test_every_rare_part_is_on_the_site_and_left_out_of_what_is_fetched_ahead():
    named = set(re.findall(r'\./(index\.modern-[\w-]+\.js)"', TEXT))
    files = {p.name for p in tool.bundle().parent.glob("index.modern-*.js")}
    assert named == files and len(files) == 2, (named, files)
    assert all((site_packs.DRAW + "assets/" + n).startswith(site_packs.ON_USE) for n in files)
    assert "index.modern-" not in (tool.bundle().parent.parent / "index.html").read_text("utf8"), "no hint for a file most visitors never use"


@pytest.mark.skipif(not shutil.which("node"), reason="node not available")
def test_a_shown_tool_group_takes_its_part_ahead_once(tmp_path):
    (tmp_path / "m.mjs").write_text((ROOT / "mzlab/web/disegno-rari.js").read_text("utf8") + """
const run = (ch, times = 1) => {
  const links = [], events = [];
  const w = { mzlabViewer: "v.js", Event: class { constructor(t) { this.type = t; } }, dispatchEvent: e => events.push(e.type),
    document: { getElementById: id => links.find(l => l.id === id), createElement: () => ({}), head: { appendChild: l => links.push(l) } } };
  for (let i = 0; i < times; i++) rareParts(w, ch);
  return [events, links.map(l => l.rel + " " + l.href), w.mzlabMonomers || 0];
};
console.log(JSON.stringify([run({}), run({ bio: true }, 2), run({ calc: true }, 2)]));
""", "utf8")
    out = subprocess.run(["node", str(tmp_path / "m.mjs")], capture_output=True, text=True, timeout=30, check=True).stdout
    assert json.loads(out) == [[[], [], 0], [["mzlab-monomers"], [], 1], [[], ["prefetch v.js"], 0]]
