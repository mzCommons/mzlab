"""The built-in molecule catalogue (mzlab/web/molecules/catalogue.csv) is environmental only: built from pesticides.csv and env_compounds.csv (PubChem
descriptors), every record with a real common name, formula agreeing with the SMILES and the mass, the must-have names there, the removed codes gone."""
import collections
import csv
import re
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "tools"))
from mzlab.chem import elements  # noqa: E402
from check_acronyms import weak  # noqa: E402
from classes_structure import classes as structure_classes  # noqa: E402

csv.field_size_limit(1 << 24)
GROUPS = {"pesticide", "pharmaceutical", "contaminant", "transformation_product", "probe"}
KEYS = {"group", "use", "chemical", "parent", "structure"}


def read(path):
    with open(ROOT / path, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh, delimiter=";"))


CAT = read("mzlab/web/molecules/catalogue.csv")
ENV = read("mzlab/chem/env_compounds.csv")


def lines(name):
    return [x.strip() for x in (ROOT / "tests/data" / name).read_text(encoding="utf-8").splitlines() if x.strip() and not x.startswith("#")]


def names(r):
    return {n.strip().lower() for n in [r["name"]] + r["synonyms"].split("|") if n.strip()}


def heavy_atoms(smiles):
    out = collections.Counter()
    for bracket, plain in re.findall(r"\[([^\]]+)\]|(Cl|Br|[BCNOPSFI]|[bcnops])", smiles):
        el = re.match(r"\d*([A-Z][a-z]?|[a-z]{1,2})", bracket).group(1) if bracket else plain
        if el != "H":
            out[el.capitalize()] += 1
    return out


def test_size_and_uniqueness():
    assert 800 <= len(CAT) <= 1228, len(CAT)                       # fewer than the 1228 records of the old catalogue
    for k in ("id", "inchikey", "name"):
        vals = [r[k].lower() for r in CAT]
        assert len(set(vals)) == len(vals), (k, [v for v, n in collections.Counter(vals).items() if n > 1])
    assert all(r["origin"] == "catalog" and r["catalog"] == "hrms" for r in CAT)


def test_every_short_name_finds_all_its_compounds():
    rows = read("mzlab/chem/acronyms.csv")
    pairs = [(r["acronym"].lower(), r["compound"]) for r in rows]
    assert len(set(pairs)) == len(pairs), [p for p, n in collections.Counter(pairs).items() if n > 1]
    assert [r["acronym"] for r in rows if not r["papers"].isdigit()] == [], "run tools/check_acronyms.py"
    assert weak(rows) == [], "a short name with too few papers"
    has = {r["name"]: names(r) for r in CAT}
    assert [(a, c) for a, c in pairs if a not in has[c]] == []
    # CBZ is carbamazepine and carbendazim: both answer, none is chosen for the person
    of = lambda a: {c for x, c in pairs if x == a}
    assert of("degdma") == {"diethylene glycol dimethacrylate"} and of("cbz") == {"carbamazepine", "carbendazim"}


HAND = {"fosetyl"}          # the only rows whose descriptors are hand-given (`query` = hand): no PubChem record is the anion that is measured


def test_the_source_rows_have_their_pubchem_columns():
    assert all(r["formula"] and r["smiles"] and r["inchikey"] for r in ENV)
    assert [r["name"] for r in ENV if not r["pubchem_cid"].isdigit()] == sorted(HAND)
    assert {r["name"] for r in ENV if r["query"] == "hand"} == HAND
    assert {r["group"] for r in ENV} <= GROUPS


@pytest.mark.parametrize("r", CAT, ids=lambda r: r["name"])
def test_every_record_is_consistent(r):
    f = elements.parse_formula(r["molecular_formula"])
    assert elements.fmt(f) == r["molecular_formula"]
    z = int(r["charge"] or 0)
    assert abs(elements.mass(f) - z * elements.ELECTRON - float(r["monoisotopic_mass"])) < 5e-7      # an ion's mass has its electrons taken off
    assert heavy_atoms(r["smiles"]) == collections.Counter({k: v for k, v in f.items() if k != "H"})
    tags = [t for t in r["classes"].split("|") if t]
    assert {t.split(":")[0] for t in tags} <= KEYS
    assert [t for t in tags if t.startswith("structure:")] == structure_classes(r["smiles"])
    assert any(t.startswith("group:") and t[6:] in GROUPS for t in tags)
    # a real name: a word of lower-case letters, or a listed standard abbreviation (PFOA, 2,4,5-T) that carries its spelled-out name as a synonym
    if not re.search(r"[a-z]{4}", r["name"]):
        assert r["name"] in lines("catalogue_abbreviations.txt"), "an abbreviation that is not on the accepted list"
        assert any(re.search(r"[a-z]{6}", n) for n in r["synonyms"].split("|")), "an abbreviation without its full name"


def test_the_must_have_names_are_there_and_the_removed_codes_are_gone():
    have = set().union(*(names(r) for r in CAT))
    assert [n for n in lines("catalogue_must_have.txt") if n.lower() not in have] == []
    assert [n for n in lines("catalogue_removed.txt") if n.lower() in have] == []


def test_every_pesticide_of_the_contaminant_list_is_in_the_catalogue():
    keys = {r["inchikey"] for r in CAT}
    assert [r["name"] for r in read("mzlab/chem/pesticides.csv") if r["inchikey"] not in keys] == []


def test_the_generator_gives_the_file_in_the_repo():
    before = (ROOT / "mzlab/web/molecules/catalogue.csv").read_bytes()
    subprocess.run([sys.executable, str(ROOT / "tools/generate_molecules.py")], check=True, capture_output=True)
    assert (ROOT / "mzlab/web/molecules/catalogue.csv").read_bytes() == before


def test_the_accepted_abbreviations_are_all_in_use():
    shown = {r["name"] for r in CAT if not re.search(r"[a-z]{4}", r["name"])}
    assert shown == set(lines("catalogue_abbreviations.txt"))


IONS = {"diquat": 2, "paraquat": 2, "chlormequat": 1, "mepiquat": 1, "difenzoquat": 1, "dodine": 1, "trimethylsulfonium": 1, "didecyldimethylammonium": 1,
        "benzododecinium": 1, "myristalkonium": 1, "fosetyl": -1}


def test_an_ion_is_listed_as_the_ion_with_its_own_adduct():
    by_name = {r["name"]: r for r in CAT}
    for name, z in IONS.items():
        r = by_name[name]
        assert int(r["charge"]) == z and r["adducts"] == {1: "[M]+", 2: "[M]2+", -1: "[M]-"}[z], name
        assert re.search(r"\+" if z > 0 else r"-\]", r["smiles"]) and "." not in r["smiles"], name      # the ion itself, not a salt
        assert not re.search(r"[+-]\d*$", r["molecular_formula"]), "the charge has its own column"
    assert {r["name"] for r in CAT if r["charge"]} == set(IONS)              # no other record is charged
    assert [r["name"] for r in ENV if r["charge"]] == list(IONS)


def test_the_fosetyl_anion_has_the_hand_given_descriptors_of_ethyl_phosphonate():
    # C2H6O3P-, the deprotonated O-ethyl ester of phosphonic acid (fosetyl-aluminium dissociates to it); InChIKey from the standard InChI
    # InChI=1S/C2H7O3P/c1-2-5-6(3)4/h6H,2H2,1H3,(H,3,4)/p-1: the -M suffix is the one proton taken off
    r = {x["name"]: x for x in CAT}["fosetyl"]
    assert (r["molecular_formula"], r["charge"], r["smiles"], r["inchikey"], r["adducts"]) == (
        "C2H6O3P", "-1", "CCO[PH](=O)[O-]", "VUERQRKTYBIULR-UHFFFAOYSA-M", "[M]-")
    assert abs(float(r["monoisotopic_mass"]) - 109.006004) < 2e-6 and r["pubchem_cid"] == ""
    assert {"fosetyl-aluminium", "fosetyl-al"} <= names(r)
