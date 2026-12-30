"""Pure unit tests for the tour dialog positioning functions (mzlab/web/tour.js)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "tour.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def run(code):
    out = subprocess.run(["node", "-e", f"globalThis.NOMI=require({str(JS.with_name('nomi.js'))!r});const t=require({str(JS)!r});{code}"], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_narrow_viewport_docks_bottom():
    # Width < 700: docked at bottom
    res = run("console.log(JSON.stringify(t.computePosition({top:100,left:50,right:250,bottom:200,width:200,height:100}, 320, 160, 600, 800)))")
    assert res["side"] == "bottom-dock"
    assert res["left"] == (600 - 320) // 2
    assert res["top"] == 800 - 160 - 12


def test_fits_below_target():
    # Target near top-left, plenty of room below
    res = run("console.log(JSON.stringify(t.computePosition({top:50,left:100,right:300,bottom:150,width:200,height:100}, 320, 160, 1200, 800)))")
    assert res["side"] == "bottom"
    assert res["top"] == 150 + 12
    assert res["left"] == 100


def test_fits_above_target():
    # Target near bottom, no room below, plenty of room above
    res = run("console.log(JSON.stringify(t.computePosition({top:650,left:100,right:300,bottom:750,width:200,height:100}, 320, 160, 1200, 800)))")
    assert res["side"] == "top"
    assert res["top"] == 650 - 12 - 160


def test_fits_right_target():
    # Target spans vertically so bottom/top don't fit, but right fits
    res = run("console.log(JSON.stringify(t.computePosition({top:20,left:10,right:110,bottom:700,width:100,height:680}, 320, 160, 1200, 720)))")
    assert res["side"] == "right"
    assert res["left"] == 110 + 12


def test_fits_left_target():
    # Target spans vertically on the right side, so bottom/top/right don't fit, left fits
    res = run("console.log(JSON.stringify(t.computePosition({top:20,left:1000,right:1180,bottom:700,width:180,height:680}, 320, 160, 1200, 720)))")
    assert res["side"] == "left"
    assert res["left"] == 1000 - 12 - 320


@pytest.mark.parametrize("top", [-3000, -900, 1500, 4000])
def test_target_out_of_the_window_keeps_the_bubble_in_it(top):
    res = run(f"console.log(JSON.stringify(t.computePosition({{top:{top},left:100,right:300,bottom:{top + 100},width:200,height:100}}, 320, 160, 1200, 800)))")
    assert 8 <= res["top"] <= 800 - 160 - 8


@pytest.mark.parametrize("top,bottom,left,right,side", [
    (-900, -500, 10, 100, "bottom"),
    (1300, 1400, 10, 100, "top"),
    (0, 800, -700, -500, "right"),
    (0, 800, 1700, 1900, "left"),
])
def test_scrolled_target_keeps_dialog_inside_viewport(top, bottom, left, right, side):
    rect = dict(top=top, bottom=bottom, left=left, right=right, width=right-left, height=bottom-top)
    pos = run(f"console.log(JSON.stringify(t.computePosition({json.dumps(rect)}, 320, 160, 1280, 800)))")
    assert pos["side"] == side
    assert 8 <= pos["left"] <= 1280 - 320 - 8
    assert 8 <= pos["top"] <= 800 - 160 - 8


def test_every_step_id_has_its_texts_in_the_language_file():
    # the keys are built from the step id at run time (`tour.<id>.title`, `.text`): a renamed id without its keys only shows as a console warning
    import re
    ids = [i for f in sorted(JS.parent.glob("tour*.js")) for i in re.findall(r'\bid: "(\w+)"', f.read_text(encoding="utf-8"))]
    keys = set(re.findall(r'"(tour\.[\w.]+)"', (JS.parent / "lang" / "en" / "tour.js").read_text(encoding="utf-8")))
    assert len(ids) >= 36, ids
    missing = [k for i in ids for k in (f"tour.{i}.title", f"tour.{i}.text") if k not in keys]
    assert not missing, missing
    assert all(k[:-4] + ".title" in keys for k in keys if k.endswith(".try") and k.count(".") == 2), keys


def test_every_step_id_compared_in_the_code_is_a_known_step():
    # a literal compared with `step.id` that names no step (a renamed id left behind) silently never matches
    import re
    text = JS.read_text(encoding="utf-8")
    known = set(re.findall(r'\{? ?id: "(\w+)"', text))
    used = set(re.findall(r'step\.id\s*[!=]==\s*"(\w+)"', text))
    assert used, "no comparison found: the pattern is stale"
    assert used <= known, sorted(used - known)
