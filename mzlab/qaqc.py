"""QA/QC measures of a run series (internal standards, blanks, mass accuracy, replicate repeatability, sample/blank ratio).

Numbers only, never verdicts: the program shows how the series behaves; the reader decides (NORMAN guide, Hollender et al.,
Environ. Sci. Eur. 35:75, 2023; BP4NTA Study Reporting Tool). Pure numpy: the app feeds it traces and the page draws the result.
"""
from __future__ import annotations

import numpy as np

ROLES = ("sample", "blank", "qc", "standard", "dark")


def ppm_error(observed: float, theoretical: float) -> float:
    """Signed mass error in ppm: (observed - theoretical) / theoretical * 1e6."""
    return (observed - theoretical) / theoretical * 1e6


def _edge3(y, i: int) -> float:
    """Level of the trace at the end `i` of a window: the mean of the point and its neighbours, never below zero."""
    return max(0.0, float(np.mean(y[max(0, i - 1):i + 2])))


def _above(d, w) -> float:
    """Area of the trapezoids `d` (heights over the baseline) of widths `w`, only the part above the baseline."""
    total = 0.0
    for d0, d1, h in zip(d[:-1], d[1:], w):
        if d0 <= 0 and d1 <= 0:
            continue
        if d0 < 0 or d1 < 0:                      # the segment crosses the baseline: a triangle is left
            top = max(d0, d1)
            total += top * h * (top / (abs(d0) + abs(d1))) / 2
        else:
            total += (d0 + d1) / 2 * h
    return float(total)


def peak_in_window(rt, y, rt_expected: float, half_window: float, line=None, signed: bool = False) -> dict | None:
    """Apex RT, area (counts x s) and height of the ion above a baseline; None when the window rt_expected +- half_window (minutes) holds
    fewer than 3 scans or no signal. `line` = [t0, y0, t1, y1], the limits of the peak and the baseline there: the peak detection is Rust only, the
    reference measures what it found (`signed`: the part under the baseline is taken off, as at high resolution). Without `line` the whole window is
    measured, the part above the line between its ends."""
    rt, y = np.asarray(rt, float), np.asarray(y, float)
    m = np.flatnonzero((rt >= rt_expected - half_window) & (rt <= rt_expected + half_window))
    if len(m) < 3 or not np.any(y[m] > 0):
        return None
    if line is None:
        i0, i1 = int(m[0]), int(m[-1])
        base = [float(rt[i0]), _edge3(y, i0), float(rt[i1]), _edge3(y, i1)]
    else:
        i0, i1 = (int(np.argmin(np.abs(rt - t))) for t in (line[0], line[2]))
        base = [float(v) for v in line]
    t, v = rt[i0:i1 + 1], y[i0:i1 + 1]
    net = v - (base[1] + (base[3] - base[1]) * (t - t[0]) / (t[-1] - t[0]))
    i = int(np.argmax(net))
    if net[i] <= 0:
        return None
    w = np.diff(t)
    area = float(np.sum((net[1:] + net[:-1]) / 2 * w)) if signed and line is not None else _above(net, w)
    return {"apex": float(t[i]), "area": area * 60, "height": float(net[i]), "i0": i0, "i1": i1, "limits": "window" if line is None else "peak", "line": base}


def cv_percent(values) -> float | None:
    """Relative standard deviation (n - 1) in percent; None for fewer than two values or a zero mean."""
    v = np.asarray([x for x in values if x is not None], float)
    if len(v) < 2 or v.mean() == 0:
        return None
    return float(v.std(ddof=1) / abs(v.mean()) * 100)


def slope(values) -> float | None:
    """Least-squares slope per position of the series (drift per file); None below three defined values."""
    pts = [(i, x) for i, x in enumerate(values) if x is not None]
    if len(pts) < 3:
        return None
    x, y = np.array([p[0] for p in pts], float), np.array([p[1] for p in pts], float)
    return float(np.polyfit(x, y, 1)[0])


def mass_accuracy(errors) -> dict | None:
    """Mean and maximum (absolute) error in ppm of the observed ions; None when there are none."""
    e = [x for x in errors if x is not None]
    if not e:
        return None
    return {"mean": float(np.mean(e)), "max_abs": float(np.max(np.abs(e))), "n": len(e)}


def summarize(rows: list[dict], roles: list[str], rt_expected: float) -> dict:
    """Add the measures that need the whole series to the per-file rows of one standard and return the summary.

    rows: one dict per file in the order of the series ({'rt', 'area', 'dppm'}, None where the ion was not found).
    Adds 'drt' (RT - expected) and 'rel' (area / median area of the files that are not blanks or dark). A row with limits "window" has no peak: its RT
    and its m/z are those of the highest noise, and the RT drift and the mass accuracy leave it out."""
    ref = [r["area"] for r, ro in zip(rows, roles) if r and ro != "blank" and ro != "dark" and r.get("area")]
    med = float(np.median(ref)) if ref else None
    out = []
    for r in rows:
        if not r:
            out.append(None)
            continue
        o = dict(r)
        o["drt"] = o["rt"] - rt_expected
        o["rel"] = (o["area"] / med) if med else None
        out.append(o)
    peaks = [o if o and o.get("limits") != "window" else None for o in out]
    live = [o["area"] for o, ro in zip(out, roles) if o and ro not in ("blank", "dark")]
    reps = [o["area"] for o, ro in zip(out, roles) if o and ro == "qc"]
    return {
        "rows": out,
        "median_area": med,
        "rt_drift_per_file": slope([o["rt"] if o else None for o in peaks]),
        "area_drift_per_file": slope([o["area"] if o else None for o in out]),
        "cv_area": cv_percent(live),
        "cv_area_qc": cv_percent(reps),
        "mass_accuracy": mass_accuracy([o.get("dppm") for o in peaks if o]),
    }


def sample_blank_ratios(areas: list[float | None], roles: list[str], threshold: float = 3.0) -> dict:
    """Sample / blank area ratio of one ion: for every non-blank file area / mean area of the blanks (None when no blank is
    measured or when neither the file nor the blanks have the ion; infinite when it is absent from the blanks only). 'at_least' = the ratio reaches `threshold` (3 or 10): a number
    against the line the user chose, not an identification."""
    bl = [a for a, ro in zip(areas, roles) if ro == "blank" and a is not None]
    ref = float(np.mean(bl)) if bl else None
    rows = []
    for a, ro in zip(areas, roles):
        if ro == "blank" or ref is None or a is None or (a == 0 and ref == 0):
            rows.append(None)
            continue
        ratio = float("inf") if ref == 0 else a / ref
        rows.append({"ratio": None if ratio == float("inf") else ratio, "absent_in_blank": ratio == float("inf"), "at_least": ratio >= threshold})
    return {"blank_area": ref, "threshold": threshold, "rows": rows}
