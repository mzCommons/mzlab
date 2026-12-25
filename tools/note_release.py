#!/usr/bin/env python3
"""Release notes of the GitHub release: a download table (one row per kind of computer) on top, then the CHANGELOG.md section.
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


def testo(tag: str, repo: str, changelog: str) -> str:
    n = nomi(tag.removeprefix("v"))
    url = lambda k: f"https://github.com/{repo}/releases/download/{tag}/{n[k]}"  # noqa: E731
    return (
        "| Your computer | Download |\n"
        "|---|---|\n"
        f"| Windows 10 or 11, Intel or AMD (64-bit) | [Installer (.exe)]({url('windows')}) |\n"
        f"| Windows 11 on ARM (Snapdragon) | [Installer ARM64 (.exe)]({url('windows_arm')}) |\n"
        f"| Windows 10 or 11, Intel or AMD, PC with no internet | [Offline installer (.exe)]({url('windows_offline')}) |\n"
        f"| Windows 10 or 11, from a USB stick, no installer | [Portable zip]({url('windows_portable')}) |\n"
        f"| Mac, Apple silicon (M1 or later) and Intel | [Disk image (.dmg)]({url('mac')}) (one file for both) |\n"
        f"| Linux, Intel or AMD (x86_64) | [AppImage]({url('appimage')}) · [.deb]({url('deb')}) |\n"
        "| Linux, ARM64 | command line only (below) |\n\n"
        f"Command line for AI agents and servers (static Linux binaries, any distro): [`{n['cli_x86_64_xz']}`]({url('cli_x86_64_xz')}) · "
        f"[`{n['cli_aarch64_xz']}`]({url('cli_aarch64_xz')}); macOS (unsigned): [`{n['cli_mac_xz']}`]({url('cli_mac_xz')}) on Apple silicon · "
        f"[`{n['cli_mac_intel_xz']}`]({url('cli_mac_intel_xz')}) on Intel (macOS 10.12 or later); Windows 10 or 11 (unsigned): "
        f"[`{n['cli_win_zip']}`]({url('cli_win_zip')}) on Intel or AMD · [`{n['cli_win_arm_zip']}`]({url('cli_win_arm_zip')}) on ARM; "
        "verify with `SHA256SUMS`, unpack with `tar -xf FILE.tar.xz`, or install with `tools/install.sh` (docs/agenti/cli-agenti.md).\n\n"
        "The same programs not compressed, for scripts that already use these names: "
        + " · ".join(f"[`{n[k]}`]({url(k)})" for k in ("cli_x86_64", "cli_aarch64", "cli_mac", "cli_mac_intel", "cli_win", "cli_win_arm")) + ".\n\n"
        f"On a Mac, make the command line runnable once, in Terminal: `chmod +x {n['cli_mac']}` and "
        f"`xattr -d com.apple.quarantine {n['cli_mac']}` (it is not inside the app; it is a separate file).\n\n"
        f"`{n['sito']}` is a copy of the website to host yourself or open offline; `{n['sbom']}` holds the software bills of materials "
        f"and `SHA256SUMS` the checksums of every file. `{n['librerie']}` holds the spectral libraries for a PC with no internet: "
        "in the app, Libraries, \"Install from file…\".\n\n" + changelog.strip() + "\n"
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--tag", required=True, help="vX.Y.Z")
    ap.add_argument("--repo", required=True, help="owner/name")
    ap.add_argument("--notes", required=True, type=Path, help="the CHANGELOG section (tools/versione.py --note)")
    a = ap.parse_args(argv)
    sys.stdout.write(testo(a.tag, a.repo, a.notes.read_text(encoding="utf-8")))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
