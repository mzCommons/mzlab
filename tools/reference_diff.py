#!/usr/bin/env python3
"""Read-only report of what a change does to the scientific references: expected answers, tolerances, excluded tests.

    python3 tools/reference_diff.py [BASE [HEAD]] [--json] [--body FILE|-] [--scope GLOB ...] [--report-only]

BASE defaults to `origin/main`, HEAD to `HEAD`; the diff is `BASE...HEAD` (the merge base), as a PR shows it. The tool
only reads git objects as text: it never checks out, imports or runs code from the revision it reads, so it is safe to
point at an untrusted PR head. It reads no label and has no waiver option: a change to scientific evidence is reported
every time, and a person reviews it (docs/agenti/reference-diff.md). Standard library only.

Exit codes: 0 nothing sensitive, 3 sensitive changes found (the report lists them), 2 usage or git error.
`--report-only` turns 3 into 0. Data goes to stdout; errors go to stderr."""
import argparse
import difflib
import fnmatch
import json
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FORMAT = "reference-diff/1"
EXIT_FOUND, EXIT_ERROR = 3, 2

# Versioned references: expected answers that a test compares a result with.
SCOPE = (
    "tests/golden/*", "tests_e2e/fixtures/*", "crates/*/tests/data/*",
    "tools/*_reference.py", "tools/golden.py", "tools/external_reference.json",
)
# Inside the scope but not scientific evidence: the text a command prints.
NOT_EVIDENCE = ("crates/*/tests/data/help/*",)
# Where a test is excluded or a tolerance is set.
TEST_AREAS = ("tests/*", "tests_e2e/*", "crates/*/tests/*", "tools/skip_ammessi.txt", "pyproject.toml")
# The guard itself: a change here weakens or replaces the check, so it is always reported.
GUARD = (
    "tools/reference_diff.py", "tests/test_reference_diff.py", "docs/agenti/reference-diff.md",
    "tools/pr_reference_review.py", "tests/test_pr_reference_review.py",
    "tests/test_importorskip_guard.py", "tests/test_verifica_skip.py", "tools/skip_ammessi.txt",
    ".github/workflows/*", ".github/CODEOWNERS",
)
SENSITIVE = {"changed_value", "deleted", "renamed_changed", "relaxed_tolerance", "computed_threshold",
             "new_exclusion", "removed_test", "guard_changed"}
REQUIRED_FIELDS = ("Rationale", "Independent reference")
MIN_FIELD_CHARS = 12
MAX_BLOB = 5_000_000
MAX_LISTED = 20
TOL_WORDS = {"tol", "tolerance", "tolerances", "eps", "epsilon", "ppm", "rtol", "atol", "threshold", "thresholds",
             "margin", "slack", "limit"}
NUM = r"-?\d[\d_]*(?:\.\d+)?(?:[eE][-+]?\d+)?"
ASSIGN = re.compile(r"""(?P<name>[A-Za-z_][\w.]*)(?:\s*:\s*[\w\[\], .|]+)?\s*=(?!=)\s*(?P<rhs>.*)""")
KEYED = re.compile(r"""["']?(?P<name>[A-Za-z_][\w.]*)["']?\s*:\s*(?P<rhs>[^,}]*)""")
DECL = re.compile(r"^(?:pub(?:\([a-z]+\))?\s+)?(?:const|static|let(?:\s+mut)?)\s+")
LITERAL = re.compile(
    rf"""["']?(?P<name>[A-Za-z_][\w.]*)["']?(?:\s*:\s*[A-Za-z_][\w\[\], .|]*?)?\s*[:=](?!=)\s*(?P<num>{NUM})(?:_?[fiu]\d+)?"""
    r"""(?=\s*(?:[,;)}\]]|#|//|$))""")
KWARG = re.compile(rf"\b(rel|abs|rtol|atol|rel_tol|abs_tol)\s*=\s*({NUM})")
ABSLT = re.compile(rf"\.abs\(\)\s*<=?\s*({NUM})")
EXCLUDE = re.compile(
    r"pytest\.mark\.(?:skip|skipif|xfail)|pytest\.skip\(|importorskip|@unittest\.skip|#\[ignore|--deselect|--ignore"
    r"|collect_ignore|\bxfail\b|\bpytest\.xfail\b")
TEST_DEF = re.compile(r"^\s*(?:def test_\w+|#\[test\]|#\[tokio::test\])")
LIMITATIONS = (
    "A threshold that the code computes (`tol = 3 * sigma`) is listed as `computed_threshold` but not evaluated: "
    "the report cannot say whether it grew.",
    "A tolerance is found by name (tol, eps, ppm, threshold, rel=, abs=, `.abs() <`); one under another name is missed.",
    "The tool reads text. A binary or very large reference is reported as changed, with no values.",
    "It checks that the PR text has a Rationale and an Independent reference, not that the reference is independent: "
    "a person reviews that on the current head.",
)


class GitError(Exception):
    pass


def git(repo, *args, raw=False):
    r = subprocess.run(["git", "-c", "core.quotepath=off", "-C", str(repo), *args], capture_output=True)
    if r.returncode:
        raise GitError(r.stderr.decode("utf-8", "replace").strip() or f"git {args[0]} failed")
    return r.stdout if raw else r.stdout.decode("utf-8", "replace")


def match(path, patterns):
    return any(fnmatch.fnmatch(path, p) for p in patterns)


def read_blob(repo, rev, path):
    """The text of `path` at `rev`, or None when it is absent, too big or not UTF-8. A blob that is listed but cannot be read
    (a failed fetch in a partial clone) is an error: the report must not miss a change in silence."""
    try:
        data = git(repo, "cat-file", "blob", f"{rev}:{path}", raw=True)
        return data.decode("utf-8") if len(data) <= MAX_BLOB else None
    except UnicodeDecodeError:
        return None
    except GitError:
        if " blob " in git(repo, "ls-tree", rev, "--", f":(literal){path}"):
            raise
        return None


def is_tol_name(name):
    return bool(TOL_WORDS & set(re.split(r"[_.\W]+", name.lower())))


def to_float(s):
    try:
        return float(s.replace("_", ""))
    except ValueError:
        return None


def tolerances(text):
    """{name: [values]} and [(name, expression)] for the tolerance-like settings in `text`: literal and computed."""
    found, computed = {}, []
    for line in text.splitlines():
        s = line.strip()
        if not s or s.startswith(("#", "//")):
            continue
        s = DECL.sub("", s)
        for m in LITERAL.finditer(s):
            v = to_float(m.group("num"))
            if v is not None and is_tol_name(m.group("name")):
                found.setdefault(m.group("name"), []).append(v)
        for m in KWARG.finditer(s):
            v = to_float(m.group(2))
            if v is not None and re.search(r"approx|isclose|allclose|\bassert", s):
                found.setdefault("approx." + m.group(1), []).append(v)
        for m in ABSLT.finditer(s):
            v = to_float(m.group(1))
            if v is not None:
                found.setdefault("abs_diff_lt", []).append(v)
        m = ASSIGN.match(s) or KEYED.match(s)
        if m and is_tol_name(m.group("name")):
            rhs = re.split(r"\s+#|\s+//", m.group("rhs"))[0].strip().rstrip(",;").strip()
            if rhs and not rhs.startswith(("{", "[")) and not re.fullmatch(rf"{NUM}(?:_?[fiu]\d+)?", rhs):
                computed.append((m.group("name"), rhs[:80]))
    return found, computed


def flatten(obj, key=""):
    if isinstance(obj, dict):
        for k, v in obj.items():
            yield from flatten(v, f"{key}.{k}" if key else str(k))
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            yield from flatten(v, f"{key}[{i}]")
    else:
        yield key, obj


def short(v):
    s = json.dumps(v) if not isinstance(v, str) else v
    return s if len(s) <= 80 else s[:77] + "..."


def value_changes(old, new, path):
    """What differs between two versions of one reference file: [{key, before, after, rel}], total count."""
    out = []
    if path.endswith(".json"):
        try:
            a, b = dict(flatten(json.loads(old))), dict(flatten(json.loads(new)))
        except ValueError:
            a = b = None
        if a is not None:
            for k in list(a) + [k for k in b if k not in a]:
                if k in a and k in b and a[k] == b[k] and type(a[k]) is type(b[k]):
                    continue
                ch = {"key": k, "before": a.get(k, "<absent>"), "after": b.get(k, "<absent>")}
                x, y = a.get(k), b.get(k)
                if isinstance(x, (int, float)) and isinstance(y, (int, float)) and not isinstance(x, bool):
                    ch["rel"] = None if x == 0 else abs(y - x) / abs(x)
                out.append(ch)
            return out
    ol, nl = old.splitlines(), new.splitlines()
    if len(ol) > 5000 or len(nl) > 5000:
        gone, came = Counter(ol) - Counter(nl), Counter(nl) - Counter(ol)
        return [{"key": "line", "before": short(l), "after": "<absent>"} for l in gone] + [
            {"key": "line", "before": "<absent>", "after": short(l)} for l in came]
    for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, ol, nl, autojunk=False).get_opcodes():
        if tag == "equal":
            continue
        for n in range(max(i2 - i1, j2 - j1)):
            out.append({"key": f"line {i1 + n + 1}",
                        "before": short(ol[i1 + n]) if i1 + n < i2 else "<absent>",
                        "after": short(nl[j1 + n]) if j1 + n < j2 else "<absent>"})
    return out


def listed(changes):
    return changes[:MAX_LISTED]


def tolerance_findings(path, old, new):
    a, old_computed = tolerances(old)
    b, computed = tolerances(new)
    out = []
    for name in sorted(b):
        nv, ov = b[name], a.get(name)
        if ov is None or nv == ov:
            continue
        relaxed = max(nv) > max(ov) or (len(nv) == len(ov) and any(y > x for x, y in zip(ov, nv)))
        out.append({"kind": "relaxed_tolerance" if relaxed else "tightened_tolerance", "path": path, "name": name,
                    "before": ov, "after": nv})
    for name, rhs in computed:
        if (name, rhs) not in old_computed:
            out.append({"kind": "computed_threshold", "path": path, "name": name, "expression": rhs,
                        "note": "computed in code; not evaluated"})
    return out


def exclusion_findings(path, old, new):
    ol, nl = Counter(x.strip() for x in (old or "").splitlines()), Counter(x.strip() for x in (new or "").splitlines())
    out = []
    added = nl - ol
    for line in added:
        if path == "tools/skip_ammessi.txt":
            hit = bool(line) and not line.startswith("#")
        else:
            hit = bool(EXCLUDE.search(line)) and not line.startswith(("#", "//", '"""'))
        if hit:
            out.append({"kind": "new_exclusion", "path": path, "line": short(line)})
    gone_tests = sum(c for l, c in (ol - nl).items() if TEST_DEF.match(l))
    came_tests = sum(c for l, c in added.items() if TEST_DEF.match(l))
    if gone_tests > came_tests:
        out.append({"kind": "removed_test", "path": path, "count": gone_tests - came_tests})
    return out


def diff_files(repo, old, new):
    """[(status, old_path, new_path, similarity)] from commit OLD to commit NEW."""
    rows = []
    for line in git(repo, "diff", "--name-status", "-M50%", old, new).splitlines():
        parts = line.split("\t")
        st = parts[0][0]
        rows.append((st, parts[1], parts[-1], int(parts[0][1:] or 0) if st == "R" else 100))
    return rows


def report(repo, base="origin/main", head="HEAD", extra_scope=(), merge_base=None):
    """The findings of BASE...HEAD. `merge_base` gives the merge base when the repository is too shallow to compute it."""
    scope = SCOPE + tuple(extra_scope)
    mb = merge_base or git(repo, "merge-base", base, head).strip()
    findings = []
    for st, old_path, new_path, sim in diff_files(repo, mb, head):
        in_scope = (match(new_path, scope) or match(old_path, scope)) and not match(new_path, NOT_EVIDENCE)
        in_tests = match(new_path, TEST_AREAS) or match(old_path, TEST_AREAS)
        if match(new_path, GUARD) or match(old_path, GUARD):
            findings.append({"kind": "guard_changed", "path": new_path, "status": st})
        if not (in_scope or in_tests):
            continue
        old = read_blob(repo, mb, old_path) if st != "A" else ""
        new = read_blob(repo, head, new_path) if st != "D" else None
        if in_scope:
            if st == "A":
                findings.append({"kind": "added", "path": new_path})
            elif st == "D":
                findings.append({"kind": "deleted", "path": old_path})
            elif st == "R" and sim == 100:
                findings.append({"kind": "renamed", "path": new_path, "from": old_path})
            else:
                f = {"kind": "renamed_changed" if st == "R" else "changed_value", "path": new_path}
                if st == "R":
                    f["from"] = old_path
                if old is None or new is None:
                    f.update(count=None, changes=[], note="not text or too large: content differs, no values")
                else:
                    ch = value_changes(old, new, new_path)
                    f.update(count=len(ch), changes=listed(ch))
                    if len(ch) > MAX_LISTED:
                        f["more"] = len(ch) - MAX_LISTED
                    if not ch:
                        continue
                findings.append(f)
        if st not in "AD" and old is not None and new is not None and old != new:
            findings += tolerance_findings(new_path, old, new)
        if in_tests and (st == "D" or (old is not None and new is not None and old != new)):
            findings += exclusion_findings(new_path, old if st != "A" else "", new)
    return findings


def check_body(text, findings):
    sensitive = any(f["kind"] in SENSITIVE for f in findings)
    out = []
    for field in REQUIRED_FIELDS:
        m = re.search(rf"^\W*{field}\s*:\s*(.+)$", text or "", re.I | re.M)
        out.append({"field": field, "required": sensitive, "met": bool(m and len(m.group(1).strip()) >= MIN_FIELD_CHARS)})
    return out


def build(repo, base, head, body=None, extra_scope=(), merge_base=None):
    findings = report(repo, base, head, extra_scope, merge_base)
    counts = dict(Counter(f["kind"] for f in findings))
    sensitive = sum(n for k, n in counts.items() if k in SENSITIVE)
    return {"format": FORMAT, "base": base, "head": head, "scope": list(SCOPE + tuple(extra_scope)),
            "summary": {"findings": len(findings), "sensitive": sensitive, "by_kind": counts},
            "findings": findings, "requirements": check_body(body, findings) if body is not None else None,
            "limitations": list(LIMITATIONS)}


def text(rep):
    s = rep["summary"]
    lines = [f"Reference changes {rep['base']}...{rep['head']}: {s['sensitive']} sensitive, {s['findings']} in all"]
    for f in rep["findings"]:
        mark = "!" if f["kind"] in SENSITIVE else "-"
        extra = f" (from {f['from']})" if "from" in f else ""
        lines.append(f"{mark} {f['kind']}: {f['path']}{extra}")
        if "name" in f:
            lines.append(f"    {f['name']}: {f.get('before', f.get('expression'))} -> {f.get('after', '(computed)')}")
        if "line" in f:
            lines.append(f"    + {f['line']}")
        for c in f.get("changes", []):
            rel = f"  (rel {c['rel']:.3g})" if c.get("rel") is not None else ""
            lines.append(f"    {c['key']}: {c['before']} -> {c['after']}{rel}")
        if f.get("more"):
            lines.append(f"    ... {f['more']} more")
        if f.get("note"):
            lines.append(f"    {f['note']}")
    if rep["requirements"]:
        for r in rep["requirements"]:
            lines.append(f"{'ok' if r['met'] or not r['required'] else 'MISSING'} PR text field: {r['field']}")
    elif s["sensitive"]:
        lines.append("PR text not checked: pass --body FILE")
    if s["sensitive"]:
        lines += ["Limits:"] + [f"  {l}" for l in rep["limitations"]]
    return "\n".join(lines)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("base", nargs="?", default="origin/main")
    ap.add_argument("head", nargs="?", default="HEAD")
    ap.add_argument("--json", action="store_true", help="the report as one JSON object (format reference-diff/1)")
    ap.add_argument("--body", help="PR text file (or - for stdin): checks the Rationale and Independent reference lines")
    ap.add_argument("--scope", action="append", default=[], help="extra path glob to treat as a reference")
    ap.add_argument("--repo", default=str(ROOT), help="repository to read (default: this one)")
    ap.add_argument("--report-only", action="store_true", help="exit 0 even when sensitive changes are found")
    a = ap.parse_args(argv)
    try:
        body = None
        if a.body:
            body = sys.stdin.read() if a.body == "-" else Path(a.body).read_text(encoding="utf-8")
        rep = build(a.repo, a.base, a.head, body, a.scope)
    except (GitError, OSError) as e:
        print(f"reference_diff: {e}", file=sys.stderr)
        return EXIT_ERROR
    print(json.dumps(rep, indent=1) if a.json else text(rep))
    return EXIT_FOUND if rep["summary"]["sensitive"] and not a.report_only else 0


if __name__ == "__main__":
    sys.exit(main())
