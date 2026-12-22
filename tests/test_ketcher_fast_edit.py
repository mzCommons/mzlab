"""The vendored Ketcher has the two changes of tools/ketcher_fast_edit.py, and the tool finds their places in the original text and does nothing twice."""
import importlib.util
import pathlib

import pytest

ROOT = pathlib.Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("ketcher_fast_edit", ROOT / "tools" / "ketcher_fast_edit.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

ORIGINAL = ("U.atoms.forEach(function(J,N){(d===hn.IUPAC||d===hn.Classic)&&J.a.fragment===l&&U.markAtom(N,0)});"
            "var JU=function(H){var g=JU.ps=JU.ps||{};return g[H]};")
CHANGED = ("U.atoms.forEach(function(J,N){(d===hn.IUPAC||d===hn.Classic)&&J.a.fragment===l&&J.a.stereoLabel&&U.markAtom(N,0)});"
           "var JU=function(H){H=String(H);var g=JU.ps=JU.ps||{};return g[H]};")


def test_the_two_places_change_once():
    assert tool.patched(ORIGINAL) == CHANGED
    assert tool.patched(CHANGED) == CHANGED


def test_a_place_that_is_missing_or_double_is_an_error():
    with pytest.raises(ValueError):
        tool.patched("var a=1;")
    with pytest.raises(ValueError):
        tool.patched(ORIGINAL + ORIGINAL)


def test_the_vendored_bundle_is_changed():
    text = tool.bundle().read_bytes().decode("utf8")
    assert tool.patched(text) == text
