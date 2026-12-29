"""The sets of reactions the Flow page offers are the sets of the rule file that can be used (#7767)."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def usable():
    """The profiles of `regole_tp_3.json` that are not frozen, the default first."""
    doc = json.loads((ROOT / "TP_Mine" / "data" / "regole_tp_3.json").read_text(encoding="utf-8"))
    names = [n for n, p in doc["profiles"].items() if not p.get("frozen")]
    return [doc["default_profile"]] + [n for n in names if n != doc["default_profile"]]


def offered():
    """Every set of the rule file the page can ask for: the base of the degradation, the sets of the water, and the metabolism."""
    js = (ROOT / "flow" / "lazy" / "flow-button-tp.js").read_text(encoding="utf-8")
    block = re.search(r"const REACTIONS = \{(.*?)\};", js, re.S).group(1)
    base = re.search(r'base: "(\w+)"', block).group(1)
    water = re.findall(r'\["(\w+)", "flow\.tp\.water\.\w+"\]', block)
    return [base, re.search(r'metabolism: "(\w+)"', block).group(1)] + water


def test_the_page_offers_every_usable_set_of_reactions_and_no_other():
    assert sorted(offered()) == sorted(usable()), "a set added to or frozen in regole_tp_3.json goes in REACTIONS of flow-button-tp.js, with its text in lang/en/flow-button.js"
    assert offered()[0] == usable()[0], "the base of the degradation is the default set of the rule file"


def test_each_offered_set_has_its_text():
    lang = (ROOT / "mzlab" / "web" / "lang" / "en" / "flow-button.js").read_text(encoding="utf-8")
    js = (ROOT / "flow" / "lazy" / "flow-button-tp.js").read_text(encoding="utf-8")
    for key in re.findall(r'"(flow\.tp\.(?:water|profile)\.\w+)"', js):
        assert f'"{key}":' in lang, key
