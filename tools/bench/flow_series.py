"""Synthetic series with a known answer for the quality bench of the Flow presets (`run_flow.py`, `flow_quality.py`). Every ion and number is invented.

    python3 tools/bench/flow_series.py OUT_DIR --kind dilution|yeast --instrument orbitrap|qtof --seed 1

- `dilution`: 2 blanks and 6 levels (1, 1/2 ... 1/32) x 3 injections: the standards follow the level, 800 matrix ions do not.
- `yeast`: 1 blank and 3 injections of a 12C/13C mix: every compound is a light ion and its fully labelled partner at the same RT, among matrix ions with no partner.
OUT_DIR gets the mzML files and `truth.json` (`flow-truth/1`). MS1 only, centroids. Seeds 1-3 are for development, 7, 11 and 13 for the test (pre-registration)."""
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
from valida.sintetici_mzml import _scan  # noqa: E402

FORMAT = "flow-truth/1"
LEVELS = [1.0, 0.5, 0.25, 0.125, 0.0625, 0.03125]
C13 = 1.0033548378
PURITY = 0.99                      # 13C of the labelled culture
RT_END = 12.0
CYCLE = 0.012                      # min between two scans
# sd_ppm: scatter of one centroid; off_ppm: calibration offset of a file; floor: lowest intensity written; top: height range of the true ions at level 1
INSTRUMENTS = {
    "orbitrap": {"sd_ppm": 0.8, "off_ppm": 1.0, "floor": 3e3, "top": (1e5, 1e8), "res": 70000, "noise": 150, "filter": "FTMS + p ESI Full ms [100.0000-900.0000]",
                 "model": ("MS:1001911", "Q Exactive"), "analyzer": ("MS:1000484", "orbitrap")},
    "qtof": {"sd_ppm": 3.0, "off_ppm": 4.0, "floor": 15.0, "top": (3e2, 3e5), "res": 30000, "noise": 300, "filter": "",
             "model": ("MS:1000932", "TripleTOF 5600"), "analyzer": ("MS:1000084", "time-of-flight")},
}


def _ions(rng, n: int, top) -> dict:
    """Invented protonated ions: m/z with a plausible mass defect, RT, peak width, height at level 1 and number of carbons."""
    nominal = rng.integers(110, 700, n)
    mz = nominal + nominal * 5e-4 + rng.normal(0, 0.02, n)
    return {"mz": mz, "rt": rng.uniform(0.8, RT_END - 0.8, n), "sigma": rng.uniform(0.03, 0.07, n),
            "height": np.exp(rng.uniform(np.log(top[0]), np.log(top[1]), n)), "carbons": np.maximum(3, (nominal / 20 + rng.integers(-2, 4, n)).astype(int))}


def _apart(d: dict, ppm: float = 60.0, rt: float = 0.6) -> dict:
    """Keeps the ions with no neighbour that would make the truth ambiguous."""
    keep: list[int] = []
    for i in range(len(d["mz"])):
        if all(abs(d["mz"][i] - d["mz"][j]) > d["mz"][i] * ppm * 1e-6 or abs(d["rt"][i] - d["rt"][j]) > rt for j in keep):
            keep.append(i)
    return {k: v[keep] for k, v in d.items()}


def _with_isotopes(d: dict, heavy: bool = False) -> tuple[np.ndarray, ...]:
    """m/z, RT, sigma, height of every peak: the main one and its first two neighbours (above it for natural carbon, below it for the labelled ion)."""
    p = 1 - PURITY if heavy else 0.0107
    n, step = d["carbons"], -C13 if heavy else C13
    r1, r2 = n * p / (1 - p), n * (n - 1) / 2 * (p / (1 - p)) ** 2
    return (np.concatenate([d["mz"] + k * step for k in range(3)]), np.tile(d["rt"], 3), np.tile(d["sigma"], 3), np.concatenate([d["height"], d["height"] * r1, d["height"] * r2]))


def _instrument(path: Path, ins: dict) -> None:
    """Puts the instrument of the series in place of the one the shared writer names, with its analyzer."""
    s = path.read_text(encoding="utf-8")
    old = '<cvParam cvRef="MS" accession="MS:1000651" name="3200 QTRAP" value=""/>'
    if s.count(old) != 1:
        raise ValueError("the shared mzML writer no longer names the instrument this function replaces")
    part = [("source", ("MS:1000073", "electrospray ionization")), ("analyzer", ins["analyzer"]), ("detector", ("MS:1000624", "inductive detector"))]
    if ins["analyzer"][1] == "time-of-flight":
        part[2] = ("detector", ("MS:1000253", "electron multiplier"))
    new = f'<cvParam cvRef="MS" accession="{ins["model"][0]}" name="{ins["model"][1]}" value=""/><componentList count="3">'
    new += "".join(f'<{tag} order="{i + 1}"><cvParam cvRef="MS" accession="{a}" name="{n}" value=""/></{tag}>' for i, (tag, (a, n)) in enumerate(part)) + "</componentList>"
    path.write_text(s.replace(old, new), encoding="utf-8")


def _write_file(path: Path, rng, ins: dict, parts: list, shift: float) -> None:
    """One file: `parts` are (m/z, RT, sigma, height) arrays; the noise of a height is counting-like plus 3 %."""
    mz, rt, sg, h = (np.concatenate([p[i] for p in parts]) for i in range(4))
    offset = 1 + rng.normal(0, ins["off_ppm"]) * 1e-6
    specs = []
    for i, t in enumerate(np.arange(0.3, RT_END, CYCLE)):
        near = np.flatnonzero(np.abs(rt + shift - t) < 5 * sg)
        v = h[near] * np.exp(-0.5 * ((t - rt[near] - shift) / sg[near]) ** 2)
        v = v * rng.normal(1, 0.03, len(v)) + np.sqrt(np.maximum(v, 0) * ins["floor"]) * rng.normal(0, 0.5, len(v))
        on = v > ins["floor"]
        m = mz[near][on] * offset * (1 + rng.normal(0, ins["sd_ppm"] * 1e-6, int(on.sum())))
        m = np.concatenate([m, rng.uniform(100, 900, ins["noise"])])
        v = np.concatenate([v[on], ins["floor"] * (1 + rng.exponential(0.5, ins["noise"]))])
        o = np.argsort(m)
        specs.append(_scan(i, float(t), 1, m[o], v[o], filt=ins["filter"], res=ins["res"]))
    ds._write(path, specs, [])
    _instrument(path, ins)


def generate(out: Path, kind: str, instrument: str, seed: int, levels=None, reps: int = 3) -> dict:
    """Writes the series and returns its truth."""
    out.mkdir(parents=True, exist_ok=True)
    ins, rng = INSTRUMENTS[instrument], np.random.default_rng([seed, len(kind), len(instrument)])
    matrix = _ions(rng, 800, (ins["top"][0], ins["top"][1] / 10))
    true = _ions(rng, 150 if kind == "dilution" else 200, ins["top"])
    order = {k: np.concatenate([true[k], matrix[k]]) for k in true}
    n_true, kept = len(true["mz"]), _apart(order)
    first = int(np.isin(kept["mz"], true["mz"][:n_true]).sum())            # the true ions come first, so they win over the matrix
    true, matrix = {k: v[:first] for k, v in kept.items()}, {k: v[first:] for k, v in kept.items()}
    levels = levels or LEVELS
    plan = [(f"Blank_{i + 1}", 0.0) for i in range(2 if kind == "dilution" else 1)]
    plan += [(f"Sample_L{k + 1}_r{r + 1}", x) for k, x in enumerate(levels) for r in range(reps)] if kind == "dilution" else [(f"Sample_mix_r{r + 1}", 1.0) for r in range(reps)]
    heavy = {**true, "mz": true["mz"] + true["carbons"] * C13, "height": true["height"] * rng.uniform(0.7, 1.4, first)}
    for name, x in plan:
        gain, parts = rng.normal(1, 0.03), [_with_isotopes(matrix)]
        if x > 0:
            parts.append(_with_isotopes({**true, "height": true["height"] * x * gain}))
            if kind == "yeast":
                parts.append(_with_isotopes({**heavy, "height": heavy["height"] * gain}, heavy=True))
        _write_file(out / f"{name}.mzML", rng, ins, parts, rng.normal(0, 0.02))
    comp = [{"id": f"S{i + 1}", "mz": round(float(true["mz"][i]), 6), "rt": round(float(true["rt"][i]), 4), "height": float(f"{true['height'][i]:.6g}"), "carbons": int(true["carbons"][i]),
             **({"mz_heavy": round(float(heavy["mz"][i]), 6)} if kind == "yeast" else {})} for i in range(first)]
    truth = {"format": FORMAT, "kind": kind, "instrument": instrument, "seed": seed, "floor": ins["floor"], "files": [{"name": n, "level": x} for n, x in plan], "compounds": comp,
             "matrix": [[round(float(m), 6), round(float(t), 4), float(f"{h:.6g}")] for m, t, h in zip(matrix["mz"], matrix["rt"], matrix["height"])]}
    (out / "truth.json").write_text(json.dumps(truth, indent=1) + "\n", encoding="utf-8")
    return truth


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("--kind", choices=("dilution", "yeast"), required=True)
    ap.add_argument("--instrument", choices=sorted(INSTRUMENTS), default="orbitrap")
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args(argv)
    t = generate(a.out, a.kind, a.instrument, a.seed)
    print(f"{len(t['files'])} files, {len(t['compounds'])} true compounds")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
