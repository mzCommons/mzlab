#!/usr/bin/env python3
"""Two mzlab-cli on the same real files: what the last published version read and the new one reads less, or with other numbers (job `compare` of release.yml).

    python3 tools/release_compare.py fetch DIR                              # the public files: ProteoWizard's reader tests at a pinned commit (85 MB)
    python3 tools/release_compare.py run --old CLI --new CLI --files DIR    # a table on stdout; --json: release-compare/1; --report FILE.md: the table too

About 50 short runs of Agilent, Bruker, MOBILion, PNNL, SCIEX, Shimadzu, Thermo and Waters. Each is converted to mzML by both programs and compared spectrum by
spectrum. A stop: a file or a spectrum that no longer opens, fewer points, or another m/z, intensity, time, precursor, level or polarity (times are read in minutes,
whatever unit the mzML states). A changed item that now
equals the MSConvert mzML kept beside the run is a correction; that, and what the new version reads in addition, is only told. Any other change made on purpose goes
in tools/release_compare_expected.json on main ({file: {from: the published version, why}}), so it counts for one release only. The files are not ours: they are fetched for each run and never kept or published.
Exit codes: 0 nothing lost or changed, 1 something is, 2 usage, 4 the files did not come. Needs numpy and git."""
from __future__ import annotations

import argparse
import base64
import html
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
EXPECTED = ROOT / "tools/release_compare_expected.json"
SOURCE, COMMIT = "https://github.com/ProteoWizard/pwiz", "a0303426839f059f1d466fa2462d4e42ee197573"
READERS = "pwiz/data/vendor_readers"
RUNS = {".d", ".raw", ".lcd", ".wiff", ".wiff2", ".mbi", ".uimf"}
PPM, REL = 1e-6, 1e-3      # the same points move by less than 1 ppm; sums and times agree within 0.1 %
MIN_RUNS = 40              # fewer files than this prove nothing: the source changed
ITEM = re.compile(rb"<spectrum .*?</spectrum>|<chromatogram .*?</chromatogram>", re.S)


class Missing(Exception):
    pass


def fetch(dst: Path) -> None:
    """A sparse checkout of the pinned commit, then the archives of the readers that keep their runs in one."""
    dst.mkdir(parents=True, exist_ok=True)

    def git(*a: str) -> None:
        r = subprocess.run(["git", "-C", str(dst), *a], capture_output=True, text=True)
        if r.returncode:
            raise Missing(f"git {a[0]}: {r.stderr.strip()[-300:]}")
    if not (dst / ".git").is_dir():
        git("init", "-q")
        git("remote", "add", "origin", SOURCE)
    git("fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", COMMIT)
    git("sparse-checkout", "set", "--no-cone", f"/{READERS}/*/Reader_*_Test.data/**", f"/{READERS}/*/*_Test.data.tar.bz2", "!*.mzML")
    git("checkout", "-q", "--force", COMMIT)
    for t in sorted((dst / READERS).glob("*/*.tar.bz2")):
        with tarfile.open(t) as z:
            z.extractall(t.parent, members=[m for m in z if not m.name.endswith(".mzML")], filter="data")


def runs(files: Path) -> list[Path]:
    """The runs to open: files and folders with a maker's ending, and the MALDI folders of Bruker, which have none."""
    found = [p for d in sorted((files / READERS).glob("*/Reader_*_Test.data")) for p in sorted(d.iterdir())]
    return [p for p in found if p.suffix.lower() in RUNS or (p.is_dir() and any(p.glob("**/acqus")))]


def arrays(item: bytes) -> dict[str, np.ndarray]:
    out = {}
    for m in re.finditer(rb"<binaryDataArray .*?</binaryDataArray>", item, re.S):
        head, _, rest = m[0].partition(b"<binary>")
        kind = next((k for k, acc in (("mz", b"MS:1000514"), ("int", b"MS:1000515"), ("time", b"MS:1000595")) if acc in head), None)
        if not kind or kind in out:
            continue
        raw = base64.b64decode(rest.partition(b"</binary>")[0])
        if b"MS:1000574" in head and raw:
            raw = zlib.decompress(raw)
        out[kind] = np.frombuffer(raw, "<f8" if b"MS:1000523" in head else "<f4").astype("f8")
        if kind == "time" and b'"UO:0000010"' in head:      # seconds
            out[kind] = out[kind] / 60
    return out


def term(head: bytes, acc: bytes) -> str:
    m = re.search(rb'accession="' + acc + rb'"[^>]*?value="([^"]*)"', head)
    return m[1].decode() if m else ""


def minutes(head: bytes) -> str:
    """The scan start time in minutes (MSConvert writes seconds for some makers); "" when the spectrum states none."""
    value = term(head, b"MS:1000016")
    stated = re.search(rb'<cvParam\b[^>]*accession="MS:1000016"[^>]*>', head)
    return str(float(value) / 60) if value and stated and b'"UO:0000010"' in stated[0] else value


def parse(mzml: bytes) -> dict[str, dict]:
    """What a spectrum or a trace holds, by its id: the points with an intensity, so zeros dropped or kept around a peak are no difference."""
    out: dict[str, dict] = {}
    for m in ITEM.finditer(mzml):
        item, spectrum = m[0], m[0].startswith(b"<spectrum")
        head = item.partition(b"<binaryDataArrayList")[0]
        a = arrays(item)
        y = a.get("int", np.zeros(0))
        x = a.get("mz" if spectrum else "time", np.zeros(0))
        if len(x) == len(y):
            x = x[y != 0]
        y = y[y != 0]
        name = html.unescape(re.search(rb' id="([^"]*)"', head)[1].decode(errors="replace"))      # a letter or its &#x...; is the same id
        r = {"x": x, "y": y}
        if spectrum:
            r["level"], r["time"], r["precursor"] = term(head, b"MS:1000511"), minutes(head), term(head, b"MS:1000744")
            r["polarity"] = "+" if b'"MS:1000130"' in head else "-" if b'"MS:1000129"' in head else ""
        out[("" if spectrum else "trace ") + name] = r
    return out


def far(a: float, b: float, rel: float) -> bool:
    return abs(a - b) > rel * max(abs(a), abs(b), 1e-12)


def differ(a: dict, b: dict) -> str | None:
    """The first reason why `b` is not as good as `a`; None when nothing is lost or moved."""
    if len(b["y"]) < len(a["y"]):
        return "fewer points"
    if len(a["x"]) == len(b["x"]):
        if len(a["x"]) and np.max(np.abs(a["x"] - b["x"]) / np.maximum(np.abs(a["x"]), 1e-3)) > (PPM if "level" in a else REL):
            return "m/z" if "level" in a else "time"
    elif "level" in a and len(a["x"]) == len(a["y"]) and len(b["x"]) == len(b["y"]) and a["y"].sum() and b["y"].sum():
        # another number of points: their centre of mass stays
        if far(float((a["x"] * a["y"]).sum() / a["y"].sum()), float((b["x"] * b["y"]).sum() / b["y"].sum()), REL):
            return "m/z"
    if len(a["y"]) == len(b["y"]) and far(float(a["y"].sum()), float(b["y"].sum()), REL):
        return "intensity"
    for k in ("level", "polarity"):
        if a.get(k) and a[k] != b.get(k):
            return k
    for k in ("time", "precursor"):
        if a.get(k) and (not b.get(k) or far(float(a[k]), float(b[k]), PPM * 10 if k == "precursor" else REL)):
            return k
    return None


def matches(ref: dict, new: dict) -> bool:
    """`new` holds what MSConvert holds. MSConvert states no time for some MALDI scans, where we write 0."""
    if not ref.get("time") and new.get("time") and float(new["time"]) == 0:
        ref = {**ref, "time": new["time"]}
    return differ(ref, new) is None and differ(new, ref) is None


def reference(files: Path, run: Path) -> dict[str, dict]:
    """The MSConvert mzML of a run, taken from the pinned commit only when something changed; empty when there is none."""
    name = run.relative_to(files).with_suffix(".mzML") if run.suffix.lower() in RUNS else Path(f"{run.relative_to(files)}.mzML")
    r = subprocess.run(["git", "-C", str(files), "show", f"{COMMIT}:{name.as_posix()}"], capture_output=True, timeout=300)
    return parse(r.stdout) if r.returncode == 0 else {}


def compare(old: dict[str, dict], new: dict[str, dict], ref=dict) -> tuple[dict[str, list], int, int]:
    """({reason: [how many, the first id]}, corrections, spectra and traces only the new one has). An item that only changed its id is found again by its points.
    `ref()` gives the items of MSConvert; it is asked only when an item changed. A lost item is never a correction: the reference may hold a part of the run."""
    def points(r: dict) -> tuple:
        return len(r["y"]), r["x"].round(4).tobytes()
    bad: dict[str, list] = {}
    truth: dict[str, dict] | None = None
    fixed = 0
    left = {k: v for k, v in new.items() if k not in old}
    by_points = {points(v): k for k, v in left.items()}
    for k, a in old.items():
        b = new.get(k)
        if b is None:
            again = by_points.pop(points(a), None)
            b = left.pop(again) if again else None
        why = differ(a, b) if b is not None else ("lost" if len(a["y"]) else None)
        if why and b is not None:
            truth = ref() if truth is None else truth
            if k in truth and matches(truth[k], b):
                fixed += 1
                continue
        if why:
            bad.setdefault(why, [0, k])[0] += 1
    return bad, fixed, len(left)


def convert(cli: str, run: Path, out: Path) -> tuple[int, dict[str, Path]]:
    r = subprocess.run([cli, "file", "convert", str(run), "--out", str(out), "--workers", "1", "--zlib", "1"], capture_output=True, timeout=600)
    return r.returncode, {p.name: p for p in sorted(out.glob("*.mzML"))}


def one(run: Path, old: str, new: str, files: Path, tmp: str) -> dict:
    """The row of a run: what stops the release in `bad`, what is only told in `more`."""
    row: dict = {"file": f"{run.parent.parent.name}/{run.name}", "bad": {}, "fixed": 0, "more": 0, "items": 0}
    with tempfile.TemporaryDirectory(dir=tmp) as t:
        (rc_a, a), (rc_b, b) = convert(old, run, Path(t) / "old"), convert(new, run, Path(t) / "new")
        row["exit"] = [rc_a, rc_b]
        for name, p in a.items():
            if name not in b:
                row["bad"]["does not open"] = [1, name]
                continue
            first = parse(p.read_bytes())
            bad, fixed, more = compare(first, parse(b[name].read_bytes()), lambda: reference(files, run))
            row["fixed"] += fixed
            row["items"] += len(first)
            row["more"] += more
            for why, (n, k) in bad.items():
                row["bad"].setdefault(why, [0, k])[0] += n
        if a and rc_a == 0 and rc_b:      # 3 = written with scans missing: a warning the old version did not give is not a loss
            if rc_b != 3:
                row["bad"].setdefault("does not open", [1, f"exit {rc_b}"])
        row["more"] += len(set(b) - set(a))
        row["opens"] = [bool(a), bool(b)]
    return row


def version(cli: str) -> str:
    return json.loads(subprocess.run([cli, "--version", "--json"], capture_output=True, text=True, check=True).stdout)["version"].partition("+")[0]


def judge(rows: list[dict], expected: dict, previous: str) -> list[dict]:
    """The rows that stop the release; an expected change is told in the row (`why`) and does not."""
    for r in rows:
        e = expected.get(r["file"])
        if r["bad"] and e and e["from"] == previous:
            r["why"] = e["why"]
    return [r for r in rows if r["bad"] and "why" not in r]


def table(rows: list[dict], stops: list[dict], previous: str, now: str) -> str:
    opened = sum(r["opens"][1] for r in rows)
    out = [f"## Readers: {now} against {previous}", "",
           f"{len(rows)} public runs, {opened} open, {sum(r['items'] for r in rows)} spectra and traces compared. " +
           (f"**{len(stops)} runs lost something or changed.**" if stops else "Nothing lost, nothing changed."), ""]
    told = [r for r in rows if r["bad"] or r["fixed"] or r["more"]]
    if told:
        out += ["| run | lost or changed | now as MSConvert | new | |", "|---|---|---|---|---|"]
        for r in told:
            bad = "; ".join(f"{why}: {n} (first: {k})" for why, (n, k) in r["bad"].items())
            out.append(f"| {r['file']} | {bad} | {r['fixed'] or ''} | {r['more'] or ''} | {'expected: ' + r['why'] if 'why' in r else 'STOP' if r['bad'] else ''} |")
    return "\n".join(out) + "\n"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    f = sub.add_parser("fetch", help="download the public runs")
    f.add_argument("dir", type=Path)
    r = sub.add_parser("run", help="compare two programs")
    for name in ("--old", "--new"):
        r.add_argument(name, required=True, metavar="CLI")
    r.add_argument("--files", type=Path, required=True, metavar="DIR", help="the folder of `fetch`")
    r.add_argument("--expected", type=Path, default=EXPECTED, help="changes made on purpose")
    r.add_argument("--report", type=Path, metavar="FILE.md")
    r.add_argument("--json", action="store_true")
    a = ap.parse_args(argv)
    if a.cmd == "fetch":
        try:
            fetch(a.dir)
        except (Missing, tarfile.TarError, OSError) as e:
            print(f"ERROR the files did not come: {e}", file=sys.stderr)
            return 4
        print(f"{len(runs(a.dir))} runs in {a.dir}")
        return 0
    found = runs(a.files)
    if len(found) < MIN_RUNS:
        print(f"ERROR {len(found)} runs in {a.files}, expected at least {MIN_RUNS}: run `fetch` first", file=sys.stderr)
        return 4
    old, new = (str(Path(shutil.which(x) or x).resolve()) for x in (a.old, a.new))
    previous, now = version(old), version(new)
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(3) as pool:
        rows = list(pool.map(lambda x: one(a.files.resolve() / x.relative_to(a.files), old, new, a.files.resolve(), tmp), found))
    stops = judge(rows, json.loads(a.expected.read_text(encoding="utf-8")), previous)
    text = table(rows, stops, previous, now)
    if a.report:
        a.report.write_text(text, encoding="utf-8")
    print(json.dumps({"schema": "release-compare/1", "old": previous, "new": now, "stops": len(stops), "runs": rows}, indent=1) if a.json else text)
    return 1 if stops else 0


if __name__ == "__main__":
    sys.exit(main())
