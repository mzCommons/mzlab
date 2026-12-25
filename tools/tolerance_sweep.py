#!/usr/bin/env python3
"""Tolerance sweep: how every reader copes with a file it only partly understands (study docs/studies/TOLERANT_READERS_STUDY.md).

    python3 tools/tolerance_sweep.py run   [--cli PATH] [--work DIR] [--only PREFIX] [--json]   # build the altered copies, convert, compare
    python3 tools/tolerance_sweep.py table [--work DIR] [--write]                                 # docs/reader-tolerance.md

`run` fetches the library items of the study (`tools/library.py fetch`), copies each into the work folder (the cached originals are never
touched: the library checks their SHA-256), applies one change per case (a version number, a type in a schema, junk bytes at a fraction of a
file), converts the copy with `mzlab-cli file convert --json` and compares its mzML item by item with the clean file's, the `index` and
`defaultArrayLength` attributes aside (they shift when an item is left out). Outcome per case: `same` (exit 0, same items), `partial` (exit 3,
items left out and counted), `refused` (the file is refused, with its key), `silent` (items changed, exit 0: the outcome to fix). mzML inputs are
opened with `file index`, which cannot compare items: their outcome is `opens` or `refused`. One JSON line per case in WORK/tolerance.jsonl.
`table` writes the public table: library ids and outcomes only, no file name and no value read from the data. Without the `gh` access the
library needs: «SKIPPED: no library», exit 0. Standard library only; a dev tool, not part of the program.
"""
import argparse
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TABLE = ROOT / "docs" / "reader-tolerance.md"
JUNK = b"\xab"

# (case, library id, what the case changes, change): `change` is applied to the copy's folder by `apply`.
CASES = [
    ("T1", "06c311d0aa3a3efa", "Thermo: format version set to 65", ("u32", "*.raw", 36, 65)),
    ("T2", "06c311d0aa3a3efa", "Thermo: format version set to 67", ("u32", "*.raw", 36, 67)),
    ("T3", "06c311d0aa3a3efa", "Thermo: junk at 97 %", ("junk", "*.raw", 0.97, 4096)),
    ("T4", "06c311d0aa3a3efa", "Thermo: junk at 50 %", ("junk", "*.raw", 0.50, 4096)),
    ("T5", "06c311d0aa3a3efa", "Thermo: junk at 10 %", ("junk", "*.raw", 0.10, 4096)),
    ("T6", "06c311d0aa3a3efa", "Thermo: junk at 2 %", ("junk", "*.raw", 0.02, 4096)),
    ("S1", "c7328dc242806db7", "SCIEX: one scan block with version 4", ("wiffver", 1)),
    ("S2", "c7328dc242806db7", "SCIEX: every scan block with version 4", ("wiffver", 0)),
    ("S3", "c7328dc242806db7", "SCIEX: junk at 50 % of the .wiff", ("junk", "*.wiff", 0.50, 4096)),
    ("S5", "c7328dc242806db7", "SCIEX: junk inside one scan block", ("junk", "*.wiff.scan", 0.50, 64)),
    ("A1", "7c00da902b02159c", "Agilent: one MSScan.xsd type unknown", ("xsd",)),
    ("A2", "7c00da902b02159c", "Agilent: Devices.xml not XML", ("text", "*/AcqData/Devices.xml")),
    ("A4", "7c00da902b02159c", "Agilent: junk in MSScan.bin", ("junk", "*/AcqData/MSScan.bin", 0.50, 256)),
    ("A5", "7c00da902b02159c", "Agilent: junk in MSPeak.bin", ("junk", "*/AcqData/MSPeak.bin", 0.50, 256)),
    ("H1", "b187ac651efd547c", "Shimadzu: junk at 50 %", ("junk", "*.lcd", 0.50, 4096)),
    ("H2", "b187ac651efd547c", "Shimadzu: junk at 10 %", ("junk", "*.lcd", 0.10, 4096)),
    ("M3", "09aa5abb2b81d5a6", "mzML: one array with an unknown compression term", ("mzmlterm", 10)),
    ("M6", "09aa5abb2b81d5a6", "mzML: every array with an unknown compression term", ("mzmlterm", -1)),
    ("M1", "09aa5abb2b81d5a6", "mzML: unknown element and cvParams", ("mzmlelem",)),
]
ZLIB = '<cvParam cvRef="MS" accession="MS:1000574" name="zlib compression" value="" />'
UNKNOWN = '<cvParam cvRef="MS" accession="MS:1009999" name="future compression" value="" />'


def one(folder: Path, pattern: str) -> Path:
    """The single file of `folder` that matches `pattern` (a glob, `**` free)."""
    hits = [p for p in folder.rglob(pattern.split("/")[-1]) if p.is_file() and p.match(pattern)]
    if len(hits) != 1:
        raise SystemExit(f"tolerance_sweep: {len(hits)} files match {pattern} in {folder}")
    return hits[0]


def junk(path: Path, frac: float, n: int) -> None:
    """Writes `n` junk bytes at `frac` of `path` (within the file)."""
    size = path.stat().st_size
    at = int(size * frac)
    with open(path, "r+b") as f:
        f.seek(at)
        f.write(JUNK * min(n, size - at))


def apply(folder: Path, change: tuple) -> None:
    kind = change[0]
    if kind == "u32":
        with open(one(folder, change[1]), "r+b") as f:
            f.seek(change[2])
            f.write(struct.pack("<I", change[3]))
    elif kind == "junk":
        junk(one(folder, change[1]), change[2], change[3])
    elif kind == "text":
        one(folder, change[1]).write_text("<<<not xml")
    elif kind == "xsd":
        p = one(folder, "*/AcqData/MSScan.xsd")
        s = p.read_text()
        m = re.search(r'type="xs:(\w+)"', s)
        p.write_text(s.replace(m.group(0), 'type="xs:decimal128"', 1))
    elif kind == "wiffver":
        p = one(folder, "*.wiff.scan")
        b = bytearray(p.read_bytes())
        marks = [m.start() for m in re.finditer(re.escape(bytes([0xFE, 0xFF, 0xFF, 0xFF])), bytes(b))]
        pick = [marks[len(marks) // 2]] if change[1] else marks
        for at in pick:
            if struct.unpack("<I", b[at + 4:at + 8])[0] in (1, 2, 3):
                b[at + 4:at + 8] = struct.pack("<I", 4)
        p.write_bytes(bytes(b))
    elif kind == "mzmlterm":
        p = one(folder, "*.mzML")
        s = p.read_text(encoding="utf-8")
        if change[1] < 0:
            s = s.replace(ZLIB, UNKNOWN)
        else:
            at = [m.start() for m in re.finditer(re.escape(ZLIB), s)][change[1]]
            s = s[:at] + UNKNOWN + s[at + len(ZLIB):]
        p.write_text(s, encoding="utf-8")
    elif kind == "mzmlelem":
        p = one(folder, "*.mzML")
        s = p.read_text(encoding="utf-8")
        s = s.replace("<spectrum ", '<futureBlock a="1"><x/></futureBlock><spectrum ', 1)
        s = s.replace("<binaryDataArrayList", '<cvParam cvRef="MS" accession="MS:4999999" name="future term" value="7" /><binaryDataArrayList', 5)
        p.write_text(s, encoding="utf-8")


def main_input(folder: Path) -> Path:
    """What the CLI is given for an item folder: a `.d` folder, a `.wiff`, else the single file."""
    for p in sorted(folder.iterdir()):
        if p.is_dir() and p.suffix.lower() == ".d":
            return p
    for p in sorted(folder.iterdir()):
        if p.suffix.lower() == ".wiff":
            return p
    files = [p for p in folder.iterdir() if p.is_file() and not p.name.startswith(".")]
    return files[0]


ITEM = re.compile(r'<(spectrum|chromatogram) [^>]*?id="([^"]*)"[^>]*>(.*?)</\1>', re.S)
SHIFTING = re.compile(r' (?:index|defaultArrayLength)="\d+"')


def items(mzml: Path) -> dict:
    text = SHIFTING.sub("", mzml.read_text(encoding="utf-8", errors="replace"))
    return {m.group(2): m.group(3) for m in ITEM.finditer(text)}


def convert(cli: str, src: Path, out: Path) -> tuple[int, dict, str]:
    r = subprocess.run([cli, "file", "convert", str(src), "--out", str(out), "--json", "--fresh"], capture_output=True, text=True)
    try:
        doc = json.loads(r.stdout)
    except ValueError:
        doc = {}
    return r.returncode, doc, r.stderr


def classify(code: int, key: str, clean: dict | None, got: dict | None) -> dict:
    """The outcome of one case from the exit code, the error key and the items of the clean and the altered mzML (None: not compared)."""
    if code not in (0, 3):
        return {"outcome": "refused", "key": key}
    if clean is None or got is None:
        return {"outcome": "opens" if code == 0 else "partial", "key": key}
    changed = sum(1 for k, v in got.items() if k in clean and clean[k] != v)
    missing = sum(1 for k in clean if k not in got)
    if code == 3:
        return {"outcome": "partial", "key": key, "changed": changed, "missing": missing}
    if changed or missing:
        return {"outcome": "silent", "changed": changed, "missing": missing}
    return {"outcome": "same"}


def error_key(stderr: str) -> str:
    keys = re.findall(r"\b((?:err|warn)\.[A-Za-z]+\.[A-Za-z]+)\b", stderr)
    return keys[0] if keys else ""


def fetch(ids: list[str]) -> dict:
    """Library item id -> its cached folder, or {} when the library cannot be reached."""
    r = subprocess.run([sys.executable, str(ROOT / "tools" / "library.py"), "fetch", *ids, "--json"], capture_output=True, text=True)
    if r.returncode != 0:
        return {}
    try:
        listed = json.loads(r.stdout)
    except ValueError:
        return {}
    return {it["id"]: Path(it["dir"]) for it in listed if isinstance(it, dict) and it.get("id") and it.get("dir")}


def run(args) -> int:
    cases = [c for c in CASES if not args.only or c[0].startswith(args.only)]
    folders = fetch(sorted({c[1] for c in cases}))
    if not folders:
        print("SKIPPED: no library", file=sys.stderr)
        return 0
    work = Path(args.work)
    work.mkdir(parents=True, exist_ok=True)
    clean_items: dict = {}
    lines = []
    for case, item, what, change in cases:
        print(f"[{case}] {what}", file=sys.stderr)
        src = folders[item]
        copy = work / case
        shutil.rmtree(copy, ignore_errors=True)
        shutil.copytree(src, copy, ignore=shutil.ignore_patterns(".verified"))
        apply(copy, change)
        is_mzml = change[0].startswith("mzml")
        if is_mzml:
            r = subprocess.run([args.cli, "file", "index", str(main_input(copy)), "--cache", str(work / "cache")],
                               capture_output=True, text=True)
            res = classify(r.returncode, error_key(r.stderr), None, None)
        else:
            if item not in clean_items:
                with tempfile.TemporaryDirectory(dir=work) as t:
                    convert(args.cli, main_input(src), Path(t))
                    clean_items[item] = {p.name: items(p) for p in Path(t).glob("*.mzML")}
            with tempfile.TemporaryDirectory(dir=work) as t:
                code, _, err = convert(args.cli, main_input(copy), Path(t))
                got = {p.name: items(p) for p in Path(t).glob("*.mzML")}
            clean = clean_items[item]
            name = next(iter(clean), None)
            res = classify(code, error_key(err), clean.get(name), next(iter(got.values()), None))
        shutil.rmtree(copy, ignore_errors=True)
        lines.append({"case": case, "item": item, "what": what, **res})
    with open(work / "tolerance.jsonl", "w") as f:
        for d in lines:
            f.write(json.dumps(d) + "\n")
    if args.json:
        print(json.dumps({"schema": "tolerance-sweep/1", "cases": lines}))
    else:
        for d in lines:
            print(f"{d['case']}\t{d['outcome']}\t{d.get('key', '')}\t{d['what']}")
    return 0


def table(args) -> int:
    path = Path(args.work) / "tolerance.jsonl"
    if not path.exists():
        print("SKIPPED: no sweep (run first)", file=sys.stderr)
        return 0
    rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    out = ["# Reader tolerance", "",
           "Generated by `python3 tools/tolerance_sweep.py table --write` (never edited by hand). Method and cases: "
           "`docs/studies/TOLERANT_READERS_STUDY.md`. `silent` is the outcome to fix: data changed with exit 0 and no warning.", "",
           "| case | library item | change | outcome | key |", "|---|---|---|---|---|"]
    out += [f"| {d['case']} | `{d['item']}` | {d['what']} | {d['outcome']} | {d.get('key', '')} |" for d in rows]
    text = "\n".join(out) + "\n"
    if args.write:
        TABLE.write_text(text)
    else:
        print(text)
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run", help="build the altered copies, convert them and compare")
    r.add_argument("--cli", default=os.environ.get("MZLAB_CLI", str(ROOT / "target" / "release" / "mzlab-cli")))
    r.add_argument("--work", default=str(Path(tempfile.gettempdir()) / "mzlab-tolerance"))
    r.add_argument("--only", default="", help="cases whose name starts with this (T, S, A, H, M)")
    r.add_argument("--json", action="store_true")
    t = sub.add_parser("table", help="write the public table from the last run")
    t.add_argument("--work", default=str(Path(tempfile.gettempdir()) / "mzlab-tolerance"))
    t.add_argument("--write", action="store_true")
    a = ap.parse_args()
    return run(a) if a.cmd == "run" else table(a)


if __name__ == "__main__":
    sys.exit(main())
