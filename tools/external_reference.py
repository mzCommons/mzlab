#!/usr/bin/env python3
"""Vendor-reference harness: `mzlab-cli file convert` output against an mzML written by an independent converter (msconvert,
ThermoRawFileParser) for the same vendor file. Datasets, tolerances and the expected-fail list are in
`tools/external_reference.json` (public dataset names only; the files live in the private data repository).
    python3 tools/external_reference.py [--only NAME] [--cli PATH] [--json FILE] [--keep DIR]
Without the data repository it prints «SKIPPED: no data» and exits 0. Exit 1 when a check fails that is not expected to,
or when an expected failure passes (the list only shrinks). Standard library only; a dev tool, not part of the program."""
import argparse, json, math, os, re, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import dati_percorsi  # noqa: E402
from external_convert import convert, report_items  # noqa: E402,F401
from external_mzml import read_mzml  # noqa: E402

MANIFEST = ROOT / "tools" / "external_reference.json"

CHECKS = ("well_formed", "encoding", "count", "level", "polarity", "representation", "rt", "precursors", "parent_ref", "isolation", "selected_ion", "activation",
          "collision_energy", "scan_terms", "charge", "array_length", "points", "finite", "mz", "intensity", "paired", "chrom_count", "chrom_finite", "chrom_paired",
          "chrom_time", "chrom_length", "chrom_intensity", "chrom_q1q3", "chrom_polarity")


def banner(text: str) -> None:
    line = "=" * max(40, len(text) + 4)
    for out in (sys.stdout, sys.stderr):
        print(f"{line}\n  {text}\n{line}", file=out, flush=True)


# --- comparison -------------------------------------------------------------------------------------------------

class Result:
    """Per check: number compared, number failed, first few examples."""

    def __init__(self):
        self.n, self.bad, self.ex, self.pairing = {}, {}, {}, None  # pairing: set by compare_spectra
        self.parents = {}         # precursors by what their parent link allows: see `compare_parent`
        self.omitted_zeros = 0    # zero points of a chromatogram that one side leaves out

    def add(self, check: str, ok: bool, example: str = "") -> None:
        self.n[check] = self.n.get(check, 0) + 1
        if not ok:
            self.bad[check] = self.bad.get(check, 0) + 1
            if len(self.ex.setdefault(check, [])) < 3:
                self.ex[check].append(example)

    def failed(self) -> set:
        return set(self.bad)


def _close(a, b, tol: float) -> bool:
    if a is None or b is None:
        return a is None and b is None
    return abs(a - b) <= tol


def _ppm_ok(a: float, b: float, ppm: float) -> bool:
    return math.isfinite(b) and abs(a - b) <= abs(b) * ppm * 1e-6


def _intensity_off(x: float, y: float, tol: float, top: float) -> bool:
    """A NaN fails every comparison and an infinite reference makes the tolerance infinite: neither is agreement."""
    return not (math.isfinite(x) and math.isfinite(y)) or abs(x - y) > tol * max(abs(y), 1e-12 * top)


def _nonfinite(sides) -> str:
    """The values that are no number in `sides` = (name, values), as text ("" when there are none): how many and the first of each."""
    out = []
    for name, values in sides:
        bad = [(k, v) for k, v in enumerate(values or []) if not math.isfinite(v)]
        if bad:
            out.append(f"{name}: {len(bad)} of {len(values)}, point {bad[0][0]} is {bad[0][1]}")
    return "; ".join(out)


_SCAN = re.compile(r"(?:^|\s)scan=(\d+)$")
_FULL = re.compile(r"(?:^|\s)controllerType=(\d+) controllerNumber=(\d+) scan=(\d+)$")


def pair_spectra_how(mine: list, ref: list) -> tuple:
    """(pairs, how). Pairs by the whole native id when both sides share ids (how "id"); else by controllerType,
    controllerNumber and scan when every spectrum on both sides has the full Thermo id ("controller+scan"); else by
    the bare vendor scan number (`scan=N` at the end of the id) when every spectrum has one ("scan number": a numeric
    match, not proof that the ids agree); else by position ("position"). A scan on one side only then fails `paired`."""
    by = {s["id"]: s for s in mine}
    if len(by) == len(mine) and any(b["id"] in by for b in ref):
        return [(by[b["id"]], b) for b in ref if b["id"] in by], "id"

    def keys(lst, rx, n):
        out = [rx.search(s["id"] or "") for s in lst]
        return None if not all(out) else [tuple(int(m.group(i)) for i in range(1, n + 1)) for m in out]
    for rx, n, how in ((_FULL, 3, "controller+scan"), (_SCAN, 1, "scan number")):
        ka, kb = keys(mine, rx, n), keys(ref, rx, n)
        if ka is None or kb is None:
            continue
        if len(set(ka)) != len(ka):
            break
        by = dict(zip(ka, mine))
        return [(by[k], b) for k, b in zip(kb, ref) if k in by], how
    return list(zip(mine, ref)), "position"


def pair_spectra(mine: list, ref: list) -> list:
    return pair_spectra_how(mine, ref)[0]


def compare_parent(pa: dict, pb: dict, ids: tuple | None, where: str, res: Result) -> None:
    """The parent scan of a precursor. `ids` = the spectrum ids of mzLab and of the reference, None when the spectra are
    not paired by their whole id: a link cannot be compared then. Only a link the reference resolves in its own file is a
    check; every other precursor is counted in `res.parents` by the reason, never as agreement."""
    a, b = pa.get("parent"), pb.get("parent")
    why = "not in the reference" if b is None and a is not None else "on neither side" if b is None else \
        "spectra not paired by id" if ids is None else "unresolved in the reference" if b not in ids[1] else "compared"
    res.parents[why] = res.parents.get(why, 0) + 1
    if why != "compared":
        return
    got = "no link" if a is None else a if a in ids[0] else f"{a} (not a spectrum of the file)"
    res.add("parent_ref", a == b and a in ids[0], f"{where}: {got} vs {b}")


def _compare_charges(pa: dict, pb: dict, where: str, res: Result) -> None:
    """Check only reference-reported charges, accepting legacy single-ion records."""
    mine = pa.get("charges", (pa.get("charge"),))
    reference = pb.get("charges", (pb.get("charge"),))
    for i, expected in enumerate(reference):
        if expected is not None:
            actual = mine[i] if i < len(mine) else None
            res.add("charge", actual == expected, f"{where} ion {i}: {actual} vs {expected}")


def compare_spectra(mine: list, ref: list, tol: dict, res: Result, arrays: bool, nonzero: bool = False) -> None:
    """Header checks against `ref`; with `arrays`, also representation and points (the zeros of both sides dropped
    first with `nonzero`, for readers that do not keep zero-intensity records)."""
    res.add("count", len(mine) == len(ref), f"mzLab {len(mine)} vs reference {len(ref)}")
    pairs, how = pair_spectra_how(mine, ref)
    got = {id(x) for p in pairs for x in p}  # equal counts can hide a scan on one side only: every spectrum must pair
    res.pairing = {"paired": len(pairs), "by": how, "only_reference": [b["id"] for b in ref if id(b) not in got],
                   "only_mzlab": [a["id"] for a in mine if id(a) not in got]}
    for side, lst in (("the reference", ref), ("mzLab", mine)):
        for x in lst:
            res.add("paired", id(x) in got, f"only in {side}: {x['id']}")
    ids = ({a["id"] for a in mine}, {b["id"] for b in ref}) if how == "id" else None
    for i, (a, b) in enumerate(pairs):
        where = f"#{i} ({b['id']})"
        res.add("level", a["level"] == b["level"], f"{where}: {a['level']} vs {b['level']}")
        res.add("polarity", a["polarity"] == b["polarity"], f"{where}: {a['polarity']} vs {b['polarity']}")
        if arrays and b["representation"] is not None:
            res.add("representation", a["representation"] == b["representation"],
                    f"{where}: {a['representation']} vs {b['representation']}")
        if a.get("rt_error") or b.get("rt_error"):
            res.add("rt", False, f"{where}: mzLab {a.get('rt_error') or 'ok'}, reference {b.get('rt_error') or 'ok'}")
        elif b["rt"] is not None:  # msconvert leaves the start time out of a SCIEX scan at time zero
            res.add("rt", _close(a["rt"], b["rt"], tol["rt_min"]), f"{where}: {a['rt']} vs {b['rt']} min")
        res.add("scan_terms", all(_close(a.get("terms", {}).get(k), v, 1e-6) for k, v in b.get("terms", {}).items()), f"{where}: {a.get('terms')} vs {b.get('terms')}")
        res.add("precursors", len(a["precursors"]) == len(b["precursors"]),
                f"{where}: {len(a['precursors'])} vs {len(b['precursors'])}")
        for j, (pa, pb) in enumerate(zip(a["precursors"], b["precursors"])):
            w = f"{where} precursor {j}"
            compare_parent(pa, pb, ids, w, res)
            iso = all(_close(pa[k], pb[k], tol["precursor_mz"]) for k in ("target", "low", "high"))
            res.add("isolation", iso, f"{w}: {pa['target']}-{pa['low']}+{pa['high']} vs {pb['target']}-{pb['low']}+{pb['high']}")
            sel = len(pa["selected"]) == len(pb["selected"]) and all(
                abs(x - y) <= tol["precursor_mz"] for x, y in zip(pa["selected"], pb["selected"]))
            res.add("selected_ion", sel, f"{w}: {pa['selected']} vs {pb['selected']}")
            res.add("activation", pa["activation"] == pb["activation"], f"{w}: {pa['activation']} vs {pb['activation']}")
            _compare_charges(pa, pb, w, res)
            if pb["ce"] is not None:
                res.add("collision_energy", _close(pa["ce"], pb["ce"], tol["collision_energy"]), f"{w}: {pa['ce']} vs {pb['ce']}")
        if arrays and (a.get("array_error") or b.get("array_error")):
            check = "encoding" if "encoding" in (a.get("array_check"), b.get("array_check")) else "array_length"
            res.add(check, False, f"{where}: mzLab {a.get('array_error') or 'ok'}, reference {b.get('array_error') or 'ok'}")
            continue
        if not arrays or b["mz"] is None or b["intensity"] is None:
            continue
        am, ai = a["mz"] or [], a["intensity"] or []
        ok = len(am) == len(ai) and len(b["mz"]) == len(b["intensity"])  # before the zeros go: the filter can hide a short array
        res.add("array_length", ok, f"{where}: mzLab {len(am)} m/z, {len(ai)} intensities; reference {len(b['mz'])}, {len(b['intensity'])}")
        if not ok:
            continue
        if nonzero:
            am, ai = _drop_zeros(am, ai)
            b = dict(b, **dict(zip(("mz", "intensity"), _drop_zeros(b["mz"], b["intensity"]))))
        same = len(am) == len(b["mz"]) and len(ai) == len(b["intensity"])
        res.add("points", same, f"{where}: {len(am)} m/z and {len(ai)} intensities vs {len(b['mz'])} and {len(b['intensity'])}")
        if not same:
            continue
        # invalid data on one side is told apart from a disagreement between two measurements, and nothing is compared
        odd = _nonfinite((("mzLab m/z", am), ("mzLab intensity", ai), ("reference m/z", b["mz"]), ("reference intensity", b["intensity"])))
        res.add("finite", not odd, f"{where}: {odd}")
        if odd:
            continue
        bad_mz = next((k for k, (x, y) in enumerate(zip(am, b["mz"])) if not _ppm_ok(x, y, tol["mz_ppm"])), None)
        res.add("mz", bad_mz is None, f"{where} point {bad_mz}: {am[bad_mz] if bad_mz is not None else ''} vs "
                f"{b['mz'][bad_mz] if bad_mz is not None else ''}")
        top = max((abs(y) for y in b["intensity"]), default=0.0) or 1.0
        bad_i = next((k for k, (x, y) in enumerate(zip(ai, b["intensity"]))
                      if _intensity_off(x, y, tol["intensity_rel"], top)), None)
        res.add("intensity", bad_i is None, f"{where} point {bad_i}: "
                f"{ai[bad_i] if bad_i is not None else ''} vs {b['intensity'][bad_i] if bad_i is not None else ''}")


def _drop_zeros(mz: list, it: list) -> tuple:
    keep = [k for k, v in enumerate(it) if v != 0]
    return [mz[k] for k in keep], [it[k] for k in keep]


def with_centroid_arrays(mine: list, ref: list, cref: list) -> list:
    """`ref` with the arrays of `cref` (the converter's vendor-centroid output) wherever mzLab wrote a centroid
    spectrum: profile is compared with profile, centroids with the vendor's centroids; `representation` still
    compares with `ref`, the file as stored."""
    cent = {b["id"] for a, b in pair_spectra(mine, ref) if a["representation"] == "centroid"}
    by = {c["id"]: c for c in cref}

    def replace(b):
        c = by.get(b["id"])
        if b["id"] not in cent or c is None:
            return b
        return dict(b, mz=c["mz"], intensity=c["intensity"], default_length=c.get("default_length"),
                    array_error=b.get("array_error") or c.get("array_error"),
                    array_check=b.get("array_check") or c.get("array_check"))

    return [replace(b) for b in ref]


def _data_key(c: dict) -> tuple:
    """Non-zero intensities at 6 significant digits. Traces with this key are candidates for each other: the key does not
    say at which times the intensities are."""
    return tuple(float(f"{v:.6g}") for v in (c["intensity"] or []) if v != 0)


def _points_key(c: dict) -> tuple:
    """`_data_key` with the time (min) of each intensity: two traces with this key are the same trace."""
    return tuple((round(t, 6), float(f"{v:.6g}")) for t, v in zip(c["time"] or [], c["intensity"] or []) if v != 0)


def _same_trace(a: dict, b: dict, tol: dict) -> bool:
    """One transition by what the checks look at (polarity, Q1, Q3), with points that agree within the tolerances: rounded keys may still differ. The name is not
    asked for, as two converters write different ones."""
    if b["polarity"] not in (None, a["polarity"]):
        return False
    if any(_q_class(a[q], b[q], tol) != "exact" for q in ("q1", "q3")):
        return False
    if any(len(c["time"] or []) != len(c["intensity"] or []) for c in (a, b)):
        return False
    return compare_points(a, b, tol)[0] is None


def compare_points(a: dict, b: dict, tol: dict) -> tuple:
    """(first difference or None, zeros left out) of two chromatograms, point by point at the same time. A point one side
    does not have is a difference unless its intensity is zero: those are counted apart, not taken for measured zeros."""
    pa, pb = list(zip(a["time"], a["intensity"])), list(zip(b["time"], b["intensity"]))
    top = max((abs(y) for _, y in pb), default=0.0) or 1.0
    i = j = zeros = 0
    while i < len(pa) or j < len(pb):
        x, y = pa[i] if i < len(pa) else None, pb[j] if j < len(pb) else None
        if x and y and abs(x[0] - y[0]) <= tol["rt_min"]:
            if _intensity_off(x[1], y[1], tol["intensity_rel"], top):
                return f"at {y[0]} min {x[1]} vs {y[1]}", zeros
            i, j = i + 1, j + 1
            continue
        mine_first = y is None or (x is not None and x[0] < y[0])
        t, v = x if mine_first else y
        if v != 0:
            return f"at {t} min {v} only in {'mzLab' if mine_first else 'the reference'}", zeros
        zeros, i, j = zeros + 1, i + mine_first, j + (not mine_first)
    return None, zeros


def _q_class(a, b, tol: dict) -> str:
    if a is None or b is None:
        return "exact" if a is None and b is None else "missing"
    d = abs(a - b) - 1e-9  # a reference rounded at half the last digit it prints still counts as exact
    return "exact" if d <= tol["q_exact"] else "rounded" if d <= tol["q_rounded"] else "wrong"


def _pair_traces(mine: list, ref: list, tol: dict) -> list:
    """The mzLab trace of each reference trace (or None), one to one. A trace with the same polarity, Q1, Q3 and points within the tolerances is that transition:
    these are paired first, equal data before near data, so that the rounded key of another transition never takes its place. The rest pair by their data, and
    their labels are then checked."""
    by_mass, by_data, free, found = {}, {}, {id(c) for c in mine}, [None] * len(ref)
    for c in mine:
        by_mass.setdefault(round(c["q1"] or 0), []).append(c)
        by_data.setdefault(_data_key(c), []).append(c)

    def near(b):
        return [c for d in (-1, 0, 1) for c in by_mass.get(round(b["q1"] or 0) + d, []) if id(c) in free]

    passes = (lambda b: [c for c in near(b) if _points_key(c) == _points_key(b) and _same_trace(c, b, tol)],
              lambda b: [c for c in near(b) if _same_trace(c, b, tol)],
              lambda b: [c for c in by_data.get(_data_key(b), []) if id(c) in free])
    for candidates in passes:
        for k, b in enumerate(ref):
            if found[k] is None and (cands := candidates(b)):
                # among equals, the one with its data at the same times, then of the same name, then with the closest masses
                at = _points_key(b)
                found[k] = min(cands, key=lambda c: (_points_key(c) != at, c["id"] != b["id"], abs((c["q1"] or 0) - (b["q1"] or 0)) + abs((c["q3"] or 0) - (b["q3"] or 0))))
                free.remove(id(found[k]))
    return found


def compare_chromatograms(mine: list, ref: list, tol: dict, res: Result) -> None:
    for side, traces in (("mzLab", mine), ("reference", ref)):
        for c in traces:
            if c["ms"] and c.get("array_error"):
                check = "encoding" if c.get("array_check") == "encoding" else "chrom_length"
                res.add(check, False, f"{side} {c['id']}: {c['array_error']}")
    # Keep comparing the other traces. Partial data cannot identify a trace or establish duplicates.
    mine = [c for c in mine if not c.get("array_error")]
    ref = [c for c in ref if not c.get("array_error")]
    seen = set()  # msconvert lists a transition that two scan events monitor twice, with the same points: one is compared
    ref = [c for c in ref if c["ms"] and not ((k := (c["id"], _points_key(c))) in seen or seen.add(k))]
    mine = [c for c in mine if c["ms"]]
    res.add("chrom_count", len(mine) == len(ref), f"mzLab {len(mine)} vs reference {len(ref)} (SRM and SIM traces)")
    for side, lst in (("mzLab", mine), ("reference", ref)):
        for c in lst:
            odd = _nonfinite(((f"{side} time", c["time"]), (f"{side} intensity", c["intensity"])))
            res.add("chrom_finite", not odd, f"{c['id']}: {odd}")
    for b, a in zip(ref, _pair_traces(mine, ref, tol)):
        res.add("chrom_paired", a is not None, f"{b['id']}: no mzLab trace with the same data")
        if a is None:
            continue
        ta, tb = a["time"] or [], b["time"] or []
        res.add("chrom_time", len(ta) == len(tb) and all(abs(x - y) <= tol["rt_min"] for x, y in zip(ta, tb)),
                f"{b['id']}: time axis {ta[:3]}.. ({len(ta)}) vs {tb[:3]}.. ({len(tb)}) min")
        size = [len(c[k] or []) for c in (a, b) for k in ("time", "intensity")]
        whole = size[0] == size[1] and size[2] == size[3]
        res.add("chrom_length", whole, f"{b['id']}: mzLab {size[0]} times, {size[1]} intensities; reference {size[2]}, {size[3]}")
        if whole and size[0] and size[2]:
            diff, zeros = compare_points(a, b, tol)
            res.omitted_zeros += zeros
            res.add("chrom_intensity", diff is None, f"{b['id']}: {diff}")
        k1, k3 = _q_class(a["q1"], b["q1"], tol), _q_class(a["q3"], b["q3"], tol)
        res.add("chrom_q1q3", k1 == "exact" and k3 == "exact",
                f"{b['id']}: Q1 {a['q1']} vs {b['q1']} ({k1}), Q3 {a['q3']} vs {b['q3']} ({k3})")
        if b["polarity"] is not None:
            res.add("chrom_polarity", a["polarity"] == b["polarity"], f"{b['id']}: {a['polarity']} vs {b['polarity']}")


# --- running ----------------------------------------------------------------------------------------------------

def find_cli(given: str | None) -> Path:
    if given:
        return Path(given)
    for p in (ROOT / "target" / "release" / "mzlab-cli", ROOT / "target" / "debug" / "mzlab-cli"):
        if p.exists():
            return p
    subprocess.run(["cargo", "build", "--release", "-p", "mzlab-cli"], cwd=ROOT, check=True)
    return ROOT / "target" / "release" / "mzlab-cli"



def run_dataset(d: dict, tol: dict, cli: Path, keep: Path | None) -> dict:
    src, ref = dati_percorsi.percorso(d["input"]), dati_percorsi.percorso(d["reference"])
    ref_arr = dati_percorsi.percorso(d["reference_arrays"]) if d.get("reference_arrays") else None
    tol = {**tol, **d.get("tolerances", {})}
    if src is None or ref is None or (d.get("reference_arrays") and ref_arr is None):
        return {"name": d["name"], "status": "missing", "detail": "input or reference not in the data repository"}
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(keep or tmp) / d["name"].replace(" ", "_")
        out.mkdir(parents=True, exist_ok=True)
        try:
            path, conversion = convert(cli, src, d.get("sample"), d.get("peaks", "file"), out)
            mine = read_mzml(path)
        except (RuntimeError, subprocess.TimeoutExpired) as e:
            mine, conversion = None, None
            err = str(e)
        refd = read_mzml(ref)
    res = Result()
    if mine is None:
        res.add("count", False, f"conversion failed: {err}")
    else:
        res.add("well_formed", mine["well_formed"], mine.get("xml_error", ""))
        what = d.get("compare", ["spectra", "chromatograms"])
        nz = bool(d.get("nonzero_points"))
        if "spectra" in what:
            rs = [b for b in refd["spectra"] if b["level"] is not None]  # not the UV or PDA spectra of other detectors
            if "arrays" in what and ref_arr:
                rs = with_centroid_arrays(mine["spectra"], rs, read_mzml(ref_arr)["spectra"])
            compare_spectra(mine["spectra"], rs, tol, res, "arrays" in what, nz)
        if "chromatograms" in what:
            compare_chromatograms(mine["chromatograms"], refd["chromatograms"], tol, res)
    for c in d.get("ignore", {}):
        res.n.pop(c, None), res.bad.pop(c, None), res.ex.pop(c, None)
    expected = d.get("expected", {})
    failed = res.failed()
    unexpected = sorted(failed - expected.keys())
    # an expected difference may not get worse: `expected_max` caps how many items fail
    unexpected += sorted(k for k, cap in d.get("expected_max", {}).items() if res.bad.get(k, 0) > cap and k not in unexpected)
    fixed = sorted(k for k in expected if k not in failed and k in res.n)
    return {"name": d["name"], "status": "fail" if unexpected or fixed else "ok", "checked": res.n, "failed": res.bad,
            "examples": res.ex, "expected": expected, "unexpected": unexpected, "now_passing": fixed,
            "ignored": d.get("ignore", {}), "pairing": res.pairing, "parents": res.parents, "omitted_zeros": res.omitted_zeros, "expected_max": d.get("expected_max", {}),
            "partial": bool(conversion and conversion["partial"]), "conversion": conversion}


def validate_manifest(m: dict) -> list[str]:
    """Problems with the manifest itself (unknown checks, missing fields, duplicate names)."""
    errs, seen = [], set()
    for k in ("rt_min", "precursor_mz", "collision_energy", "mz_ppm", "intensity_rel", "q_exact", "q_rounded"):
        if not isinstance(m.get("tolerances", {}).get(k), (int, float)):
            errs.append(f"tolerance {k} missing")
    for d in m.get("datasets", []):
        n = d.get("name", "?")
        for k in ("name", "source", "input", "reference", "producer"):
            if not d.get(k):
                errs.append(f"{n}: field {k} missing")
        if n in seen:
            errs.append(f"{n}: duplicate name")
        seen.add(n)
        errs += [f"{n}: unknown check {c}" for c in d.get("expected", {}) if c not in CHECKS]
        errs += [f"{n}: expected {c}: {why!r} is not a review ID or a listed observation"
                 for c, why in d.get("expected", {}).items()
                 if not (re.fullmatch(r"[A-Z]{2}-\d{2}", why or "") or why in m.get("observations", {}))]
        errs += [f"{n}: expected_max {c} is not an expected check or not a count" for c, cap in d.get("expected_max", {}).items()
                 if c not in d.get("expected", {}) or isinstance(cap, bool) or not isinstance(cap, int) or cap < 0]
        errs += [f"{n}: ignored check {c} unknown or without a reason" for c, why in d.get("ignore", {}).items()
                 if c not in CHECKS or not why]
        errs += [f"{n}: tolerance override {k} unknown or without a reason" for k in d.get("tolerances", {})
                 if k not in m.get("tolerances", {}) or not d.get("tolerances_why")]
        if d.get("peaks", "file") not in ("file", "profile", "mzlab"):
            errs.append(f"{n}: peaks must be file, profile or mzlab")
    return errs


def report(r: dict) -> None:
    head = {"ok": "OK  ", "fail": "FAIL", "missing": "MISS"}[r["status"]]
    print(f"{head} {r['name']}" + (" (partial conversion)" if r.get("partial") else ""))
    if r["status"] == "missing":
        print(f"     {r['detail']}")
        return
    if r.get("partial"):
        c = r.get("conversion") or {}
        print(f"     partial: exit {c.get('exit')}, {c.get('read', '?')} of {c.get('declared', '?')} read ({c.get('loss') or 'cause not stated'})")
    for c, why in r.get("ignored", {}).items():
        print(f"     {c}: not compared ({why})")
    if (pr := r.get("pairing")) and pr.get("by") in ("scan number", "position"):
        print(f"     spectra paired by {pr['by']} only: a numeric match, not proof that the ids agree")
    if (pr := r.get("pairing")) and (pr["only_reference"] or pr["only_mzlab"]):
        print(f"     spectra paired {pr['paired']}, only in reference {len(pr['only_reference'])}, only in mzLab {len(pr['only_mzlab'])}")
    if pr := r.get("parents"):
        print(f"     parent scan of {sum(pr.values())} precursors: " + ", ".join(f"{n} {why}" for why, n in sorted(pr.items())))
    if r.get("omitted_zeros"):
        print(f"     {r['omitted_zeros']} zero points of the chromatograms are on one side only")
    for c in CHECKS:
        if c not in r["checked"]:
            continue
        bad = r["failed"].get(c, 0)
        cap = r.get("expected_max", {}).get(c)
        tag = f"UNEXPECTED: more than the {cap} expected" if bad and c in r["unexpected"] and c in r["expected"] else \
            "expected " + r["expected"][c] + (f", at most {cap}" if cap is not None else "") if c in r["expected"] and bad else \
            "UNEXPECTED" if bad else "now passing: remove from expected" if c in r["expected"] else ""
        if bad or tag:
            print(f"     {c}: {bad}/{r['checked'][c]} differ  [{tag}]")
            for e in r["examples"].get(c, []):
                print(f"         {e}")


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--only", action="append", help="only datasets whose name contains this text (repeatable)")
    ap.add_argument("--cli", help="mzlab-cli binary (default target/release, built when missing)")
    ap.add_argument("--json", help="write the full results here")
    ap.add_argument("--keep", help="keep the converted mzML in this folder")
    a = ap.parse_args(argv)
    m = json.loads(MANIFEST.read_text())
    errs = validate_manifest(m)
    if errs:
        print("manifest errors:\n  " + "\n  ".join(errs), file=sys.stderr)
        return 1
    if dati_percorsi.radice() is None:
        banner("SKIPPED: no data (private data repository not found; see tools/dati_percorsi.py)")
        return 0
    sets = [d for d in m["datasets"] if not a.only or any(s in d["name"] for s in a.only)]
    cli = find_cli(a.cli)
    results = []
    for d in sets:
        r = run_dataset(d, m["tolerances"], cli, Path(a.keep) if a.keep else None)
        report(r)
        results.append(r)
    if a.json:
        Path(a.json).write_text(json.dumps(results, indent=1))
    missing = [r["name"] for r in results if r["status"] == "missing"]
    if missing:
        banner(f"SKIPPED: no data for {len(missing)} of {len(results)} datasets")
    bad = [r["name"] for r in results if r["status"] == "fail"]
    print(f"\n{len(results) - len(bad) - len(missing)} ok, {len(bad)} fail, {len(missing)} missing")
    return 1 if bad else 0


if __name__ == "__main__":
    os.environ.setdefault("PYTHONHASHSEED", "0")
    sys.exit(main())
