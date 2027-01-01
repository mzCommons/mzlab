"""The committed regulatory lists: a formula names no element that its structure lacks. It catches a two-letter symbol read as two elements
(«Sn» as S + N, «Ni» as I + N) and a salt whose formula, and so mass, keeps the counter-ion that the MS-ready structure has dropped."""
import csv
import re
from pathlib import Path

LISTS = sorted((Path(__file__).resolve().parent.parent / "mzlab" / "data" / "regulatory" / "lists").glob("*.csv"))
HYDROGEN = {"H", "D", "T"}
BRACKET = re.compile(r"\[\d*(se|as|[A-Z][a-z]?|[bcnops])[^\]]*\]")
ORGANIC = re.compile(r"Cl|Br|[BCNOPSFIbcnops]")


def of_formula(text: str) -> set[str]:
    return set(re.findall(r"[A-Z][a-z]?", text)) - HYDROGEN


def of_smiles(text: str) -> set[str]:
    atoms = BRACKET.findall(text) + ORGANIC.findall(BRACKET.sub(" ", text))
    return {a[0].upper() + a[1:] for a in atoms} - HYDROGEN


def test_element_readers():
    assert of_formula("C20H18O2Sn") == {"C", "O", "Sn"}
    assert of_smiles("O=C(O[Sn](c1ccccc1))C.[Cl-].[nH]1cccc1Br") == {"O", "C", "Sn", "Cl", "N", "Br"}


def test_formulas_name_only_the_elements_of_their_structure():
    assert LISTS
    wrong, rows = [], 0
    for path in LISTS:
        with path.open(encoding="utf-8", newline="") as f:
            for r in csv.DictReader(f, delimiter=";"):
                if r["formula"] and r["smiles"]:
                    rows += 1
                    if of_formula(r["formula"]) - of_smiles(r["smiles"]):
                        wrong.append(f"{path.stem} {r['entry_ref']} {r['name']}: {r['formula']} <> {r['smiles']}")
    assert rows > 3000
    assert not wrong, "\n".join(wrong)
