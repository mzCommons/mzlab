#!/usr/bin/env python3
"""Notes and file names of the rolling pre-release `app-prebuilt` (app-main.yml): the commit and the dates on top, then the steps of docs/download-app.md.
The one place that names the files, so the workflow and the notes cannot drift apart.

    python3 tools/note_app_main.py --repo mzCommons/mzlab --sha <40 hex> --commit-date 2026-11-26 --built 2026-11-26T10:00Z > NOTES.md
    python3 tools/note_app_main.py --names     # one "<artifact>|<glob>|<final name>" per line, for the workflow
    python3 tools/note_app_main.py --build-json --sha <40 hex> --commit-date 2026-11-26   # the tiny asset BUILD_ASSET (the app's opt-in build notice)
    python3 tools/note_app_main.py --plan --event schedule --head <sha> --last <published sha|none>   # prints build=true|false
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TAG = "app-prebuilt"
TITLE = "mzLab app built from main (NOT a release)"

# (artifact of desktop.yml, glob inside it, name attached to the pre-release); fixed names without a version, so a link never changes
FILES = [
    ("mzlab-desktop-macOS", "*.dmg", "mzLab-latest-Mac.dmg"),
    ("mzlab-desktop-Windows", "*.exe", "mzLab-latest-Windows.exe"),
    ("mzlab-desktop-Windows-arm64", "*.exe", "mzLab-latest-Windows-ARM64.exe"),
    ("mzlab-desktop-Linux", "*.AppImage", "mzLab-latest-Linux.AppImage"),
    ("mzlab-desktop-Linux", "*.deb", "mzLab-latest-Linux.deb"),
]

# Tiny asset with the commit of the build, read by the installed app's opt-in notice (crates/mzlab-desktop/src/release.rs, BUILD_API)
BUILD_ASSET = "mzLab-latest-build.json"

# What the app is built from: a scheduled or tag run with none of these changed since the published commit builds nothing
APP_PATHS = re.compile(
    r"^(crates/|mzlab/web/|Cargo\.(toml|lock)$|rust-toolchain\.toml$|tools/(build_site|prepara_sito|note_app_main)\.py$"
    r"|docs/download-app\.md$|\.github/workflows/(app-main|desktop)\.yml$)"
)


def changed(last: str, head: str) -> list[str] | None:
    """Paths changed from `last` to `head`, or None when git cannot tell (unknown or missing commit)."""
    r = subprocess.run(["git", "diff", "--no-renames", "--name-only", last, head], capture_output=True, text=True, cwd=ROOT)
    return r.stdout.splitlines() if r.returncode == 0 else None


def plan(event: str, head: str, last: str, diff=changed) -> tuple[bool, str]:
    """(build?, why). By hand always builds; otherwise only when an app path changed since the published build. Any doubt builds."""
    if event == "workflow_dispatch":
        return True, "started by hand"
    if not re.fullmatch(r"[0-9a-f]{40}", last):
        return True, "no published build to compare with"
    if last == head:
        return False, "the published build is this commit"
    files = diff(last, head)
    if files is None:
        return True, "git cannot compare with the published commit"
    hit = [f for f in files if APP_PATHS.match(f)]
    return (True, f"{len(hit)} app file(s) changed, e.g. {hit[0]}") if hit else (False, f"{len(files)} file(s) changed, none the app is built from")


def build_json(sha: str, commit_date: str) -> str:
    """`{"commit": 40 hex, "date": YYYY-MM-DD}`; nothing else, so the app never reads more than it needs."""
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError(f"not a full commit: {sha!r}")
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", commit_date):
        raise ValueError(f"not a date: {commit_date!r}")
    return json.dumps({"commit": sha, "date": commit_date}) + "\n"


def steps() -> str:
    """The sections of docs/download-app.md from the first `##` heading to the maintainers' one (the intro is the notes' own table)."""
    t = (ROOT / "docs" / "download-app.md").read_text(encoding="utf-8")
    return ("## " + t.split("\n## ", 1)[1]).split("## For maintainers")[0].strip()


def notes(repo: str, sha: str, commit_date: str, built: str) -> str:
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError(f"not a full commit: {sha!r}")
    base = f"https://github.com/{repo}/releases/download/{TAG}/"
    link = lambda n: f"[{n}]({base}{n})"  # noqa: E731
    return (
        f"**Preview build for testing.** For a first installation, choose the [latest stable release](https://github.com/{repo}/releases/latest). "
        "This preview is built from `main` up to three times a day when the app changes. Each build replaces the files below.\n\n"
        f"- Commit: [`{sha[:12]}`](https://github.com/{repo}/commit/{sha}) (`{sha}`)\n"
        f"- Commit date: {commit_date}\n"
        f"- Built: {built}\n"
        "- Unsigned and not notarised: see the steps below. The same commit and date are in the app's About box (the i button in the header).\n\n"
        "| Your computer | Download |\n|---|---|\n"
        f"| Mac, Apple silicon and Intel | {link(FILES[0][2])} |\n"
        f"| Windows 10 or 11, Intel or AMD | {link(FILES[1][2])} |\n"
        f"| Windows 11 on ARM | {link(FILES[2][2])} |\n"
        f"| Linux, Intel or AMD (x86_64) | {link(FILES[3][2])} · {link(FILES[4][2])} |\n\n"
        f"Checksums: {link('SHA256SUMS')}. Command line for agents (Linux): the pre-release "
        f"[`cli-prebuilt`](https://github.com/{repo}/releases/tag/cli-prebuilt), built by its own workflow.\n\n"
        + steps() + "\n"
    )


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--names", action="store_true")
    p.add_argument("--build-asset", action="store_true", help="print the fixed name of the build asset")
    p.add_argument("--build-json", action="store_true", help="print the build asset for --sha and --commit-date")
    p.add_argument("--plan", action="store_true", help="print build=true|false for --event, --head and --last (stdout), the reason on stderr")
    p.add_argument("--event")
    p.add_argument("--head")
    p.add_argument("--last", default="none")
    p.add_argument("--repo")
    p.add_argument("--sha")
    p.add_argument("--commit-date", default="unknown")
    p.add_argument("--built", default="unknown")
    a = p.parse_args(argv)
    if a.names:
        print("\n".join("|".join(f) for f in FILES))
        return 0
    if a.plan:
        if not (a.event and a.head and re.fullmatch(r"[0-9a-f]{40}", a.head)):
            print("error: --plan needs --event and a full --head commit", file=sys.stderr)
            return 2
        build, why = plan(a.event, a.head, a.last)
        print(f"build={'true' if build else 'false'}")
        print(f"plan: {'build' if build else 'skip'} ({why})", file=sys.stderr)
        return 0
    if a.build_asset:
        print(BUILD_ASSET)
        return 0
    if a.build_json:
        try:
            sys.stdout.write(build_json(a.sha or "", a.commit_date))
        except ValueError as e:
            print(f"error: {e}", file=sys.stderr)
            return 2
        return 0
    if not (a.repo and a.sha):
        p.error("--repo and --sha are required")
    try:
        sys.stdout.write(notes(a.repo, a.sha, a.commit_date, a.built))
    except ValueError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
