"""The `edges` baseline has one definition, in Rust (`manint::edges_measure`): `mzlab-cli peak area --baseline edges` and the engine .wasm (`peak_area`, mode 3, what the Data view
asks) give the same bytes on a Gaussian of height 1000 on an offset of +50 and of -50 (window 1.1-1.5 min, 0.01 min steps), the same area and height for both: the
line follows a trace below zero), and so does the end mean the page places handles on (peak_area with a == b on one sample); picchi.js holds none of that arithmetic. Skipped without cargo,
wasm-bindgen or node on a machine; in CI it fails."""
import json
import math
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
needs_tools, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("edges") / "pkg"
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm")
    return d


def trace(offset):
    rt = [i * 0.01 for i in range(300)]
    return rt, [1000.0 * math.exp(-(((t - 1.3) / 0.03) ** 2) / 2) + offset for t in rt]


@needs_tools
@pytest.mark.parametrize("offset", [50.0, -50.0])
def test_site_app_and_cli_give_the_same_edges_bytes(pkg, tmp_path, offset):
    rt, y = trace(offset)
    (tmp_path / "t.tsv").write_text("\n".join(f"{a!r}\t{b!r}" for a, b in zip(rt, y)), encoding="utf-8")
    (tmp_path / "t.json").write_text(json.dumps({"rt": rt, "y": y}), encoding="utf-8")
    app = cli("peak", "area", str(tmp_path / "t.tsv"), "--from", "1.1", "--to", "1.5", "--baseline", "edges").stdout.strip()
    site = json.loads(run("node", str(ROOT / "tests" / "edges_area_node.js"), str(pkg), str(tmp_path / "t.json"), "1.1", "1.5").stdout)
    assert site["wasm"] == app
    got = json.loads(app)
    assert got["baseline"] == "edges" and "below" not in got
    assert got["area"] == pytest.approx(4511.93, abs=0.5) and got["height"] == pytest.approx(1000.0, abs=1.0)
    assert got["line"][1] == pytest.approx(offset, abs=0.1) and got["line"][3] == pytest.approx(offset, abs=0.1)
    # the end means the page puts handles and dots on are the engine's line
    assert site["ends"] == pytest.approx([got["line"][1], got["line"][3]], abs=1e-9)


def test_the_page_holds_no_baseline_arithmetic():
    """integ() and edge3 are gone: no mean of three points, no trapezoid sum minus a line in the page's baseline code."""
    web = ROOT / "mzlab" / "web"
    src = (web / "picchi.js").read_text(encoding="utf-8")
    assert "edge3" not in src and "function integ(" not in src and "baseAt" not in src
    for f in ("integra-base.js", "integra-estremi.js", "integra-segue.js", "integra-valli.js", "grafici.js"):
        text = (web / f).read_text(encoding="utf-8")
        assert "edge3" not in text and "integ(s" not in text, f
