"""The parent of every MSn scan: the scan its ion was chosen from (`rows.rs::finish`, `scantable/rows/surveys.rs`)."""
from __future__ import annotations

import re

from .profile import mass_profile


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
    MS3 and above: the last scan of the level below whose path is this path without its last stage (nominal masses); without a path, the scan the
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
        elif s.path:
            s.parent = last_path.get((s.level - 1, _path_key(s.path[:-1])))
        else:
            j = by_native.get(refs.get(s.index))
            s.parent = j if j is not None and run.scans[j].level == s.level - 1 else None
        if s.path:
            last_path[(s.level, _path_key(s.path))] = s.index
    run.hr1 = bool(mass_profile([s for s in run.scans if s.level == 1])["hr"])        # high-resolution survey scans (used to size the peak table)
