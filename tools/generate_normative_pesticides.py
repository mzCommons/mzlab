"""Write mzlab/data/regulatory/entries/MZLAB_PEST.csv, the entries file (`voci` reader) of the built-in pesticide list, from mzlab/chem/pesticides.csv.

The list is not a law: it is mzLab's own list of pesticides and environmental contaminants, offered next to the regulatory lists (status "reference").
Each row gives its structure (InChIKey, SMILES, PubChem CID); the builder computes formula and mass from the SMILES.

    python3 tools/generate_normative_pesticides.py
Then pin it: update the sha256 of MZLAB_PEST in mzlab/data/regulatory/sources.json and rebuild the list (docs/agenti/pesticides.md).
"""
import csv
import hashlib
import io
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "mzlab" / "chem" / "pesticides.csv"
OUT = ROOT / "data" / "regulatory" / "entries" / "MZLAB_PEST.csv"
ACT = "mzLab pesticide list"
HEAD = ["entry_ref", "name", "cas", "ec", "attr", "kind", "group_entry", "act", "inchikey", "smiles", "formula", "cid"]


def text() -> str:
    rows = list(csv.DictReader(SRC.open(encoding="utf-8"), delimiter=";"))
    buf = io.StringIO()
    w = csv.writer(buf, delimiter=";", lineterminator="\n")
    w.writerow(HEAD)
    for r in sorted(rows, key=lambda r: r["id"]):
        attr = f"class={r['class']} ; use={r['use']}"
        w.writerow([r["id"], r["name"], "", "", attr, "structure", "", ACT, r["inchikey"], r["smiles"], r["formula"], r["pubchem_cid"]])
    return buf.getvalue()


if __name__ == "__main__":
    t = text()
    OUT.write_text(t, encoding="utf-8", newline="")
    print(f"{OUT} {len(t.encode())} bytes sha256 {hashlib.sha256(t.encode()).hexdigest()}")
