"""The files of a Flow run have the same names on the site as with `flow run` (#7133). The names of the command are the `endings` of crates/mzlab-core/src/flow/check_names.rs, which its own cases
hold to what the executors write. Here: every ending the page's runners write is one of them for the steps of that file, and a text found in the cache takes the name of the step that asks for it
(the key of the cache does not hold the id). Fails in CI without node."""
import json
import os
import re
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]


def endings():
    src = (ROOT / "crates/mzlab-core/src/flow/check_names.rs").read_text(encoding="utf-8")
    body = src[src.index("fn endings") : src.index("/// The plan inputs a step runs once for")]
    arms = re.findall(r'((?:\s*\|?\s*"[a-z0-9_.]+")+)\s*=>\s*\{?\s*&\[([^\]]*)\]', body)
    out = {s: re.findall(r'"([^"]+)"', ends) for steps, ends in arms for s in re.findall(r'"([^"]+)"', steps)}
    assert out["export.fbmn_bundle"] == [".fbmn.quant.csv", ".fbmn.mgf", ".fbmn.pairs.csv"] and len(out) > 30
    return out


def written():
    """(file, ending) of every name `<id><ending>` a runner of the page gives a file."""
    for p in sorted((ROOT / "flow/lazy").glob("flow-*.js")):
        if not re.match(r"flow-(web-|live-jobs)", p.name):
            continue
        for m in re.finditer(r'(?:name|Name): inst\.id \+ "(\.[A-Za-z.]+)"|\[inst\.id(?: \+ "[.\w]+")?, inst\.id \+ "(\.[A-Za-z.]+)"', p.read_text(encoding="utf-8")):
            yield p.name, m.group(1) or m.group(2)


def test_every_name_the_page_writes_is_one_of_the_command():
    known = {e for v in endings().values() for e in v} | {".json", ".mzTab", ".md"}
    got = list(written())
    assert len(got) > 30, got
    assert [g for g in got if g[1] not in known] == []
    tp = [g for g in got if g[0] == "flow-web-tp.js"]
    assert tp and {e for _, e in tp} == {".json", ".csv", ".svg"}, tp  # .csv and .svg: tp.scheme


@pytest.mark.skipif(not shutil.which("node") and not os.environ.get("GITHUB_ACTIONS"), reason="node not available")
def test_a_cached_text_takes_the_name_of_the_step_that_asks():
    p = subprocess.run(["node", str(ROOT / "tests" / "flow_out_names_node.js"), str(ROOT)], capture_output=True, encoding="utf-8", cwd=ROOT)
    assert p.returncode == 0, p.stderr
    got = json.loads(p.stdout)
    assert got["filter"] == {"flt": "flt.json"} and got["dig"] == {"lr": "lr.json"}
    assert got["fbmn"] == {"fb": "fb.fbmn.quant.csv", "fb.mgf": "fb.fbmn.mgf", "fb.pairs": "fb.fbmn.pairs.csv"}
    assert got["semi"] == {"est": "est.semi.csv", "est.model": "est.semi.json"}
    assert got["second"] == "two.union.json" and got["asKept"] == "first.union.json"
    assert got["partial"] == {}
    assert got["scheme"] == {"sch": "sch.csv", "sch.figure": "sch.svg", "sch.evidence": "sch.json"}
    assert got["kept"] == ["sch.csv", "sch.svg", "sch.json", "flt.json", "lr.json", "fb.fbmn.quant.csv", "fb.fbmn.mgf", "fb.fbmn.pairs.csv", "est.semi.csv", "est.semi.json"]
