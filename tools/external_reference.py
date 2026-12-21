#!/usr/bin/env python3
"""Vendor-reference harness: `mzlab-cli file convert` output against an mzML written by an independent converter (msconvert,
ThermoRawFileParser) for the same vendor file. Datasets, tolerances and the expected-fail list are in
`tools/external_reference.json` (public dataset names only; the files live in the private data repository).
    python3 tools/external_reference.py [--only NAME] [--cli PATH] [--json FILE] [--keep DIR]
Without the data repository it prints «SKIPPED: no data» and exits 0. Exit 1 when a check fails that is not expected to,
or when an expected failure passes (the list only shrinks). Standard library only; a dev tool, not part of the program."""
import argparse, base64, json, math, os, re, struct, subprocess, sys, tempfile, zlib
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import dati_percorsi  # noqa: E402

MANIFEST = ROOT / "tools" / "external_reference.json"

MS_LEVEL, MS_POS, MS_NEG = "MS:1000511", "MS:1000130", "MS:1000129"
MS_CENTROID, MS_PROFILE = "MS:1000127", "MS:1000128"
MS_RT, MS_ISO_TARGET, MS_ISO_LOW, MS_ISO_HIGH = "MS:1000016", "MS:1000827", "MS:1000828", "MS:1000829"
MS_SEL_MZ, MS_CHARGE, MS_CE = "MS:1000744", "MS:1000041", "MS:1000045"
# Energy terms are compared as a value, not as the dissociation method (MS:1000045 for Thermo's NCE, as msconvert writes it, or MS:1000138).
ENERGY = {MS_CE, "MS:1000138", "MS:1000509", "MS:1002013", "MS:1002680"}
MS_MZ_ARR, MS_INT_ARR, MS_TIME_ARR = "MS:1000514", "MS:1000515", "MS:1000595"
MS_F32, MS_F64, MS_ZLIB = "MS:1000521", "MS:1000523", "MS:1000574"
NUMPRESS = {"MS:1002312", "MS:1002313", "MS:1002314", "MS:1002746", "MS:1002747", "MS:1002748"}
MS_TIC_CHROM, MS_SRM_CHROM, MS_SIM_CHROM = "MS:1000235", "MS:1001473", "MS:1001472"
UO_MIN, UO_SEC, UO_MS = "UO:0000031", "UO:0000010", "UO:0000028"
CHECKS = ("well_formed", "count", "level", "polarity", "representation", "rt", "precursors", "isolation", "selected_ion", "activation",
          "collision_energy", "scan_terms", "charge", "array_length", "points", "mz", "intensity", "paired", "chrom_count", "chrom_paired", "chrom_time", "chrom_q1q3", "chrom_polarity")


def banner(text: str) -> None:
    line = "=" * max(40, len(text) + 4)
    for out in (sys.stdout, sys.stderr):
        print(f"{line}\n  {text}\n{line}", file=out, flush=True)


# --- mzML reading -----------------------------------------------------------------------------------------------

def _local(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def _params(el, groups: dict) -> dict:
    """cvParams of `el` (own and from referenceableParamGroupRef), accession -> (value, unitAccession)."""
    out = {}
    for ch in el:
        t = _local(ch.tag)
        if t == "referenceableParamGroupRef":
            out.update(groups.get(ch.get("ref"), {}))
        elif t == "cvParam":
            out[ch.get("accession")] = (ch.get("value") or "", ch.get("unitAccession") or "")
    return out


def _array(bda, groups: dict):
    """(kind, values) of one binaryDataArray; values is None when the encoding is not read here (numpress)."""
    p = _params(bda, groups)
    kind = MS_MZ_ARR if MS_MZ_ARR in p else MS_INT_ARR if MS_INT_ARR in p else MS_TIME_ARR if MS_TIME_ARR in p else None
    if NUMPRESS & p.keys():
        return kind, None
    raw = next((ch.text or "" for ch in bda if _local(ch.tag) == "binary"), "")
    data = base64.b64decode(raw.strip()) if raw.strip() else b""
    if MS_ZLIB in p and data:
        data = zlib.decompress(data)
    w, f = (4, "f") if MS_F32 in p else (8, "d")
    vals = list(struct.unpack(f"<{len(data) // w}{f}", data[: len(data) // w * w]))
    if kind == MS_TIME_ARR:  # the time axis is compared in minutes, whatever unit the file states
        div = 60.0 if any(u == UO_SEC for _, u in p.values()) else 60000.0 if any(u == UO_MS for _, u in p.values()) else 1.0
        vals = [v / div for v in vals]
    return kind, vals


def _minutes(val: str, unit: str) -> float | None:
    try:
        v = float(val)
    except ValueError:
        return None
    return v / 60.0 if unit == UO_SEC else v / 60000.0 if unit == UO_MS else v


def _polarity(p: dict) -> str | None:
    return "+" if MS_POS in p else "-" if MS_NEG in p else None


def _precursor(pre, groups: dict) -> dict:
    out = {"target": None, "low": None, "high": None, "selected": [], "charge": None, "activation": [], "ce": None}
    for ch in pre.iter():
        t = _local(ch.tag)
        if t == "isolationWindow":
            p = _params(ch, groups)
            for k, acc in (("target", MS_ISO_TARGET), ("low", MS_ISO_LOW), ("high", MS_ISO_HIGH)):
                if acc in p and p[acc][0]:
                    out[k] = float(p[acc][0])
        elif t == "selectedIon":
            p = _params(ch, groups)
            if MS_SEL_MZ in p and p[MS_SEL_MZ][0]:
                out["selected"].append(float(p[MS_SEL_MZ][0]))
            if MS_CHARGE in p and p[MS_CHARGE][0]:
                out["charge"] = int(float(p[MS_CHARGE][0]))
        elif t == "activation":
            p = _params(ch, groups)
            for acc in (MS_CE, "MS:1000138"):
                if out["ce"] is None and acc in p and p[acc][0]:
                    out["ce"] = float(p[acc][0])
            out["activation"] = sorted(a for a in p if a not in ENERGY and a.startswith("MS:"))
    return out


def _target_of(el, name: str, groups: dict) -> float | None:
    for ch in el:
        if _local(ch.tag) == name:
            for iw in ch.iter():
                if _local(iw.tag) == "isolationWindow":
                    p = _params(iw, groups)
                    if MS_ISO_TARGET in p and p[MS_ISO_TARGET][0]:
                        return float(p[MS_ISO_TARGET][0])
    return None


_ATTR = re.compile('="([^"]*[<>][^"]*)"')
_NOT_XML_CHAR = re.compile("[\x00-\x08\x0b\x0c\x0e-\x1f\ud800-\udfff\ufffe\uffff]")


def read_mzml(path: Path) -> dict:
    """Spectra and chromatograms of an mzML (plain or indexed), as plain dicts. A file that is not well-formed XML
    because of characters outside the XML Char production is read from a copy with those characters replaced, and
    or `<`/`>` inside attribute values, and says so in `well_formed`."""
    try:
        out = _read_mzml(str(path))
        out["well_formed"] = True
        return out
    except ET.ParseError as e:
        first = str(e)
    text = _NOT_XML_CHAR.sub("?", path.read_text(encoding="utf-8", errors="surrogatepass"))
    text = _ATTR.sub(lambda m: '="' + m.group(1).replace("<", "&lt;").replace(">", "&gt;") + '"', text)
    with tempfile.NamedTemporaryFile("w", suffix=".mzML", delete=False, encoding="utf-8", errors="replace") as f:
        f.write(text)
    try:
        out = _read_mzml(f.name)
    finally:
        os.unlink(f.name)
    out["well_formed"] = False
    out["xml_error"] = first
    return out


def _read_mzml(path: str) -> dict:
    groups, spectra, chroms = {}, [], []
    for _ev, el in ET.iterparse(path, events=("end",)):
        t = _local(el.tag)
        if t == "referenceableParamGroup":
            groups[el.get("id")] = _params(el, groups)
        elif t == "spectrum":
            p = _params(el, groups)
            s = {"id": el.get("id"), "level": int(p[MS_LEVEL][0]) if MS_LEVEL in p else None, "polarity": _polarity(p),
                 "representation": "centroid" if MS_CENTROID in p else "profile" if MS_PROFILE in p else None,
                 "rt": None, "precursors": [], "mz": None, "intensity": None, "terms": {}}
            for ch in el.iter():
                ct = _local(ch.tag)
                if ct == "scan" and s["rt"] is None:
                    q = _params(ch, groups)
                    if MS_RT in q:
                        s["rt"] = _minutes(*q[MS_RT])
                    s["terms"] = {k: float(q[k][0]) for k in ("MS:1000800", "MS:1000616") if k in q}  # resolving power, preset configuration
                elif ct == "precursor":
                    s["precursors"].append(_precursor(ch, groups))
                elif ct == "binaryDataArray":
                    kind, vals = _array(ch, groups)
                    if kind == MS_MZ_ARR:
                        s["mz"] = vals
                    elif kind == MS_INT_ARR:
                        s["intensity"] = vals
            spectra.append(s)
            el.clear()
        elif t == "chromatogram":
            p = _params(el, groups)
            c = {"id": el.get("id"), "ms": bool({MS_SRM_CHROM, MS_SIM_CHROM} & p.keys()), "polarity": _polarity(p),
                 "q1": _target_of(el, "precursor", groups), "q3": _target_of(el, "product", groups),
                 "time": None, "intensity": None}
            for ch in el.iter():
                if _local(ch.tag) == "binaryDataArray":
                    kind, vals = _array(ch, groups)
                    if kind == MS_TIME_ARR:
                        c["time"] = vals
                    elif kind == MS_INT_ARR:
                        c["intensity"] = vals
            chroms.append(c)
            el.clear()
    return {"spectra": spectra, "chromatograms": chroms}


# --- comparison -------------------------------------------------------------------------------------------------

class Result:
    """Per check: number compared, number failed, first few examples."""

    def __init__(self):
        self.n, self.bad, self.ex, self.pairing = {}, {}, {}, None  # pairing: set by compare_spectra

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
    return abs(a - b) <= abs(b) * ppm * 1e-6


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
    for i, (a, b) in enumerate(pairs):
        where = f"#{i} ({b['id']})"
        res.add("level", a["level"] == b["level"], f"{where}: {a['level']} vs {b['level']}")
        res.add("polarity", a["polarity"] == b["polarity"], f"{where}: {a['polarity']} vs {b['polarity']}")
        if arrays and b["representation"] is not None:
            res.add("representation", a["representation"] == b["representation"],
                    f"{where}: {a['representation']} vs {b['representation']}")
        if b["rt"] is not None:  # msconvert leaves the start time out of a SCIEX scan at time zero
            res.add("rt", _close(a["rt"], b["rt"], tol["rt_min"]), f"{where}: {a['rt']} vs {b['rt']} min")
        res.add("scan_terms", all(_close(a.get("terms", {}).get(k), v, 1e-6) for k, v in b.get("terms", {}).items()), f"{where}: {a.get('terms')} vs {b.get('terms')}")
        res.add("precursors", len(a["precursors"]) == len(b["precursors"]),
                f"{where}: {len(a['precursors'])} vs {len(b['precursors'])}")
        for j, (pa, pb) in enumerate(zip(a["precursors"], b["precursors"])):
            w = f"{where} precursor {j}"
            iso = all(_close(pa[k], pb[k], tol["precursor_mz"]) for k in ("target", "low", "high"))
            res.add("isolation", iso, f"{w}: {pa['target']}-{pa['low']}+{pa['high']} vs {pb['target']}-{pb['low']}+{pb['high']}")
            sel = len(pa["selected"]) == len(pb["selected"]) and all(
                abs(x - y) <= tol["precursor_mz"] for x, y in zip(pa["selected"], pb["selected"]))
            res.add("selected_ion", sel, f"{w}: {pa['selected']} vs {pb['selected']}")
            res.add("activation", pa["activation"] == pb["activation"], f"{w}: {pa['activation']} vs {pb['activation']}")
            if pb["charge"] is not None:
                res.add("charge", pa["charge"] == pb["charge"], f"{w}: {pa['charge']} vs {pb['charge']}")
            if pb["ce"] is not None:
                res.add("collision_energy", _close(pa["ce"], pb["ce"], tol["collision_energy"]), f"{w}: {pa['ce']} vs {pb['ce']}")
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
        bad_mz = next((k for k, (x, y) in enumerate(zip(am, b["mz"])) if not _ppm_ok(x, y, tol["mz_ppm"])), None)
        res.add("mz", bad_mz is None, f"{where} point {bad_mz}: {am[bad_mz] if bad_mz is not None else ''} vs "
                f"{b['mz'][bad_mz] if bad_mz is not None else ''}")
        top = max((abs(y) for y in b["intensity"]), default=0.0) or 1.0
        bad_i = next((k for k, (x, y) in enumerate(zip(ai, b["intensity"]))
                      if abs(x - y) > tol["intensity_rel"] * max(abs(y), 1e-12 * top)), None)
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
    return [dict(b, mz=by[b["id"]]["mz"], intensity=by[b["id"]]["intensity"]) if b["id"] in cent and b["id"] in by
            else b for b in ref]


def _data_key(c: dict) -> tuple:
    """Non-zero intensities at 6 significant digits: two chromatograms with this key carry the same trace."""
    return tuple(float(f"{v:.6g}") for v in (c["intensity"] or []) if v != 0)


def _q_class(a, b, tol: dict) -> str:
    if a is None or b is None:
        return "exact" if a is None and b is None else "missing"
    d = abs(a - b) - 1e-9  # a reference rounded at half the last digit it prints still counts as exact
    return "exact" if d <= tol["q_exact"] else "rounded" if d <= tol["q_rounded"] else "wrong"


def compare_chromatograms(mine: list, ref: list, tol: dict, res: Result) -> None:
    seen = set()  # msconvert lists a transition that two scan events monitor twice, with the same points: one is compared
    ref = [c for c in ref if c["ms"] and not ((k := (c["id"], _data_key(c))) in seen or seen.add(k))]
    mine = [c for c in mine if c["ms"]]
    res.add("chrom_count", len(mine) == len(ref), f"mzLab {len(mine)} vs reference {len(ref)} (SRM and SIM traces)")
    pool = {}
    for c in mine:
        pool.setdefault(_data_key(c), []).append(c)
    for b in ref:
        # traces that are all zero pair among themselves, by their labels alone
        cands = pool.get(_data_key(b), [])
        res.add("chrom_paired", bool(cands), f"{b['id']}: no mzLab trace with the same data")
        if not cands:
            continue
        # Among traces with equal data, the one whose labels are closest.
        a = min(cands, key=lambda c: abs((c["q1"] or 0) - (b["q1"] or 0)) + abs((c["q3"] or 0) - (b["q3"] or 0)))
        cands.remove(a)
        ta, tb = a["time"] or [], b["time"] or []
        res.add("chrom_time", len(ta) == len(tb) and all(abs(x - y) <= tol["rt_min"] for x, y in zip(ta, tb)),
                f"{b['id']}: time axis {ta[:3]}.. ({len(ta)}) vs {tb[:3]}.. ({len(tb)}) min")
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


def convert(cli: Path, src: Path, sample: str | None, peaks: str, out: Path) -> Path:
    one = ["--sample", str(sample)] if sample else []
    rep = out / "report.json"
    p = subprocess.run([str(cli), "file", "convert", str(src), *one, "--out", str(out), "--compression", "none", "--peaks", peaks,
                        "--fresh", "--workers", "1", "--report", str(rep)], capture_output=True, text=True, timeout=1800)
    rows = report_items(json.loads(rep.read_text())) if rep.exists() else []
    good = [r for r in rows if r.get("output")]
    # exit 3 is a declared partial read (the output exists and the loss is in the report): it is compared, not refused
    if p.returncode not in (0, 3) or not good:
        cause = "; ".join(f"{r.get('error')} {r.get('cause') or ''}".strip() for r in rows if r.get("error"))
        raise RuntimeError(f"convert exit {p.returncode}: {cause or p.stderr.strip()[-400:]}")
    return Path(good[0]["output"])


def report_items(rep) -> list:
    """The items of a `--report` file: `convert/1` is an object with `items`; a bare array is accepted too."""
    rows = rep.get("items", []) if isinstance(rep, dict) else rep
    return [r for r in rows if isinstance(r, dict)]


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
            mine = read_mzml(convert(cli, src, d.get("sample"), d.get("peaks", "file"), out))
        except (RuntimeError, subprocess.TimeoutExpired) as e:
            mine = None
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
    fixed = sorted(k for k in expected if k not in failed and k in res.n)
    return {"name": d["name"], "status": "fail" if unexpected or fixed else "ok", "checked": res.n, "failed": res.bad,
            "examples": res.ex, "expected": expected, "unexpected": unexpected, "now_passing": fixed,
            "ignored": d.get("ignore", {}), "pairing": res.pairing}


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
        errs += [f"{n}: ignored check {c} unknown or without a reason" for c, why in d.get("ignore", {}).items()
                 if c not in CHECKS or not why]
        errs += [f"{n}: tolerance override {k} unknown or without a reason" for k in d.get("tolerances", {})
                 if k not in m.get("tolerances", {}) or not d.get("tolerances_why")]
        if d.get("peaks", "file") not in ("file", "profile", "mzlab"):
            errs.append(f"{n}: peaks must be file, profile or mzlab")
    return errs


def report(r: dict) -> None:
    head = {"ok": "OK  ", "fail": "FAIL", "missing": "MISS"}[r["status"]]
    print(f"{head} {r['name']}")
    if r["status"] == "missing":
        print(f"     {r['detail']}")
        return
    for c, why in r.get("ignored", {}).items():
        print(f"     {c}: not compared ({why})")
    if (pr := r.get("pairing")) and pr.get("by") in ("scan number", "position"):
        print(f"     spectra paired by {pr['by']} only: a numeric match, not proof that the ids agree")
    if (pr := r.get("pairing")) and (pr["only_reference"] or pr["only_mzlab"]):
        print(f"     spectra paired {pr['paired']}, only in reference {len(pr['only_reference'])}, only in mzLab {len(pr['only_mzlab'])}")
    for c in CHECKS:
        if c not in r["checked"]:
            continue
        bad = r["failed"].get(c, 0)
        tag = "expected " + r["expected"][c] if c in r["expected"] and bad else "UNEXPECTED" if bad else \
            "now passing: remove from expected" if c in r["expected"] else ""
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
