"""Writes tests/data/glycan/masses.json: neutral masses of glycan compositions from glypy (Apache-2.0, `pip install glypy`), the independent reference of
`crates/mzlab-core/src/glycan`. Run it only to add a composition: `python3 tools/glycan_reference.py`."""
import json
import warnings
from pathlib import Path

NAMES = {"Hex": "Hex", "HexNAc": "HexNAc", "dHex": "dHex", "NeuAc": "Neu5Ac", "NeuGc": "Neu5Gc", "Pent": "Pen", "HexA": "aHex"}
CASES = [
    {"Hex": 1}, {"HexNAc": 1}, {"dHex": 1}, {"NeuAc": 1}, {"NeuGc": 1}, {"Hex": 2}, {"Hex": 2, "NeuAc": 1}, {"Hex": 3, "HexNAc": 2},
    {"Hex": 5, "HexNAc": 2}, {"Hex": 3, "HexNAc": 2, "dHex": 1}, {"Hex": 5, "HexNAc": 4, "NeuAc": 2}, {"Hex": 5, "HexNAc": 4, "dHex": 1, "NeuAc": 1},
    {"Hex": 5, "HexNAc": 4, "NeuGc": 2}, {"Hex": 6, "HexNAc": 5, "dHex": 1, "NeuAc": 3}, {"Hex": 3, "HexNAc": 2, "Pent": 1},
    {"Hex": 9, "HexNAc": 2}, {"HexNAc": 2, "HexA": 1}, {"Hex": 4, "HexNAc": 1},
]
OUT = Path(__file__).resolve().parents[1] / "tests" / "data" / "glycan" / "masses.json"


def main():
    warnings.simplefilter("ignore")
    from glypy.composition.composition_transform import derivatize
    from glypy.structure.glycan_composition import GlycanComposition
    from glypy.structure.monosaccharide import ReducedEnd

    rows = []
    for case in CASES:
        text = "{" + "; ".join(f"{NAMES[k]}:{n}" for k, n in case.items()) + "}"
        for deriv, group in (("native", None), ("permethylated", "methyl"), ("peracetylated", "acetyl")):
            # glypy also acetylates the carboxyl group of an acid, which peracetylation leaves free: no reference for those
            if deriv == "peracetylated" and {"NeuAc", "NeuGc", "HexA"} & set(case):
                continue
            # it does not count the hydroxyl of the glycolyl group either (terminal permethylated NeuGc is m/z 406, checked in the tests)
            if group and "NeuGc" in case:
                continue
            for end in ("free", "reduced"):
                g = GlycanComposition.parse(text)
                if end == "reduced":
                    g.reducing_end = ReducedEnd()
                if group:
                    derivatize(g, group)
                rows.append({"counts": case, "deriv": deriv, "end": end, "mass": round(g.mass(), 5)})
    OUT.write_text("[\n" + ",\n".join(json.dumps(r) for r in rows) + "\n]\n", encoding="utf-8")


if __name__ == "__main__":
    main()
