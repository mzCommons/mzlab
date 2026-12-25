"""tools/store_msix.py: the Store manifest is valid XML with the right identity, an X.Y.Z.0 version, the full-trust entry, the `mzlab`
command alias and every file type of tauri.conf.json; the layout holds the exe, the three tiles and the taskbar icons. The two switches of store.yml, the
report of the certification kit and the limits Microsoft sets for the fields of docs/release/microsoft-store-listing.md."""

import json
import os
import re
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
    text = store_msix.manifest(CONF, "3.4.5", "Pub.mzLab", "CN=ABC-123", "Some Lab & Co", "mzLab")
    root = ET.fromstring(text)
    ident = root.find("m:Identity", NS)
    assert ident.get("Name") == "Pub.mzLab" and ident.get("Publisher") == "CN=ABC-123"
    assert ident.get("Version") == "3.4.5.0" and ident.get("ProcessorArchitecture") == "x64"
    assert root.find("m:Properties/m:PublisherDisplayName", NS).text == "Some Lab & Co"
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


def test_layout_has_exe_manifest_and_tiles(tmp_path):
    exe = tmp_path / "mzlab.exe"
    exe.write_bytes(b"MZ fake")
    assert store_msix.main(["--exe", str(exe), "--out", str(tmp_path / "out"), "--version", "1.2.3", "--no-pack"]) == 0
    lay = tmp_path / "out" / "layout"
    assert (lay / "mzlab.exe").read_bytes() == b"MZ fake"
    names = {p.name for p in (lay / "Assets").iterdir()}
    assert {n for n in names if "targetsize" not in n} == {"Square150x150Logo.png", "Square44x44Logo.png", "StoreLogo.png"}
    # the sizes Microsoft asks for at least, each also without a plate for the dark and the light theme
    for px in (16, 24, 32, 48, 256):
        for form in ("", "_altform-unplated", "_altform-lightunplated"):
            png = (lay / "Assets" / f"Square44x44Logo.targetsize-{px}{form}.png").read_bytes()
            assert png[:4] == b"\x89PNG" and int.from_bytes(png[16:20], "big") == int.from_bytes(png[20:24], "big") == px
    root = ET.fromstring((lay / "AppxManifest.xml").read_bytes())
    assert root.find("m:Identity", NS).get("Name") == store_msix.PLACEHOLDER_NAME
    assert root.find("m:Properties/m:Logo", NS).text == "Assets\\StoreLogo.png"


IDENTITY = {"MSSTORE_IDENTITY_NAME": "Pub.mzLab", "MSSTORE_PUBLISHER": "CN=ABC-123", "MSSTORE_PUBLISHER_NAME": "Some Lab"}
ACCOUNT = {"PRODUCT_ID": "ABCDEFGHIJKL", "HAS_SECRETS": "true"}


@pytest.mark.parametrize(
    ("given", "pack", "submit"),
    [
        ({}, "false", "false"),
        (IDENTITY, "true", "false"),  # the first submission, by hand
        (ACCOUNT, "false", "false"),
        ({**IDENTITY, **ACCOUNT}, "true", "true"),
        ({"REHEARSE": "true"}, "true", "false"),
        ({**IDENTITY, **ACCOUNT, "REHEARSE": "true"}, "true", "false"),
    ],
)
def test_the_two_switches_of_the_workflow(tmp_path, given, pack, submit):
    import yaml

    job = yaml.safe_load((ROOT / ".github" / "workflows" / "store.yml").read_text(encoding="utf-8"))["jobs"]["submit"]
    gate = next(s for s in job["steps"] if s.get("id") == "gate")
    out = tmp_path / "out"
    env = {"PATH": os.environ["PATH"], "GITHUB_OUTPUT": str(out), "HAS_SECRETS": "false", "REHEARSE": "false", **dict.fromkeys([*IDENTITY, "PRODUCT_ID"], ""), **given}
    subprocess.run(["bash", "-euo", "pipefail", "-c", gate["run"]], env=env, check=True, capture_output=True)
    assert out.read_text(encoding="utf-8").splitlines() == [f"pack={pack}", f"submit={submit}"]
    # only the switch `submit` opens the steps that talk to the Store
    for step in job["steps"]:
        if "apppublisher" in step.get("uses", "") or "msstore" in step.get("run", ""):
            assert step is gate or step["if"] == "steps.gate.outputs.submit == 'true'", step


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
