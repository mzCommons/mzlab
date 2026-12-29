"""The Python reference reads subscript counts as digits, like the engine; superscripts and misplaced subscripts stay unreadable."""
import pytest
from mzlab.chem.elements import parse_formula
from mzlab.i18n import UserError


@pytest.mark.parametrize("sub, plain", [("C₁₂H₂₂O₁₁", "C12H22O11"), ("Ca(OH)₂", "Ca(OH)2"), ("C1₂H₂2", "C12H22"), ("C₃₄H₅₆N₇₈O₉₀", "C34H56N78O90")])
def test_subscript_counts_read_as_digits(sub, plain):
    assert parse_formula(sub, True) == parse_formula(plain, True)


@pytest.mark.parametrize("text", ["₂H", "C₁₂⁺", "C¹²"])
def test_other_unicode_digits_stay_refused(text):
    with pytest.raises(UserError):
        parse_formula(text, True)
