"""Difference from a reference (blank or t0): sample minus reference, for traces and spectra. Pure numpy.

The program shows only the difference: it never says what the difference is (principle 1). The reference is compared with a tolerance
(a retention time that drifts a little, a mass that falls in the same nominal cell) so that what is present in both cancels instead of
leaving a pair of opposite signs, and what is lower in the sample than in the reference stays NEGATIVE unless the student asks to clip it.
"""
from __future__ import annotations

import numpy as np

from .peaks import hr_peaks, merge_unit

NORMS = ("none", "tic", "istd")


def local_max(x: np.ndarray, y: np.ndarray, xr: np.ndarray, yr: np.ndarray, tol: float) -> np.ndarray:
    """Reference at the times x: the highest value of the reference within +-tol of each time (and never lower than its interpolation at x).
    NaN where x lies outside the time range of the reference."""
    x, y = np.asarray(x, dtype=np.float64), np.asarray(y, dtype=np.float64)
    xr, yr = np.asarray(xr, dtype=np.float64), np.asarray(yr, dtype=np.float64)
    if len(xr) == 0:
        return np.full(len(x), np.nan)
    ref = np.interp(x, xr, yr)
    if tol > 0 and len(xr) > 1:
        lo = np.searchsorted(xr, x - tol, side="left")
        hi = np.searchsorted(xr, x + tol, side="right")
        for i in np.flatnonzero(hi > lo):
            m = yr[lo[i]:hi[i]].max()
            if m > ref[i]:
                ref[i] = m
    ref[(x < xr[0]) | (x > xr[-1])] = np.nan
    return ref


def subtract_trace(x, y, xr, yr, factor: float = 1.0, rttol: float = 0.1, clip: bool = False) -> np.ndarray:
    """y minus factor times the reference (xr, yr), on the times x of the sample. The reference is its local maximum within +-rttol minutes,
    interpolated on the sample times; outside the time range of the reference the answer is NaN (no data), not 0. clip: negatives become 0."""
    y = np.asarray(y, dtype=np.float64)
    d = y - float(factor) * local_max(x, y, xr, yr, float(rttol))
    return np.where(d < 0, 0.0, d) if clip else d


def area(x, y) -> float:
    """Trapezoid area of a trace (intensity x minutes)."""
    x, y = np.asarray(x, dtype=np.float64), np.asarray(y, dtype=np.float64)
    return float(np.sum((x[1:] - x[:-1]) * (y[1:] + y[:-1]) / 2)) if len(x) > 1 else 0.0


def norm_factor(kind: str, sample: float, ref: float) -> float:
    """Scale to put the reference on the sample: 1 for no normalization, otherwise sample / reference of the total ion current (tic) or of the
    area of the internal standard (istd). 1 too when one of the two is not positive: there is nothing to scale by."""
    if kind not in NORMS:
        raise ValueError(f"norm must be one of {', '.join(NORMS)}, not {kind!r}")
    if kind == "none" or not (sample > 0 and ref > 0):
        return 1.0
    return float(sample) / float(ref)


def _nominal(mz: np.ndarray, below: float) -> np.ndarray:
    """Nominal mass of each m/z at unit resolution: the cell [n - below, n + 1 - below) (the spectrum cell of peaks.py)."""
    return np.floor(np.asarray(mz, dtype=np.float64) + below).astype(np.int64)


LEAST = 0.002          # the share of the highest peak under which a peak of a profile is not listed


def exact_points(item, level: int, hr: bool) -> bool:
    """Is the level a high-resolution profile, whose lines are its peaks?"""
    return bool(item._step(level)) and item.profile(level, hr)["hr"]


def whole_ions(item, level: int, hr: bool, mean: tuple, join: bool = True, least: float = LEAST) -> tuple:
    """The lines of a mean spectrum to subtract. The centroid of one ion moves between scans by more than a cell, so for unit-resolution centroids the
    cells of one nominal mass are joined first, as the plain mean does: the strongest cell alone is only a part of the ion. A high-resolution profile gives its
    peaks, from `least` of the highest."""
    if join and exact_points(item, level, hr):
        u, mz, y, n = mean
        return (u, *hr_peaks(mz, y, item._step(level), item.profile(level, hr)["tol"] if n > 1 else 0.0, max(n, 1), least, getattr(item, "own", None) if n > 1 else None), n)
    if not join or item.hr_on(level, hr) or item._step(level):
        return mean
    u, mz, y, n = mean
    return (u, *merge_unit(mz, y), n)


def subtract_spectrum(mz, y, rmz, ry, factor: float = 1.0, unit: bool = True, tol: float = 5.0, below: float = 0.2, clip: bool = False):
    """Difference of two centroid spectra (mean intensity per scan, so windows of different length compare): (m/z, difference).
    unit: low resolution, the lines are compared on the nominal mass (cell [n - below, n + 1 - below)); otherwise high resolution, a reference
    line counts for a sample line within +-tol ppm. Lines only in the reference give negative values at their own m/z. Only the lines
    that are not zero are returned, sorted by m/z. clip: negatives become 0 and are dropped."""
    mz, y = np.asarray(mz, dtype=np.float64), np.asarray(y, dtype=np.float64)
    rmz, ry = np.asarray(rmz, dtype=np.float64), np.asarray(ry, dtype=np.float64) * float(factor)
    if unit:
        ca, cb = _nominal(mz, below), _nominal(rmz, below)
        cells = np.union1d(ca, cb)
        out_mz, out_y = [], []
        for c in cells:
            ia, ib = np.flatnonzero(ca == c), np.flatnonzero(cb == c)
            a = y[ia].max() if len(ia) else 0.0
            b = ry[ib].max() if len(ib) else 0.0
            at = ia[np.argmax(y[ia])] if len(ia) else None
            bt = ib[np.argmax(ry[ib])] if len(ib) else None
            out_mz.append(mz[at] if (at is not None and (bt is None or a >= b)) else rmz[bt])
            out_y.append(a - b)
        out_mz, out_y = np.array(out_mz), np.array(out_y)
    else:
        # high resolution: each sample line minus the strongest reference line within +-tol ppm, then the reference lines no sample line covers. A
        # reference line that is the only one within the tolerance of several sample lines is taken off once: they share it, nearest first, each up to
        # its height, what is left on the nearest
        o = np.argsort(rmz)
        rmz, ry = rmz[o], ry[o]
        w = mz * tol * 1e-6
        lo, hi = np.searchsorted(rmz, mz - w, side="left"), np.searchsorted(rmz, mz + w, side="right")
        lost = np.array([ry[l:h].max() if h > l else 0.0 for l, h in zip(lo, hi)])
        covered = np.zeros(len(rmz), dtype=bool)
        sole = {}
        for i, (l, h) in enumerate(zip(lo, hi)):
            covered[l:h] = True
            if h - l == 1:
                sole.setdefault(l, []).append((abs(rmz[l] - mz[i]), i))
        for j, lines in sole.items():
            if len(lines) > 1:
                rest = ry[j]
                for _, i in sorted(lines):
                    lost[i] = max(min(y[i], rest), 0.0)
                    rest -= lost[i]
                lost[min(lines)[1]] += rest
        only = ~covered
        out_mz = np.concatenate([mz, rmz[only]])
        out_y = np.concatenate([y - lost, -ry[only]])
    keep = out_y != 0
    if clip:
        keep &= out_y > 0
    out_mz, out_y = out_mz[keep], out_y[keep]
    o = np.argsort(out_mz)
    return out_mz[o], out_y[o]


def subtract_mean(item, level: int, hr: bool, sample: tuple, ref: tuple, bg: dict):
    """`subtract_spectrum` of two lists of `whole_ions` by the resolution of the level; `bg`: factor, tol (None = 5 ppm, or the tolerance of the file for the
    peaks of a profile) and clip. What only the background of a profile has is listed from the same share as the peaks."""
    points, factor, tol = exact_points(item, level, hr), float(bg.get("factor", 1.0)), bg.get("tol")
    if tol is None:
        tol = item.profile(level, hr)["tol"] if points else 5.0
    mz, y = subtract_spectrum(*sample, *ref, factor, unit=not (points or item.hr_on(level, hr)), tol=float(tol), clip=bool(bg.get("clip", True)))
    if points:
        keep = (y > 0) | (y <= -LEAST * factor * ref[1].max(initial=0.0))
        mz, y = mz[keep], y[keep]
    return mz, y
