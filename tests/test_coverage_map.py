"""The tools of the coverage map (docs/agenti/coverage-map.md): the tests they measure are the ones of rust.yml, a served script is matched to its source,
and the tables count what they say."""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import coverage_map  # noqa: E402
import coverage_rust  # noqa: E402
import js_min  # noqa: E402


def test_the_rust_tests_measured_are_the_ones_of_the_ci():
    got = coverage_rust.commands()
    text = (ROOT / ".github" / "workflows" / "rust.yml").read_text(encoding="utf-8")
    assert len(got) == sum(("ci_binari_test.py -j" in line or line.strip().startswith("cargo test")) and "--locked" in line for line in text.splitlines()) > 5
    assert any("--workspace" in c for c in got) and any(c[-1] == "mzlab-feat" for c in got)
    assert not any("--release" in c for c in got)


def test_a_test_file_is_not_measured():
    for path in ("crates/a/src/b_tests.rs", "crates/a/src/b/tests.rs", "crates/a/tests/x.rs", "crates/a/src/b_test.rs"):
        assert coverage_rust.IS_TEST.search(path), path
    for path in ("crates/a/src/latest.rs", "crates/a/src/b.rs", "crates/a/src/contest/x.rs"):
        assert not coverage_rust.IS_TEST.search(path), path


@pytest.mark.skipif(not shutil.which("node"), reason="node is not installed")
def test_a_function_of_the_shrunk_script_is_found_in_its_source(tmp_path):
    source = "// a comment\nfunction used(a) {\n  return a.map(x => y => x + y);\n}\n\n/* another */\nconst kept = {\n  never(b) { return b; },\n};\n"
    served = js_min.minify(source)
    assert served != source
    (tmp_path / "site").mkdir()
    (tmp_path / "runs").mkdir()
    (tmp_path / "x.js").write_text(source, encoding="utf-8")
    (tmp_path / "site" / "x.js").write_text(served, encoding="utf-8")
    a, inner = served.index("function used"), served.index("x=>") if "x=>" in served else served.index("x =>")
    end = served.index("}", a) + 1
    stop = served.index(")", served.index("y", inner))
    (tmp_path / "runs" / "e2e_a-1-2.json").write_text(json.dumps({"http://127.0.0.1:1/static/x.js?v=3": [f"0-{len(served)}", f"{a}-{end}", f"{inner}-{stop}"]}), encoding="utf-8")
    p = subprocess.run(["node", "--expose-internals", "--no-warnings", str(ROOT / "tools" / "coverage" / "functions.mjs"), str(tmp_path / "site"), str(tmp_path / "runs")],
                       input=json.dumps([[str(tmp_path / "x.js"), "x.js"]]), capture_output=True, text=True, encoding="utf-8", check=True)
    got = json.loads(p.stdout)
    assert got["trouble"] == []
    rows = got["files"][str(tmp_path / "x.js")]["functions"]
    assert [(r["name"], r["line"], r["run"]) for r in rows] == [("used", 2, True), ("(in used)", 3, True), ("(in used)", 3, False), ("never", 8, False)]


def test_the_table_counts_each_area():
    row = {"line": 1, "last": 9, "size": 100, "run": ""}
    got = coverage_map.merge([
        {**row, "file": "crates/mzlab-core/src/agilent/ms.rs", "name": "a"}, {**row, "file": "crates/mzlab-core/src/agilent/ms.rs", "name": "b", "run": "private"},
        {**row, "file": "crates/mzlab-core/src/figure_svg.rs", "name": "c", "run": "run"}, {**row, "file": "mzlab/web/sw.js", "name": "(in d)", "named": False}])
    agilent = got["Agilent reader"]
    assert (agilent["functions"], agilent["never"], agilent["private"]) == (2, 1, 1)
    assert got["Figures and export"]["never"] == 0
    assert got["Page: workers and engine calls"]["never"] == 1 and got["Page: workers and engine calls"]["list"] == []


def test_a_function_inside_a_listed_one_is_not_listed_twice():
    rows = [{"file": "a.js", "name": "outer", "line": 1, "last": 9, "size": 90}, {"file": "a.js", "name": "inner", "line": 2, "last": 3, "size": 20}, {"file": "a.js", "name": "next", "line": 10, "last": 12, "size": 20}]
    assert [r["name"] for r in coverage_map.outer(rows)] == ["outer", "next"]
