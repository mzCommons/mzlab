"""Python reference of crates/mzlab-core/src/centroids (profile scan -> centroids), same operations in the same order, for
crates/mzlab-core/tests/centroids_parity.rs. Only a reference for the tests: the program uses the Rust version.

    python3 tools/centroids_reference.py OUT.json

Synthetic scans only (seeded generator): [{params, mz, y, centroids: [[mz, value, area, height, flags], ...]}] and the estimates of a few scan sets.
"""
import json
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from centroids_core import *  # noqa: E402,F401,F403
from centroids_core import CONTINUOUS, COUNTS, P, Buf, background, centroids, fill, noise, rnd, smooth  # noqa: E402


# ---- estimate


def mode_of(v):
    v = sorted(v)
    key = lambda x: f"{x:.5e}"  # noqa: E731
    best, best_n, i = v[0], 0, 0
    while i < len(v):
        j = i
        while j < len(v) and key(v[j]) == key(v[i]):
            j += 1
        if j - i > best_n:
            best_n, best = j - i, v[i]
        i = j
    return best


def unit_and_mode(scans):
    mins = [min(v for v in y if v > 0.0) for _, y in scans if any(v > 0.0 for v in y)]
    if not mins:
        return 1.0, CONTINUOUS
    u = mode_of(mins)
    allc = ok = 0
    for _, y in scans:
        for v in y:
            if v > 0.0:
                allc += 1
                q = v / u
                if rnd(q) >= 1.0 and abs(q - rnd(q)) <= 0.01:
                    ok += 1
    return u, (COUNTS if allc > 0 and ok >= 0.95 * allc else CONTINUOUS)


def step_and_grid(scans):
    d = sorted(mz[i + 1] - mz[i] for mz, _ in scans for i in range(len(mz) - 1) if mz[i + 1] - mz[i] > 0.0)
    if not d:
        return 1.0, False
    mn, median = d[0], d[(len(d) - 1) // 2]
    # a few near-duplicate points are not the step of a grid
    stray = mn < median / 20.0 and sum(1 for x in d if x <= 1.5 * mn) * 100 < len(d)
    reg = not stray and all(abs(x / mn - rnd(x / mn)) <= 0.01 * max(rnd(x / mn), 1.0) for x in d)
    return (mn if reg else median), reg


def fwhms(buf, p, sigma, out):
    n = len(buf.s)
    wb = p.wb()
    u = p.unit if p.mode == COUNTS else 1.0
    for j in range(1, n - 1):
        s = buf.s[j]
        if not (s >= buf.s[j - 1] and s > buf.s[j + 1]):
            continue
        h = s - buf.b[j]
        sn = h / u / math.sqrt(max(s / u, 1.0)) if p.mode == COUNTS else h / sigma
        if sn < 20.0:
            continue
        lo, hi = max(j - 3 * wb, 0), min(j + 3 * wb, n - 1)
        iso = all(i == j or not (buf.s[i] >= buf.s[max(i - 1, 0)] and buf.s[i] > buf.s[min(i + 1, n - 1)]) or buf.s[i] <= 0.2 * s for i in range(lo, hi + 1))
        if not iso:
            continue
        half = buf.b[j] + 0.5 * h
        l = r = j
        while l > 0 and buf.s[l] > half:
            l -= 1
        while r + 1 < n and buf.s[r] > half:
            r += 1
        if buf.s[l] > half or buf.s[r] > half:
            continue
        xl = buf.x[l] + (half - buf.s[l]) / (buf.s[l + 1] - buf.s[l]) * (buf.x[l + 1] - buf.x[l])
        xr = buf.x[r - 1] + (buf.s[r - 1] - half) / (buf.s[r - 1] - buf.s[r]) * (buf.x[r] - buf.x[r - 1])
        out.append((buf.x[j], xr - xl))


def median(v):
    v.sort()
    return v[(len(v) - 1) // 2]


def median_w(pairs):
    return median([w for _, w in pairs])


def width_model(pairs):
    pts = [(math.log(m), math.log(w)) for m, w in pairs if m > 0.0 and w > 0.0]
    if len(pts) < 8 or max(x for x, _ in pts) - min(x for x, _ in pts) < math.log(1.3):
        return None
    n = len(pts)
    mx, my = sum(x for x, _ in pts) / n, sum(y for _, y in pts) / n
    sxx = sum((x - mx) * (x - mx) for x, _ in pts)
    sxy = sum((x - mx) * (y - my) for x, y in pts)
    b = sxy / sxx
    return (math.exp(my - b * mx), b) if 0.0 <= b <= 2.0 else None


def widths_at(scans, p):
    widths = []
    for mz, y in scans:
        buf = Buf()
        fill(mz, y, p, buf)
        if len(buf.v) < 5:
            continue
        smooth(buf, 5)
        background(buf, p.wb(), p.mode == COUNTS)
        sigma = noise(buf, p.wb()) if p.mode == CONTINUOUS else 1.0
        fwhms(buf, p, sigma, widths)
    return widths


def estimate(scans, fallback_w):
    unit, mode = unit_and_mode(scans)
    step, reg = step_and_grid(scans)
    vmax = 0.0
    for _, y in scans:
        for v in y:
            vmax = max(vmax, v)
    p = P(mode, unit, step, max(fallback_w, 3.0 * step), 3.0, vmax, True)
    widths = widths_at(scans, p)
    if len(widths) < 32 and mode == CONTINUOUS:
        wanted = 8 if len(widths) < 8 else 4 * len(widths)
        for points in (8.0, 24.0, 64.0):
            q = P(mode, unit, step, points * step, 3.0, vmax, True)
            if q.w >= p.w:
                break
            found = widths_at(scans, q)
            if len(found) >= wanted:
                again = P(mode, unit, step, max(median_w(found), 3.0 * step), 3.0, vmax, True)
                more = widths_at(scans, again)
                widths = more if len(more) >= wanted else found
                break
    peaks = len(widths) if len(widths) >= 8 else 0
    if peaks:
        p.w = max(median_w(widths), 3.0 * step)
    p.area = mode == COUNTS or (p.w > 0.25 and not p.hr())
    if peaks and p.hr():
        p.wm = width_model(widths)
    return p, reg, peaks


# ---- synthetic scans


def gauss(x, c, h, w):
    return h * math.exp(-((x - c) ** 2) / (2.0 * (w / 2.355) ** 2))


def counts_scan(rng, step, bins, peaks, bg, unit, start=100.0):
    mz, y = [], []
    for b in range(bins):
        x = start + b * step
        lam = bg + sum(gauss(x, c, h, w) for c, h, w in peaks)
        n = 0
        # Poisson by inversion (the Rust tests use their own generator; here the numbers only have to be the same for both sides)
        lim, k, pr = math.exp(-lam), 0, 1.0
        while True:
            pr *= rng.random()
            if pr <= lim:
                break
            k += 1
        n = k
        if n > 0:
            mz.append(x)
            y.append(n * unit)
    return mz, y


def continuous_scan(rng, mz0, n, jitter, peaks, noise_amp):
    mz, y = [], []
    for i in range(n):
        x = mz0 + i * 0.001 + jitter * rng.random()
        mz.append(x)
        y.append(sum(gauss(x, c, h, w) for c, h, w in peaks) + noise_amp * rng.random())
    return mz, y


def orbitrap(rng, rows, est, steep=False):
    # Orbitrap-like file over m/z 150-1200 (FWHM = a * m^1.5, points only near the peaks): the width model is fitted from the isolated peaks; on the
    # steep grid the spacing grows as m^0.5 while the widths grow as m^1.5 (3 points per FWHM at m/z 180, 20 at 1200), so the windows in points change with m/z
    def fw(m):
        return 200.0 / 60000.0 * (m / 200.0) ** 1.5

    def spacing(m):
        return fw(600.0) / 10.0 * math.sqrt(m / 600.0) if steep else fw(m) / 10.0
    scans = []
    for _ in range(3):
        mz, y = [], []
        for j in range(16):
            c, h = 150.0 + 65.0 * j + 5.0 * rng.random(), 1e4 * (0.5 + rng.random())
            m = c - 6.0 * fw(c)
            while m < c + 6.0 * fw(c):
                mz.append(m)
                y.append(gauss(m, c, h, fw(c)) + 20.0 * rng.random())
                m += spacing(m)
        scans.append((mz, y))
    p, reg, peaks = estimate(scans, 0.7)
    est.append({"scans": [{"mz": a, "y": b} for a, b in scans], "params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "regular": reg, "peaks": peaks})
    # two points a ten-millionth of a Da apart in one scan: the step stays the one of the file
    slipped = [(a + [a[-1] + 1e-7], b + [0.0]) if i == 1 else (a, b) for i, (a, b) in enumerate(scans)]
    p, reg, peaks = estimate(slipped, 0.7)
    est.append({"scans": [{"mz": a, "y": b} for a, b in slipped], "params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "regular": reg, "peaks": peaks})
    p, reg, peaks = estimate(scans, 0.7)
    # the same file centroided with its model: singles, 1:1 doublets 0.5 and 1.2 FWHM apart and 1:0.3 shoulders 1 FWHM away, each at the width of its m/z
    mz, y = [], []
    for j in range(12):
        c = 180.0 + 85.0 * j + rng.random()
        pair = [[(c, 5e3)], [(c, 5e3), (c + 0.5 * fw(c), 5e3)], [(c, 5e3), (c + 1.2 * fw(c), 5e3)], [(c, 5e3), (c + fw(c), 1.5e3)]][j % 4]
        m = c - 6.0 * fw(c)
        while m < c + 8.0 * fw(c):
            mz.append(m)
            y.append(sum(gauss(m, x, h, fw(x)) for x, h in pair) + 20.0 * rng.random())
            m += spacing(m)
    rows.append({"params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "mz": mz, "y": y, "centroids": centroids(mz, y, p)})


def main():
    rng = random.Random(2024)
    rows = []
    for k in range(80):
        unit = rng.choice([1.0, 2.5, 7.3])
        w = 0.7
        peaks = [(100.0 + 1.0 + rng.random() * 4.0 + 3.0 * j, rng.choice([8.0, 30.0, 150.0, 900.0]), w) for j in range(rng.randint(0, 4))]
        mz, y = counts_scan(rng, 0.06, 200, peaks, rng.choice([0.0, 0.3, 2.0]), unit)
        vmax = 0.0
        if y and k % 5 == 0:                       # clip the tallest peaks: a flat top at the saturation level
            vmax = 0.6 * max(y)
            y = [min(v, vmax) for v in y]
        p = P(COUNTS, unit, 0.06, w, 3.0, vmax, True)
        rows.append({"params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "mz": mz, "y": y, "centroids": centroids(mz, y, p)})
    for k in range(30):
        fw = 400.0 / 60000.0
        peaks = [(400.05 + 0.01 * rng.random() + 0.03 * j, 10.0 ** rng.uniform(4.0, 7.0), fw) for j in range(rng.randint(1, 3))]
        mz, y = continuous_scan(rng, 400.0, 120, 0.0003, peaks, 50.0)
        p = P(CONTINUOUS, 1.0, 0.001, fw, 3.0, 0.0, False)
        rows.append({"params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "mz": mz, "y": y, "centroids": centroids(mz, y, p)})
    # irregular grid whose spacing grows with m/z (Orbitrap-like), high resolution: no zero inside a peak at high m/z
    for k in range(10):
        fw = 0.012
        mz, y, m = [], [], 795.0 + 0.0008 * rng.random()
        cs = [800.0 + 0.4 * j + 0.05 * rng.random() for j in range(4)]
        while m < 802.0:
            v = sum(gauss(m, c, 1e5, fw) for c in cs)
            if v > 50.0:
                mz.append(m)
                y.append(v + 20.0 * rng.random())
            m += 0.0008 * (m / 400.0) ** 1.5
        p = P(CONTINUOUS, 1.0, 0.00105, fw, 3.0, 0.0, False)
        rows.append({"params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "mz": mz, "y": y, "centroids": centroids(mz, y, p)})
    # saturated high-resolution peaks (a flat top at the ceiling) and an unsaturated tallest peak at 30 points per FWHM
    for k in range(12):
        fw = 0.025
        mult, ppf = [(1.5, 10.0), (3.0, 10.0), (10.0, 10.0), (1.0, 30.0)][k % 4]
        st, c = fw / ppf, 500.0 + rng.random()
        mz, y, m = [], [], c - 3.0 * fw + rng.random() * fw / ppf
        while m < c + 3.0 * fw:
            mz.append(m)
            y.append(min(gauss(m, c, mult * 1e5, fw), 1e5) + 10.0)
            m += st
        vmax = max(y) if mult == 1.0 else 1e5 + 10.0
        p = P(CONTINUOUS, 1.0, st, fw, 3.0, vmax, False)
        rows.append({"params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "mz": mz, "y": y, "centroids": centroids(mz, y, p)})
    est = []
    for k in range(4):
        scans = [counts_scan(rng, 0.06, 240, [(110.0 + 0.01 * t, 900.0, 0.7), (112.5, 700.0, 0.7), (115.0, 500.0, 0.7)], 0.3, 2.5, 107.0) for t in range(20)]
        p, reg, peaks = estimate(scans, 0.7)
        est.append({"scans": [{"mz": a, "y": b} for a, b in scans], "params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "regular": reg, "peaks": peaks})
    for n_peaks in (12, 2):                       # high-resolution profile: the width is looked for on the scale of the grid
        scans = [continuous_scan(rng, 300.0, 3000, 0.0, [(300.1 + 0.24 * j, 5000.0 + 400.0 * j, 0.005) for j in range(n_peaks)], 40.0) for _ in range(3)]
        p, reg, peaks = estimate(scans, 0.7)
        est.append({"scans": [{"mz": a, "y": b} for a, b in scans], "params": [p.mode, p.unit, p.step, p.w, p.k, p.vmax, p.area, p.wm], "regular": reg, "peaks": peaks})
    orbitrap(rng, rows, est)
    orbitrap(rng, rows, est, steep=True)
    json.dump({"scans": rows, "estimates": est}, open(sys.argv[1], "w"))


if __name__ == "__main__":
    main()
