"""The tracks of the emerging-signals report in the browser: `flow_report_map` of the flowemerging .wasm (through Node) gives the bytes of
`mzlab-cli flow report --inputs REQUEST --map`. Invented values only.
Skipped without cargo, wasm-bindgen or node on a local machine; in CI it fails instead."""
import json
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

FILES = [{"file_uid": "f1", "campaign": "a", "role": "sample", "sample_exclusion": ""},
         {"file_uid": "f2", "campaign": "b", "role": "sample", "sample_exclusion": ""}]


def cell(state, apex):
    return {"state": state, "area": None if state == "absent" else 5, "apex": apex}


def row(i, uid, a, b):
    return {"id": i, "row_uid": uid, "evidence": "e", "level": None, "mz": 300.1, "rt": 5.0, "polarity": "+", "adduct": "[M+H]+",
            "cells": [cell(a, 5.0), cell(b, 5.1)]}


ROWS = [row(1, "x1", "detected", "absent"), row(2, "x2", "absent", "detected")]
REQUEST = {"files": FILES, "settings": {"campaigns": ["a", "b"]},
           "attrib": {"schema": "attrib/1", "files": [{"file": "a.mzML", "file_uid": "f1"}, {"file": "b.mzML", "file_uid": "f2"}],
                      "rows": ROWS, "measures": [{"id": r["id"], "cells": r["cells"]} for r in ROWS]}}


@pytest.fixture(scope="module")
def package(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowemerging")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"),
        str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_emerging")))
    return d


def test_the_wasm_gives_the_bytes_of_the_cli(package, tmp_path):
    request = tmp_path / "request.json"
    request.write_text(json.dumps(REQUEST))
    run("node", str(ROOT / "tests" / "flow_emerging_node.js"), str(package / "pkg"), str(request), str(package / "out"))
    native = cli("flow", "report", "--inputs", str(request), "--map")
    got = (package / "out").read_text()
    assert got == native.stdout.removesuffix("\n")   # the CLI ends its output with one newline
    doc = json.loads(got)
    assert doc["schema"] == "emerging-map/1" and [t["track_id"] for t in doc["tracks"]] == ["t:x1"]
