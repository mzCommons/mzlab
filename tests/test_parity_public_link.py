"""«Open link» reads the same on the site and in the program: the .wasm of mzlab-publink-wasm, through Node, gives the documents and the errors that the test of
crates/mzlab-core/src/publink gives on the same invented answers (tests/data/public_link), and refuses a file that is not whole. No network. Skipped without cargo, wasm-bindgen or node.
The hosts of the program are the ones of the privacy page, and the page's own scripts name no other."""
import json
import re
import subprocess
import zipfile
from pathlib import Path

from cargo_util import build, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "tests" / "data" / "public_link"
wasm_only, test_the_tools_are_there_in_ci = wasm_leg()


def test_every_host_is_on_the_privacy_page():
    code = (ROOT / "crates/mzlab-core/src/publink.rs").read_text(encoding="utf-8")
    m = re.search(r"pub const HOSTS: \[&str; \d+\] = \[(.*?)\];", code, re.S)
    assert m
    hosts = re.findall(r'"([^"]+)"', m.group(1))
    page = re.sub(r"<!--.*?-->", "", (ROOT / "docs/users/privacy.md").read_text(encoding="utf-8"), flags=re.S)
    assert len(hosts) >= 6 and [h for h in hosts if h not in page] == []


def test_the_page_builds_no_address():
    # the addresses come from the engine, which checks each host: the page's code holds none
    for f in ("public-link.js", "public-link-worker.js"):
        assert "://" not in (ROOT / "mzlab/web" / f).read_text(encoding="utf-8"), f


@wasm_only
def test_the_site_gives_the_same_documents(tmp_path):
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-publink-wasm")
    subprocess.run(["wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path), str(ROOT / "target/wasm32-unknown-unknown/release/mzlab_publink_wasm.wasm")], check=True, capture_output=True)
    r = subprocess.run(["node", str(ROOT / "tests/public_link_wasm_node.js"), str(tmp_path), str(DATA)], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-2000:]
    got = json.loads(r.stdout)
    for case, g in zip(json.loads((DATA / "cases.json").read_text()), got["out"], strict=True):
        if "error" in case:
            assert g == case["error"], case["link"]
        else:
            assert g == {"asks": case["asks"], "doc": (DATA / case["doc"]).read_text(encoding="utf-8")}, case["link"]
    names = [(r["name"], r["known"], r["bytes"]) for r in got["inside"]["runs"]]
    assert got["inside"]["inside"] == "A.zip" and names == [("S.d", True, 900), ("day 1/a.mzML", True, 40), ("notes.txt", False, 200_000)]
    assert len(got["wanted"]) == 1 and got["notZip"] == "err.publink.notZip"
    # the piece is an archive that any program reads
    with zipfile.ZipFile(tmp_path / "cut.zip") as z:
        assert z.namelist() == ["day 1/a.mzML"] and z.testzip() is None and z.read("day 1/a.mzML") == b"<mzML>invented</mzML>" + b" " * 19
    assert got["checks"] == [None] + ["err.publink.damaged"] * 3
    assert got["unknown"] is True and got["hosts"] == [True, False, False, False]
