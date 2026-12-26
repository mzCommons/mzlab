#!/usr/bin/env python3
"""The short page of a GitHub release: what mzLab is, a download table (one row per kind of computer), the notes (tools/versione.py --note), the links to every change and to the DOI.
Also the single place that names the release files, so release.yml and the table cannot drift apart. Used by release.yml (job `bozza`).

    python3 tools/note_release.py --tag v1.0.0 --repo mzCommons/mzlab --notes NOTE.md > RELEASE_NOTES.md
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path


def nomi(version: str) -> dict[str, str]:
    """Names of the files attached to the release of `version` (X.Y.Z, no leading v)."""
    p = f"mzLab-{version}-"
    return {
        "windows": p + "Windows.exe",
        # native ARM64 build (Windows 11 on ARM); the x64 one above also runs there, emulated, only slower
        "windows_arm": p + "Windows-ARM64.exe",
        # the same program with the WebView2 runtime inside, for a PC that is never online (desktop.yml, step "Offline installer")
        "windows_offline": p + "Windows-offline.exe",
        # zip with no installer and no administrator rights, for a USB stick (docs/users/usb.md)
        "windows_portable": p + "Windows-portable.zip",
        "mac": p + "Mac.dmg",
        # what the app's self-update installs on macOS (tools/updater_manifest.py), the program of one processor; the others install the .exe and the AppImage above
        "mac_update_arm": p + "Mac-aarch64.app.tar.gz",
        "mac_update_intel": p + "Mac-x86_64.app.tar.gz",
        # both processors: what the releases up to 1.2 had, still attached for the check that starts from the last release (e2e_selfupdate.py)
        "mac_update": p + "Mac.app.tar.gz",
        "appimage": p + "Linux.AppImage",
        "deb": p + "Linux.deb",
        # Fixed names (no version), so tools/install.sh reaches them at releases/latest/download/.
        "cli_x86_64": "mzlab-cli-linux-x86_64",
        "cli_aarch64": "mzlab-cli-linux-aarch64",
        "cli_mac": "mzlab-cli-macos-aarch64",
        "cli_mac_intel": "mzlab-cli-macos-x86_64",
        "cli_win": "mzlab-cli-windows-x86_64.exe",
        "cli_win_arm": "mzlab-cli-windows-aarch64.exe",
        # The same binaries compressed (tools/package_indexes.py pack): what a person or install.sh downloads.
        "cli_x86_64_xz": "mzlab-cli-linux-x86_64.tar.xz",
        "cli_aarch64_xz": "mzlab-cli-linux-aarch64.tar.xz",
        "cli_mac_xz": "mzlab-cli-macos-aarch64.tar.xz",
        "cli_mac_intel_xz": "mzlab-cli-macos-x86_64.tar.xz",
        "cli_win_zip": "mzlab-cli-windows-x86_64.zip",
        "cli_win_arm_zip": "mzlab-cli-windows-aarch64.zip",
        "sito": p + "sito.zip",
        # the library packages of the site for an app with no internet (it installs them from this file: docs/agenti/libraries.md)
        "librerie": f"mzLab-libraries-{version}.zip",
        "sbom": p + "sicurezza-SBOM.zip",
    }


DOI = "10.5281/zenodo.24946752"  # every version: the DOI of one version is born after its page


def testo(tag: str, repo: str, notes: str) -> str:
    n = nomi(tag.removeprefix("v"))
    link = lambda text, k: f"[{text}](https://github.com/{repo}/releases/download/{tag}/{n[k]})"  # noqa: E731
    parts = [
        "mzLab opens and compares LC-MS and GC-MS files. It is free, and your files stay on your computer. "
        "You can also use it in the [browser](https://mzcommons.github.io/mzlab/), with nothing to install.",
        "| System | Download |\n|---|---|\n"
        f"| Windows (Intel, AMD) | {link('Installer', 'windows')} · {link('no internet', 'windows_offline')} · {link('portable', 'windows_portable')} |\n"
        f"| Windows (ARM) | {link('Installer', 'windows_arm')} |\n"
        f"| Mac (all) | {link('Disk image', 'mac')} |\n"
        f"| Linux (Intel, AMD) | {link('AppImage', 'appimage')} · {link('.deb', 'deb')} |",
        "The `mzlab-cli-…` files below are the command line, and `mzlab-mcp-…` are for AI assistants.",
        notes.strip(),
        f"[All changes](https://github.com/{repo}/blob/{tag}/CHANGELOG.md) · DOI [{DOI}](https://doi.org/{DOI})",
    ]
    return "\n\n".join(p for p in parts if p) + "\n"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--tag", required=True, help="vX.Y.Z")
    ap.add_argument("--repo", required=True, help="owner/name")
    ap.add_argument("--notes", required=True, type=Path, help="the notes of the version (tools/versione.py --note), empty if it has none")
    a = ap.parse_args(argv)
    sys.stdout.write(testo(a.tag, a.repo, a.notes.read_text(encoding="utf-8")))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
