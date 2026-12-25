#!/usr/bin/env python3
"""Notes and file names of the rolling pre-release `app-prebuilt` (app-main.yml): the commit and the dates on top, then the steps of DOWNLOAD.md.
The one place that names the files, so the workflow and the notes cannot drift apart.

    python3 tools/note_app_main.py --repo mzCommons/mzlab --sha <40 hex> --commit-date 2026-11-26 --built 2026-11-26T10:00Z > NOTES.md
    python3 tools/note_app_main.py --names     # one "<artifact>|<glob>|<final name>" per line, for the workflow
    python3 tools/note_app_main.py --build-json --sha <40 hex> --commit-date 2026-11-26   # the tiny asset BUILD_ASSET (the app's opt-in build notice)
    python3 tools/note_app_main.py --stamp       # numbers the build of the checked out commit in tauri.conf.json (desktop.yml), and prints the number
    python3 tools/note_app_main.py --build-version             # the same number, only printed
    python3 tools/note_app_main.py --plan --event schedule --head <sha> --last <published sha|none>   # prints build=true|false
"""
from __future__ import annotations

import argparse
import datetime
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
# Read only by the app that installs a build by itself (selfupdate_channel.rs), with UPDATE_ASSET as their list: not in the table of the notes
UPDATE_FILES = [
    ("mzlab-desktop-macOS", "*-aarch64.app.tar.gz", "mzLab-latest-Mac-aarch64.app.tar.gz"),
    ("mzlab-desktop-macOS", "*-x86_64.app.tar.gz", "mzLab-latest-Mac-x86_64.app.tar.gz"),
    ("mzlab-desktop-Windows", "mzlab-portable.zip", "mzLab-latest-Windows-portable.zip"),
]
UPDATE_ASSET = "mzLab-latest-update.json"
# key of tools/updater_manifest.py -> file of the pre-release
UPDATE_NAMES = {
    "mac_update_arm": UPDATE_FILES[0][2], "mac_update_intel": UPDATE_FILES[1][2], "windows": FILES[1][2], "windows_arm": FILES[2][2], "appimage": FILES[3][2],
    "deb": FILES[4][2], "windows_portable": UPDATE_FILES[2][2],
}
CONF = "crates/mzlab-desktop/tauri.conf.json"

# Tiny asset with the commit of the build, read by the installed app's opt-in notice (crates/mzlab-desktop/src/release.rs, BUILD_API)
BUILD_ASSET = "mzLab-latest-build.json"

# What the app is built from: a scheduled or tag run with none of these changed since the published commit builds nothing
APP_PATHS = re.compile(
    r"^(crates/|mzlab/web/|Cargo\.(toml|lock)$|rust-toolchain\.toml$|tools/(build_site|prepara_sito|note_app_main)\.py$"
    r"|DOWNLOAD\.md$|\.github/workflows/(app-main|desktop)\.yml$)"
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


def build_version(code: str, commit_time: int) -> str:
    """The number of a build of main: the patch after the version in the code, `-main.`, the time of the commit (UTC). So a build is newer than the release it
    follows and than the builds before it, and older than the next release (crates/mzlab-desktop/src/selfupdate_channel.rs)."""
    m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", code)
    if not m:
        raise ValueError(f"not X.Y.Z: {code!r}")
    at = datetime.datetime.fromtimestamp(commit_time, datetime.timezone.utc)
    return f"{m[1]}.{m[2]}.{int(m[3]) + 1}-main.{at:%Y%m%d%H%M}"


def numbered(root: Path = ROOT) -> tuple[str, str]:
    """(text of tauri.conf.json with the number of this build, the number), for the commit checked out in `root`."""
    text = (root / CONF).read_text(encoding="utf-8")
    code = json.loads(text)["version"]
    ct = subprocess.run(["git", "show", "-s", "--format=%ct", "HEAD"], capture_output=True, text=True, check=True, cwd=root).stdout
    v = build_version(code, int(ct))
    out = text.replace(f'"version": "{code}"', f'"version": "{v}"', 1)
    if json.loads(out)["version"] != v:
        raise ValueError(f"{CONF}: the version is not where it was")
    return out, v


def steps() -> str:
    """The sections of DOWNLOAD.md from "Check the download" up to "Source and license" (the notes have their own file table)."""
    t = (ROOT / "DOWNLOAD.md").read_text(encoding="utf-8")
    return t[t.index("## Check the download") : t.index("## Source and license")].strip()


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
    p.add_argument("--build-version", action="store_true", help="print the number of the build of the checked out commit")
    p.add_argument("--stamp", action="store_true", help="write that number in tauri.conf.json as well")
    p.add_argument("--update-asset", action="store_true", help="print the fixed name of the list that the app installs from")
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
        print("\n".join("|".join(f) for f in FILES + UPDATE_FILES))
        return 0
    if a.build_version or a.stamp:
        text, version = numbered()
        if a.stamp:
            (ROOT / CONF).write_text(text, encoding="utf-8")
        print(version)
        return 0
    if a.update_asset:
        print(UPDATE_ASSET)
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
