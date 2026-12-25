"""tools/ci_pytest_doppi.py: the 3.11 job of a pull request with a Rust change leaves the slow files to the solo311 shard of main, except the test of a .wasm the diff can change."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import ci_pytest_doppi as ci  # noqa: E402
import pytest  # noqa: E402


def test_a_rust_change_leaves_the_slow_files_to_main():
    assert ci.to_skip(["crates/mzlab-cli/src/main.rs", "docs/x.md"]) == ci.MAIN_ONLY
    assert ci.to_skip(["crates/mzlab-chem/src/lib.rs"]) == ci.MAIN_ONLY


@pytest.mark.parametrize("f", ["crates/mzlab-feat/src/lib.rs", "crates/mzlab-feat-wasm/src/lib.rs", "crates/mzlab-core/src/lib.rs", "Cargo.lock", "tests/test_feat_wasm.py", "tests/feat_wasm_node.js",
                               "tests/golden/feat/cinetica_v1.json"])
def test_a_change_that_reaches_the_feature_wasm_keeps_its_test(f):
    """A fill that differed between node and the engine was merged: the pull request had left test_feat_wasm.py out and nothing else ran it."""
    assert ci.to_skip([f, "crates/mzlab-cli/src/main.rs"]) == [t for t in ci.MAIN_ONLY if t != "tests/test_feat_wasm.py"]


def test_the_kept_files_name_the_packages_their_test_builds():
    for t, packages in ci.KEPT.items():
        text = (ROOT / t).read_text(encoding="utf-8")
        assert t in ci.MAIN_ONLY and set(re.findall(r'"-p", "([\w-]+)"', text)) == set(packages)


def test_no_rust_change_keeps_every_test():
    assert ci.to_skip(["mzlab/web/shell.js", "docs/x.md", "tools/verifica.py"]) == []
    assert ci.to_skip([]) == []


def test_every_skipped_file_exists_and_main_runs_it_in_solo311():
    solo = (ROOT / "tools/pytest_solo_311.txt").read_text(encoding="utf-8").splitlines()
    for f in ci.MAIN_ONLY:
        assert (ROOT / f).is_file(), f
        assert f in solo, f"the solo311 shard does not run {f}"
    test = (ROOT / ".github/workflows/test.yml").read_text(encoding="utf-8")
    assert '- {python: "3.11", parte: solo311}' in test and 'done < tools/pytest_solo_311.txt' in test
    # only a pull request has a base in the two steps that leave tests out: a push to main and a merge group get none, and no base keeps every test
    for step in ("doppi", "aree"):
        body = test.split(f"- id: {step}\n", 1)[1].split("\n      - ", 1)[0]
        assert "BASE: ${{ github.event.pull_request.base.sha }}\n" in body, step
    assert "\n  push:\n    branches: [main]\n" in test


def test_a_change_of_the_slow_file_itself_runs_it():
    for f in ci.MAIN_ONLY:
        assert ci.to_skip([f]) == [], f
    assert ci.rust_gira([".github/workflows/rust.yml"])


def test_a_file_the_crates_read_runs_rust_yml_and_skips_the_slow_files():
    assert ci.rust_gira(["mzlab/web/lang/en/errors-flow.js"]) and ci.to_skip(["mzlab/web/lang/en/errors-flow.js"])
    assert "tests/test_flow_determinismo.py" in ci.to_skip(["tests/golden/feat/cinetica_v1.json"])


def test_a_pull_request_never_runs_the_wasm_job_and_main_always_does():
    rust = (ROOT / ".github/workflows/rust.yml").read_text(encoding="utf-8")
    assert 'if [ "$GITHUB_EVENT_NAME" = pull_request ]; then PRW=false; else PRW=true; fi' in rust
    assert not re.search(r'wasm=\$PRW" >> "\$GITHUB_OUTPUT"; else', rust)
