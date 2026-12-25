#!/usr/bin/env python3
"""Cut an RT window out of a (centroid, zlib) mzML and anonymise it.

Keeps the scans inside [rt0, rt1] plus the MS1 parent of every kept MS2, drops
the chromatograms and the index, and removes sample names, paths, checksums and
spectrum titles. Usage:
    python3 tools/crop_mzml.py IN.mzML OUT.mzML --rt0 5.0 --rt1 6.4 [--id HRMS-0min]
Optional, to show one compound and not the background: `--mz0/--mz1` keep only that m/z range in the MS1 spectra (arrays, counts, TIC, base peak
and limits are rewritten) and `--precursors M1,M2,.. [--prec-tol 0.02]` keep only the MS2 scans whose precursor is one of those m/z; `--filter-string "EI scan"` keeps only the scans with that filter string (a GC-MS run that mixes scan and SIM).
"""
import argparse
import base64
import re
import struct
import sys
import zlib
from pathlib import Path

SPECTRUM = re.compile(r"[ \t]*<spectrum .*?</spectrum>[ \t]*\n?", re.S)
RT = re.compile(r'name="scan start time" value="([-\d.eE+]+)"[^>]*?unitName="(minute|second)"')
PARENT = re.compile(r'<precursor spectrumRef="([^"]*)"')
NATIVE = re.compile(r'<spectrum index="\d+" id="([^"]*)"')


def scan_rt_min(sp):
    m = RT.search(sp)
    if not m:
        return None
    v = float(m.group(1))
    return v / 60 if m.group(2) == "second" else v

ARRAY = re.compile(r'<binaryDataArray encodedLength="\d+">(.*?)</binaryDataArray>', re.S)
MSLEVEL = re.compile(r'<cvParam\b(?=[^>]*\bname="ms level")[^>]*\bvalue="(\d)"')
FILTER = re.compile(r'<cvParam\b(?=[^>]*\bname="filter string")[^>]*\bvalue="([^"]*)"')
SELECTED = re.compile(r'<cvParam\b(?=[^>]*\bname="selected ion m/z")[^>]*\bvalue="([-\d.eE+]+)"')


def _decode(block):
    """(kind, values) of one binaryDataArray body; kind is 'mz', 'int' or other."""
    raw = base64.b64decode(re.search(r"<binary>(.*?)</binary>", block, re.S).group(1))
    if "zlib compression" in block:
        raw = zlib.decompress(raw)
    f64 = "64-bit float" in block
    n = len(raw) // (8 if f64 else 4)
    vals = list(struct.unpack(("<%dd" if f64 else "<%df") % n, raw))
    kind = "mz" if 'name="m/z array"' in block else "int" if 'name="intensity array"' in block else "other"
    return kind, vals, f64


def _encode(vals, f64, zipped):
    raw = struct.pack(("<%dd" if f64 else "<%df") % len(vals), *vals)
    return base64.b64encode(zlib.compress(raw) if zipped else raw).decode()


def clip_mz(sp, mz0, mz1):
    """The MS1 spectrum `sp` with only the peaks in [mz0, mz1]: arrays, length, TIC, base peak and observed limits follow."""
    arrays = [(m, _decode(m.group(1))) for m in ARRAY.finditer(sp)]
    mz = next((a for _, a in arrays if a[0] == "mz"), None)
    if mz is None:
        return sp
    keep = [i for i, v in enumerate(mz[1]) if mz0 <= v <= mz1]
    out = []
    ints = None
    for m, (kind, vals, f64) in arrays:
        new = [vals[i] for i in keep]
        if kind == "int":
            ints = new
        body = m.group(1)
        enc = _encode(new, f64, "zlib compression" in body)
        body = re.sub(r"<binary>.*?</binary>", f"<binary>{enc}</binary>", body, flags=re.S)
        out.append((m.start(), m.end(), f'<binaryDataArray encodedLength="{len(enc)}">{body}</binaryDataArray>'))
    for a, b, rep in reversed(out):
        sp = sp[:a] + rep + sp[b:]
    sp = re.sub(r'defaultArrayLength="\d+"', f'defaultArrayLength="{len(keep)}"', sp, count=1)
    if keep and ints:
        top = max(range(len(keep)), key=lambda i: ints[i])
        vals_mz = [mz[1][i] for i in keep]

        def setv(name, v):
            nonlocal sp
            sp = re.sub(rf'(name="{name}" value=")[^"]*"', lambda m: f'{m.group(1)}{v!r}"', sp, count=1)
        setv("base peak m/z", vals_mz[top]); setv("base peak intensity", ints[top]); setv("total ion current", sum(ints))
        setv("lowest observed m/z", min(vals_mz)); setv("highest observed m/z", max(vals_mz))
    sp = re.sub(r'(name="scan window lower limit" value=")[^"]*"', rf'\g<1>{mz0}"', sp, count=1)
    sp = re.sub(r'(name="scan window upper limit" value=")[^"]*"', rf'\g<1>{mz1}"', sp, count=1)
    return sp


def wanted_ms2(sp, precursors, tol):
    """False for an MS2 scan whose selected ion is none of `precursors` (within `tol`); other scans are always wanted."""
    lvl = MSLEVEL.search(sp)
    if not precursors or not lvl or lvl.group(1) != "2":
        return True
    m = SELECTED.search(sp)
    return bool(m) and any(abs(float(m.group(1)) - p) <= tol for p in precursors)


def wanted_filter(sp, filter_string):
    """True when no filter string is asked or the scan's `filter string` is exactly it (GC-MS files mix «EI scan» and «EI SIM» scans)."""
    if not filter_string:
        return True
    m = FILTER.search(sp)
    return bool(m) and m.group(1) == filter_string


def crop(text, rt0, rt1, run_id="run", mz_range=None, precursors=(), prec_tol=0.02, filter_string=None):
    spectra = [m.group(0) for m in SPECTRUM.finditer(text)]
    if not spectra:
        raise ValueError("no spectra found")
    head = text[:text.index("<spectrumList")]
    head = head[head.index("<mzML"):]
    head = re.sub(r"<sourceFileList.*?</sourceFileList>\s*", "", head, flags=re.S)
    head = re.sub(r'(<mzML\b[^>]*?) id="[^"]*"', rf'\1 id="{run_id}"', head, count=1)
    head = re.sub(r'(<run\b[^>]*?) id="[^"]*"', rf'\1 id="{run_id}"', head, count=1)
    head = re.sub(r' startTimeStamp="[^"]*"| defaultSourceFileRef="[^"]*"', "", head)
    # the sample name and mzLab's own provenance records carry file names, hashes and method names: out
    head = re.sub(r'(<sample\b[^>]*?) name="[^"]*"', rf'\1 name="{run_id}"', head)
    head = re.sub(r'[ \t]*<userParam\b(?:"[^"]*"|[^>"])*?\bname="mzLab (?:method|conversion)/1"(?:"[^"]*"|[^>"])*/>\s*\n?', "", head)
    tail_attr = re.search(r'<spectrumList count="\d+"([^>]*)>', text).group(1)

    keep = []
    ids = {}
    for sp in spectra:
        rt = scan_rt_min(sp)
        if rt is not None and rt0 <= rt <= rt1 and wanted_ms2(sp, precursors, prec_tol) and wanted_filter(sp, filter_string):
            keep.append(sp)
            ids[NATIVE.search(sp).group(1)] = True
    # an MS2 inside the window keeps its (possibly earlier) MS1 parent
    by_id = {NATIVE.search(sp).group(1): sp for sp in spectra}
    out, seen = [], set()
    for sp in keep:
        p = PARENT.search(sp)
        if p and p.group(1) in by_id and p.group(1) not in seen and p.group(1) not in ids and wanted_filter(by_id[p.group(1)], filter_string):
            out.append(by_id[p.group(1)])
            seen.add(p.group(1))
        sid = NATIVE.search(sp).group(1)
        if sid not in seen:
            out.append(sp)
            seen.add(sid)
    out = [sp for sp in out if sp is not None]
    out.sort(key=lambda sp: scan_rt_min(sp) or 0)

    body = []
    for i, sp in enumerate(out):
        sp = re.sub(r'<spectrum index="\d+"', f'<spectrum index="{i}"', sp, count=1)
        sp = re.sub(r'[ \t]*<cvParam [^>]*name="spectrum title"[^>]*/>\s*\n', "", sp)
        if mz_range and MSLEVEL.search(sp).group(1) == "1":
            sp = clip_mz(sp, *mz_range)
        body.append(sp if sp.endswith("\n") else sp + "\n")
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n    ' + head
        + f'<spectrumList count="{len(body)}"{tail_attr}>\n' + "".join(body)
        + "      </spectrumList>\n    </run>\n</mzML>\n"
    )


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("src")
    ap.add_argument("dst")
    ap.add_argument("--rt0", type=float, required=True, help="start of the window (min)")
    ap.add_argument("--rt1", type=float, required=True, help="end of the window (min)")
    ap.add_argument("--mz0", type=float, default=None, help="lowest m/z kept in the MS1 spectra")
    ap.add_argument("--mz1", type=float, default=None, help="highest m/z kept in the MS1 spectra")
    ap.add_argument("--precursors", default="", help="comma list of m/z: keep only the MS2 scans of these precursors")
    ap.add_argument("--prec-tol", type=float, default=0.02, help="tolerance of --precursors (m/z)")
    ap.add_argument("--filter-string", default=None, help="keep only the scans whose `filter string` is exactly this (e.g. \"EI scan\")")
    ap.add_argument("--id", default=None, help="run id written in the output (default: output name)")
    a = ap.parse_args(argv)
    text = Path(a.src).read_text(encoding="utf-8")
    if (a.mz0 is None) != (a.mz1 is None):
        ap.error("--mz0 and --mz1 go together")
    mz_range = (a.mz0, a.mz1) if a.mz0 is not None else None
    precs = [float(x) for x in a.precursors.split(",") if x.strip()]
    res = crop(text, a.rt0, a.rt1, a.id or Path(a.dst).stem, mz_range, precs, a.prec_tol, a.filter_string)
    Path(a.dst).write_text(res, encoding="utf-8")
    print(f"{a.dst}: {len(res) / 1e6:.1f} MB", file=sys.stderr)


if __name__ == "__main__":
    main()
