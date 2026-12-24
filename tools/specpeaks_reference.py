"""Reference answers of mzlab/peaks.py (profile_peaks, merge_unit, pad_zeros) for crates/mzlab-core/tests/specpeaks_parity.rs.

    python3 tools/specpeaks_reference.py OUT.json

Synthetic spectra only (seeded numpy generator): [{kind, mz, y, step?, peaks: [[mz, y], ...]}].
"""
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from mzlab.peaks import Own, hr_peaks, hr_zeros, merge_unit, pad_zeros, profile_peaks  # noqa: E402


def profile(rng, step, n_peaks, noise, gaps):
    centres = np.sort(rng.uniform(60, 600, n_peaks))
    mz = np.arange(50.0, 620.0, step)
    y = np.zeros_like(mz)
    for c in centres:
        y += rng.uniform(1e2, 1e5) * np.exp(-0.5 * ((mz - c) / rng.uniform(0.15, 0.35)) ** 2)
    y += rng.uniform(0, noise, len(mz))
    keep = y > noise * 0.3 if gaps else np.ones(len(mz), bool)
    return mz[keep], np.round(y[keep], 3)


def main() -> None:
    rng = np.random.default_rng(7)
    out = []
    for k in range(60):
        step = float(rng.choice([0.05, 0.1, 0.07]))
        mz, y = profile(rng, step, int(rng.integers(0, 40)), float(rng.choice([0.0, 5.0, 200.0])), bool(k % 2))
        out.append({"kind": "profile", "mz": mz.tolist(), "y": y.tolist(), "min_rel": float(rng.choice([0.002, 0.0, 0.05])),
                    "peaks": [a.tolist() for a in profile_peaks(mz, y, 0.002 if False else 0.002)]})
        out[-1]["peaks"] = [a.tolist() for a in profile_peaks(mz, y, out[-1]["min_rel"])]
        out.append({"kind": "pad", "mz": mz.tolist(), "y": y.tolist(), "step": step, "peaks": [a.tolist() for a in pad_zeros(mz, y, step)]})
    for n in [0, 1, 2]:                                   # a line of no point, of a single one (zeros on each side) and of two far apart
        mz = np.sort(rng.uniform(100, 110, n))
        out.append({"kind": "pad", "mz": mz.tolist(), "y": rng.uniform(1, 10, n).tolist(), "step": 0.06})
        out[-1]["peaks"] = [a.tolist() for a in pad_zeros(mz, out[-1]["y"], 0.06)]
    for n in [0, 1, 2, 4, 5, 6]:
        mz = np.sort(rng.uniform(100, 110, n))
        y = rng.uniform(0, 10, n)
        out.append({"kind": "profile", "mz": mz.tolist(), "y": y.tolist(), "min_rel": 0.002, "peaks": [a.tolist() for a in profile_peaks(mz, y, 0.002)]})
    # plateaus: equal in exact arithmetic, different in the last bit with the summation order (the tie rule of profile_peaks)
    plateau = [([100.1, 100.2, 100.3, 100.8, 100.9], [50.0, 10.0, 10.0, 10.0, 0.0])]
    for _ in range(40):
        n = 60
        plateau.append((np.sort(rng.uniform(100, 130, n)), rng.integers(0, 6, n).astype(float) * float(rng.choice([1, 10, 1000]))))
    for mz, y in plateau:
        mz, y = np.asarray(mz, float), np.asarray(y, float)
        out.append({"kind": "profile", "mz": mz.tolist(), "y": y.tolist(), "min_rel": 0.0, "peaks": [a.tolist() for a in profile_peaks(mz, y, 0.0)]})
    for k in range(40):                                   # a TOF: the spacing grows with m/z, the empty points are left out
        root = np.sqrt(rng.uniform(80, 1500)) + 2e-4 * np.arange(int(rng.integers(0, 600)))
        mz = root ** 2
        y = np.zeros(len(mz))
        for c in rng.choice(mz, 8) if len(mz) else []:
            y += rng.uniform(50, 5000) * np.exp(-4 * np.log(2) * ((mz - c) / rng.uniform(5e-5, 2e-4) / c) ** 2)
        keep = y > 1.0
        scans = int(rng.choice([1, 7]))
        mz, y = mz[keep], np.round(rng.poisson(y[keep] / (1 if k % 3 else 40)) / scans, 9) * (0.37 if k % 5 == 0 else 1)
        step, ppm = float(rng.choice([0.0, 0.002, 0.004])), float(rng.choice([0.0, 5.0, 30.0]))
        row = {"mz": mz.tolist(), "y": y.tolist(), "step": step, "ppm": ppm, "scans": scans}
        out.append({**row, "kind": "hr", "peaks": [a.tolist() for a in hr_peaks(mz, y, step, ppm, scans)]})
        out.append({**row, "kind": "hrpad", "peaks": [a.tolist() for a in hr_zeros(mz, y, step, ppm)]})
    for k in range(30):                                   # the mean of scans whose points moved a little from one another, their step growing with m/z
        scans = int(rng.integers(2, 8))
        points = []
        for scan, moved in enumerate(rng.uniform(0, 1e-5, scans) if k % 3 else np.zeros(scans)):
            weight = rng.uniform(0.05, 1)
            for at, height in ((150.05, 1e4), (420.21, 1e6), (420.25, 3e5), (900.4, 1e5)):
                step = 1.2e-8 * at ** 2
                m = (at - 14 * step) * (1 + moved) + step * np.arange(29)
                v = np.round(height * weight * np.exp(-0.5 * ((m - at) / 2.2 / step) ** 2) - 20).clip(0)
                points += zip(m.tolist(), v.tolist(), [scan] * len(m))
        points.sort()
        mz, y, scan = (list(v) for v in zip(*points))
        own = Own(mz, scan)
        row = {"mz": mz, "y": [v / scans for v in y], "of": scan, "step": 0.0002, "ppm": 5.0, "scans": scans}
        out.append({**row, "kind": "hr", "peaks": [a.tolist() for a in hr_peaks(mz, row["y"], 0.0002, 5.0, scans, own=own)]})
        out.append({**row, "kind": "hrpad", "peaks": [a.tolist() for a in hr_zeros(mz, row["y"], 0.0002, 5.0, own)]})
    for k in range(40):
        n = int(rng.integers(0, 300))
        mz = rng.uniform(50, 500, n)
        y = rng.uniform(0, 1e5, n)
        out.append({"kind": "merge", "mz": mz.tolist(), "y": y.tolist(), "peaks": [a.tolist() for a in merge_unit(mz, y)]})
    Path(sys.argv[1]).write_text(json.dumps(out), encoding="utf-8")
    print(len(out))


if __name__ == "__main__":
    main()
