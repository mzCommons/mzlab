"""The case of tests/data/samples_parity/case.json for the tests of the site and of the CLI: writes its files and reads a samples/1 table the same way."""
import hashlib
import json
from pathlib import Path

import synth

ROOT = Path(__file__).resolve().parents[1]
CASE = json.loads((ROOT / "tests" / "data" / "samples_parity" / "case.json").read_text(encoding="utf-8"))


def write(folder):
    """The files of the case under `folder`: {path of the case: file}."""
    out = {}
    for f in CASE["files"]:
        p = Path(folder, f["path"])
        p.parent.mkdir(parents=True, exist_ok=True)
        synth.write_full(p, 0, seed=f["seed"])
        if f.get("polarity") == "negative":
            p.write_text(p.read_text(encoding="utf-8").replace("MS:1000130", "MS:1000129").replace("positive scan", "negative scan"), encoding="utf-8")
        out[f["path"]] = p
    return out


def by_path(entries, files):
    """The entries of a table keyed by the path of the case, found by the SHA-256 (the page renames a duplicated name)."""
    path = {hashlib.sha256(p.read_bytes()).hexdigest(): k for k, p in files.items()}
    assert len(entries) == len(files) and len(path) == len(files)
    return {path[e["sha256"]]: e for e in entries}


def role(e):
    return "t0" if e["kind"] == "sample" and e["time_min"] == 0 else e["kind"]


def facts(entries, files):
    """{path: [series, role, minutes, matrix]}, what a sort, a shuffle, a save or an undo must not change."""
    return {k: [e["series"], role(e), e["time_min"], e["matrix"]] for k, e in by_path(entries, files).items()}


def replicate_sets(table):
    """The files that are replicates of each other: same experiment, role and time."""
    sets = {}
    for path, (series, kind, time, _) in table.items():
        if time is not None:
            sets.setdefault((series, kind, time), set()).add(path)
    return sets


def check_numbers(entries, files):
    """A number written in a name stays, and no two files of a replicate set share one."""
    got = by_path(entries, files)
    for path, number in CASE["written"].items():
        assert got[path]["replicate"] == number, (path, got[path]["replicate"])
    for members in replicate_sets(facts(entries, files)).values():
        assert len({got[m]["replicate"] for m in members}) == len(members), {m: got[m]["replicate"] for m in members}


def findings(warnings, entries, files):
    """The codes of `check`, with the file named by its path of the case."""
    names = list(by_path(entries, files))
    return sorted(([w["code"], w["series"], None if w["file"] is None else names[w["file"]]] for w in warnings), key=json.dumps)
