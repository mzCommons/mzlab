#!/usr/bin/env python3
"""Tables of the code no test runs, from the files of coverage_rust.py and coverage_page.py (docs/agenti/coverage-map.md).

    python3 tools/coverage_map.py [--rust RUST.json] [--page PAGE.json] [--top 20] [--json]

Markdown on stdout: per area the functions, those never run and the largest of them. A list to read, not a threshold.
"""
from __future__ import annotations

import argparse
import collections
import json
import re
import sys
from pathlib import Path

# (area, start of the path): the first that matches wins
AREAS = [
    ("Agilent reader", r"crates/mzlab-core/src/agilent"),
    ("Figures and export", r"crates/[^/]+/src/(.*/)?(\w*_)?(fig|figure|svg|png|pdf|xlsx|csv|export|report)\w*(\.rs|/)"),
    ("Vendor and mzML readers", r"crates/mzlab-(lettori|rawsynth|parquet)|crates/mzlab-core/src/(raw(reader|filter|info)?(_\w+)?(\.rs|/)|wiff|chromeleon|analog|mzml|mzidx|idx|reader|readat|early_scan|zip|pack|gunzip|upload|sniff|source|numpress|ole|meth|scanhead|hashio)"),
    ("Desktop app", r"crates/mzlab-desktop/"),
    ("CLI and MCP", r"crates/mzlab-(cli|ops)/"),
    ("Libraries and identification", r"crates/mzlab-(lib|lib-wasm|msn\w*-wasm|ms2annot-wasm|querychk-wasm|normative-wasm|parent-wasm)/|crates/mzlab-feat/src/(attrib|interp|ident|insilico|msn|lib)"),
    ("Molecules", r"crates/mzlab-(mol|chem|calc|ion|manions)[-/]|crates/mzlab-feat/src/chem"),
    ("Assistant", r"crates/mzlab-llm"),
    ("Features, statistics, Flow", r"crates/mzlab-(feat|target|finder|flow|attributio|picchi|isofit|specdeconv|samplepair)"),
    ("Engine: spectra, peaks, figures", r"crates/"),
    ("Page: workers and engine calls", r".*(worker|/rust-|/sw\.js|opfs|archivio)"),
    ("Page: Draw", r"mzlab/web/(disegno|draw|ketcher|mol)"),
    ("Page: Flow and mzFinder", r"flow/|TP_Mine/"),
    ("Page: Data and the rest", r"mzlab/web/"),
]


def area(path: str) -> str:
    return next(name for name, start in AREAS if re.match(start, path))


def merge(rows: list[dict]) -> dict[str, dict]:
    out: dict[str, dict] = {}
    for r in rows:
        a = out.setdefault(area(r["file"]), {"functions": 0, "never": 0, "private": 0, "bytes": 0, "bytes_never": 0, "files": collections.Counter(), "list": []})
        a["functions"] += 1
        a["bytes"] += r["size"]
        if r["run"] == "private":
            a["private"] += 1
        if not r["run"]:
            a["never"] += 1
            a["bytes_never"] += r["size"]
            a["files"][r["file"]] += 1
            if r.get("named", True):
                a["list"].append(r)
    return out


def outer(rows: list[dict]) -> list[dict]:
    """Without the functions inside another one of the list."""
    keep: list[dict] = []
    for r in sorted(rows, key=lambda r: (r["file"], r["line"], -r["last"], -r["size"])):
        if not (keep and keep[-1]["file"] == r["file"] and r["last"] <= keep[-1]["last"] and r["size"] < keep[-1]["size"]):
            keep.append(r)
    return keep


def markdown(name: str, got: dict, top: int) -> str:
    areas, tests = merge(got["functions"]), got["tests"]
    count = f"{tests['passed']} tests passed, {tests['failed']} failed" if isinstance(tests, dict) else f"{tests} browser tests"
    text = [f"## {name}", "", f"Commit `{got['commit'][:10]}`, {count}.", "", "| Area | Functions | Never run | % | Only with private data | kB never run |", "|---|---:|---:|---:|---:|---:|"]
    order = sorted(areas, key=lambda a: -areas[a]["bytes_never"])
    text += [f"| {a} | {v['functions']} | {v['never']} | {100 * v['never'] / v['functions']:.0f} | {v['private']} | {v['bytes_never'] / 1000:.0f} |" for a, v in ((a, areas[a]) for a in order)]
    for a in order:
        rows = sorted(outer(areas[a]["list"]), key=lambda r: -r["size"])[:top]
        if rows:
            text += ["", f"### {a}", "", "| Function | Place | Characters |", "|---|---|---:|"] + [f"| `{r['name']}` | `{r['file']}:{r['line']}` | {r['size']} |" for r in rows]
    for key, title in (("not_built", "Files no test build compiles"), ("tests_absent", "Tests no program runs, per file"), ("not_loaded", "Scripts no browser test loads"), ("absent", "Browser tests that did not run (what only they reach is listed as never run)")):
        if got.get(key):
            text += ["", f"### {title}", "", ", ".join(f"`{f}`" for f in got[key])]
    return "\n".join(text)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--rust", type=Path)
    ap.add_argument("--page", type=Path)
    ap.add_argument("--top", type=int, default=20)
    ap.add_argument("--json", action="store_true", help="the never-run functions as JSON lines instead of the tables")
    a = ap.parse_args()
    if not (a.rust or a.page):
        ap.error("give --rust, --page or both")
    for name, path in (("Rust", a.rust), ("Page", a.page)):
        if not path:
            continue
        got = json.loads(path.read_text(encoding="utf-8"))
        if a.json:
            for r in got["functions"]:
                if not r["run"]:
                    print(json.dumps({"area": area(r["file"]), **r}))
        else:
            print(markdown(name, got, a.top) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
