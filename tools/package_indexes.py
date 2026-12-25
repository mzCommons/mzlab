#!/usr/bin/env python3
"""Package indexes for a release: MCP bundles of mzlab-cli, the MCP registry entry, the Homebrew formula and the winget manifests.

    python3 tools/package_indexes.py mcpb --version 1.3.0 --dist dist           # release.yml: one .mcpb per CLI binary in dist/
    python3 tools/package_indexes.py pack --dist dist                           # release.yml: a compressed copy of each CLI binary
    python3 tools/package_indexes.py manifests --version 1.3.0 --sums SHA256SUMS --out out
    python3 tools/package_indexes.py manifests --tag v1.3.0 --out out           # reads SHA256SUMS from the published release
    python3 tools/package_indexes.py manifests --tag v1.3.0 --out out --only winget

`manifests` writes out/server.json (registry.modelcontextprotocol.io), out/Formula/mzlab-cli.rb (Homebrew tap) and
out/winget/manifests/m/mzCommons/mzLab/<version>/<3 files> (microsoft/winget-pkgs). Every checksum comes from SHA256SUMS: nothing is typed by hand.
Publishing is in .github/workflows/packaging.yml, off until the owner turns each index on (docs/agenti/packaging.md)."""
from __future__ import annotations

import argparse
import io
import json
import lzma
import re
import sys
import tarfile
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "mzCommons/mzlab"
MCP_NAME = "io.github.mzCommons/mzlab"      # the registry namespace io.github.<owner>/ is proved by the GitHub OIDC token of this repository
WINGET_ID = "mzCommons.mzLab"
WINGET_SCHEMA = "1.10.0"
SUMMARY = "Free, open-source software for LC-MS and GC-MS data: open mzML and vendor raw files, integrate MRM peaks, screen high-resolution data."
MCP_TEXT = "mzLab commands as MCP tools: read mzML and vendor LC-MS/GC-MS files, chromatograms, spectra, peaks and feature tables, on your computer."
# the CLI binaries of a release (fixed names, tools/note_release.py) -> MCP bundle platform and Homebrew/winget keys
CLI = {
    "mzlab-cli-linux-x86_64": ("linux", "x86_64"),
    "mzlab-cli-linux-aarch64": ("linux", "aarch64"),
    "mzlab-cli-macos-x86_64": ("darwin", "x86_64"),
    "mzlab-cli-macos-aarch64": ("darwin", "aarch64"),
    "mzlab-cli-windows-x86_64.exe": ("win32", "x86_64"),
    "mzlab-cli-windows-aarch64.exe": ("win32", "aarch64"),
}


def packed_name(cli: str) -> str:
    """The compressed copy of one CLI binary: .tar.xz (30 % smaller than .gz, keeps the executable bit), .zip on Windows (Explorer opens it)."""
    return cli.removesuffix(".exe") + ".zip" if cli.endswith(".exe") else cli + ".tar.xz"


def pack_cli(dist: Path) -> list[Path]:
    """One compressed copy beside each CLI binary of dist/, with no time and no user name inside: same binary, same bytes."""
    made = []
    for cli in CLI:
        src = dist / cli
        if not src.is_file():
            raise SystemExit(f"{src}: missing CLI binary")
        out = dist / packed_name(cli)
        if out.suffix == ".zip":
            with zipfile.ZipFile(out, "w") as z:
                info = zipfile.ZipInfo(cli, date_time=(2020, 1, 1, 0, 0, 0))
                info.compress_type = zipfile.ZIP_DEFLATED
                z.writestr(info, src.read_bytes(), compresslevel=9)
        else:
            info = tarfile.TarInfo("mzlab-cli")
            info.size, info.mode = src.stat().st_size, 0o755
            tar = io.BytesIO()
            with tarfile.open(fileobj=tar, mode="w", format=tarfile.USTAR_FORMAT) as t:
                t.addfile(info, io.BytesIO(src.read_bytes()))
            out.write_bytes(lzma.compress(tar.getvalue(), preset=9 | lzma.PRESET_EXTREME))
        made.append(out)
    return made


def bundle_name(version: str, cli: str) -> str:
    """The .mcpb file of one CLI binary; the registry wants "mcp" in the address, the release table wants the version."""
    stem = cli.removeprefix("mzlab-cli-").removesuffix(".exe")
    return f"mzlab-mcp-{version}-{stem}.mcpb"


def bundle_manifest(version: str, cli: str) -> dict:
    """manifest.json of an MCP bundle (MCPB spec 0.3): the binary under server/, the work folder asked once at install time."""
    platform, _ = CLI[cli]
    exe = "server/mzlab-cli" + (".exe" if cli.endswith(".exe") else "")
    return {
        "manifest_version": "0.3", "name": "mzlab", "display_name": "mzLab", "version": version,
        "description": MCP_TEXT, "author": {"name": "mzLab contributors", "url": f"https://github.com/{REPO}"},
        "homepage": "https://mzcommons.github.io/mzlab/", "documentation": "https://mzcommons.github.io/mzlab/docs/cli/mcp.html",
        "support": f"https://github.com/{REPO}/issues", "repository": {"type": "git", "url": f"https://github.com/{REPO}"},
        "license": "MIT", "icon": "icon.png", "keywords": ["mass spectrometry", "LC-MS", "GC-MS", "mzML", "chemistry"],
        "server": {"type": "binary", "entry_point": exe,
                   "mcp_config": {"command": "${__dirname}/" + exe, "args": ["mcp", "--root", "${user_config.root}"]}},
        "user_config": {"root": {"type": "directory", "title": "Work folder", "required": True,
                                 "description": "The folder with your files. mzLab reads and writes only inside it."}},
        "tools_generated": True,
        "compatibility": {"platforms": [platform]},
    }


def build_bundles(version: str, dist: Path) -> list[Path]:
    """One .mcpb (a zip) beside each CLI binary found in dist/; the binary keeps its executable bit."""
    icon = (ROOT / "mzlab" / "web" / "app-icon-512.png").read_bytes()
    made = []
    for cli in CLI:
        src = dist / cli
        if not src.is_file():
            raise SystemExit(f"{src}: missing CLI binary")
        out = dist / bundle_name(version, cli)
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
            z.writestr("manifest.json", json.dumps(bundle_manifest(version, cli), indent=2) + "\n")
            z.writestr("icon.png", icon)
            info = zipfile.ZipInfo(bundle_manifest(version, cli)["server"]["entry_point"], date_time=(2020, 1, 1, 0, 0, 0))
            info.external_attr = 0o100755 << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, src.read_bytes())
        made.append(out)
    return made


def parse_sums(text: str) -> dict[str, str]:
    """SHA256SUMS lines `<hex>  <name>` -> {name: hex}."""
    out = {}
    for line in text.splitlines():
        m = re.fullmatch(r"([0-9a-f]{64})\s+\*?(\S+)", line.strip())
        if m:
            out[m.group(2)] = m.group(1)
    return out


def need(sums: dict[str, str], name: str) -> str:
    if name not in sums:
        raise SystemExit(f"SHA256SUMS has no {name}")
    return sums[name]


def download(tag: str, name: str) -> str:
    return f"https://github.com/{REPO}/releases/download/{tag}/{name}"


def server_json(version: str, sums: dict[str, str]) -> dict:
    tag = f"v{version}"
    packages = [{"registryType": "mcpb", "identifier": download(tag, bundle_name(version, cli)),
                 "fileSha256": need(sums, bundle_name(version, cli)), "transport": {"type": "stdio"}} for cli in CLI]
    return {"$schema": "https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json", "name": MCP_NAME,
            "title": "mzLab", "description": MCP_TEXT[:100], "version": version,
            "repository": {"url": f"https://github.com/{REPO}", "source": "github"},
            "websiteUrl": "https://mzcommons.github.io/mzlab/docs/cli/mcp.html", "packages": packages}


def formula(version: str, sums: dict[str, str]) -> str:
    """Homebrew formula of the command-line tool, from the release binaries (no build from source)."""
    tag = f"v{version}"
    def block(os_key: str) -> str:
        rows = []
        for arch, cond in (("aarch64", "on_arm"), ("x86_64", "on_intel")):
            name = f"mzlab-cli-{os_key}-{arch}"
            if packed_name(name) in sums:      # brew unpacks a .tar.xz by itself; older releases have only the plain file
                name = packed_name(name)
            rows.append(f'    {cond} do\n      url "{download(tag, name)}"\n      sha256 "{need(sums, name)}"\n    end')
        return "\n".join(rows)
    return f'''# Generated by tools/package_indexes.py from SHA256SUMS of {tag}; do not edit by hand.
class MzlabCli < Formula
  desc "{SUMMARY[:79].rstrip(" ,:")}"
  homepage "https://mzcommons.github.io/mzlab/"
  version "{version}"
  license "MIT"

  on_macos do
{block("macos")}
  end

  on_linux do
{block("linux")}
  end

  def install
    bin.install Dir["mzlab-cli*"].first => "mzlab-cli"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/mzlab-cli --version")
  end
end
'''


def winget(version: str, sums: dict[str, str]) -> dict[str, str]:
    """The three manifests of microsoft/winget-pkgs for the desktop installers (NSIS, per-user).
    ProductCode is the name of the installer's key among the installed programs of Windows: winget finds the program again by it, to update or remove it."""
    tag = f"v{version}"
    head = f"# Generated by tools/package_indexes.py from SHA256SUMS of {tag}\n# yaml-language-server: $schema=https://aka.ms/winget-manifest.{{kind}}.{WINGET_SCHEMA}.schema.json\n"
    base = f"PackageIdentifier: {WINGET_ID}\nPackageVersion: {version}\n"
    files = {}
    files[f"{WINGET_ID}.yaml"] = head.format(kind="version") + base + f"DefaultLocale: en-US\nManifestType: version\nManifestVersion: {WINGET_SCHEMA}\n"
    inst = ""
    for arch, name in (("x64", f"mzLab-{version}-Windows.exe"), ("arm64", f"mzLab-{version}-Windows-ARM64.exe")):
        inst += f"- Architecture: {arch}\n  InstallerUrl: {download(tag, name)}\n  InstallerSha256: {need(sums, name).upper()}\n"
    files[f"{WINGET_ID}.installer.yaml"] = (head.format(kind="installer") + base + "InstallerType: nullsoft\nScope: user\nProductCode: mzLab\n"
                                            + "Installers:\n" + inst + f"ManifestType: installer\nManifestVersion: {WINGET_SCHEMA}\n")
    files[f"{WINGET_ID}.locale.en-US.yaml"] = (head.format(kind="defaultLocale") + base + "PackageLocale: en-US\nPublisher: mzCommons\n"
        + f"PublisherUrl: https://github.com/mzCommons\nPackageName: mzLab\nPackageUrl: https://mzcommons.github.io/mzlab/\nLicense: MIT\n"
        + f"LicenseUrl: https://github.com/{REPO}/blob/main/LICENSE\nShortDescription: {json.dumps(SUMMARY, ensure_ascii=False)}\n"
        + f"ReleaseNotesUrl: https://github.com/{REPO}/releases/tag/{tag}\n"
        + "Tags:\n- mass-spectrometry\n- lc-ms\n- gc-ms\n- mzml\n- chemistry\n"
        + f"ManifestType: defaultLocale\nManifestVersion: {WINGET_SCHEMA}\n")
    return files


def write_winget(version: str, sums: dict[str, str], out: Path) -> list[Path]:
    """The winget files in the folder that microsoft/winget-pkgs wants; the same bytes on every system."""
    wdir = out / "winget" / "manifests" / "m" / "mzCommons" / "mzLab" / version
    wdir.mkdir(parents=True, exist_ok=True)
    written = []
    for name, text in winget(version, sums).items():
        (wdir / name).write_text(text, encoding="utf-8", newline="\n")
        written.append(wdir / name)
    return written


def write_manifests(version: str, sums: dict[str, str], out: Path) -> list[Path]:
    (out / "Formula").mkdir(parents=True, exist_ok=True)
    written = [out / "server.json", out / "Formula" / "mzlab-cli.rb"]
    written[0].write_text(json.dumps(server_json(version, sums), indent=2) + "\n", encoding="utf-8")
    written[1].write_text(formula(version, sums), encoding="utf-8")
    return written + write_winget(version, sums, out)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    b = sub.add_parser("mcpb", help="build the .mcpb bundles beside the CLI binaries")
    b.add_argument("--version", required=True)
    b.add_argument("--dist", type=Path, required=True)
    k = sub.add_parser("pack", help="write a compressed copy (.tar.xz, .zip for Windows) beside each CLI binary")
    k.add_argument("--dist", type=Path, required=True)
    m = sub.add_parser("manifests", help="write server.json, the Homebrew formula and the winget manifests")
    g = m.add_mutually_exclusive_group(required=True)
    g.add_argument("--tag", help="read SHA256SUMS of this published release")
    g.add_argument("--sums", type=Path, help="a local SHA256SUMS (needs --version)")
    m.add_argument("--version")
    m.add_argument("--out", type=Path, required=True)
    m.add_argument("--only", choices=["winget"], help="write only these files (a release from before the MCP bundles has no others)")
    a = ap.parse_args(argv)
    if a.cmd == "mcpb":
        for p in build_bundles(a.version, a.dist):
            print(p.name)
        return 0
    if a.cmd == "pack":
        for p in pack_cli(a.dist):
            print(p.name, p.stat().st_size)
        return 0
    if a.tag:
        version = a.tag.removeprefix("v")
        with urllib.request.urlopen(download(a.tag, "SHA256SUMS"), timeout=60) as r:
            sums = parse_sums(r.read().decode("utf-8"))
    else:
        if not a.version:
            ap.error("--sums needs --version")
        version, sums = a.version, parse_sums(a.sums.read_text(encoding="utf-8"))
    for p in (write_winget if a.only else write_manifests)(version, sums, a.out):
        print(p)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
