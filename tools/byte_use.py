#!/usr/bin/env python3
"""How much of a vendor file mzLab reads and uses: the bytes used, the ones read and not used, the ones never read, with the block and the field they belong to.

    python3 tools/byte_use.py measure FILE... [--out DIR] [--harness PATH]   # one JSON per file in DIR (default byte-use/)
    python3 tools/byte_use.py report DIR [--json] [--all]                    # one table for all the files of DIR

`measure` names every byte with the map of the format (`byte_use_thermo.py`, `byte_use_maps.py`), then changes one field at a time and reads the file again with
the readers of the app (`crates/mzlab-lettori/examples/byte_use.rs`): a field whose change leaves the index, the spectra, the scan headers, the traces, the
optical data, the method, the logs and the losses as they were is not used. The published readers are not touched. Build the harness first:
    CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_PANIC=unwind cargo build --release -p mzlab-lettori --example byte_use
A field not used is `zero` (all its bytes are 0), `same` (one value in every record) or `varies`: only the last can hide something. The results of private files
stay in the private repository. Guide: `docs/agenti/byte-use.md`. Exit 0, 1 when a file could not be measured, 2 on usage.
"""
import argparse
import bisect
import collections
import hashlib
import itertools
import json
import random
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import byte_use_maps  # noqa: E402

HARNESS = ROOT / "target" / "release" / "examples" / "byte_use"
# ranges of a field changed together: the records after these say the same as the ones before
MOST_RANGES = 4000
# the bytes tried one by one in the smallest member or stream
FEWEST = 16
LETTERS = {"I": "index", "S": "spectra", "H": "scan header", "R": "scan extras", "C": "traces", "U": "optical data", "M": "method", "G": "log series",
           "L": "losses", "!": "the file opens"}


def content(members: list[bytes], ranges: list[tuple[int, int, int]]) -> tuple[str, int]:
    """What a field holds: `zero`, `same` or `varies`, and the number of different values."""
    values = {members[m][a:a + n] for m, a, n in ranges[:MOST_RANGES]}
    if not any(any(v) for v in values):
        return "zero", len(values)
    return ("same" if len(values) == 1 and len(ranges) > 1 else "varies"), len(values)


def overlap(reads: list[tuple[int, int]], at: int, size: int) -> int:
    """How many of `size` bytes from `at` lie in the ranges read (sorted, not touching)."""
    i, got = max(0, bisect.bisect_right(reads, (at, 1 << 62)) - 1), 0
    while i < len(reads) and reads[i][0] < at + size:
        got += max(0, min(at + size, reads[i][0] + reads[i][1]) - max(at, reads[i][0]))
        i += 1
    return got


def gaps(size: int, taken: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """The bytes of a member no field covers."""
    out, at = [], 0
    for a, n in sorted(taken):
        if a > at:
            out.append((at, a - at))
        at = max(at, a + n)
    return out + [(at, size - at)] * (at < size)


class Harness:
    """The readers of the app on one dataset with some of its bytes changed."""

    def __init__(self, program: Path, path: Path, names: list[str], threads: int, scans: int):
        self.command, self.names = [str(program), str(path)], names
        self.options = ["--threads", str(threads), "--scans", str(scans)]
        self.reads: list[list[tuple[int, int]]] = []

    def ask(self, jobs: list[tuple[list[tuple[int, int, int]], int]]) -> list[str]:
        """For each job (its ranges, how many changes to try) the letters of what it changed, empty when nothing did."""
        if not jobs:
            return []
        with tempfile.TemporaryDirectory() as tmp:
            asked, out, reads = (Path(tmp) / n for n in ("jobs", "out", "reads"))
            asked.write_text("".join(f"{i}\t{','.join(f'{m}:{a}+{n}' for m, a, n in r)}\t{k}\n" for i, (r, k) in enumerate(jobs)))
            done = subprocess.run([*self.command, str(asked), str(out), "--reads", str(reads), *self.options], capture_output=True, text=True)
            if done.returncode:
                raise RuntimeError(done.stderr.strip()[-300:] or f"exit {done.returncode}")
            read = collections.defaultdict(list)
            for line in reads.read_text().splitlines():
                name, a, n = line.rsplit("\t", 2)
                read[name].append((int(a), int(n)))
            self.reads = [read[n] for n in self.names]
            return [line.split("\t")[1].strip("-") for line in out.read_text().splitlines()]


def places(ranges: list[tuple[int, int, int]], n: int, seed: str) -> list[tuple[int, int, int]]:
    """`n` bytes taken at random from the ranges (all of them when they are fewer), the same at every run."""
    ends = list(itertools.accumulate(k for *_, k in ranges))
    picked = sorted(random.Random(seed).sample(range(ends[-1]), min(n, ends[-1])))
    out = []
    for x in picked:
        i = bisect.bisect_right(ends, x)
        m, a, k = ranges[i]
        out.append((m, a + x - (ends[i] - k), 1))
    return out


def sampled(h: Harness, members: list[bytes], rows: list[dict], parts: list[list[tuple[int, int, int]]], n: int) -> None:
    """For each member or stream that is used, the share of it that is: single bytes at random, each changed by itself. About `n` in all, more in the bigger ones."""
    whole = sum(r["bytes"] for r in rows if r["used"]) or 1
    looked = [(r, places(p, min(200, max(FEWEST, n * r["bytes"] // whole)), f"{r['block']}|{r['field']}")) for r, p in zip(rows, parts) if r["used"]]
    answers = iter(h.ask([([place], 2) for _, some in looked for place in some]))
    for r, some in looked:
        got = [(m, a, next(answers)) for m, a, _ in some]
        left = [(m, a, members[m][a]) for m, a, used in got if not used]
        r["sample"] = {"n": len(got), "used": len(got) - len(left), "zero": sum(b == 0 for *_, b in left), "left": left}


def measure(path: Path, program: Path, threads: int, scans: int | None = None, sample: int = 1000) -> dict:
    names, members = byte_use_maps.members(path)
    parts, fields = byte_use_maps.parts(path, names, members)
    for m, data in enumerate(members):
        for a, n in gaps(len(data), [(a, n) for r in parts.values() for k, a, n in r if k == m]):
            parts.setdefault(("not described", names[m].split("/", 1)[-1] if len(names) > 1 else "bytes with no name"), []).append((m, a, n))
    whole = [k not in fields and k[0] != "not described" for k in parts]
    # a field is changed in all its records together, so some scans are enough; a byte taken at random may be of any scan
    h = Harness(program, path, names, threads, scans or (1 << 40 if any(whole) else 300))
    held = [content(members, r) for r in parts.values()]
    answers = h.ask([(r[:MOST_RANGES], 4 if holds == "varies" else 1) for r, (holds, _) in zip(parts.values(), held)])
    rows = [{"block": k[0], "field": k[1], "bytes": sum(n for *_, n in r), "records": len(r), "used": used,
             "read": sum(overlap(h.reads[m], a, n) for m, a, n in r), "holds": holds, "values": values}
            for (k, r), used, (holds, values) in zip(parts.items(), answers, held)]
    asked = [(r, p) for r, p, w in zip(rows, parts.values(), whole) if w]
    sampled(h, members, [r for r, _ in asked], [p for _, p in asked], sample)
    return {"schema": "byte-use/1", "file": path.name, "format": byte_use_maps.format_of(path, members), "bytes": sum(map(len, members)), "rows": rows}


def shares(rows: list[dict]) -> dict[str, int]:
    """Bytes by what happens to them."""
    out = collections.Counter({"used": 0, "read, not used": 0, "never read": 0, "zero": 0, "same": 0})
    for r in rows:
        if "sample" in r:
            each, one = r["bytes"] / max(1, r["sample"]["n"]), r["sample"]
            out["used"] += round(each * one["used"])
            out["zero"] += round(each * one["zero"])
            out["read, not used"] += round(each * (one["n"] - one["used"] - one["zero"]))
        elif r["used"]:
            out["used"] += r["bytes"]
        elif r["holds"] in ("zero", "same"):
            out[r["holds"]] += r["bytes"]
        else:
            out["read, not used"] += r["read"]
            out["never read"] += r["bytes"] - r["read"]
    return dict(out)


def joined(docs: list[dict]) -> dict[str, list[dict]]:
    """By format, one row per field over all the files: a field is used when one file shows it is."""
    out: dict[str, dict[tuple[str, str], dict]] = {}
    for d in docs:
        rows = out.setdefault(d["format"], {})
        for r in d["rows"]:
            j = rows.setdefault((r["block"], r["field"]), {"block": r["block"], "field": r["field"], "bytes": 0, "files": 0, "used": set(), "varies": 0, "read": 0})
            j["bytes"] += r["bytes"]
            j["read"] += r["read"]
            j["files"] += 1
            j["used"] |= set(r["used"])
            j["varies"] += r["holds"] == "varies"
    return {f: [r | {"used": "".join(c for c in LETTERS if c in r["used"])} for r in rows.values()] for f, rows in out.items()}


def report(folder: Path, every: bool) -> str:
    docs = [json.loads(p.read_text()) for p in sorted(folder.glob("*.json"))]
    lines = ["| Format | File | Bytes | Used | Read, not used | Never read | Zero or one value |", "|---|---|---|---|---|---|---|"]
    for d in sorted(docs, key=lambda d: (d["format"], d["file"])):
        s, n = shares(d["rows"]), max(1, d["bytes"])
        lines.append(f"| {d['format']} | {d['file']} | {n} | " + " | ".join(
            f"{100 * x / n:.2f} %" for x in (s["used"], s["read, not used"], s["never read"], s["zero"] + s["same"])) + " |")
    for f, rows in joined(docs).items():
        left = [r for r in rows if not r["used"] and (r["varies"] or every)]
        lines += ["", f"## {f}: fields not used" + ("" if every else " that vary"), "", "| Block | Field | Bytes | Files | Varies in | Read |", "|---|---|---|---|---|---|"]
        lines += [f"| {r['block']} | {r['field']} | {r['bytes']} | {r['files']} | {r['varies']} | {100 * r['read'] // max(1, r['bytes'])} % |"
                  for r in sorted(left, key=lambda r: -r["bytes"])]
    return "\n".join(lines) + "\n"


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="what", required=True)
    m = sub.add_parser("measure", help="measure files, one JSON each")
    m.add_argument("files", nargs="+", type=Path)
    m.add_argument("--out", type=Path, default=Path("byte-use"))
    m.add_argument("--harness", type=Path, default=HARNESS)
    m.add_argument("--threads", type=int, default=4)
    m.add_argument("--scans", type=int, help="scans of a sample decoded at each try (default 300 for a format with a map, else all)")
    m.add_argument("--sample", type=int, default=1000, help="bytes changed one by one in a dataset with no map, about (default 1000)")
    r = sub.add_parser("report", help="one table for all the files measured")
    r.add_argument("folder", type=Path)
    r.add_argument("--json", action="store_true")
    r.add_argument("--all", action="store_true", help="also the fields that hold zero or one value")
    a = ap.parse_args(argv)
    if a.what == "report":
        docs = [json.loads(p.read_text()) for p in sorted(a.folder.glob("*.json"))] if a.json else []
        print(json.dumps(joined(docs), indent=1) if a.json else report(a.folder, a.all), end="")
        return 0
    if not a.harness.is_file():
        print(f"no harness at {a.harness}: build it as the help says", file=sys.stderr)
        return 2
    a.out.mkdir(parents=True, exist_ok=True)
    bad = 0
    for f in a.files:
        try:
            doc = measure(f, a.harness, a.threads, a.scans, a.sample)
        except (OSError, RuntimeError, ValueError, struct.error) as e:
            print(f"{f.name}: not measured: {e}", file=sys.stderr)
            bad = 1
            continue
        tag = hashlib.sha256(str(f.resolve()).encode()).hexdigest()[:6]
        (a.out / f"{f.name}.{tag}.json").write_text(json.dumps(doc))
        s = shares(doc["rows"])
        print(f"{f.name}: {doc['format']}, {doc['bytes']} bytes: " + ", ".join(f"{k} {100 * v / max(1, doc['bytes']):.2f} %" for k, v in s.items()), flush=True)
    return bad


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
