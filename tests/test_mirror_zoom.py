"""Zoom of the mirror plot in the «What is it?» window (mzlab/web/libreria-zoom.js):
the range stays inside the spectrum, keeps the point under the pointer, and never gets narrower than MIN_SPAN.
"""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODULE = ROOT / "mzlab" / "web" / "libreria-zoom.js"


def run_node(body: str) -> dict:
    code = f"""
    (async () => {{
      const Z = await import({json.dumps(MODULE.as_uri())});
      {body}
    }})().catch(err => {{ console.error(err); process.exit(1); }});
    """
    r = subprocess.run(["node", "-e", code], capture_output=True, text=True, encoding="utf-8")
    assert r.returncode == 0, f"node failed:\nSTDOUT: {r.stdout}\nSTDERR: {r.stderr}"
    return json.loads(r.stdout.strip().splitlines()[-1])


def test_clamp_range_bounds():
    out = run_node("""
      const full = [100, 500];
      console.log(JSON.stringify({
        whole: Z.clampRange(100, 500, full),
        wider: Z.clampRange(50, 900, full),
        sorted: Z.clampRange(300, 200, full),
        pushedIn: Z.clampRange(60, 120, full),
        tiny: Z.clampRange(200, 200.001, full),
        minSpan: Z.MIN_SPAN,
        empty: Z.clampRange(100, 500, [300, 300]),
      }));
    """)
    assert out["whole"] is None, "the full range means no zoom"
    assert out["wider"] is None
    assert out["sorted"] == [200, 300], "a drag from right to left zooms the same range"
    assert out["pushedIn"][0] == 100 and out["pushedIn"][1] > 100, "a range over the left edge is moved inside"
    assert abs((out["tiny"][1] - out["tiny"][0]) - out["minSpan"]) < 1e-9, "a very small drag keeps the narrowest range"
    assert out["empty"] is None, "a spectrum with no width has no zoom"


def test_scale_and_pan_keep_the_pointer_and_the_edges():
    out = run_node("""
      const full = [100, 500];
      const inA = Z.scaleRange(null, full, 0.5, 300);
      const inB = Z.scaleRange(inA, full, 0.5, inA[0]);
      console.log(JSON.stringify({
        inA, inB,
        out: Z.scaleRange(inA, full, 4, 300),
        panRight: Z.panRange([200, 300], full, 0.25),
        panPastEdge: Z.panRange([420, 500], full, 1),
        panNoZoom: Z.panRange(null, full, 0.25),
      }));
    """)
    assert out["inA"] == [200, 400], "zooming at the middle halves the range around it"
    assert abs(out["inB"][0] - 200) < 1e-9, "the m/z under the pointer does not move"
    assert out["out"] is None, "zooming out past the spectrum shows all of it"
    assert out["panRight"] == [225, 325]
    assert out["panPastEdge"] == [420, 500], "panning stops at the end of the spectrum"
    assert out["panNoZoom"] is None, "with no zoom there is nothing to pan"
