"""Peaks of a mass spectrum with unit resolution: the same rule for profile files and for centroid files.

One nominal mass = one peak. The unit cell of nominal mass n is [n - XIC_BELOW, n + 1 - XIC_BELOW]: the cells tile the axis, and the
default XIC window of web/pannelli.js `xicWin` is the cell of the peak (tests/test_xic_finestra.py).
"""
from __future__ import annotations

import math

import numpy as np

XIC_BELOW = 0.2         # unit cell of nominal mass n = [n - 0.2, n + 0.8]
_SG5 = np.array([-3.0, 12.0, 17.0, 12.0, -3.0]) / 35.0      # Savitzky-Golay, 5 points, quadratic: a short smoothing that keeps the width of the peak


def nominal(mz):
    """Nominal mass of the unit window that holds m/z."""
    return np.floor(np.asarray(mz, dtype=float) + XIC_BELOW).astype(np.int64)


def profile_peaks(mz, y, min_rel: float = 0.002):
    """Peaks ('cime') of a profile spectrum: (m/z, height), one per nominal mass.

    The profile is smoothed a little; each unit window gives at most one peak: its highest real top (a point that is only the tail of the
    neighbouring peak is not a top). m/z = centroid (weighted by intensity) of the points above half height around the maximum,
    height = height of the smoothed maximum. Peaks lower than min_rel x the highest one are noise and are dropped.
    """
    mz = np.asarray(mz, dtype=float)
    y = np.asarray(y, dtype=float)
    n = len(mz)
    if n == 0:
        return np.zeros(0), np.zeros(0)
    if n < 5:
        keep = y > 0
        return mz[keep], y[keep]
    s = np.maximum(np.convolve(y, _SG5, mode="same"), 0.0)
    # Ties: smoothed values equal in exact arithmetic can differ in the last bits with the summation order, so two values closer than
    # 1e-12 x the highest smoothed value are equal (the same rule as specpeaks.rs; the result never depends on the order of the sums).
    smax = float(s.max())
    tie = 1e-12 * smax
    nom = nominal(mz)
    starts = np.flatnonzero(np.r_[True, nom[1:] != nom[:-1]])
    g = np.cumsum(np.r_[False, nom[1:] != nom[:-1]])
    left = np.r_[-np.inf, s[:-1]]
    right = np.r_[s[1:], -np.inf]
    top = np.where((s >= left - tie) & (s > right + tie) & (s > 0), s, 0.0)      # only real tops count: the tail of a neighbouring peak is not a peak
    gmax = np.maximum.reduceat(top, starts)
    cand = np.flatnonzero((top >= gmax[g] - tie) & (top > 0))
    _, first = np.unique(g[cand], return_index=True)
    j = cand[first]                                  # the highest top of each window
    gj = g[j]
    ok = s[j] >= min_rel * smax
    j, gj = j[ok], gj[ok]
    if len(j) == 0:
        return np.zeros(0), np.zeros(0)
    half = np.full(len(starts), np.inf)
    half[gj] = 0.5 * s[j]
    m = s >= half[g]
    rid = np.cumsum(np.r_[True, m[1:] != m[:-1]])
    rj = np.full(len(starts), -1)
    rj[gj] = rid[j]
    keep = m & (rid == rj[g])                         # the points above half height that are joined to the maximum
    w = np.where(keep, s, 0.0)
    sw = np.bincount(g, weights=w, minlength=len(starts))[gj]
    sm = np.bincount(g, weights=w * mz, minlength=len(starts))[gj]
    return sm / np.maximum(sw, np.finfo(float).tiny), s[j]


def _gaps(mz, step: float, ppm: float):
    """For each pair of points (i - 1, i), i from 1: the local step and whether they follow each other. The spacing of a TOF, Orbitrap or FT-ICR grows with
    m/z, so the step is the shortest of the three spacings before and after (of points within 2 % of m/z, at most 1e-4 of m/z)."""
    n, out = len(mz), []
    for i in range(1, n):
        near = [mz[j] - mz[j - 1] for j in range(max(i - 3, 1), min(i + 3, n - 1) + 1)
                if j != i and mz[j] - mz[i] <= 0.02 * mz[i] and mz[i - 1] - mz[j - 1] <= 0.02 * mz[i]]
        s = max(min([*near, 1e-4 * mz[i]]), step)
        out.append((s, bool(mz[i] - mz[i - 1] <= max(1.5 * s, 1e-6 * ppm * mz[i]))))
    return out


def hr_peaks(mz, y, step: float, ppm: float = 0.0, scans: int = 1, min_rel: float = 0.002):
    """Peaks of a high-resolution profile: (m/z, height). A peak ends at a gap, or at a valley under half of the lower of the two tops beside it (in a sum of
    scans, valleys narrower than `ppm` are teeth; in detector counts, a valley no deeper than three sigma of its noise is none).
    `scans`: how many this mean is made of. m/z = weighted mean of the points above half height, height = the highest point."""
    mz, y = [float(v) for v in mz], [float(v) for v in y]
    n = len(mz)
    if n == 0:
        return np.zeros(0), np.zeros(0)
    e, a = [], 0
    for i in range(n):
        half = 0.5e-6 * ppm * mz[i]
        while mz[i] - mz[a] > half:
            a += 1
        b = i
        while b + 1 < n and mz[b + 1] - mz[i] <= half:
            b += 1
        e.append(max(y[a:b + 1]))
    out = []
    counts = all(abs(v * scans - round(v * scans)) <= 1e-6 * max(v * scans, 1.0) for v in y)

    def deep(low, top):
        return low < 0.5 * top and not (counts and (top - low) * scans <= 3.0 * math.sqrt((top + low) * scans))

    def close(a, b, top):
        if y[top] <= 0:
            return
        s = m = 0.0
        for i in range(a, b):
            if y[i] >= y[top] / 2:
                s += y[i]
                m += y[i] * mz[i]
        out.append((m / s, y[top]))

    a = top = low = 0
    for i, (_, joined) in enumerate(_gaps(mz, step, ppm), 1):
        if not joined:
            close(a, i, top)
            a = top = low = i
        elif deep(e[low], min(y[top], y[i])):
            close(a, low + 1, top)
            a, top, low = low + 1, i, i
        elif y[i] > y[top]:
            top = low = i
        elif e[i] < e[low]:
            low = i
    close(a, n, top)
    least = min_rel * max(max(y), 0.0)
    out = [p for p in out if p[1] >= least]
    return np.array([p[0] for p in out]), np.array([p[1] for p in out])


def hr_zeros(mz, y, step: float, ppm: float = 0.0):
    """`pad_zeros` of a high-resolution profile: each gap is judged on the step around it."""
    mz, y = np.asarray(mz, dtype=float), np.asarray(y, dtype=float)
    if len(mz) < 2:
        return pad_zeros(mz, y, step)
    zeros = [z for i, (s, joined) in enumerate(_gaps(mz.tolist(), step, ppm), 1) if not joined for z in (mz[i - 1] + s, mz[i] - s)]
    out_m, out_y = np.r_[mz, zeros], np.r_[y, np.zeros(len(zeros))]
    o = np.argsort(out_m, kind="stable")
    return out_m[o], out_y[o]


def merge_unit(mz, y):
    """Centroids of the same unit window become one peak (intensity = sum, m/z = weighted mean), like a unit-resolution instrument sees them."""
    mz = np.asarray(mz, dtype=float)
    y = np.asarray(y, dtype=float)
    if len(mz) < 2:
        return mz, y
    order = np.argsort(mz, kind="stable")
    mz, y = mz[order], y[order]
    nom = nominal(mz)
    starts = np.flatnonzero(np.r_[True, nom[1:] != nom[:-1]])
    sy = np.add.reduceat(y, starts)
    smz = np.add.reduceat(mz * y, starts) / np.maximum(sy, np.finfo(float).tiny)
    return smz, sy


def pad_zeros(mz, y, step: float):
    """Profile points with the zeros that the converter left out put back next to each gap, so that a line drawn through them goes down to zero;
    a single point gets one on each side."""
    mz = np.asarray(mz, dtype=float)
    y = np.asarray(y, dtype=float)
    if len(mz) == 1 and step and step > 0:
        return np.array([mz[0] - step, mz[0], mz[0] + step]), np.array([0.0, y[0], 0.0])
    if len(mz) < 2 or not step:
        return mz, y
    gap = np.flatnonzero(np.diff(mz) > 1.5 * step)
    if len(gap) == 0:
        return mz, y
    zm = np.r_[mz[gap] + step, mz[gap + 1] - step]
    out_m = np.r_[mz, zm]
    out_y = np.r_[y, np.zeros(len(zm))]
    o = np.argsort(out_m, kind="stable")
    return out_m[o], out_y[o]


# One ion, one line: the reference of `crates/mzlab-core/src/linejoin.rs`. The mean of high-resolution scans is summed on cells of 3 ppm; the cells that
# hold the pieces of one ion are joined from the strongest down: a line joins the ion of a stronger one within the tolerance (and within two of its top line),
# unless at least half of the scans of the rarer line show both.
REACH = 7       # lines looked at on each side


def join_lines(line, scan, mz, y, ppm: float) -> tuple:
    """`line` and `scan` of every peak (line = position in `mz`, `y`, which are in order of m/z); returns the joined m/z and intensities."""
    n = len(mz)
    if not n:
        return mz, y
    line, scan = np.unique(np.stack([line, scan]), axis=1)
    count = np.bincount(line, minlength=n)
    has = set(zip(line.tolist(), scan.tolist()))
    of: list[list[int]] = [[] for _ in range(n)]
    for k, s in zip(line.tolist(), scan.tolist()):
        of[k].append(s)

    def near(a: int, b: int, tol: float) -> bool:
        return abs(mz[a] - mz[b]) <= mz[b] * tol * 1e-6 and 2 * sum((a, s) in has for s in of[b]) < min(count[a], count[b])

    ion: dict[int, int] = {}
    sums: dict[int, list[float]] = {}
    for k in sorted(range(n), key=lambda i: (-y[i], i)):
        got = [(abs(mz[j] - mz[k]), j) for j in range(max(0, k - REACH), min(n, k + REACH + 1))
               if j in ion and abs(ion[j] - k) <= REACH and near(k, j, ppm) and near(k, ion[j], 2 * ppm)]
        top = ion[k] = ion[min(got)[1]] if got else k
        at = sums.setdefault(top, [0.0, 0.0])
        at[0] += float(y[k])
        at[1] += float(y[k] * mz[k])
    out = [(float(mz[k]) if t == float(y[k]) else m / t, t) for k, (t, m) in sums.items()]
    out.sort(key=lambda p: p[0])
    return np.array([p[0] for p in out]), np.array([p[1] for p in out])


def decimals(y, figures: int = 9) -> int:
    """Decimals of the intensities of one trace or spectrum (`smallint.rs`): 1 from a highest point of 100 up, else as many as keep it to `figures`."""
    y = np.abs(np.asarray(y, float)); y = y[np.isfinite(y)]
    top = float(y.max()) if len(y) else 0.0
    return 1 if top >= 100 or top <= 0 else int(min(15, max(1, figures - 1 - math.floor(math.log10(top)))))


def levels(y) -> list:
    """The intensities of one trace or spectrum as the engine writes them."""
    d = decimals(y)
    return [round(float(v), d) for v in y]


def shown(v) -> float:
    """One height or area as the engine writes it."""
    return round(float(v), decimals([v], 6))


def means(y) -> list:
    """The intensities of a mean spectrum as the engine writes them: one decimal, four under 10, six figures when all are small."""
    d = decimals(y, 6)
    return [round(float(v), max(4, d) if abs(v) < 10 else d) for v in y]


def precursor_tol(p: float, ppm: float) -> float:
    """Half width (Da) of a precursor of a high-resolution file: its ppm, at least 1 mDa; one written with one decimal (the list of the file) is every precursor that rounds to it."""
    return max(p * ppm * 1e-6, 0.0501 if round(p, 1) == p else 1e-3)
