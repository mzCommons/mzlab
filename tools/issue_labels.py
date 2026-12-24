#!/usr/bin/env python3
"""The labels the issue forms apply (.github/ISSUE_TEMPLATE/*.yml): one list, so a form never names a label the repository lacks.
Default: print the list as JSON. `--apply` creates each missing label with `gh api` REST; existing labels and others are left alone.
tests/test_issue_forms.py checks that every label of a form is here."""
import argparse
import json
import subprocess
import sys

REPO = "mzCommons/mzlab"
LABELS = {
    "bug": ("d73a4a", "Something does not work"),
    "question": ("d876e3", "A question on how to use mzLab"),
    "suggestion": ("a2eeef", "An idea to improve mzLab"),
    "file-offer": ("0e8a16", "Someone offers an instrument file (never attached to the issue)"),
    "trial": ("0e8a16", "A report from the one-page trial for QTRAP labs"),
    "new-instrument": ("1d76db", "A file from an instrument or format mzLab has not read before"),
    "reader-wrong": ("b60205", "mzLab opens the file but a value differs from the instrument software"),
    "from-form": ("c5def5", "Sent from the no-account report form of the site or app"),
    "triaged": ("0e8a16", "Examined: verdict comment written, queue row if needed (docs/agenti/triage.md)"),
}


def apply(repo: str) -> int:
    have = set(json.loads(subprocess.run(["gh", "api", f"repos/{repo}/labels?per_page=100", "--jq", "[.[].name]"],
                                         capture_output=True, text=True, check=True).stdout))
    for name, (color, desc) in LABELS.items():
        if name in have:
            print(f"kept {name}", file=sys.stderr)
            continue
        cmd = ["gh", "api", "-X", "POST", f"repos/{repo}/labels", "-f", f"name={name}", "-f", f"color={color}", "-f", f"description={desc}"]
        r = subprocess.run(cmd, capture_output=True, text=True)
        print(f"created {name}" if r.returncode == 0 else f"failed {name}: {r.stderr.strip()}", file=sys.stderr)
        if r.returncode:
            return 1
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--apply", action="store_true", help="create the missing labels on GitHub")
    ap.add_argument("--repo", default=REPO, help=f"owner/name (default {REPO})")
    a = ap.parse_args()
    if a.apply:
        return apply(a.repo)
    print(json.dumps({k: {"color": c, "description": d} for k, (c, d) in LABELS.items()}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
