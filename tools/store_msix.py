#!/usr/bin/env python3
"""Microsoft Store package of the desktop app: lays out `mzlab.exe` with AppxManifest.xml, the Store tiles and the taskbar icons, then (on Windows)
indexes them with makepri.exe and packs them with makeappx.exe of the Windows SDK into an unsigned .msix; Microsoft signs it when the Store certifies it.
The exe is the one of the NSIS installer, unchanged: it sees its package identity at run time (crates/mzlab-desktop/src/msstore.rs).
The identity is the one of Partner Center (page Product identity): public values, inside every package. Doc: docs/agenti/microsoft-store.md.
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

ROOT = Path(__file__).resolve().parent.parent
CONF = ROOT / "crates" / "mzlab-desktop" / "tauri.conf.json"
TILES = ROOT / "crates" / "mzlab-desktop" / "icons" / "store"
ICO = ROOT / "crates" / "mzlab-desktop" / "icons" / "icon.ico"
# Partner Center compares only the name of the package with the reserved one; the name under the icon stays the short one, as Windows Terminal does («Terminal»)
STORE_NAME, APP_NAME = "mzLab Mass Spec", "mzLab"
IDENTITY, PUBLISHER, PUBLISHER_NAME = "Freesta.mzLabMassSpec", "CN=E4E5C221-C26F-406E-9748-F3772FD78AB6", "Freesta"
DESCRIPTION = "Free, open-source software for LC-MS and GC-MS data: mzML and vendor raw files, MRM quantitation, high-resolution screening"
# Windows 10 1809 is the oldest system with WebView2 support that the Store still serves; tested up to Windows 11 24H2
MIN_OS, MAX_TESTED = "10.0.17763.0", "10.0.26100.0"


def store_version(version: str) -> str:
    """X.Y.Z -> X.Y.Z.0 (the Store keeps the fourth part for itself and wants it 0)."""
    m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:-main\.\d+)?", version.strip())      # a build of main packs too (desktop.yml), it is never sent
    if not m:
        raise ValueError(f"version {version!r} is not X.Y.Z")
    parts = [int(p) for p in m.groups()]
    if any(p > 65535 for p in parts):
        raise ValueError(f"version {version!r}: each part must be at most 65535")
    return ".".join(str(p) for p in parts) + ".0"


def architecture(exe: Path) -> str:
    """The processor of a Windows program, as the manifest names it, read from the program itself: the release keeps an x64 and an ARM64 mzlab.exe."""
    head = exe.read_bytes()[:4096]
    at = struct.unpack_from("<I", head, 0x3C)[0] if head[:2] == b"MZ" and len(head) >= 0x40 else len(head)
    name = {0x8664: "x64", 0xAA64: "arm64"}.get(struct.unpack_from("<H", head, at + 4)[0]) if head[at : at + 4] == b"PE\0\0" and len(head) >= at + 6 else None
    if name is None:
        raise ValueError(f"{exe}: not a Windows program for x64 or ARM64")
    return name


def associations(conf: dict) -> list[tuple[str, str, list[str]]]:
    """The file types of tauri.conf.json as MSIX associations: (name, description, ['.ext', ...])."""
    out = []
    for fa in conf["bundle"].get("fileAssociations", []):
        name = re.sub(r"[^a-z0-9]", "", fa["name"].lower())
        exts = ["." + e.lower() for e in fa["ext"]]
        out.append((name, fa.get("description", fa["name"]), exts))
    return out


def manifest(conf: dict, version: str, arch: str = "x64") -> str:
    """AppxManifest.xml of a full-trust desktop app with the `mzlab` command alias (the CLI and MCP server) and the file types."""
    fta = []
    for n, desc, exts in associations(conf):
        types = "".join(f"<uap:FileType>{escape(e)}</uap:FileType>" for e in exts)
        fta.append(
            f'        <uap:Extension Category="windows.fileTypeAssociation">\n'
            f'          <uap:FileTypeAssociation Name="{n}">\n'
            f"            <uap:DisplayName>{escape(desc)}</uap:DisplayName>\n"
            f"            <uap:SupportedFileTypes>{types}</uap:SupportedFileTypes>\n"
            f"          </uap:FileTypeAssociation>\n"
            f"        </uap:Extension>\n"
        )
    return f"""<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap3="http://schemas.microsoft.com/appx/manifest/uap/windows10/3"
  xmlns:desktop="http://schemas.microsoft.com/appx/manifest/desktop/windows10"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap3 desktop rescap">
  <Identity Name={quoteattr(IDENTITY)} Publisher={quoteattr(PUBLISHER)} Version="{store_version(version)}" ProcessorArchitecture="{arch}"/>
  <Properties>
    <DisplayName>{escape(STORE_NAME)}</DisplayName>
    <PublisherDisplayName>{escape(PUBLISHER_NAME)}</PublisherDisplayName>
    <Logo>Assets\\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="{MIN_OS}" MaxVersionTested="{MAX_TESTED}"/>
  </Dependencies>
  <Resources>
    <Resource Language="en-us"/>
  </Resources>
  <Applications>
    <Application Id="mzLab" Executable="mzlab.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName={quoteattr(APP_NAME)} Description={quoteattr(DESCRIPTION)} BackgroundColor="transparent"
        Square150x150Logo="Assets\\Square150x150Logo.png" Square44x44Logo="Assets\\Square44x44Logo.png"/>
      <Extensions>
        <uap3:Extension Category="windows.appExecutionAlias" Executable="mzlab.exe" EntryPoint="Windows.FullTrustApplication">
          <uap3:AppExecutionAlias>
            <desktop:ExecutionAlias Alias="mzlab.exe"/>
          </uap3:AppExecutionAlias>
        </uap3:Extension>
{"".join(fta)}      </Extensions>
    </Application>
  </Applications>
  <Capabilities>
    <rescap:Capability Name="runFullTrust"/>
  </Capabilities>
</Package>
"""


def ico_frames(ico: Path) -> dict[int, bytes]:
    """The PNG pictures of the program's own icon, by size in pixels."""
    d = ico.read_bytes()
    out = {}
    for i in range(struct.unpack_from("<H", d, 4)[0]):
        width, *_, size, offset = struct.unpack_from("<BBBBHHII", d, 6 + 16 * i)
        png = d[offset : offset + size]
        if not png.startswith(b"\x89PNG"):
            raise ValueError(f"{ico}: the picture of {width or 256} px is not a PNG")
        out[width or 256] = png
    return out


def write_taskbar_icons(assets: Path) -> None:
    """The icon for the taskbar, Start and Alt+Tab, one file per size and theme. Without the two `unplated` names Windows shrinks the icon and puts a plate behind it."""
    for px, png in ico_frames(ICO).items():
        for form in ("", "_altform-unplated", "_altform-lightunplated"):
            (assets / f"Square44x44Logo.targetsize-{px}{form}.png").write_bytes(png)


def layout(exe: Path, out: Path, text: str) -> Path:
    """out/layout: mzlab.exe, AppxManifest.xml, Assets/*.png (a fresh folder each time)."""
    lay = out / "layout"
    if lay.exists():
        shutil.rmtree(lay)
    (lay / "Assets").mkdir(parents=True)
    shutil.copyfile(exe, lay / "mzlab.exe")
    for png in sorted(TILES.glob("*.png")):
        shutil.copyfile(png, lay / "Assets" / png.name)
    write_taskbar_icons(lay / "Assets")
    (lay / "AppxManifest.xml").write_text(text, encoding="utf-8", newline="\r\n")
    return lay


def sdk_tool(name: str) -> str:
    """A program of the newest Windows SDK on the machine (the GitHub Windows runners have one)."""
    found = shutil.which(name)
    if found:
        return found
    kits = os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")
    hits = sorted(glob.glob(os.path.join(kits, "Windows Kits", "10", "bin", "10.*", "x64", f"{name}.exe")))
    if not hits:
        raise SystemExit(f"{name}.exe not found: install the Windows SDK")
    return hits[-1]


def index_icons(lay: Path) -> None:
    """layout/resources.pri: Windows finds the icons with a size in their name only through this index."""
    pri = sdk_tool("makepri")
    with tempfile.TemporaryDirectory() as t:
        conf = Path(t) / "priconfig.xml"
        subprocess.run([pri, "createconfig", "/cf", str(conf), "/dq", "en-US", "/o"], check=True)
        # one index for everything: the default configuration also makes packages per scale and language, which a single .msix cannot carry
        conf.write_text(re.sub(r"<packaging>.*?</packaging>", "", conf.read_text(encoding="utf-8-sig"), flags=re.S), encoding="utf-8")
        subprocess.run([pri, "new", "/pr", str(lay), "/cf", str(conf), "/mn", str(lay / "AppxManifest.xml"), "/of", str(lay / "resources.pri"), "/o"], check=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--exe", type=Path, required=True, help="mzlab.exe built by `cargo tauri build` (target/desktop/mzlab.exe)")
    ap.add_argument("--out", type=Path, required=True, help="output folder (layout/ and the .msix go here)")
    ap.add_argument("--version", help="X.Y.Z (default: the version of tauri.conf.json)")
    ap.add_argument("--arch", choices=("x64", "arm64"), help="refuse a program for another processor (default: take the one of the program)")
    ap.add_argument("--no-pack", action="store_true", help="only write the layout (no makeappx; any system)")
    a = ap.parse_args(argv)
    conf = json.loads(CONF.read_text(encoding="utf-8"))
    version = a.version or conf["version"]
    arch = architecture(a.exe)
    if a.arch and a.arch != arch:
        print(f"{a.exe} is a program for {arch}, not for {a.arch}", file=sys.stderr)
        return 3
    lay = layout(a.exe, a.out, manifest(conf, version, arch))
    print(f"layout {lay} ({arch}, version {store_version(version)}, identity {IDENTITY})", file=sys.stderr)
    if a.no_pack:
        return 0
    msix = a.out / f"mzLab-{version}-{arch}.msix"
    index_icons(lay)
    subprocess.run([sdk_tool("makeappx"), "pack", "/o", "/d", str(lay), "/p", str(msix)], check=True)
    print(msix)
    return 0


if __name__ == "__main__":
    sys.exit(main())
