"""Writes the two invented runs of `quant proteins` (tests/data/proteins): `python3 tests/proteins_data.py`.

The peptides are those of the invented proteins of the peptide search (tests/data/pepsearch/proteins.fasta). Each has a product-ion spectrum, written as in
tests/pepsearch_data.py, and a peak of three isotopes over the survey scans. In the second run every peak is 1.5 times as high, as if more had been injected, and
those of INV03 four times that; INV05 is not in it at all.
"""
import math
import pathlib
import random

import pepsearch_data as one

HERE = pathlib.Path(__file__).parent / "data" / "proteins"
CHANGED, ABSENT = "INV03", "INV05"


def proteins():
    text = (one.HERE / "proteins.fasta").read_text(encoding="utf-8")
    blocks = [b.split("\n") for b in text.split(">")[1:]]
    return {b[0].split()[0]: "".join(b[1:]) for b in blocks if not b[0].startswith("DECOY") and "damaged" not in b[0]}


def write(name, second):
    rng = random.Random(8902 + second)
    home = {p: n for n, s in proteins().items() for p in one.tryptic(s)}
    order = sorted(home)
    random.Random(1).shuffle(order)
    ions = []
    for k, peptide in enumerate(order[:80]):
        mass, b, y = one.ions(peptide, -1)
        z = 2 if len(peptide) < 16 else 3
        height = (1 + k % 7) * 1e5 * (1.5 if second else 1) * (4 if second and home[peptide] == CHANGED else 1)
        ions.append((peptide, 8 + k, mass / z + one.PROTON, z, 0 if second and home[peptide] == ABSENT else height, b, y))
    spectra, i = [], 0
    for cycle in range(94):
        i += 1
        points = [(round(rng.uniform(350, 1500), 3), rng.randint(20, 200)) for _ in range(6)]
        for _, apex, mz, z, height, _, _ in ions:
            now = height * math.exp(-((cycle - apex) ** 2) / 8)
            if abs(cycle - apex) < 7 and now > 50:
                points += [(mz * (1 + rng.uniform(-2e-6, 2e-6)) + k * one.C13 / z, round(now * part)) for k, part in enumerate((1, 0.7, 0.3))]
        spectra.append(one.scan(i, 1, points))
        for _, apex, mz, z, height, b, y in ions:
            if apex == cycle and height:
                i += 1
                found = [(m * (1 + rng.uniform(-4e-6, 4e-6)), rng.randint(30, 90)) for m in b + y if m > 110 and rng.random() < 0.85]
                spectra.append(one.scan(i, 2, found + [(round(rng.uniform(110, 1500), 2), rng.randint(1, 12)) for _ in range(10)], mz, z))
    HERE.mkdir(parents=True, exist_ok=True)
    (HERE / f"{name}.mzML").write_text(one.document(spectra), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    write("a", False)
    write("b", True)
