"""Size limits of the first-party code: files over 500 lines and functions over 80 lines are WARNINGS; the check FAILS only when
the list gets worse than the saved base (tools/soglie_base.json): a file or function over the limit that is not in the base, or one
that grew by more than 10% (at least 10 lines) over its base. Going over a limit by up to 5% is only a warning. The base can only shrink.
The agent documents (AGENTS.md, CLAUDE.md, docs/agenti/*.md except the generated mappa.md) have two more limits:
lines over 600 characters (counted per file) and files over 25 KB. It also fails on a web API newer than the Safari floor that
tools/safari_api_ammesse.txt does not list (tools/safari_api.py).

    python3 tools/controlla.py             # report + exit 1 if worse than the base
    python3 tools/controlla.py --list     # also print every entry over a limit
    python3 tools/controlla.py --update  # rewrite the base from the current code; refuses if anything got worse
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import indice  # noqa: E402
import html_safe  # noqa: E402
import safari_api  # noqa: E402
import guardia_wasm  # noqa: E402

BASE = indice.ROOT / "tools" / "soglie_base.json"
MAX_FILE, MAX_FUNC = 500, 80
MAX_DOC_LINE, MAX_DOC_BYTES = 600, 25 * 1024
DOC_SKIP = {"mappa.md"}
SIZE_EXEMPT = {"INDICE.md"}   # a table with one row per area file (checked by gate_release.py): no 25 KB cap, the 600-character line cap stays
NEAR_FILE, NEAR_DOC_BYTES = 475, int(23.5 * 1024)       # strong warning (never an error) before the limits: two parallel PRs may cross them together
KINDS = ("file", "funzioni", "doc_righe", "doc_kb")
LABEL = {"file": "file", "funzioni": "function", "doc_righe": "document (long lines)", "doc_kb": "document (bytes)"}
SLACK = 0.10          # growth tolerated on an entry that is already over the limit
SLACK_MIN = 10        # ... but at least this many lines
HOT_MERGES, HOT_TOUCHES, HOT_FRACTION = 50, 5, 0.90      # a file touched by more than 5 of the last 50 merges is "hot": warn from 90% of its cap
GRACE = 0.05          # an entry over a limit by up to 5% is only a warning (log + job summary); more than that is red. Limits stay as they are.
NEAR_TOL = 20         # warn when an entry over the limit is this close to its tolerance


def misura() -> dict[str, dict[str, int]]:
    files: dict[str, int] = {}
    funcs: dict[str, int] = {}
    for f in indice.tracked():
        text = (indice.ROOT / f).read_text(encoding="utf-8", errors="replace")
        n = text.count("\n") + 1
        if n > MAX_FILE:
            files[f] = n
        for name, _line, length in indice.definizioni(f, text):
            if length > MAX_FUNC:
                k = f"{f}::{name}"
                funcs[k] = max(funcs.get(k, 0), length)
    long_lines: dict[str, int] = {}
    big: dict[str, int] = {}
    docs = [indice.ROOT / "AGENTS.md", indice.ROOT / ".claude" / "CLAUDE.md"] + sorted((indice.ROOT / "docs" / "agenti").glob("*.md"))
    for d in docs:
        if d.name in DOC_SKIP or not d.exists():
            continue
        raw = d.read_bytes()
        rel = d.relative_to(indice.ROOT).as_posix()
        n = sum(1 for line in raw.decode("utf-8", errors="replace").split("\n") if len(line) > MAX_DOC_LINE)
        if n:
            long_lines[rel] = n
        if len(raw) > MAX_DOC_BYTES and d.name not in SIZE_EXEMPT:
            big[rel] = len(raw)
    return {"file": files, "funzioni": funcs, "doc_righe": long_lines, "doc_kb": big}


def tolerance(b: int) -> int:
    return b + max(SLACK_MIN, int(b * SLACK))


def neighbor_tolerance(now: dict[str, dict[str, int]], base: dict[str, dict[str, int]]) -> list[str]:
    """Files and functions already over the limit that are within NEAR_TOL lines of their tolerance (base + 10%): a warning, since the next PR to grow them turns main red."""
    out = []
    for kind in ("file", "funzioni"):
        for k, v in sorted(now[kind].items()):
            b = base.get(kind, {}).get(k)
            if b is None:
                continue
            m = tolerance(b)
            if 0 <= m - v < NEAR_TOL:
                out.append(f"{k} is {m - v} lines from its tolerance (base {b}, max {m}): split it before adding more")
    return out


def neighbors() -> list[str]:
    """Files within 25 lines of the 500-line limit and documents within 1.5 KB of 25 KB (but not over): a warning, so that two PRs growing the same file do not cross the limit together."""
    out = []
    for f in indice.tracked():
        n = (indice.ROOT / f).read_text(encoding="utf-8", errors="replace").count("\n") + 1
        if NEAR_FILE <= n <= MAX_FILE:
            out.append(f"{f} has {n} lines (limit {MAX_FILE})")
    docs = [indice.ROOT / "AGENTS.md", indice.ROOT / ".claude" / "CLAUDE.md"] + sorted((indice.ROOT / "docs" / "agenti").glob("*.md"))
    for d in docs:
        if d.name in DOC_SKIP or d.name in SIZE_EXEMPT or not d.exists():
            continue
        size = len(d.read_bytes())
        if NEAR_DOC_BYTES <= size <= MAX_DOC_BYTES:
            out.append(f"{d.relative_to(indice.ROOT).as_posix()} is {size / 1024:.1f} KB (limit 25 KB): split it by topic before adding more")
    return out


def caldi(ref: str = "origin/main") -> dict[str, int]:
    """How many of the last HOT_MERGES commits of `ref` (squash merges) touched each file; empty when git or the ref is missing."""
    r = subprocess.run(["git", "log", f"-{HOT_MERGES}", "--first-parent", "--name-only", "--pretty=format:@", ref], cwd=indice.ROOT, capture_output=True, text=True)
    if r.returncode:
        return {}
    n: dict[str, int] = {}
    for block in r.stdout.split("@"):
        for f in set(block.split()):
            n[f] = n.get(f, 0) + 1
    return n


def hot_neighbors(tocchi: dict[str, int]) -> list[str]:
    """Hot files (more than HOT_TOUCHES of the last merges) from 90% of their cap: lines for code, bytes for the agent documents."""
    out = []
    for f, t in sorted(tocchi.items(), key=lambda x: -x[1]):
        p = indice.ROOT / f
        if t <= HOT_TOUCHES or not p.is_file() or Path(f).name in DOC_SKIP | SIZE_EXEMPT:
            continue
        if f in {"AGENTS.md", ".claude/CLAUDE.md"} or f.startswith("docs/agenti/") and f.endswith(".md"):
            if len(p.read_bytes()) >= HOT_FRACTION * MAX_DOC_BYTES:
                out.append(f"{f} is {len(p.read_bytes()) / 1024:.1f} KB and was touched by {t} of the last {HOT_MERGES} merges (limit 25 KB)")
        elif f.endswith((".js", ".py", ".rs")) and not any(k in f for k in indice.SKIP):
            n = p.read_text(encoding="utf-8", errors="replace").count("\n") + 1
            if HOT_FRACTION * MAX_FILE <= n <= MAX_FILE:
                out.append(f"{f} has {n} lines and was touched by {t} of the last {HOT_MERGES} merges (limit {MAX_FILE})")
    return out


def cap(kind: str) -> int:
    return {"file": MAX_FILE, "funzioni": MAX_FUNC, "doc_kb": MAX_DOC_BYTES}.get(kind, 0)


def grace_max(kind: str) -> int:
    """Highest value that is only a warning when the entry is not in the base: the limit plus GRACE (0 for kinds without a size, e.g. long-line counts)."""
    return int(cap(kind) * (1 + GRACE))


def peggiori(now: dict[str, dict[str, int]], base: dict[str, dict[str, int]]) -> list[str]:
    bad = []
    for kind in KINDS:
        for k, v in sorted(now[kind].items()):
            b = base.get(kind, {}).get(k)
            if b is None:
                if v > grace_max(kind):
                    bad.append(f"NEW {LABEL[kind]} over the limit: {k} ({v}; over {cap(kind)} by more than {GRACE:.0%})" if cap(kind) else f"NEW {LABEL[kind]} over the limit: {k} ({v})")
            elif v > max(tolerance(b) if kind in ("file", "funzioni") else b, grace_max(kind)):
                bad.append(f"GREW {k}: {b} -> {v}")
    return bad


def tollerati(now: dict[str, dict[str, int]], base: dict[str, dict[str, int]]) -> list[str]:
    """Entries over a limit by at most GRACE that are not in the base: a warning that says what to trim, never an error."""
    out = []
    for kind in ("file", "funzioni", "doc_kb"):
        for k, v in sorted(now[kind].items()):
            if k not in base.get(kind, {}) and v <= grace_max(kind):
                out.append(f"{LABEL[kind]} {k} is {v} (limit {cap(kind)}, tolerated up to {grace_max(kind)}): trim it in the next change")
    return out


BYTE_API = indice.ROOT / "tools" / "api_byte_ammesse.txt"
STRING_API = indice.ROOT / "tools" / "api_string_ammesse.txt"
IDB_OK = {"mzlab/web/qqq-db.js", "mzlab/web/libreria-corpo.js", "mzlab/web/libreria-worker.js", "mzlab/web/liste.js", "mzlab/web/llm/trasporto.js", "TP_Mine/js/19_tpmine_base.js"}     # the schema point and the historical databases


def static_rules() -> list[str]:
    """Rules of memory that grep can keep true (docs/agenti/memory.md): no exported WASM function returns a whole `Vec<u8>` unless it is in the list of
    tools/api_byte_ammesse.txt (`crate/file::function`; new outputs go to a `WriteAt` sink), and IndexedDB is opened only in the files of IDB_OK."""
    bad = guardia_wasm.peggiori(indice.tracked(), lambda f: (indice.ROOT / f).read_text(encoding="utf-8", errors="replace"), guardia_wasm.read_list(BYTE_API), guardia_wasm.read_list(STRING_API))
    for f in indice.tracked():
        if f.endswith(".js") and f.startswith(("mzlab/web/", "TP_Mine/")) and f not in IDB_OK and "/vendor/" not in f:
            if "indexedDB.open(" in (indice.ROOT / f).read_text(encoding="utf-8", errors="replace"):
                bad.append(f"indexedDB.open outside qqq-db.js: {f}")
    return bad


def rules_state() -> list[str]:
    """E.tab / E.active / E.cur / E.panels and S.view / S.adding are written only by the transitions of mzlab/web/stato.js (docs/agenti/data.md)."""
    import re
    rx = re.compile(r"\b(?:E\.(?:tab|active|cur|panels)|S\.(?:view|adding)|UIP\.tog)\s*=(?!=)")
    bad = []
    for f in indice.tracked():
        if f.endswith(".js") and f.startswith("mzlab/web/") and "/vendor/" not in f and f != "mzlab/web/stato.js":
            for n, line in enumerate((indice.ROOT / f).read_text(encoding="utf-8", errors="replace").split("\n"), 1):
                if not line.lstrip().startswith("//") and rx.search(line):
                    bad.append(f"direct write of the page state outside stato.js: {f}:{n} (use STATO.file/scheda/attiva/pannelli/vista/aggiunta/insieme)")
    return bad


def rules_layout() -> list[str]:
    """mzlab/web/layout.js knows rows and quotas only: it never names an experiment (no panel type, no kind of file)."""
    import re
    f = indice.ROOT / "mzlab" / "web" / "layout.js"
    if not f.exists():
        return []
    rx = re.compile(r"""["'](?:full|ms2|mrm|spec|chrom|map)["']|\.(?:type|kind)\s*===""")
    return [f"layout.js names an experiment: layout.js:{n} (rows and quotas only, the type of a panel is not its business)"
            for n, line in enumerate(f.read_text(encoding="utf-8").split("\n"), 1) if not line.lstrip().startswith("//") and rx.search(line)]


ESP_BASE = indice.ROOT / "tools" / "esperimenti_base.json"
def comparisons_experiments() -> dict[str, int]:
    """Per file of mzlab/web: comparisons of a variable with "full", "ms2" or "mrm" (the experiment type is data of esperimenti.js)."""
    import re
    rx = re.compile(r'[=!]==?\s*"(?:full|ms2|mrm)"|"(?:full|ms2|mrm)"\s*[=!]==?')
    out = {}
    for f in indice.tracked():
        if f.endswith(".js") and f.startswith("mzlab/web/") and "/vendor/" not in f and f != "mzlab/web/esperimenti.js":
            n = sum(len(rx.findall(l)) for l in (indice.ROOT / f).read_text(encoding="utf-8", errors="replace").split("\n") if not l.lstrip().startswith("//"))
            if n:
                out[f] = n
    return out


def rules_experiments(update: bool = False) -> list[str]:
    """The comparisons with the experiment names outside esperimenti.js can only go down, file by file (base: tools/esperimenti_base.json)."""
    now = comparisons_experiments()
    base = json.loads(ESP_BASE.read_text(encoding="utf-8")) if ESP_BASE.exists() else dict(now)
    bad = [f"comparisons with an experiment name grew in {f}: {n} (base {base.get(f, 0)}); read it from ESP in esperimenti.js" for f, n in sorted(now.items()) if n > base.get(f, 0)]
    if update and not bad:
        ESP_BASE.write_text(json.dumps({f: min(n, base.get(f, n)) for f, n in now.items()}, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    return bad


FRAME_BASE = indice.ROOT / "tools" / "frame_base.json"
def calls_frame() -> dict[str, int]:
    """Per file of mzlab/web: direct uses of requestAnimationFrame / cancelAnimationFrame / new ResizeObserver (frame.js owns them)."""
    import re
    rx = re.compile(r"\b(?:requestAnimationFrame|cancelAnimationFrame)\(|new ResizeObserver\(")
    out = {}
    for f in indice.tracked():
        if f.endswith(".js") and f.startswith("mzlab/web/") and "/vendor/" not in f and f != "mzlab/web/frame.js":
            n = sum(len(rx.findall(l)) for l in (indice.ROOT / f).read_text(encoding="utf-8", errors="replace").split("\n") if not l.lstrip().startswith("//"))
            if n:
                out[f] = n
    return out


def rules_frame(update: bool = False) -> list[str]:
    """Direct frame-clock calls outside frame.js can only go down, file by file (base: tools/frame_base.json)."""
    now = calls_frame()
    base = json.loads(FRAME_BASE.read_text(encoding="utf-8")) if FRAME_BASE.exists() else dict(now)
    bad = [f"direct requestAnimationFrame/ResizeObserver calls grew in {f}: {n} (base {base.get(f, 0)}); use FRAME in frame.js" for f, n in sorted(now.items()) if n > base.get(f, 0)]
    if update and not bad:
        FRAME_BASE.write_text(json.dumps({f: min(n, base.get(f, n)) for f, n in now.items()}, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    return bad


EXPECTED_BASE = indice.ROOT / "tools" / "attese_base.json"
def fixed_expectations() -> dict[str, int]:
    """Per e2e script of tests_e2e/: fixed pauses (wait_for_timeout / time.sleep); wait on the STATE instead (wait_for_js() in lib.py)."""
    import re
    rx = re.compile(r"\bwait_for_timeout\(|\btime\.sleep\(")
    out = {}
    for f in indice.tracked():
        if f.startswith("tests_e2e/") and f.endswith(".py"):
            n = sum(len(rx.findall(l)) for l in (indice.ROOT / f).read_text(encoding="utf-8", errors="replace").split("\n") if not l.lstrip().startswith("#"))
            if n:
                out[f] = n
    return out


def rules_expected(update: bool = False) -> list[str]:
    """Fixed pauses in the e2e scripts can only go down, file by file; a new script cannot have any (base: tools/attese_base.json)."""
    now = fixed_expectations()
    base = json.loads(EXPECTED_BASE.read_text(encoding="utf-8")) if EXPECTED_BASE.exists() else dict(now)
    bad = [f"fixed pauses grew in {f}: {n} (base {base.get(f, 0)}); wait on the state with wait_for_js() in tests_e2e/lib.py" for f, n in sorted(now.items()) if n > base.get(f, 0)]
    if update and not bad:
        EXPECTED_BASE.write_text(json.dumps({f: min(n, base.get(f, n)) for f, n in now.items()}, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    return bad


def main() -> int:
    now = misura()
    base = json.loads(BASE.read_text(encoding="utf-8")) if BASE.exists() else {}
    # a limit that is not in the base file yet starts from the current state (--update writes it)
    base = {kind: base[kind] if kind in base else dict(now[kind]) for kind in KINDS}
    bad = peggiori(now, base) + static_rules() + rules_state() + rules_layout() + rules_experiments("--update" in sys.argv) + rules_frame("--update" in sys.argv) + rules_expected("--update" in sys.argv) + safari_api.controlla() + html_safe.peggiori(html_safe.misura(), json.loads(html_safe.BASE.read_text(encoding="utf-8")) if html_safe.BASE.exists() else {})
    if "--update" in sys.argv:
        if bad and BASE.exists():
            print("refusing to update the base, it would get worse:\n  " + "\n  ".join(bad))
            return 1
        # only shrink: keep the smaller of base and now, drop the entries that are no longer over the limit
        new = {kind: {k: min(v, base.get(kind, {}).get(k, v)) for k, v in now[kind].items()} for kind in now}
        BASE.write_text(json.dumps(new, indent=1, sort_keys=True, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"base written: {len(new['file'])} files over {MAX_FILE} lines, {len(new['funzioni'])} functions over {MAX_FUNC}, "
              f"{len(new['doc_righe'])} documents with lines over {MAX_DOC_LINE} characters, {len(new['doc_kb'])} documents over 25 KB")
        return 0
    print(f"WARN {len(now['file'])} files over {MAX_FILE} lines, {len(now['funzioni'])} functions over {MAX_FUNC} lines "
          f"(base: {len(base['file'])} / {len(base['funzioni'])}); documents: {len(now['doc_righe'])} with lines over "
          f"{MAX_DOC_LINE} characters, {len(now['doc_kb'])} over 25 KB")
    tol = tollerati(now, base)
    for w in tol:
        print("WARN over the limit, within 5%: " + w)
    if tol and os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as fh:
            fh.write("### Size limits: over the limit by less than 5% (warning only)\n" + "".join(f"- {w}\n" for w in tol))
    for w in neighbors() + neighbor_tolerance(now, base) + hot_neighbors(caldi()):
        print("WARN near the limit: " + w)
    if "--list" in sys.argv:
        for kind in KINDS:
            for k, v in sorted(now[kind].items(), key=lambda kv: -kv[1]):
                print(f"  {v:5d}  {k}")
    for b in bad:
        print("FAIL " + b)
    shrunk = [k for kind in KINDS for k in base[kind] if k not in now[kind]]
    if shrunk and not bad:
        print(f"note: {len(shrunk)} entries of the base are now under the limit: run python3 tools/controlla.py --update to narrow it")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
