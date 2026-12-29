"""Synthetic DDA and DIA series of the same invented mixture, with the library to search and the identity truth (`flow_identity.py` scores them).

    python3 tools/bench/identity_series.py OUT_DIR --instrument orbitrap|qtof --seed 1

OUT_DIR gets `dda/` and `dia/` (1 blank and 3 injections each, the same molecules at the same times), `library.msp` and `truth.json` (`identity-truth/1`).
Classes of the molecules: `known` (its record is in the library), `twin` (so is an isomer with the same fragments at other intensities), `coeluting` (a second
molecule with no record leaves the column with it, inside the isolation window, where the elements allow one), `weak` (known, missing in the last injection), `absent` (no record),
`absent_isomer` (no record, but an isomer that shares two fragments has one). Part of them also ionises with sodium or ammonium. Every molecule is invented."""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    __package__ = "tools.bench"
from . import TOOLS  # noqa: E402,F401  (puts tools/ on the path)
import dati_sintetici as ds  # noqa: E402
from valida.sintetici_identita import E, formula_inventata, formula_sum, model  # noqa: E402
from valida.sintetici_mzml import _scan  # noqa: E402
from .flow_series import INSTRUMENTS, _instrument  # noqa: E402

FORMAT = "identity-truth/1"
COUNT = {"known": 60, "twin": 15, "coeluting": 15, "weak": 15, "absent": 20, "absent_isomer": 20}
IN_LIBRARY = ("known", "twin", "coeluting", "weak")
FILES = ["Blank_1", "Sample_r1", "Sample_r2", "Sample_r3"]
RT_END, CYCLE = 12.0, 0.02          # min; one survey scan and its MS2 scans in a cycle
TOP_N, EXCLUDE = 6, 0.12            # DDA: MS2 scans in a cycle, minutes before an ion is taken again
HALF_DDA, WIDTH_DIA, DIA_RANGE = 0.6, 25.0, (150.0, 550.0)
YIELD = 0.3                         # share of the ion that the detector sees in its MS2
ADDUCTS = {"[M+H]+": {"H": 1}, "[M+Na]+": {"Na": 1}, "[M+NH4]+": {"N": 1, "H": 4}}


def _key(rng) -> str:
    """An invented InChIKey: right in form, of no molecule."""
    s = "".join(chr(65 + int(i)) for i in rng.integers(0, 26, 24))
    return f"{s[:14]}-{s[14:22]}SA-N"


def _fragments(rng, neutral: dict, n: int = 7) -> list[dict]:
    """Even-electron ions whose atoms are all in the molecule, spread in mass, with an intensity."""
    out, seen, whole = [], [], E.mass(neutral)
    for _ in range(4000):
        if len(out) == n:
            break
        f = {e: int(rng.integers(0, k + 1)) for e, k in neutral.items() if e != "H"}
        c, x = f.get("C", 0), f.get("N", 0)
        top = 2 * c + x + 3 - f.get("Cl", 0)                    # hydrogens of the saturated cation
        h = top - 2 * int(rng.integers(1, max(2, c)))           # one ring or double bond at least, so the electrons stay paired
        if c < 3 or not 0.3 * c <= h <= neutral["H"] or sum(f.get(e, 0) for e in "NOS") > c:
            continue
        ion = {k: v for k, v in {**f, "H": h}.items() if v}
        mz = E.ion_mz(E.mass(formula_sum(ion, {"H": 1}, -1)), "[M+H]+")
        if not 60 < mz < 0.93 * whole or any(abs(mz - y) < 0.02 for y in seen):
            continue
        seen.append(mz)
        out.append({"mz": mz, "rel": float(rng.uniform(0.08, 1.0)), "ion": E.fmt(ion)})
    return sorted(out, key=lambda p: p["mz"])


def _molecule(rng, taken: set, near=None) -> dict | None:
    """An invented molecule; `near` asks for one whose protonated ion has the same nominal mass as that m/z and is 0.02 or more away, `None` when the elements give none."""
    for _ in range(200000):
        f = formula_inventata(rng)
        mz = E.ion_mz(E.mass(f), "[M+H]+")
        if E.fmt(f) in taken or not DIA_RANGE[0] + 5 < mz < DIA_RANGE[1] - 5 or (near and not 0.02 < abs(mz - near) < 0.15):
            continue
        frags = _fragments(rng, f)
        if len(frags) < 5:
            continue
        taken.add(E.fmt(f))
        return {"formula": E.fmt(f), "atoms": f, "mz": mz, "inchikey": _key(rng), "fragments": frags}
    if near:
        return None
    raise RuntimeError("no formula left")


def _record(name: str, m: dict, frags=None) -> str:
    frags = frags or m["fragments"]
    top = max(p["rel"] for p in frags)
    return "\n".join([f"NAME: {name}", f"PRECURSORMZ: {m['mz']:.5f}", "PRECURSORTYPE: [M+H]+", "IONMODE: Positive", f"FORMULA: {m['formula']}", f"INCHIKEY: {m['inchikey']}",
                      "COLLISIONENERGY: 30", f"Num Peaks: {len(frags)}"] + [f"{p['mz']:.5f}\t{999 * p['rel'] / top:.0f}" for p in frags]) + "\n\n"


def build(instrument: str, seed: int) -> tuple[dict, list[dict], str]:
    """The truth, the ions to write and the library."""
    ins, rng = INSTRUMENTS[instrument], np.random.default_rng([seed, 8891, len(instrument)])
    lo, hi = ins["top"][0] * 5, ins["top"][1] / 5
    taken: set = set()
    plan = [k for k, n in COUNT.items() for _ in range(n)]
    slots = rng.permutation(np.linspace(0.8, RT_END - 0.8, len(plan)))
    compounds, ions, records = [], [], []

    def ion(owner, adduct, height, rt, sigma, frags, weak):
        name = E.fmt(formula_sum(owner["atoms"], ADDUCTS[adduct]))
        _, mz, rel = model(name)
        ions.append({"id": owner["id"], "adduct": adduct, "mz": mz, "rel": np.asarray(rel) / rel[0], "rt": rt, "sigma": sigma, "height": height, "fragments": frags, "weak": weak})
        return {"adduct": adduct, "mz": round(float(mz[0]), 6), "height": float(f"{height:.6g}")}

    def add(cls, rt, height, sigma, near=None):
        if (made := _molecule(rng, taken, near)) is None:
            return None
        m = {**made, "id": f"I{len(compounds) + 1:03d}"}
        got = [ion(m, "[M+H]+", height, rt, sigma, m["fragments"], cls == "weak")]
        if rng.random() < 0.3:
            got.append(ion(m, "[M+Na]+", height * float(rng.uniform(0.1, 0.5)), rt, sigma, [], cls == "weak"))
        if rng.random() < 0.15:
            got.append(ion(m, "[M+NH4]+", height * float(rng.uniform(0.1, 0.5)), rt, sigma, m["fragments"], cls == "weak"))
        compounds.append({"id": m["id"], "class": cls, "formula": m["formula"], "inchikey": m["inchikey"], "mz": round(m["mz"], 6), "rt": round(rt, 4), "ions": got})
        return m

    for cls, rt in zip(plan, slots):
        rt, sigma = float(rt + rng.uniform(-0.02, 0.02)), float(rng.uniform(0.04, 0.07))
        height = float(np.exp(rng.uniform(np.log(lo), np.log(hi)))) if cls != "weak" else lo * float(rng.uniform(1, 3))
        m = add(cls, rt, height, sigma)
        if cls in IN_LIBRARY:
            records.append(_record(f"Invented {m['id']}", m))
        if cls == "twin":
            same = [{**p, "rel": float(rng.uniform(0.08, 1.0))} for p in m["fragments"]]
            records.append(_record(f"Isomer of {m['id']}", {**m, "inchikey": _key(rng)}, same))
        elif cls == "absent_isomer":
            other = m["fragments"][:2] + _fragments(rng, m["atoms"], 5)
            records.append(_record(f"Isomer of {m['id']}", {**m, "inchikey": _key(rng)}, sorted(other, key=lambda p: p["mz"])))
        elif cls == "coeluting":
            add("coeluting_absent", rt + float(rng.uniform(-0.01, 0.01)), height * float(rng.uniform(0.5, 1.5)), sigma, near=m["mz"])
    for i in range(400):
        records.append(_record(f"Not in the mixture {i + 1}", _molecule(rng, taken)))
    return {"format": FORMAT, "instrument": instrument, "seed": seed, "files": FILES, "compounds": compounds}, ions, "".join(records)


def _precursor(survey: int, low: float, high: float, ion=None) -> str:
    cv, mid = ds._cvp, (low + high) / 2
    selected = cv("MS:1000744", "selected ion m/z", f"{ion or mid:.6f}", ds._U_MZ) + (cv("MS:1000041", "charge state", 1) if ion else "")
    return (f'<precursorList count="1"><precursor spectrumRef="controllerType=0 controllerNumber=1 scan={survey + 1}"><isolationWindow>'
            + cv("MS:1000827", "isolation window target m/z", f"{mid:.6f}", ds._U_MZ) + cv("MS:1000828", "isolation window lower offset", f"{mid - low:.4f}", ds._U_MZ)
            + cv("MS:1000829", "isolation window upper offset", f"{high - mid:.4f}", ds._U_MZ) + f'</isolationWindow><selectedIonList count="1"><selectedIon>{selected}'
            + "</selectedIon></selectedIonList><activation>" + cv("MS:1000422", "beam-type collision-induced dissociation")
            + cv("MS:1000045", "collision energy", 30.0, ' unitCvRef="UO" unitAccession="UO:0000266" unitName="electronvolt"') + "</activation></precursor></precursorList>")


def _write(path: Path, rng, ins: dict, ions: list[dict], mode: str) -> None:
    offset, shift, gain = 1 + rng.normal(0, ins["off_ppm"]) * 1e-6, rng.normal(0, 0.03), rng.normal(1, 0.05)
    floor, last, specs = ins["floor"], {}, []
    first = np.array([o["mz"][0] for o in ions]) if ions else np.zeros(0)
    rt, sg, h = (np.array([o[k] for o in ions]) if ions else np.zeros(0) for k in ("rt", "sigma", "height"))
    ft = ins["filter"].startswith("FTMS")

    def peaks(mz, v, noise, low, high, base):
        mz, v = np.asarray(mz, float), np.asarray(v, float)
        v = v * rng.normal(1, 0.03, len(v)) + np.sqrt(np.maximum(v, 0) * base) * rng.normal(0, 0.5, len(v))
        on = v > base
        mz = mz[on] * offset * (1 + rng.normal(0, ins["sd_ppm"] * 1e-6, int(on.sum())))
        mz, v = np.concatenate([mz, rng.uniform(low, high, noise)]), np.concatenate([v[on], base * (1 + rng.exponential(0.5, noise))])
        o = np.argsort(mz)
        return mz[o], v[o]

    def fragments(t, now, low, high):
        inside = np.flatnonzero((first >= low) & (first < high) & (now > 0))
        mz, v = [], []
        for i in inside:
            total = sum(p["rel"] for p in ions[i]["fragments"]) + 0.3
            for m, r in [(p["mz"], p["rel"]) for p in ions[i]["fragments"]] + [(first[i], 0.3 if ions[i]["fragments"] else total)]:
                mz.append(m)
                v.append(now[i] * YIELD * r / total * 3)
        return peaks(mz, v, 15, 60.0, high, floor / 5)

    for t in np.arange(0.3, RT_END, CYCLE):
        now = np.where(np.abs(rt + shift - t) < 5 * sg, h * gain * np.exp(-0.5 * ((t - rt - shift) / sg) ** 2), 0.0) if ions else np.zeros(0)
        near = np.flatnonzero(now)
        survey = len(specs)
        mz = np.concatenate([ions[i]["mz"] for i in near]) if len(near) else []
        v = np.concatenate([now[i] * ions[i]["rel"] for i in near]) if len(near) else []
        specs.append(_scan(survey, float(t), 1, *peaks(mz, v, ins["noise"], 100, 900, floor), filt=ins["filter"], res=ins["res"]))
        if mode == "dda":
            ready = [i for i in near[np.argsort(-now[near])] if now[i] > 5 * floor and t - last.get(int(i), -9) > EXCLUDE][:TOP_N]
            windows = [(first[i] - HALF_DDA, first[i] + HALF_DDA, float(first[i])) for i in ready]
            last |= {int(i): t for i in ready}
        else:
            windows = [(x, x + WIDTH_DIA, None) for x in np.arange(*DIA_RANGE, WIDTH_DIA)]
        for k, (low, high, chosen) in enumerate(windows, 1):
            name = f"FTMS + p ESI {'d ' if chosen else ''}Full ms2 {(low + high) / 2:.4f}@hcd30.00 [50.0000-{high:.4f}]" if ft else ""
            specs.append(_scan(len(specs), float(t + k * CYCLE / (len(windows) + 1)), 2, *fragments(t, now, low, high), prec=_precursor(survey, low, high, chosen), filt=name, res=ins["res"] // 4))
    ds._write(path, specs, [])
    _instrument(path, ins)


def generate(out: Path, instrument: str, seed: int) -> dict:
    truth, ions, library = build(instrument, seed)
    for m, mode in enumerate(("dda", "dia")):
        (out / mode).mkdir(parents=True, exist_ok=True)
        for k, name in enumerate(FILES):
            present = [] if k == 0 else [o for o in ions if not (o["weak"] and k == len(FILES) - 1)]
            _write(out / mode / f"{name}.mzML", np.random.default_rng([seed, 8891, len(instrument), m, k]), INSTRUMENTS[instrument], present, mode)
    (out / "library.msp").write_text(library, encoding="utf-8")
    (out / "truth.json").write_text(json.dumps(truth, indent=1) + "\n", encoding="utf-8")
    return truth


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--instrument", choices=sorted(INSTRUMENTS), default="orbitrap")
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args(argv)
    print(f"{len(generate(a.out, a.instrument, a.seed)['compounds'])} molecules")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
