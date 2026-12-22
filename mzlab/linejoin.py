"""One ion, one line: the reference of `crates/mzlab-core/src/linejoin.rs`. The mean of high-resolution scans is summed on cells of 3 ppm; the cells that
hold the pieces of one ion are joined from the strongest down: a line joins the ion of a stronger one within the tolerance (and within two of its top line),
unless at least half of the scans of the rarer line show both."""
import numpy as np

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


def mean_digits(v: float) -> float:
    """An intensity of a mean spectrum as the engine writes it: one decimal, four under 10."""
    return round(float(v), 4 if abs(v) < 10 else 1)


def precursor_tol(p: float, ppm: float) -> float:
    """Half width (Da) of a precursor of a high-resolution file: its ppm, at least 1 mDa; one written with one decimal (the list of the file) is every precursor that rounds to it."""
    return max(p * ppm * 1e-6, 0.0501 if round(p, 1) == p else 1e-3)
