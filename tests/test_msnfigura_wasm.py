"""The msn.figure of the native side (`mzlab-cli msn figure`, Rust SVG) and of the browser (the page drawer on the graph the .wasm gives) show the same
ion and loss texts on the public synthetic infusion. The page draws its figure in JS (the Flow step msn.figure has the .wasm msngrafo, tests_e2e/e2e_flow_web_struct.py), so here the parity is on the
labels, not on the bytes of the SVG; the graph itself is byte-equal in both sides (tests/test_msngrafo_wasm.py). Skipped without cargo, wasm-bindgen or node."""
import collections
import html
import json
import re
from pathlib import Path

import pytest
from cargo_util import build, build_example, cli, example, run, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
MZML = ROOT / "tests" / "golden" / "ref" / "msntree_rotta" / "msn.mzML"
FORMULA = "C14H15N3O5+"
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def graph(tmp_path_factory):
    d = tmp_path_factory.mktemp("msnfigura")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-msngrafo-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), "target/wasm32-unknown-unknown/release/mzlab_msngrafo_wasm.wasm")
    build_example("mzlab-core", "mzidx")
    example("mzlab-core", "mzidx", str(MZML), str(d / "msn.mzidx"))
    # the graph the browser gets: the .wasm answer, with its `vista`
    g = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(d / "pkg"), str(d / "msn.mzidx"), str(MZML), "formula=C14H15N3O5%2B&ppm_formula=10").stdout
    (d / "g.json").write_text(g, encoding="utf-8")
    return d


@pytest.mark.parametrize("mode", ["tree", "radial"])
def test_the_native_figure_and_the_page_drawer_show_the_same_texts(graph, mode):
    cli("msn", "figure", str(graph / "g.json"), "--view", mode, "--out", str(graph / mode))
    svg = (graph / (mode + ".svg")).read_text(encoding="utf-8")
    rust = collections.Counter(html.unescape(re.sub(r"<[^>]+>", "", t)) for t in re.findall(r"<text[^>]*>(.*?)</text>", svg))  # the subscripts are tspans
    page = collections.Counter(json.loads(run("node", str(ROOT / "tests" / "msn_figura_wasm_node.js"), str(graph / "g.json"), mode).stdout))
    assert sum(page.values()) >= 4
    missing = {t: n for t, n in page.items() if rust[t] < n}
    assert not missing, f"texts of the page drawer absent from the Rust SVG: {missing}"
