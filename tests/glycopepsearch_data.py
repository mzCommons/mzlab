"""Writes the invented run and the invented proteins of the glycopeptide search (tests/data/glycopepsearch): `python3 tests/glycopepsearch_data.py`.

N-glycopeptides computed here from the residue masses and not by the engine: b and y ions without the glycan, Y ions, marker ions. Some peptides have two sites:
those with electron spectra also show c and z ions that keep the glycan, and say which; the others do not. Then peptides without a glycan and noise.
`true.json` holds what each scan is.
"""
import json
import random

import pepsearch_data as base
from pepsearch_data import C13, PROTON, cv, ions, scan

HERE = base.HERE.parent / "glycopepsearch"
HEX, HEXNAC, FUC, NEUAC = 162.0528234, 203.0793725, 146.0579088, 291.0954165
AMMONIA, HYDROGEN = 17.0265491, 1.00782503
#: Hex, HexNAc, dHex, NeuAc
GLYCANS = [(5, 2, 0, 0), (6, 2, 0, 0), (8, 2, 0, 0), (5, 4, 0, 1), (5, 4, 0, 2), (5, 4, 1, 1), (5, 4, 1, 0), (3, 4, 1, 0), (6, 5, 0, 3), (4, 4, 1, 0)]


def mass(glycan):
    return sum(n * m for n, m in zip(glycan, (HEX, HEXNAC, FUC, NEUAC)))


def name(glycan):
    return "".join(f"{word}{n}" for word, n in zip(("Hex", "HexNAc", "dHex", "NeuAc"), glycan) if n)


def kept(glycan):
    """What a Y ion keeps: the core, then the arms."""
    hexose, hexnac, fucose, _ = glycan
    core = [(0, 0), (0, 1), (0, 2), (1, 2), (2, 2), (3, 2)]
    arms = [(3 + a, 2 + b) for a in range(hexose - 2) for b in range(hexnac - 1) if a or b]
    out = [(h, n, f, 0) for h, n in core + arms for f in range(min(fucose, 1) + 1) if n or not f]
    return [g for g in out if g != glycan]


def markers(glycan):
    out = [(138.0550, 90), (168.0655, 30), (186.0761, 35), (204.0867, 100)] + ([(366.1395, 60)] if glycan[1] > 2 else [])
    return out + ([(274.0921, 55), (292.1027, 50)] if glycan[3] else [])


def spectrum(rng, peptide, site, glycan, electrons):
    """The peaks of a glycopeptide, its mass."""
    whole, b, y = ions(peptide, -1)
    near = lambda m: m * (1 + rng.uniform(-3e-6, 3e-6))  # noqa: E731
    points = [(near(m), rng.randint(15, 50)) for m in b[1:] if rng.random() < 0.8]
    points += [(near(m), rng.randint(25, 80)) for m in y[1:] if rng.random() < 0.9]
    if site is not None:
        points += [(near(m), h) for m, h in markers(glycan)]
        for part in kept(glycan):
            for z in (1, 2):
                m = (whole + mass(part)) / z + PROTON
                if 400 < m < 1990 and rng.random() < 0.85:
                    points.append((near(m), rng.randint(30, 95)))
    if electrons:
        n = len(peptide)
        for k in range(1, n):
            # c: k residues from the start; z radical: k from the end. The glycan stays on its asparagine
            c = b[k - 1] + AMMONIA + (mass(glycan) if site < k else 0)
            z = whole - b[k - 1] + PROTON + PROTON - AMMONIA + HYDROGEN + (mass(glycan) if site >= k else 0)
            for m, bond in ((c, peptide[k]), (z, peptide[k])):
                if bond != "P" and rng.random() < 0.8:
                    m = m if m < 1990 else (m + PROTON) / 2
                    points += [(near(m), rng.randint(30, 80))] if m < 1990 else []
    return points, whole + (mass(glycan) if site is not None else 0)


def proteins(rng):
    """Tryptic peptides made one by one, so that enough of them hold a site; every fourth holds two."""
    letters = "AADEEFGGHLLLLMQSTTVVVWYC"
    out, some = [], []
    for k in range(148):
        body = [rng.choice(letters) for _ in range(rng.randint(8, 14))]
        body.insert(rng.randint(2, 4), "N" + rng.choice("AEGLV") + rng.choice("ST"))
        if k % 4 == 0:
            body.append("N" + rng.choice("AEGLV") + rng.choice("ST") + rng.choice(letters))
        some.append("".join(body) + rng.choice("KR"))
    for k in range(0, len(some), 12):
        out.append((f"INVG{k // 12 + 1:02d}", "MGK" + "".join(some[k:k + 12])))
    return out, some


def sites(peptide):
    return [i for i in range(len(peptide) - 2) if peptide[i] == "N" and peptide[i + 1] != "P" and peptide[i + 2] in "ST"]


def scans(rng, some):
    spectra, true = [], []

    def add(points, mz, charge, how="beam"):
        text = scan(len(spectra) + 1, 2, points + noise(10), mz, charge)
        if how == "electrons":
            text = text.replace(cv("MS:1000422", "beam-type collision-induced dissociation"), cv("MS:1000598", "electron transfer dissociation")
                                + cv("MS:1002679", "supplemental collision-induced dissociation")).replace("@hcd28.00", "@etd40.00@hcd25.00")
        spectra.append(text)

    def noise(n):
        return [(round(rng.uniform(110, 1500), 2), rng.randint(1, 8)) for _ in range(n)]

    for k, peptide in enumerate(some[:140]):
        if k % 20 == 0:
            spectra.append(scan(len(spectra) + 1, 1, noise(20)))
        place, glycan, electrons = rng.choice(sites(peptide)), GLYCANS[k % len(GLYCANS)], k % 8 == 0
        points, whole = spectrum(rng, peptide, place, glycan, electrons)
        isotope, z = (1 if k % 17 == 5 else 0), 3 if whole < 4200 else 4
        add(points, (whole + isotope * C13) / z + PROTON, z, "electrons" if electrons else "beam")
        true.append({"scan": len(spectra), "peptide": peptide, "site": place + 1, "glycan": name(glycan), "electrons": electrons, "sites": len(sites(peptide))})
    for peptide in some[140:]:
        points, whole = spectrum(rng, peptide, None, None, False)
        add(points, whole / 2 + PROTON, 2)
    for _ in range(6):
        add(noise(30), rng.uniform(700, 1200), 3)
    return spectra, true


def main():
    rng = random.Random(8906)
    entries, some = proteins(rng)
    spectra, true = scans(rng, some)
    HERE.mkdir(parents=True, exist_ok=True)
    (HERE / "run.mzML").write_text(base.document(spectra), encoding="utf-8", newline="\n")
    fasta = "".join(f">{n} invented glycoprotein\n" + "".join(s[k:k + 60] + "\n" for k in range(0, len(s), 60)) for n, s in entries)
    (HERE / "proteins.fasta").write_text(fasta, encoding="utf-8", newline="\n")
    (HERE / "true.json").write_text(json.dumps(true, indent=0) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
