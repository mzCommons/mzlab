"""tools/verifica_alone.py: the second run of a red e2e adds a note and never turns the red into a pass."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import verifica_alone as v  # noqa: E402

RED = ("e2e_a", "FAIL", 3.0, ["first cause"])


def again(state, calls):
    def one(n):
        calls.append(n)
        return n, state, 2.0, [] if state == "OK" else ["same cause"]
    return one


def test_a_green_second_run_leaves_the_test_red():
    calls = []
    out = v.second_look([RED, ("e2e_b", "OK", 1.0, [])], again("OK", calls), None)
    assert calls == ["e2e_a"] and [r[1] for r in out] == ["FAIL", "OK"]
    assert out[0][3][0] == "first cause" and "again alone: OK" in out[0][3][1]


def test_a_red_second_run_says_so():
    out = v.second_look([RED], again("FAIL", []), None)
    assert out[0][1] == "FAIL" and "again alone: FAIL" in out[0][3][1] and "same cause" in out[0][3][1]


def test_many_reds_a_spent_budget_and_other_stages_run_nothing():
    calls = []
    many = [(f"e2e_{i}", "FAIL", 1.0, ["x"]) for i in range(v.MOST + 1)]
    assert v.second_look(many, again("OK", calls), None) == many
    assert "no time left" in v.second_look([RED], again("OK", calls), 100.0, now=lambda: 0.0)[0][3][1]
    other = [("pytest", "FAIL", 1.0, ["x"]), ("e2e_c", "FAIL", 0, ["TIMEOUT budget, not run"])]
    assert v.second_look(other, again("OK", calls), None) == other
    assert calls == []
