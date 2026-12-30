"""Writes the invented runs of `quant proteins` (tests/data/proteins): `python3 tests/proteins_data.py`.

The peptides are those of the invented proteins of the peptide search (tests/data/pepsearch/proteins.fasta). Each has a product-ion spectrum, written as in
tests/pepsearch_data.py, and a peak of three isotopes over the survey scans. In the second run every peak is 1.5 times as high, as if more had been injected, and
those of INV03 four times that; INV05 is not in it at all.

Two more runs carry a label. In `tmt.mzML` every peptide has the TMT 6-plex tag and its product-ion spectrum the six reporters: INV03 has the amounts of CHANNELS, the
others are the same in five channels and nothing is in the last one. In `silac.mzML` every peptide has a light form and one of heavy lysine or arginine, as much of it
as `heavy` says; half of the spectra are of the heavy one.
"""
import math
import pathlib
import random

import pepsearch_data as one

HERE = pathlib.Path(__file__).parent / "data" / "proteins"
CHANGED, ABSENT = "INV03", "INV05"
TAG, HEAVY = 229.162932, {"K": 8.014199, "R": 10.008269}
REPORTERS = [126.127726, 127.124761, 128.134436, 129.131471, 130.141145, 131.138180]
CHANNELS = [1, 2, 4, 1, 0.5, 0]


def proteins():
    text = (one.HERE / "proteins.fasta").read_text(encoding="utf-8")
    blocks = [b.split("\n") for b in text.split(">")[1:]]
    return {b[0].split()[0]: "".join(b[1:]) for b in blocks if not b[0].startswith("DECOY") and "damaged" not in b[0]}


def heavy(protein):
    return {CHANGED: 3, ABSENT: 0}.get(protein, 0.5)


def write(name, second=False, label=None):
    rng = random.Random(8902 + (second or 0) + {None: 0, "tmt": 10, "silac": 20}[label])
    home = {p: n for n, s in proteins().items() for p in one.tryptic(s)}
    order = sorted(home)
    random.Random(1).shuffle(order)
    ions = []
    for k, peptide in enumerate(order[:80]):
        mass, b, y = one.ions(peptide, -1)
        z = 2 if len(peptide) < 16 else 3
        height = (1 + k % 7) * 1e5 * (1.5 if second else 1) * (4 if second and home[peptide] == CHANGED else 1)
        if second and home[peptide] == ABSENT:
            height = 0
        forms, extra = [(0, height)], []
        if label == "tmt":
            mass += TAG * (1 + peptide.count("K"))
            b = [m + TAG * (1 + peptide[:i + 1].count("K")) for i, m in enumerate(b)]
            y = [m + TAG * peptide[i + 1:].count("K") for i, m in enumerate(y)]
            much = CHANNELS if home[peptide] == CHANGED else [1, 1, 1, 1, 1, 0]
            extra = [(m, round(height / 100 * part)) for m, part in zip(REPORTERS, much) if part]
        elif label == "silac":
            forms.append((sum(HEAVY.get(a, 0) for a in peptide), height * heavy(home[peptide])))
        picked = k % 2 if label == "silac" and forms[1][1] else 0
        if picked:
            b = [m + sum(HEAVY.get(a, 0) for a in peptide[:i + 1]) for i, m in enumerate(b)]
            y = [m + sum(HEAVY.get(a, 0) for a in peptide[i + 1:]) for i, m in enumerate(y)]
        ions.append((8 + k, [((mass + more) / z + one.PROTON, much) for more, much in forms], z, picked, b + y, extra))
    spectra, i = [], 0
    for cycle in range(94):
        i += 1
        points = [(round(rng.uniform(350, 1500), 3), rng.randint(20, 200)) for _ in range(6)]
        for apex, forms, z, *_ in ions:
            for mz, height in forms:
                now = height * math.exp(-((cycle - apex) ** 2) / 8)
                if abs(cycle - apex) < 7 and now > 50:
                    points += [(mz * (1 + rng.uniform(-2e-6, 2e-6)) + k * one.C13 / z, round(now * part)) for k, part in enumerate((1, 0.7, 0.3))]
        spectra.append(one.scan(i, 1, points))
        for apex, forms, z, picked, lines, extra in ions:
            if apex == cycle and forms[0][1]:
                i += 1
                found = [(m * (1 + rng.uniform(-4e-6, 4e-6)), rng.randint(30, 90)) for m in lines if m > 110 and rng.random() < 0.85]
                noise = [(round(rng.uniform(140, 1500), 2) if label else round(rng.uniform(110, 1500), 2), rng.randint(1, 12)) for _ in range(10)]
                spectra.append(one.scan(i, 2, found + extra + noise, forms[picked][0], z))
    HERE.mkdir(parents=True, exist_ok=True)
    (HERE / f"{name}.mzML").write_text(one.document(spectra), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    write("a")
    write("b", second=True)
    write("tmt", label="tmt")
    write("silac", label="silac")
