#!/usr/bin/env python3
"""latest.json of a release: what the desktop app's updater reads (tauri-plugin-updater, endpoint in crates/mzlab-desktop/tauri.conf.json)
to install a new version of itself. One entry per platform: the URL of the release file and its signature (the `.sig` made at build time with
the owner's updater key). Used by release.yml (job `bozza`) on the files already renamed in `dist/`.

    python3 tools/updater_manifest.py --tag v2.5.0 --repo mzCommons/mzlab --dist dist > dist/latest.json

    python3 tools/updater_manifest.py --build-of-main 1.2.1-main.203001020304 --repo mzCommons/mzlab --dist sigs   # the builds of main (app-main.yml), under their fixed names

Exit 0 written, 3 no signature at all (installers built without the key: no latest.json, the app keeps the notice), 1 only some signatures.
"""
from __future__ import annotations

import argparse
import datetime
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import note_app_main  # noqa: E402
from note_release import nomi  # noqa: E402

# platform keys of the updater -> the release file it installs (the macOS .app archive serves both architectures: universal binary)
PLATFORMS = {
    "darwin-aarch64": "mac_update",
    "darwin-x86_64": "mac_update",
    "windows-x86_64": "windows",
    "windows-aarch64": "windows_arm",
    "linux-x86_64": "appimage",
    # asked for by name (crates/mzlab-desktop/src/selfupdate_place.rs): a .deb install and the portable copy never take the file of the lines above
    "linux-x86_64-deb": "deb",
    "windows-x86_64-portable": "windows_portable",
}


def manifest(tag: str, repo: str, dist: Path, notes: str = "") -> dict | None:
    """The manifest of a release, or None when no file has a signature; ValueError when only some do."""
    version = tag.lstrip("v")
    return listed(version, tag, nomi(version), repo, dist, notes)


def listed(version: str, tag: str, names: dict[str, str], repo: str, dist: Path, notes: str = "") -> dict | None:
    sigs = {k: dist / (names[v] + ".sig") for k, v in PLATFORMS.items()}
    have = {k for k, p in sigs.items() if p.is_file()}
    if not have:
        return None
    if have != set(PLATFORMS):
        raise ValueError(f"signatures missing for: {', '.join(sorted(set(PLATFORMS) - have))}")
    base = f"https://github.com/{repo}/releases/download/{tag}/"
    return {
        "version": version,
        "notes": notes,
        "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {k: {"url": base + names[v], "signature": sigs[k].read_text().strip()} for k, v in PLATFORMS.items()},
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    which = ap.add_mutually_exclusive_group(required=True)
    which.add_argument("--tag")
    which.add_argument("--build-of-main", metavar="VERSION")
    ap.add_argument("--repo", required=True)
    ap.add_argument("--dist", type=Path, required=True)
    ap.add_argument("--notes", default="")
    a = ap.parse_args(argv)
    try:
        m = manifest(a.tag, a.repo, a.dist, a.notes) if a.tag else listed(a.build_of_main, note_app_main.TAG, note_app_main.UPDATE_NAMES, a.repo, a.dist, a.notes)
    except ValueError as e:
        print(f"updater_manifest: {e}", file=sys.stderr)
        return 1
    if m is None:
        print("updater_manifest: no signature in the release files (built without the updater key): no latest.json", file=sys.stderr)
        return 3
    print(json.dumps(m, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
