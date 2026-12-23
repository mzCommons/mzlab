"""The role words of a lab in the site: the lazy .wasm `search` (crates/mzlab-search-wasm, `samples_model`, the call rust-rolewords.js makes for an
`api/samples/model` request with `roles`) answers tests/dati/role_words.json byte for byte, like the app (crates/mzlab-desktop/tests/parity_role_words.rs);
its `samples` part is what `mzlab-cli sample table --role` prints. A bad role is a keyed JSON error. Skipped without cargo, wasm-bindgen or node on a
machine, never in CI."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("rolewords")
    build("-p", "mzlab-cli")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-search-wasm")))
    return d / "pkg"


def test_the_wasm_answers_the_fixture_and_its_samples_are_the_cli_table(pkg, tmp_path):
    fx = json.loads((ROOT / "tests" / "dati" / "role_words.json").read_text(encoding="utf-8"))
    assert len(fx["cases"]) >= 2
    for c in fx["cases"]:
        # json.dumps keeps the order of the roles, which is their priority
        site = run("node", "tests/rolewords_wasm_node.js", str(pkg), json.dumps(c["request"], ensure_ascii=False)).stdout
        assert site == c["answer"], c["name"]
        if "model" in c:
            continue
        names = tmp_path / "names.txt"
        names.write_bytes("\n".join(c["names"]).encode("utf-8"))
        flags = [x for r in c["roles"] for x in ("--role", r)]
        table = cli("sample", "table", "--names", str(names), *flags, runner=lambda *a: run(*a).stdout)
        samples = site[len('{"samples":'):site.index(',"positions":')]
        assert table == samples + "\n", c["name"]


def test_a_bad_role_is_a_keyed_error(pkg):
    r = subprocess.run(["node", "tests/rolewords_wasm_node.js", str(pkg), '{"roles":{"darkish":["dc"]},"files":[]}'], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 1 and json.loads(r.stderr)["error_key"] == "error.badRole", r.stderr


def test_the_name_preview_of_the_wasm_is_the_cli_preview_byte_for_byte(pkg, tmp_path):
    names = ["BT02_S07_t0_rep2", "QC01_POS", "S_30min_gradient", "rinse_LQC", "AB_t5min", "CD_t10min"]
    site = run("node", "tests/rolewords_wasm_node.js", str(pkg), json.dumps({"names": names}), "samples_preview").stdout
    f = tmp_path / "names.txt"
    f.write_bytes("\n".join(names).encode("utf-8"))
    assert cli("sample", "preview", "--names", str(f), runner=lambda *a: run(*a).stdout) == site + "\n"
    # a request without names is a keyed error
    r = subprocess.run(["node", "tests/rolewords_wasm_node.js", str(pkg), "{}", "samples_preview"], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 1 and json.loads(r.stderr)["error_key"] == "error.badSamples", r.stderr
