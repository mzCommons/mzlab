#!/usr/bin/env python3
"""Which Rust functions the tests never run: builds the tests of rust.yml with `-C instrument-coverage`, runs them and writes one JSON (docs/agenti/coverage-map.md).

    python3 tools/coverage_rust.py OUT.json [--only TEXT] [--data DIR]     then: python3 tools/coverage_map.py --rust OUT.json

Needs the component llvm-tools (`rustup component add llvm-tools`). A test whose data are private runs a second time with them, when they are there:
what only that second run reaches is marked `private`. Failed tests are listed, they do not stop the measure.
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ci_binari_test  # noqa: E402
import dati_percorsi  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target" / "coverage"))
NO_DATA = "/nonexistent"
BATCH = 30
# opt-level 1 without debug info compiles in half the time of the release tests and counts the same: the counters are placed before the optimiser
PROFILE = {"OPT_LEVEL": "1", "DEBUG": "0", "DEBUG_ASSERTIONS": "false", "OVERFLOW_CHECKS": "false"}
IS_TEST = re.compile(r"(^|/)(tests?|[a-z0-9_]+_tests?)(\.rs|/)|/(tests|examples|benches)/")
TEST_MOD = re.compile(r"\d(tests?|[a-z0-9_]+_tests?)(?=\d|E)")


def commands() -> list[list[str]]:
    """The arguments of `cargo test` in rust.yml, without --release: the map measures what CI runs, with no second list to keep."""
    text = (ROOT / ".github" / "workflows" / "rust.yml").read_text(encoding="utf-8")
    found = re.findall(r"^\s+(?:cargo test|python3 tools/ci_binari_test\.py -j \d+ --) (--locked --release .+)$", text, re.M)
    return [[a for a in shlex.split(line) if a != "--release"] for line in found]


def skipped_tests(ran: set[str]) -> dict[str, int]:
    """Test functions in the source that no program ran, counted per file: a feature, a system or a target that no line of rust.yml turns on."""
    out = {}
    for f in sorted((ROOT / "crates").glob("**/*.rs")):
        n = sum(name not in ran for name in re.findall(r"#\[test\]\s*(?:#\[[^\n]*\]\s*|//[^\n]*\n\s*)*fn (\w+)", f.read_text(encoding="utf-8")))
        if n:
            out[str(f.relative_to(ROOT))] = n
    return out


def tool(name: str) -> str:
    libdir = subprocess.run(["rustc", "--print", "target-libdir"], capture_output=True, text=True, check=True, cwd=ROOT).stdout.strip()
    return str(Path(libdir).parent / "bin" / name)


class Map:
    """Regions of every function seen, by place in the source: the same function is compiled once per test binary."""

    def __init__(self) -> None:
        self.functions: dict[tuple, dict[tuple, str]] = collections.defaultdict(dict)      # (file, line, column) -> {region: "" | "run" | "private"}

    def add(self, programs: list[str], profiles: list[Path], how: str, work: Path) -> None:
        """One export every BATCH programs: llvm-cov keeps one record of a function that several of them link, and all of them at once do not fit in 16 GB."""
        data = work / f"{how}.profdata"
        subprocess.run([tool("llvm-profdata"), "merge", "-sparse", "-o", str(data), *map(str, profiles)], check=True)
        for k in range(0, len(programs), BATCH):
            first, *rest = programs[k:k + BATCH]
            p = subprocess.run([tool("llvm-cov"), "export", "-format=text", "-skip-expansions", f"-instr-profile={data}", first, *(x for r in rest for x in ("-object", r))], stdout=subprocess.PIPE, check=True)
            self.read(p.stdout, how)
            print(f"{how}: read {min(k + BATCH, len(programs))} programs of {len(programs)}", flush=True)

    def read(self, export: bytes, how: str) -> None:
        for f in json.loads(export)["data"][0]["functions"]:
            name = os.path.relpath(f["filenames"][0], ROOT)
            if not re.match(r"crates/[^/]+/src/", name) or IS_TEST.search(name) or TEST_MOD.search(f["name"]):
                continue
            regions = [r for r in f["regions"] if r[7] == 0 and r[5] == 0]      # code regions of the function's own file
            if regions:
                known = self.functions[(name, *min(r[:2] for r in regions))]
                for r in regions:
                    known[tuple(r[:4])] = known.get(tuple(r[:4])) or (how if r[4] else "")

    def rows(self) -> list[dict]:
        out, texts = [], {}
        for (file, line, column), regions in sorted(self.functions.items()):
            text = texts.setdefault(file, (ROOT / file).read_text(encoding="utf-8").splitlines())
            m = re.search(r"\bfn\s+(\w+)", " ".join(text[line - 1:line + 2])[column - 1:])
            if not m or text[line - 1][column - 1:].lstrip().startswith(("|", "move")):
                continue                        # a closure counts with the function around it
            last = max(r[2] for r in regions)
            missed = {n for r, how in regions.items() if not how for n in range(r[0], r[2] + 1)} - {n for r, how in regions.items() if how for n in range(r[0], r[2] + 1)}
            hows = set(regions.values())
            size = len("\n".join(text[line - 1:last]))
            out.append({"file": file, "name": m.group(1), "line": line, "last": last, "size": size, "missed": len(missed),
                        "run": "run" if "run" in hows else "private" if "private" in hows else ""})
        return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out", type=Path)
    ap.add_argument("--only", default="", help="only the test binaries whose label has this text")
    ap.add_argument("--data", type=lambda v: str(Path(v).resolve(strict=True)), help="the private data repository, for a second round of the tests that had no data")
    ap.add_argument("-j", type=int, default=os.cpu_count() or 4)
    a = ap.parse_args()
    if dati_percorsi.radice():
        sys.exit("The tests find the private data by themselves: move that folder out of their sight and name it with --data, or the two rounds cannot be told apart.")
    work = Path(tempfile.mkdtemp(prefix="mzlab-coverage-"))
    # only the crates of the workspace are counted; a .wasm has no profiler runtime. Python, not sh: dash drops CARGO_BIN_EXE_mzlab-cli, a name with a hyphen
    wrapper = TARGET / "rustc-coverage"
    TARGET.mkdir(parents=True, exist_ok=True)
    text = f'#!{sys.executable} -IS\nimport os, sys\na = sys.argv[1:]\nos.execvp(a[0], a if any("wasm32" in x for x in a) else [*a, "-C", "instrument-coverage"])\n'
    if not wrapper.exists() or wrapper.read_text(encoding="utf-8") != text:        # cargo rebuilds when the date of the wrapper changes
        wrapper.write_text(text, encoding="utf-8")
    wrapper.chmod(0o755)
    os.environ.update({"RUSTC_WORKSPACE_WRAPPER": str(wrapper), "CARGO_TARGET_DIR": str(TARGET), "CARGO_INCREMENTAL": "0", "LLVM_PROFILE_FILE": os.devnull,
                       "MZLAB_DATI": NO_DATA, **{f"CARGO_PROFILE_DEV_{k}": v for k, v in PROFILE.items()}})
    items: dict[str, tuple] = {}
    for args in commands():
        t0 = time.time()
        for it in ci_binari_test.build(args):
            items.setdefault(it[1], it)
        print(f"built {' '.join(args)[:90]}: {time.time() - t0:.0f} s, {len(items)} test binaries so far", flush=True)
    todo = [i for i in items.values() if a.only in i[0]]
    cover, failed, names, tests, profiles = Map(), [], set(), [0, 0, 0], {"run": [], "private": []}

    def one(it, how="run"):
        label, exe, root, pkg = it
        mine = work / f"{Path(exe).name}.{how}"
        # %m is the signature of a program: the test binary and the ones it starts (mzlab-cli) write apart, and a second start adds to its own file
        env = dict(os.environ, CARGO_MANIFEST_DIR=root, CARGO_PKG_NAME=pkg, LLVM_PROFILE_FILE=str(mine / "%4m.profraw"))
        env.update(MZLAB_DATI=a.data if how == "private" else NO_DATA)
        t = time.time()
        p = subprocess.run([exe], cwd=root, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
        raws = sorted(mine.glob("*.profraw"))
        if raws:            # a raw profile is tens of MB, the sparse one is small
            subprocess.run([tool("llvm-profdata"), "merge", "-sparse", "-o", f"{mine}.part", *map(str, raws)], check=True)
            profiles[how].append(Path(f"{mine}.part"))
            shutil.rmtree(mine)
        counts = ci_binari_test.totals(p.stdout)
        names.update(re.findall(r"^test (?:\w+::)*(\w+)", p.stdout, re.M))
        print(f"{how:7} {label}: {counts[0]} passed, {counts[1]} failed, {time.time() - t:.0f} s", flush=True)
        if p.returncode:
            failed.append({"test": label, "how": how, "names": re.findall(r"^    ([\w:]+)$", p.stdout, re.M)[:20], "tail": "" if counts[1] else p.stdout[-300:]})
        return it, counts, "no data" in p.stdout

    t0 = time.time()
    with ThreadPoolExecutor(max_workers=a.j) as pool:
        first = list(pool.map(one, todo))
        again = [it for it, _counts, more in first if a.data and more]
        list(pool.map(lambda it: one(it, "private"), again))
    for _it, counts, _more in first:
        tests = [x + y for x, y in zip(tests, counts)]
    started = [str(f) for f in sorted((TARGET / "debug").glob("mzlab-*")) if f.is_file() and os.access(f, os.X_OK)]
    for how, ran in (("run", todo), ("private", again)):
        if profiles[how]:
            cover.add([i[1] for i in ran] + started, profiles[how], how, work)
    rows = cover.rows()
    seen = {r["file"] for r in rows}
    unseen = [str(f.relative_to(ROOT)) for f in sorted((ROOT / "crates").glob("*/src/**/*.rs"))
              if str(f.relative_to(ROOT)) not in seen and not IS_TEST.search(str(f.relative_to(ROOT))) and re.search(r"\bfn \w+[^;]*\{", f.read_text(encoding="utf-8"))]
    absent = {} if a.only else skipped_tests(names)
    head = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    a.out.write_text(json.dumps({"commit": head, "tests": dict(zip(("passed", "failed", "ignored"), tests)), "private": bool(a.data), "failed": failed, "not_built": unseen,
                                 "tests_absent": [f"{f} ({n})" for f, n in absent.items()], "functions": rows}, indent=0), encoding="utf-8")
    shutil.rmtree(work, ignore_errors=True)
    print(f"{len(rows)} functions, {sum(not r['run'] for r in rows)} never run, {len(failed)} binaries with failures, {time.time() - t0:.0f} s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
