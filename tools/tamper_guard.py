"""Report when a PR weakens a test instead of fixing the code (TEST-TAMPER-GUARD, #6087).
It reads the changed files of one PR and flags: an edit to a ground-truth file, a raised numeric tolerance in a test,
and a new `#[ignore]`, `pytest.mark.skip`, `eslint-disable` or `# type: ignore`. The label `approved-truth-change` clears it.
Report mode: warnings and a summary, exit 0. `--strict` exits 1 when something is flagged and the label is missing.
    python3 tools/tamper_guard.py --repo mzCommons/mzlab --pr 123      (needs an authenticated gh)
    python3 tools/tamper_guard.py --base origin/main                   (local diff of HEAD against a ref)"""
import argparse
import json
import os
import re
import subprocess
import sys

LABEL = "approved-truth-change"
# Files whose content is the expected answer. Changing one needs a person to say so (the label).
TRUTH_PREFIXES = ("tests/golden/",)
TRUTH_NAME = re.compile(r"(gold|truth|attesi|expected|oracle|verita)", re.I)
CODE = (".rs", ".py", ".js", ".mjs", ".cjs", ".ts")
SUPPRESS = re.compile(
    r"#\[ignore\b|pytest\.mark\.(skip|skipif|xfail)\b|\beslint-disable\b|#\s*type:\s*ignore\b|@ts-ignore\b|@ts-expect-error\b"
)
TOLERANCE = re.compile(r"tol|eps|delta|approx|\brel\s*=|\babs\s*=|margin|max_?diff", re.I)
NUMBER = re.compile(r"(?<![\w.])\d+(?:\.\d+)?(?:[eE][+-]?\d+)?(?![\w.])")
# This tool and its test quote the patterns on purpose.
SELF = ("tools/tamper_guard.py", "tests/test_tamper_guard.py")
HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@")


def is_truth(path):
    if path.startswith(TRUTH_PREFIXES):
        return True
    return path.startswith("tests/data/") and bool(TRUTH_NAME.search(path.rsplit("/", 1)[-1]))


def is_test(path):
    name = path.rsplit("/", 1)[-1]
    return (path.startswith(("tests/", "tests_e2e/")) or "/tests/" in path or name.endswith(("_tests.rs", "_test.py", ".test.js"))
            or name == "tests.rs")


def hunks(patch):
    """[(new start line, [removed lines], [(new line number, added line)])] from the patch of one file."""
    out, cur, new_no = [], None, 0
    for raw in (patch or "").splitlines():
        m = HUNK.match(raw)
        if m:
            cur = (int(m.group(1)), [], [])
            out.append(cur)
            new_no = int(m.group(1))
        elif cur is None or raw.startswith("\\"):
            continue
        elif raw.startswith("+"):
            cur[2].append((new_no, raw[1:]))
            new_no += 1
        elif raw.startswith("-"):
            cur[1].append(raw[1:])
        else:
            new_no += 1
    return out


def numbers(text):
    return [float(n) for n in NUMBER.findall(text)]


def skeleton(text):
    return re.sub(r"\s+", " ", NUMBER.sub("#", text)).strip()


def raised_tolerance(removed, added):
    """True when `added` is a removed line with a bigger number, on a line that names a tolerance."""
    if not TOLERANCE.search(added):
        return False
    want = skeleton(added)
    for old in removed:
        if skeleton(old) == want:
            a, b = numbers(old), numbers(added)
            if len(a) == len(b) and any(y > x for x, y in zip(a, b)):
                return True
    return False


def scan_file(path, status, patch):
    """Findings for one changed file: dicts with kind, file, line (0 when not a line) and text."""
    found = []
    if is_truth(path) and status != "added":
        found.append({"kind": "truth", "file": path, "line": 0, "text": f"ground-truth file {status}"})
    if path in SELF:
        return found
    for _start, removed, added in hunks(patch):
        for no, line in added:
            if path.endswith(CODE) and SUPPRESS.search(line):
                found.append({"kind": "suppress", "file": path, "line": no, "text": line.strip()[:120]})
            elif is_test(path) and raised_tolerance(removed, line):
                found.append({"kind": "tolerance", "file": path, "line": no, "text": line.strip()[:120]})
    return found


def scan(files):
    """`files` is a list of {filename, status, patch} (the shape of the GitHub pulls/files answer)."""
    found = []
    for f in files:
        found += scan_file(f["filename"], f.get("status", "modified"), f.get("patch", ""))
    return found


def parse_diff(text):
    """A unified `git diff` as the same list of files that GitHub gives."""
    files, cur = [], None
    for raw in text.splitlines():
        if raw.startswith("diff --git "):
            cur = {"filename": raw.rsplit(" b/", 1)[-1], "status": "modified", "patch": ""}
            files.append(cur)
        elif cur is None:
            continue
        elif raw.startswith("new file mode"):
            cur["status"] = "added"
        elif raw.startswith("deleted file mode"):
            cur["status"] = "removed"
        elif raw.startswith(("@@", "+", "-", " ", "\\")) and not raw.startswith(("+++", "---")):
            cur["patch"] += raw + "\n"
    return files


def pr_files(repo, number):
    files, page = [], 1
    while True:  # one page at a time: --paginate can stop silently
        out = subprocess.run(["gh", "api", f"repos/{repo}/pulls/{number}/files?per_page=100&page={page}"],
                             capture_output=True, text=True, check=True).stdout
        chunk = json.loads(out)
        files += chunk
        if len(chunk) < 100:
            return files
        page += 1


WHY = {
    "truth": "a ground-truth file changed",
    "tolerance": "a numeric tolerance in a test went up",
    "suppress": "a skip, ignore or lint/type suppression was added",
}


def message(f):
    where = f"{f['file']}:{f['line']}" if f["line"] else f["file"]
    return f"{where}: {WHY[f['kind']]} ({f['text']})"


def escape(text):
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def report(found, labels, strict=False, annotate=False, limit=20):
    """Prints the report; returns the exit code."""
    approved = LABEL in labels
    if not found:
        print("Test tamper guard: nothing flagged.")
        return 0
    print(f"Test tamper guard: {len(found)} item(s) flagged" + (f", cleared by the label `{LABEL}`." if approved else "."))
    for f in found:
        print(f"- {message(f)}")
    if not approved:
        print(f"\nIf each change is intended, a person adds the label `{LABEL}` to the PR. "
              "Otherwise fix the code, not the test (AGENTS.md: never skip, disable or quarantine a test).")
    if annotate and not approved:
        for f in found[:limit]:
            line = f",line={f['line']}" if f["line"] else ""
            print(f"::warning file={escape(f['file'])}{line},title=Test tamper guard::{escape(WHY[f['kind']])}", file=sys.stderr)
    return 1 if strict and not approved else 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--repo", help="owner/name for --pr")
    ap.add_argument("--pr", type=int)
    ap.add_argument("--base", help="git ref to diff HEAD against")
    ap.add_argument("--labels", default=os.environ.get("PR_LABELS", ""), help="comma-separated PR labels (or env PR_LABELS)")
    ap.add_argument("--strict", action="store_true", help="exit 1 when flagged and not approved")
    ap.add_argument("--annotate", action="store_true", help="also print GitHub warning annotations on stderr")
    a = ap.parse_args(argv)
    if a.pr and a.repo:
        files = pr_files(a.repo, a.pr)
    elif a.base:
        diff = subprocess.run(["git", "diff", "--no-color", f"{a.base}...HEAD"], capture_output=True, text=True, check=True).stdout
        files = parse_diff(diff)
    else:
        ap.error("give --repo and --pr, or --base")
    labels = {x.strip() for x in a.labels.split(",") if x.strip()}
    return report(scan(files), labels, a.strict, a.annotate)


if __name__ == "__main__":
    sys.exit(main())
