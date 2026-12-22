#!/usr/bin/env python3
"""Which functions of the page no browser test runs: the e2e round of tools/verifica.py with a V8 coverage collector beside every Chromium (docs/agenti/coverage-map.md).

    python3 tools/coverage_page.py OUT.json [--runs DIR] [-- <options of verifica.py>]      default options: --part 1/1 --site-ready
    python3 tools/coverage_page.py OUT.json --runs DIR --read-only                           only reads the runs already in DIR (several rounds add up)
    python3 tools/coverage_page.py --site                                                    only prepares site/: this source with the published .wasm (seconds, not 40 minutes)

The tests are not touched: tools/coverage/hook goes on PYTHONPATH. Failed tests do not stop the measure, they are listed.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STATIC = ROOT / "site" / "static"
HERE = ROOT / "tools" / "coverage"
PUBLISHED = "https://mzcommons.github.io/mzlab/static/"
NOT_OURS = {"vendor", "esempi", "lang", "wasm", "wasm-feat", "wasm-lettori", "wasm-lib"}


def pairs(static: Path) -> list[tuple[str, str]]:
    """(source, served path under static/) of every script of the site."""
    parts: dict[str, list[Path]] = {}
    for folder in ("js", "files", "lazy"):
        for top in ("TP_Mine", "flow"):
            for f in (ROOT / top / folder).glob("*.js"):
                parts.setdefault(f.name, []).append(f)
    out = []
    for f in sorted(static.rglob("*.js")):
        rel = f.relative_to(static)
        if rel.parts[0] in NOT_OURS:
            continue
        source = parts.get(f.name, [None])[0] if rel.parts[0] == "mzfinder" else ROOT / "mzlab" / "web" / rel
        if source and source.exists():
            out.append((str(source), str(rel)))
    return [*out, (str(ROOT / "mzlab" / "web" / "sw.js"), "../sw.js")]       # the service worker is served beside index.html


def prepare_site() -> None:
    """site/ of this checkout with the .wasm of the published site, each checked against the SHA-256 of its build.json."""
    def get(name: str) -> bytes:
        with urllib.request.urlopen(PUBLISHED + name, timeout=120) as r:
            return r.read()

    def put(name: str) -> None:
        data = get(name)
        if name in build["modules"] and hashlib.sha256(data).hexdigest() != build["modules"][name]:
            raise SystemExit(f"{name}: the published file changed during the download, run again")
        (STATIC / name).parent.mkdir(parents=True, exist_ok=True)
        (STATIC / name).write_bytes(data)

    subprocess.run([sys.executable, "tools/build_site.py"], cwd=ROOT, check=True)
    build = json.loads(get("build.json"))
    names = {*build["modules"], *(m.replace("_bg.wasm", ".js") for m in build["modules"]), "wasm-feat/manifest.json", "wasm-lettori/manifest.json"}
    with ThreadPoolExecutor(max_workers=8) as pool:
        list(pool.map(put, sorted(names)))
    subprocess.run([sys.executable, "tools/build_site.py", "--build-json"], cwd=ROOT, check=True)
    (STATIC / "wasm" / "mzlab_wasm_bg.wasm").touch()        # tools/prepara_sito.py sees a finished site
    if build["commit"] != commit():
        print(f"the published .wasm come from {build['commit'][:10]}, this checkout is {commit()[:10]}: check out that commit for an exact pair", file=sys.stderr)


def commit() -> str:
    return subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, cwd=ROOT, check=True).stdout.strip()


def read(runs: Path) -> dict:
    with tempfile.TemporaryDirectory(prefix="mzlab-coverage-site-") as tmp:        # not site/: some tests put unshrunk scripts there
        subprocess.run([sys.executable, "tools/build_site.py", "--out", tmp], cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
        static = Path(tmp) / "static"
        p = subprocess.run(["node", "--expose-internals", "--no-warnings", str(HERE / "functions.mjs"), str(static), str(runs)], input=json.dumps(pairs(static)), capture_output=True, text=True, check=True)
    got = json.loads(p.stdout)
    for line in got["trouble"]:
        print("not read: " + line, file=sys.stderr)
    rows, unloaded = [], []
    for source, f in got["files"].items():
        name = os.path.relpath(source, ROOT)
        if f["functions"] and not f["loaded"]:
            unloaded.append(name)
        rows += [{"file": name, "name": x["name"], "line": x["line"], "last": x["last"], "size": x["size"], "named": x["named"], "run": "run" if x["run"] else ""} for x in f["functions"]]
    return {"not_loaded": unloaded, "functions": rows}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out", type=Path, nargs="?")
    ap.add_argument("--site", action="store_true")
    ap.add_argument("--runs", type=Path, help="folder of the collected runs (kept)")
    ap.add_argument("--read-only", action="store_true")
    ap.add_argument("options", nargs="*", help="after --: options of tools/verifica.py")
    a = ap.parse_args()
    if a.site:
        prepare_site()
        return 0
    if not a.out:
        ap.error("give the file to write")
    runs = (a.runs or Path(tempfile.mkdtemp(prefix="mzlab-page-coverage-"))).resolve()
    runs.mkdir(parents=True, exist_ok=True)
    if not a.read_only:
        path = os.pathsep.join(p for p in (str(HERE / "hook"), os.environ.get("PYTHONPATH")) if p)
        subprocess.run([sys.executable, str(ROOT / "tools" / "verifica.py"), "--browser", "chromium", *(a.options or ["--part", "1/1", "--site-ready"])], env={**os.environ, "PYTHONPATH": path, "MZLAB_JS_COVERAGE": str(runs)}, cwd=ROOT)
    report = ROOT / ".verifica" / "ultimo.md"
    failed = re.findall(r"^- FAIL +(e2e\w*)", report.read_text(encoding="utf-8"), re.M) if report.is_file() and not a.read_only else []
    ran = {f.name.split("-")[0] for f in runs.glob("*.json")}
    absent = [f.stem for f in sorted((ROOT / "tests_e2e").glob("e2e*.py")) if f.stem not in ran]       # skipped for a missing tool or file: their code shows as never run
    got = {"commit": commit(), "tests": len(ran), "failed": failed, "absent": absent, **read(runs)}
    a.out.write_text(json.dumps(got, indent=0), encoding="utf-8")
    print(f"{len(got['functions'])} functions, {sum(not r['run'] for r in got['functions'])} never run, {len(got['not_loaded'])} scripts never loaded, {len(absent)} browser tests did not run; runs in {runs}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
