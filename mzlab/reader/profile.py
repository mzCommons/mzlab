"""Mass profile of a group of scans: how precisely m/z values are read and compared (pure functions, no I/O).

Thermo FreeStyle ("Default Mass Precision") and Xcalibur ("Global Mass Options") use one setting per analyzer:
decimals FTMS 4, ITMS 2, TQMS 2, SQMS 1; tolerance FTMS 5 ppm, ITMS and TQMS 0.5 u, SQMS 1 u. We take the same idea.

The 3200 QTRAP of the laboratory (unit resolution, no filter string, no resolving power in the file) must keep today's behaviour:
for it (and for everything unknown with a low resolving power) the profile is `LOW`: 1 decimal and the unit window of the XIC.
"""
from __future__ import annotations

import re
from collections import Counter

# Today's behaviour: unit resolution. `dec` is the decimals shown for m/z, `tol` the half width of a "same ion" comparison in Da
# (the XIC itself uses the unit window [n-0.2, n+0.8], see peaks.py / explore.js, not this number).
LOW = {"hr": False, "an": "?", "dec": 1, "tol": 0.5, "unit": "Da"}

# analyzer -> (high resolution, decimals, tolerance, unit)
_TABLE = {
    "FTMS": (True, 4, 5.0, "ppm"),
    "TOFMS": (True, 4, 10.0, "ppm"),
    "ITMS": (False, 2, 0.5, "Da"),
}
RES_HR = 10000          # an unknown analyzer with at least this resolving power is treated as high resolution


def analyzer_from_components(names: list[str]) -> str:
    """Thermo-style analyzer code from the names of the analyzer components of an instrumentConfiguration.

    Two quadrupoles (the QTRAP: Q1, q2 and Q3 as a trap) are a triple quadrupole whatever else is there: it keeps today's behaviour."""
    low = " ".join(n.lower() for n in names)
    n_q = low.count("quadrupole")
    if "orbitrap" in low or "cyclotron" in low:                   # FT-ICR (MS:1000079) is FTMS too, also behind a quadrupole
        return "FTMS"
    if "time-of-flight" in low or "time of flight" in low:
        return "TOFMS"
    if n_q >= 2:
        return "TQMS"
    if "ion trap" in low:
        return "ITMS"
    return "SQMS" if n_q else "?"


def mass_profile(scans, min_res: float = RES_HR) -> dict:
    """{"hr", "an", "dec", "tol", "unit"} of a group of scans (objects with `.an` and `.res`; anything missing counts as unknown).

    The analyzer is the most frequent one in the group. Unknown analyzer with a median resolving power >= 10000 -> high resolution
    (4 decimals, 10 ppm). Everything else -> `LOW` (the behaviour of the 3200 QTRAP)."""
    scans = list(scans)
    if not scans:
        return dict(LOW)
    an = Counter(getattr(s, "an", None) or "?" for s in scans).most_common(1)[0][0]
    if an in _TABLE:
        hr, dec, tol, unit = _TABLE[an]
        return {"hr": hr, "an": an, "dec": dec, "tol": tol, "unit": unit}
    res = sorted(r for r in (getattr(s, "res", None) for s in scans) if r)
    if an == "?" and res and res[len(res) // 2] >= min_res:
        return {"hr": True, "an": "?", "dec": 4, "tol": 10.0, "unit": "ppm"}
    return {**LOW, "an": an}


def decimals(profile: dict) -> int:
    return int(profile.get("dec", 1))


def _path_key(path) -> tuple:
    """A path compared on nominal masses (MSn filter strings carry 244.0000, the DDA ones 244.0744)."""
    return tuple((round(m), a, ce) for m, a, ce in path)


def _waters_function(native: str) -> str | None:
    """The function of a Waters native id (`function=2 process=0 scan=1`), without leading zeros."""
    m = re.match(r"function=0*([1-9][0-9]*)(?: |$)", native)
    return m.group(1) if m else None


def _beside_the_survey(scans) -> set:
    """The MS1 functions of a Waters file, as (function, polarity), that run beside one with more scans (the lock mass above all): no ion was chosen there."""
    seen: dict = {}
    for s in scans:
        f = _waters_function(s.native) if s.level == 1 else None
        if f:
            n, a, b = seen.get((f, s.polarity), (0, s.rt, s.rt))
            seen[(f, s.polarity)] = (n + 1, min(a, s.rt), max(b, s.rt))
    found = list(seen.items())

    def beside(p, q):
        return min(p[2], q[2]) - max(p[1], q[1]) >= 0.5 * min(p[2] - p[1], q[2] - q[1])

    return {k for i, (k, p) in enumerate(found) for j, (o, q) in enumerate(found)
            if o[1] == k[1] and (q[0] > p[0] or (q[0] == p[0] and j < i)) and beside(p, q)}


def link_parents(run, refs: dict):
    """Parent of every MSn scan. MS2: the Full Scan its spectrumRef names; when that is missing, the last MS1 before it with the same polarity
    (of a Waters file: the survey, never the lock mass, `_beside_the_survey`).
    MS3 and above: the last scan of the level below whose path is this path without its last stage (nominal masses); without a path in the filter, the scan the
    spectrumRef names if it is one level below; otherwise None (in a direct infusion the generations between are often not in the file)."""
    by_native = {s.native: s.index for s in run.scans}
    last: dict = {}
    last_path: dict = {}
    aside = _beside_the_survey(run.scans)
    for s in run.scans:
        if s.level == 1:
            if (_waters_function(s.native), s.polarity) in aside:
                continue
            last[s.polarity] = s.index
            continue
        if s.level == 2:
            ref = refs.get(s.index)
            s.parent = by_native.get(ref) if ref else None
            if s.parent is None:
                s.parent = last.get(s.polarity, last.get(0))
        elif s.path and "@" in (s.filter or ""):
            s.parent = last_path.get((s.level - 1, _path_key(s.path[:-1])))
        else:
            j = by_native.get(refs.get(s.index))
            s.parent = j if j is not None and run.scans[j].level == s.level - 1 else None
        if s.path:
            last_path[(s.level, _path_key(s.path))] = s.index
    run.hr1 = bool(mass_profile([s for s in run.scans if s.level == 1])["hr"])        # high-resolution survey scans (used to size the peak table)


def source_of(components) -> str | None:
    """The ion source the header names; None when it names none or several (ei.rs `source_of`)."""
    names = (("atmospheric pressure chemical ionization", "APCI"), ("chemical ionization", "CI"), ("electrospray", "ESI"), ("photoionization", "APPI"),
             ("electron ionization", "EI"), ("electron impact", "EI"), ("matrix-assisted laser desorption", "MALDI"), ("fast atom bombardment", "FAB"))
    found = set()
    for c in components:
        c = str(c).lower()
        found.update([s for n, s in names if n in c][:1])
    return found.pop() if len(found) == 1 else None


def is_ei(run, components) -> bool:
    """Electron ionisation: a scan filter with EI as a word of its own, or the source in the header (the Rust rule is `ei.rs`)."""
    return any("ei" in (s.filter or "").lower().split() for s in run.scans) or any(re.search("electron ionization|electron impact", c, re.I) for c in components)


def ion_facts(run, components) -> dict:
    """`ei` and `source` of a file's facts, each only when the file says it."""
    ei = is_ei(run, components)
    src = source_of(components) or ("EI" if ei else None)
    return {**({"ei": True} if ei else {}), **({"source": src} if src else {})}


def over_the_run(seen) -> bool:
    """Most of the m/z of `seen`, a list of (m/z, time), last at least half of the run."""
    by: dict = {}
    for mz, rt in seen:
        lo, hi = by.get(round(mz * 10), (rt, rt)); by[round(mz * 10)] = (min(lo, rt), max(hi, rt))
    span = max(hi for _, hi in by.values()) - min(lo for lo, _ in by.values())
    return sum(1 for lo, hi in by.values() if hi - lo >= 0.5 * span) * 2 > len(by)


def spectra(run) -> list:
    """The scans that are spectra of their own: an SRM scan of a run that has its SRM chromatograms is a point of those traces."""
    if not any(c["kind"] == "srm" for c in run.chromatograms()):
        return run.scans
    return [s for s in run.scans if "srm" not in (s.filter or "").lower().split()]
