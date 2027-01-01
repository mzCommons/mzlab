"""A limit shown to the user must be possible: no lost exponent, no figures glued together, no group number read as a limit."""

import csv
import re
from pathlib import Path

LISTS = Path(__file__).resolve().parents[1] / "mzlab" / "data" / "regulatory" / "lists"
# One figure as the acts print it: a decimal comma, a space between thousands, an optional power of ten.
FIGURE = r"(?:\d{1,3}(?: \d{3})+|\d*[.,]?\d+)(?: [×x] 10⁻?[⁰¹²³⁴⁵⁶⁷⁸⁹]+)?"
ONE = re.compile(rf"(?:≤ |Σ = )?{FIGURE}")
ALTERNATIVES = re.compile(rf"(?:{FIGURE}|not applicable)(?: or (?:{FIGURE}(?:\(\*\))?|not applicable))+ \(see the act\)")
WORDS = ("not applicable", "not derived", "ND", "No individual MCL")
# The largest figure any of these limits can have, in its own unit.
MOST = 1_000_000


def _limits():
    for path in sorted(LISTS.glob("*.csv")):
        with path.open(encoding="utf-8", newline="") as handle:
            for row in csv.DictReader(handle, delimiter=";"):
                for part in re.split(r" ; (?=[A-Za-z][^;=]*=)", row["list_attribute"]):
                    label, eq, value = part.partition("=")
                    if eq and re.search(r"MCL|MRL|EQS|SML|LOQ|standard|value", label):
                        yield path.stem, row["name"], label, value


def _number(figure):
    return float(figure.split(" ×")[0].split(" x ")[0].replace(" ", "").replace(",", "."))


def test_no_limit_is_impossible():
    bad = []
    seen = 0
    for list_id, name, label, value in _limits():
        seen += 1
        plain = value.removesuffix(" µg/L").removesuffix(" (unitless)").removesuffix(" mg/l")
        why = None
        if re.search(r"[×x] 10(?![⁰¹²³⁴⁵⁶⁷⁸⁹⁻])", value):
            why = "power of ten without its exponent"
        elif "group restriction" in label:
            if not re.fullmatch(r"\(?\d+\)?(?:,? \(?\d+\)?)*", value):
                why = "not a group restriction number"
        elif label.startswith(("SML", "MCL", "MRL", "max LOQ", "guidance")):
            if not (plain in WORDS or ONE.fullmatch(plain) or ALTERNATIVES.fullmatch(plain)):
                why = "not one figure"
            elif ONE.fullmatch(plain) and "Σ" not in plain and _number(plain.removeprefix("≤ ")) > MOST:
                why = "too large: figures glued together?"
        elif re.fullmatch(r"[\d ,.]+", plain) and not (ONE.fullmatch(plain) and _number(plain) <= MOST):
            why = "figures glued together"
        if why:
            bad.append((list_id, name[:40], label, value[:60], why))
    assert seen > 300
    assert not bad
