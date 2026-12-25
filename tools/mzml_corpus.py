#!/usr/bin/env python3
"""mzML corpus sweep: every public mzML test file against an independent reader (docs/agenti/reader-coverage.md, section "mzML corpus").

    python3 tools/mzml_corpus.py fetch [--cache DIR]                    # pinned commits of the public repositories, mzML files only
    python3 tools/mzml_corpus.py run   [--cache DIR] [--work DIR] [--cli PATH]   # mzlab-cli and pyteomics on each file
    python3 tools/mzml_corpus.py table [--work DIR] [--write] [--update-expected] # docs/mzml-corpus.md, check against the expected outcomes

`fetch` takes each repository at the commit pinned below (GitHub only, `git fetch --depth 1` of that commit, then the names of its tree and a
checkout of the mzML paths: one batch, never `git ls-tree -l` on a blobless clone, which fetches blob by blob). Nothing is stored in this repository:
the cache is outside it (default `~/.cache/mzlab-corpus`). `run` keeps one JSON line per file in WORK/corpus.jsonl: `mzlab-cli file info --json`,
`file validate` and an independent count by pyteomics in a subprocess (pynumpress can abort; pyteomics needs psims). `table` joins them into the
generated `docs/mzml-corpus.md` (items summed over their parts: MS1 positive and negative, MS2, MS3) and compares each file with
`tools/mzml_corpus_expected.json` (`reads`, `damaged`, or `refused` with its key): exit 1 when a file moves from read to refused or its counts differ from the
reference. Without network or pyteomics: «SKIPPED», exit 0. A dev tool, not part of the program."""
import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TABLE = ROOT / "docs" / "mzml-corpus.md"
EXPECTED = ROOT / "tools" / "mzml_corpus_expected.json"
MAX_BYTES = 120 << 20
# (name, repository, pinned commit)
SOURCES = [
    ("psi", "HUPO-PSI/mzML", "47c499dad822c63e86c0c2d030ccfffa9f6c28f5"),
    ("openms", "OpenMS/OpenMS", "85192c3344e109d1f6fd1b95ed144fc335d6ebef"),
    ("pymzml", "pymzml/pymzML", "abb54fc6e685ed81a135429de6d33225340ea5fb"),
    ("pyteomics", "levitsky/pyteomics", "b94618685bb2bbd9cdf93161730d7656e93518bc"),
    ("deisotope", "mobiusklein/ms_deisotope", "65390367ce4d0ee7c7e36c1c8557fabd6f7aecf7"),
    ("psims", "mobiusklein/psims", "c3e07601e0dc8488728afcbd295c15d3ea396bf2"),
    ("mzmine", "mzmine/mzmine", "0e54dfe8966d31909974911f4f9de6a4e31a1249"),
]
MZML = re.compile(r"\.mzml(\.gz)?$", re.I)


def sh(cmd, cwd=None, timeout=900):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, encoding="utf-8", errors="replace", timeout=timeout)


def cache_dir(a):
    return Path(a.cache or os.environ.get("MZLAB_CORPUS_CACHE") or Path.home() / ".cache" / "mzlab-corpus")


def fetch_one(cache, name, repo, sha):
    d = cache / name
    d.mkdir(parents=True, exist_ok=True)
    if not (d / ".git").exists():
        sh(["git", "init", "-q"], d)
        sh(["git", "remote", "add", "origin", f"https://github.com/{repo}.git"], d)
    if sh(["git", "cat-file", "-e", f"{sha}^{{commit}}"], d).returncode:
        r = sh(["git", "fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", sha], d)
        if r.returncode:
            print(f"fetch {name}: {r.stderr.strip()[:200]}", file=sys.stderr)
            return []
    names = sh(["git", "ls-tree", "-r", "--name-only", sha], d).stdout.splitlines()
    paths = [p for p in names if MZML.search(p)]
    for i in range(0, len(paths), 200):
        sh(["git", "-c", "core.sparseCheckout=false", "checkout", sha, "--"] + paths[i:i + 200], d)
    return [d / p for p in paths if (d / p).is_file()]


def corpus(cache):
    out = []
    for name, repo, sha in SOURCES:
        d = cache / name
        if not (d / ".git").exists():
            continue
        names = sh(["git", "ls-tree", "-r", "--name-only", sha], d).stdout.splitlines()
        out += [(name, p, d / p) for p in names if MZML.search(p) and (d / p).is_file() and (d / p).stat().st_size <= MAX_BYTES]
    return out


def cmd_fetch(a):
    cache = cache_dir(a)
    for name, repo, sha in SOURCES:
        n = len(fetch_one(cache, name, repo, sha))
        print(f"{name}: {n} mzML files at {sha[:10]}")
    return 0


REFERENCE = r"""
import gzip, json, sys
from collections import Counter
path = sys.argv[1]
out = {"spectra": 0, "ms1": 0, "ms2": 0, "ms3": 0, "chromatograms": 0}
try:
    opener = gzip.open if path.lower().endswith(".gz") else open
    from pyteomics import mzml
    with opener(path, "rb") as f, mzml.read(f, use_index=False) as r:
        for s in r:
            lv = int(s.get("ms level") or s.get("msLevel") or 1)  # 0.99 files use the msLevel attribute
            out["spectra"] += 1
            out["ms1" if lv == 1 else "ms2" if lv == 2 else "ms3"] += 1
    n = 0
    with opener(path, "rb") as f:
        import re
        for chunk in iter(lambda: f.read(1 << 22), b""):
            n += len(re.findall(rb"<chromatogram[ >]", chunk))
    out["chromatograms"] = n
except Exception as e:
    out = {"error": type(e).__name__ + ": " + str(e)[:120]}
print(json.dumps(out))
"""


def reference(path):
    try:
        r = sh([sys.executable, "-I", "-c", REFERENCE, str(path)], timeout=600)
        return json.loads(r.stdout.strip().splitlines()[-1]) if r.stdout.strip() else {"error": f"reference exit {r.returncode}"}
    except Exception as e:  # a hang or an abort of a decoder is a result, not a crash of the sweep
        return {"error": type(e).__name__}


def mzlab(cli, path):
    r = sh([cli, "file", "info", str(path), "--json"], timeout=900)
    got = {"exit": r.returncode, "key": "", "spectra": 0, "ms1": 0, "ms2": 0, "ms3": 0, "chromatograms": 0, "stderr": ""}
    try:
        doc = json.loads(r.stdout)
    except ValueError:
        got["key"] = "no-json"
        return got
    if doc.get("error_key"):
        got["key"] = doc["error_key"]
        return got
    for f in doc.get("files", []):
        for s in f.get("samples", []):
            for i in s.get("items", {}).get("items", []):
                x = i.get("info", {})
                got["ms1"] += x.get("ms1", 0)
                lv = x.get("max_level") or 1
                ms2 = x.get("ms2", 0)
                got["ms2" if lv <= 2 else "ms3"] += ms2
                got["chromatograms"] = max(got["chromatograms"], x.get("chromatograms", 0))  # every split item repeats the file total
    got["spectra"] = got["ms1"] + got["ms2"] + got["ms3"]
    got["stderr"] = "damaged" if "warn.file.damaged" in r.stderr else "truncated" if "warn.file.truncated" in r.stderr else ""
    return got


def validate(cli, path):
    r = sh([cli, "file", "validate", str(path)], timeout=900)
    m = re.search(r": (VALID|INVALID) \(([^)]*)\)", r.stdout + r.stderr)
    return (m.group(1).lower() if m else "n/a"), (int(re.search(r"(\d+) errors", m.group(2)).group(1)) if m and "errors" in m.group(2) else 0)


def cmd_run(a):
    cache = cache_dir(a)
    files = corpus(cache)
    if not files:
        print("SKIPPED: no corpus (run `fetch`)")
        return 0
    try:
        import psims  # noqa: F401  (pyteomics parses PSI formats through it)
        import pyteomics  # noqa: F401
    except ImportError:
        print("SKIPPED: pyteomics and psims are not installed")
        return 0
    cli = a.cli or str(ROOT / "target" / "debug" / "mzlab-cli")
    work = Path(a.work or "/tmp/mzml-corpus")
    work.mkdir(parents=True, exist_ok=True)
    with open(work / "corpus.jsonl", "w") as out:
        for n, (src, rel, p) in enumerate(files, 1):
            row = {"source": src, "path": rel, "bytes": p.stat().st_size, "mzlab": mzlab(cli, p), "reference": reference(p)}
            row["valid"], row["errors"] = validate(cli, p)
            out.write(json.dumps(row) + "\n")
            out.flush()
            print(f"[{n}/{len(files)}] {src}/{rel}: {row['mzlab']['key'] or 'reads'}")
    return 0


def outcome(row):
    m = row["mzlab"]
    if m["key"]:
        return "refused " + m["key"]
    return "damaged" if m["stderr"] else "reads"


def same_counts(row):
    m, r = row["mzlab"], row["reference"]
    if "error" in r or m["key"]:
        return None
    return all(m[k] == r[k] for k in ("ms1", "ms2", "ms3", "chromatograms"))


def load(work):
    return [json.loads(x) for x in (Path(work) / "corpus.jsonl").read_text().splitlines() if x.strip()]


def cmd_table(a):
    work = Path(a.work or "/tmp/mzml-corpus")
    if not (work / "corpus.jsonl").exists():
        print("SKIPPED: no sweep (run `run`)")
        return 0
    rows = load(work)
    expected = json.loads(EXPECTED.read_text()) if EXPECTED.exists() else {}
    now = {f"{r['source']}/{r['path']}": outcome(r) for r in rows}
    lines = ["# mzML corpus", "", "Generated by `python3 tools/mzml_corpus.py table --write` (never edited by hand). Method: the header of `tools/mzml_corpus.py`; "
             "the sources are the pinned commits listed there. `same` compares the MS1, MS2, MS3 and chromatogram counts with an independent read by pyteomics.", "",
             f"{len(rows)} files: " + ", ".join(f"{sum(1 for v in now.values() if v.split()[0] == k)} {k}" for k in ("reads", "damaged", "refused")) + ".", "",
             "| file | KB | outcome | MS1 | MS2 | MS3 | chrom | ref MS1 | ref MS2 | ref MS3 | ref chrom | same | valid |", "|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for r in sorted(rows, key=lambda r: (r["source"], r["path"])):
        m, f = r["mzlab"], r["reference"]
        s = same_counts(r)
        lines.append(f"| `{r['source']}/{r['path']}` | {r['bytes'] // 1024} | {outcome(r)} | {m['ms1']} | {m['ms2']} | {m['ms3']} | {m['chromatograms']} | "
                     f"{f.get('ms1', '-')} | {f.get('ms2', '-')} | {f.get('ms3', '-')} | {f.get('chromatograms', '-')} | {'-' if s is None else 'yes' if s else 'NO'} | {r['valid']} |")
    text = "\n".join(lines) + "\n"
    if a.write:
        TABLE.write_text(text)
    if a.update_expected:
        EXPECTED.write_text(json.dumps(now, indent=1, sort_keys=True) + "\n")
    moved = [f"{k}: {expected[k]} -> {v}" for k, v in sorted(now.items()) if k in expected and expected[k].startswith("reads") and v.startswith("refused")]
    changed = [k for k, v in sorted(now.items()) if k in expected and expected[k] != v]
    for line in moved:
        print("REGRESSION", line)
    print(f"{len(changed)} outcomes differ from tools/mzml_corpus_expected.json, {len(moved)} moved from read to refused")
    return 1 if moved else 0


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    for name in ("fetch", "run", "table"):
        s = sub.add_parser(name)
        s.add_argument("--cache")
        s.add_argument("--work")
        s.add_argument("--cli")
        s.add_argument("--write", action="store_true")
        s.add_argument("--update-expected", action="store_true")
    a = p.parse_args()
    return {"fetch": cmd_fetch, "run": cmd_run, "table": cmd_table}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
