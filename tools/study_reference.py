"""Independent reference of the associations of `study links` (crates/mzlab-feat/src/study/link.rs): average ranks, least squares on the dummies of
the factors with numpy, the t tail by numerical integration and Benjamini-Hochberg. Used by tests/test_study.py only."""
import math

import numpy as np


def ranks(x):
    x = np.asarray(x, float)
    order = np.argsort(x, kind="stable")
    out = np.empty(len(x))
    i = 0
    while i < len(x):
        j = i + 1
        while j < len(x) and x[order[j]] == x[order[i]]:
            j += 1
        out[order[i:j]] = (i + j + 1) / 2
        i = j
    return out


def t_two_sided(t, df, steps=200_000):
    """P(|T| > t): the density of Student's t integrated beyond |t| with the change of variable x = |t| + u/(1-u)."""
    u = (np.arange(steps) + 0.5) / steps
    x = abs(t) + u / (1 - u)
    log_c = math.lgamma((df + 1) / 2) - math.lgamma(df / 2) - 0.5 * math.log(df * math.pi)
    density = np.exp(log_c - (df + 1) / 2 * np.log1p(x * x / df))
    return float(2 * np.sum(density / (1 - u) ** 2) / steps)


def spearman(a, b, factors):
    """(r, p) of two columns with the categorical `factors` removed from their ranks."""
    design = [np.ones(len(a))]
    for f in factors:
        design += [np.array([float(v == level) for v in f]) for level in sorted(set(f))]
    x = np.array(design).T
    res = []
    for column in (a, b):
        r = ranks(column)
        res.append(r - x @ np.linalg.lstsq(x, r, rcond=None)[0])
    r = float(res[0] @ res[1] / np.linalg.norm(res[0]) / np.linalg.norm(res[1]))
    df = len(a) - np.linalg.matrix_rank(x) - 1
    return r, t_two_sided(r * math.sqrt(df / (1 - r * r)), df)


def benjamini_hochberg(p):
    p = np.asarray(p, float)
    order = np.argsort(p)
    q = p[order] * len(p) / np.arange(1, len(p) + 1)
    out = np.empty(len(p))
    out[order] = np.minimum(1, np.minimum.accumulate(q[::-1])[::-1])
    return out
