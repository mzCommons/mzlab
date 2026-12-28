"""tools/store_msix.py: the Store manifest is valid XML with the right identity, an X.Y.Z.0 version, the full-trust entry, the `mzlab`
command alias and every file type of tauri.conf.json; the layout holds the exe, the three tiles and the taskbar icons. The switch of store.yml, the
report of the certification kit and the limits Microsoft sets for the fields of docs/release/microsoft-store-listing.md."""

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import store_msix  # noqa: E402

NS = {
    "m": "http://schemas.microsoft.com/appx/manifest/foundation/windows10",
    "uap": "http://schemas.microsoft.com/appx/manifest/uap/windows10",
    "uap3": "http://schemas.microsoft.com/appx/manifest/uap/windows10/3",
    "desktop": "http://schemas.microsoft.com/appx/manifest/desktop/windows10",
    "rescap": "http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities",
}
CONF = json.loads(store_msix.CONF.read_text(encoding="utf-8"))


def test_version_is_store_shaped():
    assert store_msix.store_version("9.8.7") == "9.8.7.0"
    assert store_msix.store_version("12.34.5") == "12.34.5.0"
    for bad in ("1.0", "9.8.7-rc1", "v9.8.7", "9.8.70000"):
        with pytest.raises(ValueError):
            store_msix.store_version(bad)


def test_manifest_identity_entry_alias_and_file_types():
    text = store_msix.manifest(CONF, "3.4.5")
    root = ET.fromstring(text)
    ident = root.find("m:Identity", NS)
    # Partner Center gives the package family name: a wrong letter in the publisher changes the hash at its end
    digest = int.from_bytes(hashlib.sha256(ident.get("Publisher").encode("utf-16-le")).digest()[:8], "big") << 1
    family = "".join("0123456789abcdefghjkmnpqrstvwxyz"[digest >> 5 * i & 31] for i in reversed(range(13)))
    assert f"{ident.get('Name')}_{family}" == "Freesta.mzLabMassSpec_m1e9haqwzq49e"
    assert ident.get("Version") == "3.4.5.0" and ident.get("ProcessorArchitecture") == "x64"
    assert root.find("m:Properties/m:PublisherDisplayName", NS).text == "Freesta"
    # the package has the name reserved in the Store, the icon the short one
    assert root.find("m:Properties/m:DisplayName", NS).text == listing()["Product name"] == "mzLab Mass Spec"
    assert root.find(".//uap:VisualElements", NS).get("DisplayName") == "mzLab"
    app = root.find("m:Applications/m:Application", NS)
    assert app.get("Executable") == "mzlab.exe" and app.get("EntryPoint") == "Windows.FullTrustApplication"
    assert root.find("m:Capabilities/rescap:Capability", NS).get("Name") == "runFullTrust"
    alias = app.find(".//uap3:AppExecutionAlias/desktop:ExecutionAlias", NS)
    assert alias.get("Alias") == "mzlab.exe"
    names, exts = [], set()
    for fta in app.findall(".//uap:FileTypeAssociation", NS):
        names.append(fta.get("Name"))
        exts |= {t.text for t in fta.findall("uap:SupportedFileTypes/uap:FileType", NS)}
    assert all(n and n.isalnum() and n == n.lower() for n in names) and len(names) == len(set(names))
    want = {"." + e.lower() for fa in CONF["bundle"]["fileAssociations"] for e in fa["ext"]}
    assert exts == want


def program(path, machine):
    """The start of a Windows program for one processor: the DOS header, then the PE signature and the machine number."""
    path.write_bytes(b"MZ".ljust(0x3C, b"\0") + (0x80).to_bytes(4, "little") + bytes(0x40) + b"PE\0\0" + machine.to_bytes(2, "little"))
    return path


def test_the_package_is_for_the_processor_of_its_program(tmp_path):
    out = tmp_path / "out"
    for machine, arch in ((0x8664, "x64"), (0xAA64, "arm64")):
        exe = program(tmp_path / "mzlab.exe", machine)
        assert store_msix.main(["--exe", str(exe), "--out", str(out), "--version", "1.2.3", "--no-pack"]) == 0
        root = ET.fromstring((out / "layout" / "AppxManifest.xml").read_bytes())
        assert root.find("m:Identity", NS).get("ProcessorArchitecture") == arch
    # the last program is the ARM64 one: the Store run asks for x64 and must not take it
    assert store_msix.main(["--exe", str(exe), "--out", str(tmp_path / "no"), "--version", "1.2.3", "--arch", "x64", "--no-pack"]) == 3
    assert not (tmp_path / "no").exists()
    for head in (b"", b"MZ fake", b"#!/bin/sh\n" * 20, program(exe, 0x14C).read_bytes()):
        exe.write_bytes(head)
        with pytest.raises(ValueError, match="not a Windows program"):
            store_msix.architecture(exe)


def test_the_release_keeps_one_program_for_the_store():
    keep = (ROOT / ".github" / "workflows" / "desktop.yml").read_text(encoding="utf-8").split("name: mzlab-store-exe-")[0].rsplit("if: ", 1)[1]
    assert keep.startswith("matrix.name == 'Windows' && inputs.store"), "two builds of Windows would keep two programs under one name"
    assert (ROOT / ".github" / "workflows" / "store.yml").read_text(encoding="utf-8").count("--arch x64") == 2


def test_the_package_takes_file_types_and_icons_of_the_version():
    """Started from main for an older version: main may open more kinds of file than the program in the package."""
    text = (ROOT / ".github" / "workflows" / "store.yml").read_text(encoding="utf-8")
    used = [p.relative_to(ROOT).as_posix() for p in (store_msix.CONF, store_msix.TILES, store_msix.ICO)]
    taken = text.split("git checkout -q FETCH_HEAD -- ")[1].split("\n")[0].split()
    assert all(any(u == t or u.startswith(t + "/") for t in taken) for u in used)
    assert text.index('git fetch -q --depth 1 origin "$sha"') < text.index("git checkout -q FETCH_HEAD") < text.index("python tools/store_msix.py")


def test_layout_has_exe_manifest_and_tiles(tmp_path):
    exe = program(tmp_path / "mzlab.exe", 0x8664)
    assert store_msix.main(["--exe", str(exe), "--out", str(tmp_path / "out"), "--version", "1.2.3", "--no-pack"]) == 0
    lay = tmp_path / "out" / "layout"
    assert (lay / "mzlab.exe").read_bytes() == exe.read_bytes()
    names = {p.name for p in (lay / "Assets").iterdir()}
    assert {n for n in names if "targetsize" not in n} == {"Square150x150Logo.png", "Square44x44Logo.png", "StoreLogo.png"}
    # the sizes Microsoft asks for at least, each also without a plate for the dark and the light theme
    for px in (16, 24, 32, 48, 256):
        for form in ("", "_altform-unplated", "_altform-lightunplated"):
            png = (lay / "Assets" / f"Square44x44Logo.targetsize-{px}{form}.png").read_bytes()
            assert png[:4] == b"\x89PNG" and int.from_bytes(png[16:20], "big") == int.from_bytes(png[20:24], "big") == px
    root = ET.fromstring((lay / "AppxManifest.xml").read_bytes())
    assert root.find("m:Properties/m:Logo", NS).text == "Assets\\StoreLogo.png"


@pytest.mark.parametrize(
    ("secrets", "rehearse", "submit"),
    [("false", "false", "false"), ("true", "false", "true"), ("true", "true", "false"), ("false", "true", "false")],
)
def test_the_switch_of_the_workflow(tmp_path, secrets, rehearse, submit):
    import yaml

    job = yaml.safe_load((ROOT / ".github" / "workflows" / "store.yml").read_text(encoding="utf-8"))["jobs"]["submit"]
    gate = next(s for s in job["steps"] if s.get("id") == "gate")
    out = tmp_path / "out"
    env = {"PATH": os.environ["PATH"], "GITHUB_OUTPUT": str(out), "HAS_SECRETS": secrets, "REHEARSE": rehearse}
    bash = "bash"
    if os.name == "nt":  # a bare `bash` there is the WSL launcher of System32
        git = next(d for d in Path(shutil.which("git")).resolve().parents if (d / "usr/bin/bash.exe").is_file())
        bash = str(git / "usr/bin/bash.exe")
        env |= {"GITHUB_OUTPUT": out.as_posix(), "SYSTEMROOT": os.environ["SYSTEMROOT"]}
    subprocess.run([bash, "-euo", "pipefail", "-c", gate["run"]], env=env, check=True, capture_output=True)
    lines = out.read_text(encoding="utf-8").splitlines()
    assert lines[-1] == f"submit={submit}" and ("result=by_hand" in lines) == (secrets == rehearse == "false")
    # only the switch `submit` opens the question to the Store, and only the answer `ready` opens the steps that send
    for step in job["steps"]:
        if "apppublisher" in step.get("uses", "") or "msstore publish" in step.get("run", ""):
            assert step["if"] == "steps.state.outputs.result == 'ready'", step
        elif "secrets." in str(step):
            assert step["if"] == "steps.gate.outputs.submit == 'true'", step


def test_the_report_of_the_certification_kit():
    sys.path.insert(0, str(ROOT / "crates" / "mzlab-desktop" / "tests"))
    import store_check

    report = """<REPORT OVERALL_RESULT="FAIL"><REQUIREMENTS><REQUIREMENT NUMBER="1" TITLE="a">
      <TEST INDEX="1" NAME="One" OPTIONAL="FALSE"><MESSAGES/><RESULT><![CDATA[PASS]]></RESULT></TEST>
      <TEST INDEX="2" NAME="Two" OPTIONAL="TRUE"><MESSAGES><MESSAGE TEXT="why"/></MESSAGES><RESULT><![CDATA[FAIL]]></RESULT></TEST>
    </REQUIREMENT></REQUIREMENTS></REPORT>"""
    assert store_check.kit_results(report) == [("One", "PASS", False, []), ("Two", "FAIL", True, ["why"])]


def listing() -> dict[str, str]:
    """The fields of the listing: the text block under each heading of the page."""
    page = (ROOT / "docs" / "release" / "microsoft-store-listing.md").read_text(encoding="utf-8")
    return dict(re.findall(r"^### ([^\n]+)\n(?:(?!#)[^\n]*\n)*?```text\n(.*?)\n```", page, flags=re.M | re.S))


def test_the_listing_is_within_the_limits_of_the_store():
    f = listing()
    assert 200 <= len(f["Description"]) <= 10_000 and len(f["Short description"]) <= 270 and len(f["What's new in this version"]) <= 1500
    assert not re.search(r"https?://|www\.|<[a-z]", f["Description"] + f["Short description"]), "the Store refuses links and HTML in the description"
    lines = {k: f[k].splitlines() for k in ("Product features", "Search terms", "Captions of the screenshots", "Minimum hardware", "Recommended hardware")}
    assert len(lines["Product features"]) <= 20 and all(len(s) <= 200 for s in lines["Product features"])
    assert len(lines["Search terms"]) <= 7 and not any(re.search("free|cheap|price", s) for s in lines["Search terms"])
    assert len(lines["Minimum hardware"]) <= 11 and len(lines["Recommended hardware"]) <= 11
    assert all(len(s) <= 200 for k in lines for s in lines[k])
    # the assistant is live generative AI: Store policy 11.16 wants it said in the listing
    assert "off by default" in f["Description"] and "AI" in f["Description"]
