"""Assign gives the level gates the same inputs as the What is it? window (#6191): the library peak count and the explained share come from the hit."""
from pathlib import Path

SRC = (Path(__file__).resolve().parent.parent / "mzlab/web/ident-assign.js").read_text(encoding="utf-8")


def test_assign_passes_the_peak_count_and_explained_share_of_the_hit():
    assert "nlib: x.nlib" in SRC and "explained: x.explained" in SRC and "entDn: x.entDn" in SRC
    assert "nlib: 1" not in SRC
