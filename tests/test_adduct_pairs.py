"""The mass differences that the spectrum ruler and the map name as adduct exchanges, against the masses of their formulas."""
import json
import re
import subprocess
from pathlib import Path

SOURCE = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "spettro.js"
H, C, N, O, NA, K, CL = 1.00782503, 12.0, 14.00307401, 15.99491462, 22.98976928, 38.96370649, 34.96885268
# exchange -> what the heavier ion has more than the lighter one
EXPECTED = {
    "Na⁺/H⁺": NA - H,
    "NH₄⁺/H⁺": N + 3 * H,
    "K⁺/H⁺": K - H,
    "[M+Cl]⁻/[M−H]⁻": CL + H,
    "[M+HCOO]⁻/[M−H]⁻": C + 2 * H + 2 * O,
}


def _run(expression: str):
    """The value of a JS expression evaluated after the adduct list and its reader, taken from the page's own source."""
    text = SOURCE.read_text(encoding="utf-8")
    pairs = re.search(r"^const AD_PAIRS = .*?^\}\);$", text, re.S | re.M).group(0)
    reader = re.search(r"^function adductPair\(.*?^\}$", text, re.S | re.M).group(0)
    js = f"{pairs}\n{reader}\nconsole.log(JSON.stringify({expression}));"
    return json.loads(subprocess.run(["node", "-e", js], capture_output=True, text=True, encoding="utf-8", check=True).stdout)


def test_every_difference_is_the_mass_of_its_formula():
    pairs = {short: dm for group in _run("AD_PAIRS").values() for dm, short, _ in group}
    assert pairs.keys() == EXPECTED.keys()
    for short, dm in pairs.items():
        assert abs(dm - EXPECTED[short]) < 1e-4, short


def test_formate_is_named_and_nitrogen_dioxide_is_not():
    formate, no2 = EXPECTED["[M+HCOO]⁻/[M−H]⁻"], N + 2 * O
    named = _run(f'[{formate}, {no2}].map(dm => (adductPair(dm, true, "negative") || {{}}).short || null)')
    assert named == ["[M+HCOO]⁻/[M−H]⁻", None]
