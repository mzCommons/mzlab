"""tools/verifica.py: an e2e script that skips is SKIP (not OK), a SKIP fails in CI outside tools/skip_ammessi.txt, a known red needs name, browser and first failure line."""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import verifica


def test_skip_line_is_skip_not_ok():
    st, why = verifica.judge_state("SKIP cargo and wasm-bindgen are needed\n", 0)
    assert st == "SKIP" and why == ["SKIP cargo and wasm-bindgen are needed"]
    assert verifica.judge_state("   ('site', 'SKIP site/ or site/static/wasm not built')\n", 0)[0] == "SKIP"


def test_fail_clean_and_exit_code():
    assert verifica.judge_state("  ('step', 'FAIL x')\n", 0)[0] == "FAIL"
    assert verifica.judge_state("ok one\nok two\n", 0) == ("OK", [])
    st, why = verifica.judge_state("ok\n", 1)
    assert st == "FAIL" and "exit with code 1" in why[0]
    assert verifica.judge_state("SKIP x\nFAIL y\n", 0)[0] == "FAIL"          # a failure outranks a skip


def test_ci_turns_an_unlisted_skip_into_a_fail():
    res = [("e2e_a", "SKIP", 0, ["SKIP cargo"]), ("e2e9", "SKIP", 0, ["needs a .dam"]), ("e2e_b", "OK", 1, []), ("e2e (no browser)", "SKIP", 0, ["no browser"])]
    allowed = {"e2e9": "dam"}
    assert [r[1] for r in verifica.ci_skips(res, allowed, True)] == ["FAIL", "SKIP", "OK", "FAIL"]
    assert verifica.ci_skips(res, allowed, False) == res


def test_the_allow_list_names_real_e2e():
    for n in verifica.allowed_skips():
        assert (verifica.E2E / f"{n}.py").exists(), n


def test_known_red_matches_name_browser_and_first_line():
    known = {"e2e_x": "chromium | pixel diff | why"}
    assert verifica.is_known("e2e_x", ["pixel diff on the header"], known, "chromium")
    assert not verifica.is_known("e2e_x", ["pixel diff on the header"], known, "firefox")
    assert not verifica.is_known("e2e_x", ["AssertionError: other"], known, "chromium")
    assert not verifica.is_known("e2e_y", ["pixel diff"], known, "chromium")
    assert not verifica.is_known("e2e_x", ["TIMEOUT budget, not run"], known, "chromium")


def test_an_e2e_that_loads_a_synthetic_only_file_gets_the_synthetic_set():
    """With the lab data beside the checkout, a test that loads a C_, D_, P_ or HR_ file and writes none of its own would not find it."""
    only_synthetic = re.compile(r"""["'](?:C|D|P|HR)_[A-Za-z]""")
    for f in verifica.E2E.glob("e2e*.py"):
        s = f.read_text(encoding="utf-8")
        if "mz(" in s and only_synthetic.search(s) and not re.search(r"dati_sintetici|lib_hr|synth\(", s):
            assert verifica.wants_synthetic(f.stem), f'{f.stem}: tag it "synth" in tools/verifica_needs.py'
