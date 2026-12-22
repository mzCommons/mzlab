"""Cost of the Flow button on 1, 10 and 100 files: `flow batch` on a series derived from one real mzML, cold and warm.

    python3 tools/bench/flow_large.py make FILE.mzML SERIES_DIR --files 100
    python3 tools/bench/flow_large.py run SERIES_DIR OUT_DIR --files 1 10 100 [--rounds 5] [--cli target/release/mzlab-cli] [--lib F]

`make` writes copies of one file with the same scans and points: heights times a factor of the file (0.5 to 2) and 10 % noise per point, times moved by up to
0.05 min, so every copy is another file and the real density of points stays. It says nothing about quality: the copies share their m/z values and peaks.
`run`: cold = a new output folder and the pages of the inputs dropped from the cache; warm = the same command again on the full folder.
The rounds go to OUT_DIR/large.json (`flow-large/1`): seconds, processor time, peak memory, bytes of the output folder, rows and SHA-256 of each table.
Only the last round stays on disk. The report holds no value of the data."""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import re
import shutil
import sys
import zlib
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from tools.bench.run_flow import _timed  # noqa: E402
from tools.bench_cold import evict  # noqa: E402

TIME = re.compile(rb'(accession="MS:1000016"[^>]*? value=")([^"]+)("[^>]*?unitName=")(\w+)')
ARRAY = re.compile(rb'<binaryDataArray encodedLength="\d+"(.*?)<binary>([^<]*)</binary>', re.S)
SPECTRUM = re.compile(rb"<spectrum .*?</spectrum>", re.S)
SHIFT, NOISE, FACTOR = 0.05, 0.10, 2.0


def _vary(xml: bytes, factor: float, shift: float, rng) -> bytes:
    """One `<spectrum>` with other heights and another time; the m/z array keeps its bytes."""
    def time(m):
        step = shift * 60 if m[4] == b"second" else shift
        return m[1] + f"{max(0.0, float(m[2]) + step):.8f}".encode() + m[3] + m[4]

    def array(m):
        if b"MS:1000515" not in m[1]:
            return m[0]
        packed = b"MS:1000574" in m[1]
        raw = base64.b64decode(m[2])
        kind = "<f8" if b"MS:1000523" in m[1] else "<f4"
        y = np.frombuffer(zlib.decompress(raw) if packed else raw, kind)
        out = (y * factor * np.exp(rng.normal(0, NOISE, y.size))).astype(kind).tobytes()
        text = base64.b64encode(zlib.compress(out, 6) if packed else out)
        return b'<binaryDataArray encodedLength="%d"' % len(text) + m[1] + b"<binary>" + text + b"</binary>"
    return ARRAY.sub(array, TIME.sub(time, xml))


def _index(body: bytes) -> bytes:
    """The closing `indexList` with the offsets and the SHA-1 of the new bytes."""
    out = [b'\n  <indexList count="2">\n']
    for name in (b"spectrum", b"chromatogram"):
        out.append(b'    <index name="%s">\n' % name)
        out += [b'      <offset idRef="%s">%d</offset>\n' % (m[1], m.start()) for m in re.finditer(rb"<%s [^>]*?\bid=\"([^\"]*)\"" % name, body)]
        out.append(b"    </index>\n")
    at = len(body) + 3
    text = body + b"".join(out) + b"  </indexList>\n  <indexListOffset>%d</indexListOffset>\n  <fileChecksum>" % at
    return text + hashlib.sha1(text).hexdigest().encode() + b"</fileChecksum>\n</indexedmzML>\n"


def make(source: Path, folder: Path, files: int, seed: int = 1) -> list[Path]:
    data = source.read_bytes()
    end = data.index(b"</mzML>") + len(b"</mzML>")
    if not data[:200].count(b"<indexedmzML") and b"<indexedmzML" not in data[:2000]:
        raise SystemExit("the source must be an indexed mzML")
    folder.mkdir(parents=True, exist_ok=True)
    out = []
    for k in range(files):
        rng = np.random.default_rng([seed, k])
        factor, shift = FACTOR ** rng.uniform(-1, 1), rng.uniform(-SHIFT, SHIFT)
        path = folder / f"series_{k + 1:03d}.mzML"
        path.write_bytes(_index(SPECTRUM.sub(lambda m: _vary(m[0], factor, shift, rng), data[:end])))
        out.append(path)
    return out


def _tables(out: Path) -> list[dict]:
    found = []
    for t in sorted(out.rglob("csv.csv")):
        text = t.read_bytes()
        found.append({"group": t.parent.name, "rows": max(0, text.count(b"\n") - 1), "sha256": hashlib.sha256(text).hexdigest()})
    return found


def _round(files: list[Path], out: Path, cli: Path, libs, log: Path) -> dict:
    r = _timed([str(cli), "flow", "batch", *map(str, files), *(x for f in libs for x in ("--lib", str(f))), "--out", str(out), "--json"], log)
    size = sum(p.stat().st_size for p in out.rglob("*") if p.is_file())
    return {**{k: r[k] for k in ("code", "seconds", "cpu_s", "peak_mb")}, "out_mb": round(size / 1e6, 1), "tables": _tables(out)}


def run(folder: Path, out: Path, sizes, rounds: int, cli: Path, libs=()) -> dict:
    files = sorted(folder.glob("*.mzML"))
    if max(sizes) > len(files):
        raise SystemExit(f"the folder has {len(files)} files")
    out.mkdir(parents=True, exist_ok=True)
    doc = {"format": "flow-large/1", "file_mb": round(files[0].stat().st_size / 1e6, 1), "libraries": len(libs), "runs": []}
    for n in sizes:
        work = out / f"n{n}"
        for k in range(rounds):
            shutil.rmtree(work, ignore_errors=True)
            for f in files[:n]:
                evict(f)
            for state in ("cold", "warm"):
                one = _round(files[:n], work, cli, libs, out / f"n{n}-{state}-{k + 1}.log")
                doc["runs"].append({"files": n, "round": k + 1, "state": state, **one})
                (out / "large.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
                print(f"{n:4d} files  {state}  {one['seconds']:8.1f} s  {one['peak_mb']} MB  exit {one['code']}", flush=True)
    return doc


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="what", required=True)
    m = sub.add_parser("make")
    m.add_argument("file", type=Path)
    m.add_argument("folder", type=Path)
    m.add_argument("--files", type=int, default=100)
    r = sub.add_parser("run")
    r.add_argument("folder", type=Path)
    r.add_argument("out", type=Path)
    r.add_argument("--files", type=int, nargs="+", default=[1, 10, 100])
    r.add_argument("--rounds", type=int, default=5)
    r.add_argument("--cli", type=Path, default=ROOT / "target" / "release" / "mzlab-cli")
    r.add_argument("--lib", type=Path, action="append", default=[], dest="libs")
    a = ap.parse_args(argv)
    if a.what == "make":
        print(f"{len(make(a.file, a.folder, a.files))} files in {a.folder}")
        return 0
    doc = run(a.folder, a.out, a.files, a.rounds, a.cli, a.libs)
    return 1 if any(x["code"] for x in doc["runs"]) else 0


if __name__ == "__main__":
    sys.exit(main())
