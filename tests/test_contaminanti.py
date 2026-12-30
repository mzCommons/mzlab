"""WP-H11: the list of known contaminants (m/z computed from the formulas), the series and the matching engine (web/liste.js run by node), the CSV of the laboratory."""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))
import generate_contaminants as g  # noqa: E402
from mzlab.chem.contaminants import builtin, expand  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CHEM = ROOT / "mzlab" / "chem"


def one(i, ad, n=None):
    r = [x["mz"] for x in builtin()["items"] if x["id"] == i and x["adduct"] == ad and (n is None or (x["series"] or {}).get("n") == n)]
    assert len(r) == 1, (i, ad, r)
    return r[0]


def test_computed_values_of_the_prompt():
    assert one("siloxano_ciclico", "[M+H]+", 6) == pytest.approx(445.1200, abs=5e-5)
    assert one("siloxano_ciclico", "[M+NH4]+", 6) == pytest.approx(462.1466, abs=5e-5)
    assert one("erucamide", "[M+H]+") == pytest.approx(338.3417, abs=5e-5)
    assert one("dbp", "[M+H]+") == pytest.approx(279.1591, abs=5e-5)
    assert one("dehp", "[M+H]+") == pytest.approx(391.2843, abs=5e-5)
    assert one("dehp", "[M+Na]+") == pytest.approx(413.2662, abs=5e-5)
    assert one("peg", "[M+NH4]+", 8) == pytest.approx(388.2541, abs=5e-5)


def test_peg_series_and_double_charge():
    a, b = one("peg", "[M+NH4]+", 8), one("peg", "[M+NH4]+", 9)
    assert b - a == pytest.approx(44.02621, abs=1e-4)
    # [M+2H]2+ of n=12: (M + 2 H+) / 2
    m = 12 * 44.0262 + 18.0106
    assert one("peg", "[M+2H]2+", 12) == pytest.approx((m + 2 * 1.007276) / 2, abs=1e-3)
    assert one("siloxano_ciclico", "[M+H]+", 7) - one("siloxano_ciclico", "[M+H]+", 6) == pytest.approx(74.0188, abs=1e-3)


def test_negative_polarity_and_mz_only():
    it = [x for x in builtin()["items"] if x["id"] == "phosphoric_acid"][0]
    assert it["pol"] == -1 and it["mz"] == pytest.approx(96.9696, abs=5e-4)
    assert one("tfa", "[M-H]-") == pytest.approx(112.9856, abs=5e-4)
    sm = expand({"id": "x", "name": "solo m/z", "formula": None, "mz": 123.4567, "polarity": "negative", "source": "prova"})
    assert len(sm) == 1 and sm[0]["mzonly"] and sm[0]["pol"] == -1 and sm[0]["mz"] == 123.4567
    assert {x["pol"] for x in builtin()["items"]} == {1, -1}


def test_keller_entries_expand_and_match():
    """Every entry comes from Keller 2008 and expands; masses computed by us (not copied from the table) of some of the entries added after the comparison."""
    d = json.loads((ROOT / "mzlab/chem/contaminants.json").read_text(encoding="utf-8"))
    assert all(e["source"] == "Keller 2008" for e in d["entries"])
    assert len({e["id"] for e in d["entries"]}) == len(d["entries"])
    for e in d["entries"]:
        its = expand(e)
        assert its and all(x["mz"] > 0 for x in its), e["id"]
    assert one("tween_c18h34o6", "[M+Na]+", 10) == pytest.approx(809.4869, abs=2e-3)
    assert one("tween_c24h44o6", "[M+Na]+", 20) == pytest.approx(1331.8273, abs=2e-3)
    assert one("trit_c15h24o", "[M+H]+", 5) == pytest.approx(441.3211, abs=2e-3)
    assert one("siloxano_ciclico", "[M+H-CH4]+", 6) == pytest.approx(429.0887, abs=2e-3)
    assert one("pep_slpr", "[M+H]+") == pytest.approx(472.2878, abs=2e-3)
    assert one("diisoottilftalato_dimero", "[M+Na]+") == pytest.approx(803.5432, abs=2e-3)
    assert one("dehp", "[M+CH3CN+Na]+") == pytest.approx(454.2928, abs=2e-3)


def test_every_entry_has_source_and_ions():
    d = json.loads((ROOT / "mzlab/chem/contaminants.json").read_text(encoding="utf-8"))
    for e in d["entries"]:
        assert e["source"] and e["id"]
        if e.get("formula") is not None:
            assert e["ions"], e["id"]
    assert len(expand(d["entries"][0])) > 100                      # a polymer gives one set of ions for each n


NODE = shutil.which("node")


@pytest.mark.skipif(not NODE, reason="node not available")
def test_list_engine_with_node(tmp_path):
    code = r"""
globalThis.NOMI = require(process.argv[1].replace(/[^\/\\]*$/, 'nomi.js'));
const L = require(process.argv[1]);
const items = JSON.parse(require('fs').readFileSync(process.argv[2], 'utf8'));
const idx = L.buildIndex([{ id: "keller", name: "K", items }, L.labList([{ mz: 123.4567, name: "mio", formula: "", polarity: 1, note: "bianco" }])]);
const out = {};
out.hit = L.find(idx, "positive", 445.1200, 5).map(x => x.name);
out.miss = L.find(idx, "positive", 445.2200, 5).length;
out.neg = L.find(idx, "negative", 445.1200, 5).length;
out.lab = L.find(idx, "positive", 123.4567, 5).map(x => x.list);
out.tolLow = L.tolDa(100, 5);
const peg = items.filter(x => x.id === "peg" && x.adduct === "[M+NH4]+").sort((a, b) => a.series.n - b.series.n);
const mzs = peg.filter(x => x.series.n >= 7 && x.series.n <= 11).map(x => x.mz).concat([500.5]);
const runs = L.seriesRuns(idx, "positive", mzs, 5);
out.runs = [...new Set(runs.values())];
out.two = L.seriesRuns(idx, "positive", peg.filter(x => x.series.n === 7 || x.series.n === 9).map(x => x.mz), 5).size;
out.tip = L.tipHtml(L.find(idx, "positive", 445.1200, 5), runs).includes("Compatible with a known contaminant");
out.none = L.tipHtml([], runs);
out.csv = L.csvOut([{ mz: 100.1, name: 'a, "b"', formula: "C2H6", polarity: -1, note: "x" }]);
console.log(JSON.stringify(out));
"""
    items = builtin()["items"]
    f = tmp_path / "items.json"; f.write_text(json.dumps(items), encoding="utf-8")
    r = subprocess.run([NODE, "-e", code, str(ROOT / "mzlab/web/liste.js"), str(f)], capture_output=True, text=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    o = json.loads(r.stdout)
    assert any("polysiloxane" in n for n in o["hit"]) and o["miss"] == 0 and o["neg"] == 0
    assert o["lab"] == ["laboratorio"] and o["tolLow"] == 0.001
    assert o["runs"] == ["serie PEG (n = 7-11)"] and o["two"] == 0          # three consecutive members are needed
    assert o["tip"] and o["none"] == ""
    assert o["csv"].strip() == 'mz,name,formula,polarity,note\n100.1,"a, ""b""",C2H6,negative,x'


def test_static_file_equals_the_route():
    from mzlab.api import dispatch
    from mzlab.app import App
    code, _ctype, body, _h = dispatch(App(), "GET", "/api/contaminants", {})
    assert code == 200
    assert g.OUT.read_text(encoding="utf-8") == body.decode("utf-8") == g.text()
    assert [l["id"] for l in json.loads(g.OUT.read_text(encoding="utf-8"))["lists"]] == ["keller", "pesticides", "additives", "environment"]


def test_every_entry_has_a_name_and_class():
    d = json.loads((CHEM / "contaminants.json").read_text(encoding="utf-8"))
    assert not [e["id"] for e in d["entries"] if not e["name"] or not e["class"]], "entries without a name or class"
    assert d["name"] and d["license"] and not (CHEM / "contaminants_en.json").exists(), "one English file, no translation sidecar"


def test_builtin_carries_one_set_of_names():
    b = builtin()
    assert b["name"] and all(i["name"] and i["cls"] for i in b["items"]) and not [k for i in b["items"] for k in i if k.endswith("_en")]


def test_more_lists_are_computed_labelled_and_apart_from_calibration():
    from mzlab.chem.contaminants import links, more
    from mzlab.chem.elements import parse_formula
    got = {l["id"]: l for l in more()}
    assert list(got) == ["additives", "environment"]
    for l in got.values():
        assert l["license"] and l["info"]["version"] and l["info"]["date"] and l["calibration"] is False
        assert not [i for i in l["items"] if i["mzonly"]], "every ion comes from a formula"
    def mz(lid, i, ad, n=None):
        r = [x["mz"] for x in got[lid]["items"] if x["id"] == i and x["adduct"] == ad and (n is None or x["series"]["n"] == n)]
        assert len(r) == 1, (i, ad)
        return r[0]
    assert mz("additives", "dep", "[M+H]+") == pytest.approx(223.0965, abs=5e-5)
    assert mz("additives", "bpa", "[M-H]-") == pytest.approx(227.1078, abs=5e-5)
    assert mz("environment", "caffeine", "[M+H]+") == pytest.approx(195.0876, abs=5e-5)
    assert mz("environment", "sds", "[M-H]-") == pytest.approx(265.1479, abs=5e-5)
    assert mz("environment", "npeo", "[M+Na]+", 2) - mz("environment", "npeo", "[M+Na]+", 1) == pytest.approx(44.02621, abs=1e-4)
    for l in got.values():
        for e in json.loads((CHEM / "contaminants_more.json").read_text(encoding="utf-8"))["lists"]:
            if e["id"] != l["id"]:
                continue
            ids = [x["id"] for x in e["entries"]]
            assert len(ids) == len(set(ids))
            for x in e["entries"]:                      # even-electron neutrals: the double-bond count is an integer
                if x.get("family"):                     # generated members: test_plastic_additives_list
                    continue
                f = parse_formula(x["formula"])
                if "series" in x or x["ions"] == ["[M]+"]:
                    continue
                h = f.get("H", 0) + sum(f.get(k, 0) for k in ("F", "Cl", "Br", "I")); n = f.get("N", 0) + f.get("P", 0)
                assert (2 * f.get("C", 0) + 2 + n - h) % 2 == 0, x["id"]
    ls = links()
    assert ls and all(x["url"].startswith("https://") and x["license"] and x["note"] for x in ls)


def test_plastic_additives_list():
    """CONT-PLASTIC-ADDITIVES: use and source on every entry, CAS check digits, and the generated family of ethoxylated alkylamines."""
    from mzlab.chem.contaminants import more
    from mzlab.chem.elements import mass, parse_formula
    data = next(x for x in json.loads((CHEM / "contaminants_more.json").read_text(encoding="utf-8"))["lists"] if x["id"] == "additives")
    assert data["name"] == "Plastic additives"
    for e in data["entries"]:
        assert e["use"] and e["source"] and e["ions"], e["id"]
        if "cas" in e:
            digits = e["cas"].replace("-", "")
            assert sum(i * int(d) for i, d in enumerate(digits[-2::-1], 1)) % 10 == int(digits[-1]), e["id"]
    items = next(x for x in more() if x["id"] == "additives")["items"]
    family = {(i["id"], i["formula"]): i for i in items if i["id"].startswith("alkylamine_eo_c") and i["adduct"] == "[M+H]+"}
    assert len(family) == 11 * 3
    for c in range(8, 19):
        for k in (2, 3, 4):
            fm = f"C{c + 2 * k}H{2 * (c + 2 * k) + 3}NO{k}"
            i = family[f"alkylamine_eo_c{c}", fm]
            assert i["mz"] == pytest.approx(mass(parse_formula(fm)) + 1.007276, abs=2e-4)
            assert i["use"] == "Antistatic agent" and i["series"]["n"] == k
            # diethanolamine ion, its water loss, and the loss of water from [M+H]+
            assert i["frags"] == pytest.approx([88.07569, 106.08626, i["mz"] - 18.01056], abs=2e-4)
    dodecyl = family["alkylamine_eo_c12", "C16H35NO2"]
    assert dodecyl["name"] == "N,N-bis(2-hydroxyethyl)dodecylamine" and dodecyl["cas"] == "1541-67-9"
    assert dodecyl["mz"] == pytest.approx(274.2741, abs=5e-5)
    mz = {(i["id"], i["adduct"]): i["mz"] for i in items}
    assert mz["dtbp", "[M-H]-"] == pytest.approx(205.1598, abs=5e-4)
    assert mz["palmitamide", "[M+H]+"] == pytest.approx(256.2635, abs=5e-4)
    assert mz["irganox3114", "[M+Na]+"] == pytest.approx(806.5079, abs=5e-4)


def test_predicted_negative_adducts_are_computed_and_marked():
    """CONT-NEG-IONS: the polyether chains, fatty acids, bisphenols and parabens get formate, acetate or chloride adducts computed from the formula; they say so and double the negative ions."""
    from mzlab.chem.contaminants import PREDICTED_NOTE, ion_shift, lists
    items = [i for lst in lists() for i in lst["items"]]
    guess = [i for i in items if i.get("predicted")]
    assert guess and all(i["pol"] == -1 and i["note"].endswith(PREDICTED_NOTE) and i["formula"] for i in guess)
    assert sum(1 for lst in lists() if lst["id"] in ("keller", "additives", "environment") for i in lst["items"] if i["pol"] < 0) >= 2 * 92
    mol = (one("peg", "[M+H]+", 10) - ion_shift("[M+H]+")[0])
    for ad in ("[M+HCOO]-", "[M+CH3COO]-", "[M+Cl]-"):
        assert one("peg", ad, 10) == pytest.approx(mol + ion_shift(ad)[0], abs=2e-5)   # from the formula and the shared adduct table, never typed
    assert all("predicted" not in i for i in builtin()["items"] if i["adduct"] == "[M-H]-" and i["id"] == "palmitico")   # an observed ion keeps no mark
