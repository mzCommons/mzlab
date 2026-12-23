"""Synthetic MSn files for the tests: a direct infusion with a fragmentation cascade (MSn tree) and a product-ion file of MS3 scans only. All numbers invented."""
from pathlib import Path

import numpy as np

from dati_sintetici import _U_MZ, _arr, _cvp, _g, _hr_head, _spec, _write


def msn_infusion(path: Path, rng, scans: int = 14) -> None:
    """Direct infusion of one invented ion with a fragmentation cascade (Orbitrap, CID 35): `scans` MS1, MS2 of 305.1000, MS3 of 305.1000 > 261.0800
    and 305.1000 > 244.0600 (paths in the filter strings, nominal masses as Thermo writes them). All numbers invented; the fragments carry a
    mass defect and a few noise peaks, and one fragment is missing from some scans (the consensus keeps the peaks of at least half of them)."""
    stages = [("ms2", [(305.1000, "cid", 35.0)], [(261.0800, 1.0), (244.0600, 0.5), (217.1200, 0.3)]),
              ("ms3", [(305.1000, "cid", 35.0), (261.0800, "cid", 35.0)], [(244.0605, 1.0), (190.0500, 0.4), (145.0400, 0.2)]),
              ("ms3", [(305.1000, "cid", 35.0), (244.0600, "cid", 35.0)], [(190.0498, 1.0), (162.0550, 0.6)])]
    specs, idx = [], 0

    def one(level, filt, peaks, rt, prec=None):
        nonlocal idx
        mz = np.array([m for m, _ in peaks] + list(rng.uniform(60, 320, 6))) * rng.normal(1, 0.2e-6, len(peaks) + 6)
        it = np.array([a * 1e6 * rng.normal(1, 0.05) for _, a in peaks] + list(rng.uniform(1e3, 8e3, 6)))
        o = np.argsort(mz); mz, it = mz[o], it[o]
        pl = (f'<precursorList count="1"><precursor><isolationWindow>{_cvp("MS:1000827", "isolation window target m/z", prec, _U_MZ)}</isolationWindow>'
              f'<selectedIonList count="1"><selectedIon>{_cvp("MS:1000744", "selected ion m/z", prec, _U_MZ)}</selectedIon></selectedIonList>'
              f'<activation>{_cvp("MS:1000133", "collision-induced dissociation")}{_cvp("MS:1000045", "collision energy", 35.0)}</activation></precursor></precursorList>') if prec else ""
        specs.append(f'<spectrum index="{idx}" id="controllerType=0 controllerNumber=1 scan={idx + 1}" defaultArrayLength="{len(mz)}">'
                     + _cvp("MS:1000579" if level == 1 else "MS:1000580", "MS1 spectrum" if level == 1 else "MSn spectrum") + _cvp("MS:1000511", "ms level", level)
                     + _cvp("MS:1000130", "positive scan") + _cvp("MS:1000127", "centroid spectrum") + _cvp("MS:1000285", "total ion current", f"{float(it.sum()):.6g}")
                     + f'<scanList count="1">{_cvp("MS:1000795", "no combination")}<scan>' + _cvp("MS:1000512", "filter string", filt)
                     + _cvp("MS:1000016", "scan start time", f"{rt:.6f}", ' unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"')
                     + f'</scan></scanList>{pl}<binaryDataArrayList count="2">' + _arr("MS:1000514", "m/z array", mz) + _arr("MS:1000515", "intensity array", it)
                     + "</binaryDataArrayList></spectrum>")
        idx += 1

    for k in range(scans):
        rt = 0.1 + 0.02 * k * 4
        one(1, "FTMS + p ESI Full ms [50.0000-400.0000]", [(305.1000, 1.0), (306.1034, 0.14)], rt)
        for j, (name, path_, peaks) in enumerate(stages):
            keep = peaks if k % 5 else peaks[:-1]
            filt = f"FTMS + p ESI d Full {name} " + " ".join(f"{m:.4f}@{a}{ce:.2f}" for m, a, ce in path_) + " [50.0000-400.0000]"
            one(int(name[-1]), filt, keep, rt + 0.005 * (j + 1), prec=path_[-1][0])
    Path(path).write_text(_hr_head("exploris", False, Path(path).stem) + f'<spectrumList count="{len(specs)}">' + "".join(specs)
                          + "</spectrumList></run></mzML>", encoding="utf-8")


def ms3(path: Path, rng) -> None:
    """A product-ion file of MS3 scans only (an ion trap's MS3 of one precursor, 194.1, itself a product of 237.1): level 3, no MS1 nor MS2 scan."""
    rts = np.linspace(0.02, 10.0, 400)
    specs = []
    for i, rt in enumerate(rts):
        sig = 4e5 * _g(rt, 5.2, 0.08) + 200
        mz = np.array([122.1, 150.1, 176.1]) + rng.normal(0, 0.03, 3); it = np.array([0.4, 1.0, 0.2]) * sig * rng.normal(1, 0.05, 3)
        specs.append(_spec(i, rt, mz, it, level=3, prec=194.1, ce=35.0))
    _write(path, specs, [])


def ms2_ms3(path: Path, rng) -> None:
    """A product-ion file with MS2 and MS3 scans in turn (MS2 of 237.1, MS3 of its product 194.1): two experiments of one file, no MS1 scan."""
    specs = []
    for i, rt in enumerate(np.linspace(0.02, 10.0, 400)):
        sig = 4e5 * _g(rt, 5.2, 0.08) + 200
        if i % 2 == 0:
            mz, rel, lv, prec = [150.1, 194.1, 219.1], [0.3, 1.0, 0.2], 2, 237.1
        else:
            mz, rel, lv, prec = [122.1, 150.1, 176.1], [0.4, 1.0, 0.2], 3, 194.1
        it = np.array(rel) * sig * rng.normal(1, 0.05, 3)
        specs.append(_spec(i, rt, np.array(mz) + rng.normal(0, 0.03, 3), it, level=lv, prec=prec, ce=35.0))
    _write(path, specs, [])


TYPES = {"PREC": ("MS:1000341", "precursor ion spectrum"), "NL": ("MS:1000326", "constant neutral loss spectrum")}


def special_scans(path: Path, rng) -> None:
    """A triple-quad run of five experiments in turn, no MS1 scan: precursors of the products 150 and 170, neutral losses of 44, 98 and 120. Each has its own ion
    at its own time, so a trace or a spectrum of another experiment shows at once. The fixed mass is written as the selected ion, as msconvert writes it."""
    specs, exps = [], [("PREC", 150.0, 400.2, 2.0), ("PREC", 170.0, 420.2, 3.0), ("NL", 44.0, 440.2, 4.0), ("NL", 98.0, 460.2, 5.0), ("NL", 120.0, 480.2, 6.0)]
    for i, rt in enumerate(np.linspace(0.02, 10.0, 500)):
        kind, fixed, ion, at = exps[i % 5]
        it = np.array([0.1, 1.0]) * (4e5 * _g(rt, at, 0.1) + 200) * rng.normal(1, 0.02, 2)
        acc, name = TYPES[kind]
        specs.append(_spec(i, rt, np.array([ion - 30.0, ion]), it, level=2, prec=fixed, ce=35.0, iso=(fixed - 0.5, fixed + 0.5))
                     .replace('accession="MS:1000580" name="MSn spectrum"', f'accession="{acc}" name="{name}"'))
    _write(path, specs, [])
