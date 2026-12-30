"""Writes the invented data-independent runs of the peptide extraction (tests/data/pepdia): `python3 tests/pepdia_data.py`.

Two runs of the same 240 tryptic peptides, out of the 400 of the FASTA file and of the library. In the second run the peptides of the proteins `HALF` are
half as high. Three windows, 70 turns, Gaussian elution, noise in every scan. Masses are computed here from the residues, not by the engine.
"""
import json
import math
import pathlib
import random

import pepsearch_data as base

HERE = pathlib.Path(__file__).parent / "data" / "pepdia"
WINDOWS = [(449.5, 550.5), (549.5, 650.5), (649.5, 750.5)]
TURNS, CYCLE, SIGMA = 70, 0.1, 0.13
LETTERS = "AADEEFGGHILLNPQSSTTVVY"


def residues(sequence):
    return [base.MASS["L" if aa == "I" else aa] for aa in sequence]


def precursor(sequence, z=2):
    return (sum(residues(sequence)) + base.WATER) / z + base.PROTON


def peptides(rng):
    out, seen = [], set()
    while len(out) < 400:
        s = "".join(rng.choice(LETTERS) for _ in range(rng.randint(7, 13))) + rng.choice("KR")
        folded = s.replace("I", "L")
        # no cut before a proline, and well inside a window: each peptide is in one only
        inside = any(a + 2 < precursor(s) < b - 2 for a, b in WINDOWS)
        if s[0] != "P" and folded not in seen and inside:
            seen.add(folded)
            out.append(s)
    return out


def fragments(sequence, rng):
    """(side, number, m/z, share) of the ions, y taller than b."""
    m, out = residues(sequence), []
    for n in range(3, len(m)):
        out.append(("y", n, sum(m[-n:]) + base.WATER + base.PROTON, rng.uniform(0.3, 1.0)))
        if n < 7:
            out.append(("b", n, sum(m[:n]) + base.PROTON, rng.uniform(0.05, 0.3)))
    out = sorted(out, key=lambda f: -f[3])[:9]
    return [(s, n, mz, y / out[0][3]) for s, n, mz, y in out]


def spread(points, mz, height, rng, ppm):
    points.append((round(mz * (1 + rng.gauss(ppm, 2) * 1e-6), 5), round(height * rng.uniform(0.93, 1.07), 1)))


def run(found, half, rng):
    scans, k = [], 1
    for t in range(TURNS):
        for w, edges in enumerate([None, *WINDOWS]):
            rt = CYCLE * (t + w / 4)
            points = [(round(rng.uniform(200, 1200), 5), round(rng.uniform(50, 400), 1)) for _ in range(25)]
            for p in found:
                share = math.exp(-0.5 * ((rt - p["rt"]) / SIGMA) ** 2)
                height = p["height"] * share * (0.5 if half and p["protein"] in half else 1)
                if height < 60:
                    continue
                if edges is None:
                    second = 5.5e-4 * p["mz"] * 2
                    for i, y in enumerate([1.0, second]):
                        spread(points, p["mz"] + i * base.C13 / 2, 2 * height * y, rng, 1.5)
                elif edges[0] < p["mz"] < edges[1]:
                    for _, _, mz, y in p["ions"]:
                        if height * y > 60:
                            spread(points, mz, height * y, rng, 3.0)
            text = {} if edges is None else {"precursor": (edges[0] + edges[1]) / 2, "half": (edges[1] - edges[0]) / 2}
            s = base.scan(k, 1 if edges is None else 2, points, **text)
            scans.append(s.replace(f'value="{k * 0.01:.2f}"', f'value="{rt:.4f}"', 1).replace("NSI d Full", "NSI Full"))
            k += 1
    return scans


def main():
    rng = random.Random(8904)
    names = peptides(rng)
    all_ = []
    for i, s in enumerate(names):
        all_.append({"sequence": s, "protein": f"INV{i // 10 + 1:02d}", "mz": precursor(s), "ions": fragments(s, rng), "present": i % 5 < 3,
                     "rt": rng.uniform(0.6, 6.2), "height": 10 ** rng.uniform(3.4, 5.0)})
    HERE.mkdir(exist_ok=True)
    rows = ["PrecursorMz\tProductMz\tLibraryIntensity\tNormalizedRetentionTime\tModifiedPeptide\tPrecursorCharge\tProteinId\tFragmentType\tFragmentSeriesNumber\tFragmentCharge"]
    for p in all_:
        irt = 20 * p["rt"] - 30 + rng.gauss(0, 1)
        for side, n, mz, y in p["ions"]:
            rows.append(f'{p["mz"]:.5f}\t{mz:.5f}\t{y * rng.uniform(0.85, 1.15):.4f}\t{irt:.2f}\t_{p["sequence"]}_\t2\t{p["protein"]}\t{side}\t{n}\t1')
    (HERE / "library.tsv").write_text("\n".join(rows) + "\n")
    proteins = [">%s invented\n%s\n" % (f"INV{i // 10 + 1:02d}", "".join(names[i:i + 10])) for i in range(0, 400, 10)]
    (HERE / "proteins.fasta").write_text("".join(proteins))
    found = [p for p in all_ if p["present"]]
    truth = [{k: p[k] for k in ("sequence", "protein", "rt", "height")} for p in found]
    (HERE / "truth.json").write_text(json.dumps(truth, indent=0) + "\n")
    half = {f"INV{n:02d}" for n in range(1, 21)}
    for name, h in (("run_a", None), ("run_b", half)):
        (HERE / f"{name}.mzML").write_text(base.document(run(found, h, rng)), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
