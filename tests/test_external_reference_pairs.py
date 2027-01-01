"""tools/external_reference.py: which mzLab trace is compared with which reference trace, when the rounded data keys of two transitions cross."""
from test_riferimento_esterno import _pair


def _trace(name: str, q1: float, y: float, q3: float = 100.0) -> dict:
    return {"id": name, "ms": True, "polarity": "+", "q1": q1, "q3": q3, "time": [0.0, 1.0, 2.0], "intensity": [0.0, y, 0.0]}


def test_rounded_keys_that_cross_do_not_swap_two_transitions():
    def pair(a, b):
        return _pair([_trace("a", 300.0, a), _trace("b", 301.0, b)], [_trace("a", 300.0, 100.0), _trace("b", 301.0, 100.0006)])

    assert not pair(100.0, 100.0006).failed()
    assert not pair(100.0006, 100.0).failed()             # each key equals the other transition's, both are within the tolerances
    assert pair(100.002, 100.0006).failed() == {"chrom_paired"}
    assert pair(100.0006, 300.0).failed() == {"chrom_paired"}     # "a" is within the tolerances, "b" is off
    swapped = _pair([_trace("a", 300.0, 7.0), _trace("b", 301.0, 5.0)], [_trace("a", 300.0, 5.0), _trace("b", 301.0, 7.0)])
    assert swapped.bad == {"chrom_q1q3": 2}               # data under the other transition's masses: still told


def test_the_same_transition_is_paired_when_the_two_converters_name_it_differently():
    ref = [_trace("SRM SIC 300,100", 300.0, 100.0), _trace("SRM SIC 301,100", 301.0, 100.0006)]
    assert not _pair([_trace("SRM SIC Q1=300 Q3=100", 300.0, 100.0006), _trace("SRM SIC Q1=301 Q3=100", 301.0, 100.0)], ref).failed()
