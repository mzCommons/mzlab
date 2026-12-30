"""Names of the release files and the short page of a release (tools/note_release.py)."""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import note_release  # noqa: E402


def test_names_are_uniform_and_sort_after_the_installers():
    n = note_release.nomi("1.0.0")
    assert n["windows"] == "mzLab-1.0.0-Windows.exe" and n["deb"] == "mzLab-1.0.0-Linux.deb"
    assert n["sbom"] == "mzLab-1.0.0-sicurezza-SBOM.zip" and n["sito"] == "mzLab-1.0.0-sito.zip"
    assert sorted(n.values()).index(n["sbom"]) > sorted(n.values()).index(n["mac"])


def test_desktop_asset_names():
    n = note_release.nomi("1.0.0")
    for key, suffix in {
        "windows": "Windows.exe",
        "windows_arm": "Windows-ARM64.exe",
        "windows_offline": "Windows-offline.exe",
        "windows_portable": "Windows-portable.zip",
        "windows_7": "Windows7-trial.zip",
        "mac": "Mac.dmg",
        "appimage": "Linux.AppImage",
        "deb": "Linux.deb",
    }.items():
        assert n[key] == "mzLab-1.0.0-" + suffix


def test_the_page_links_one_download_per_system():
    t = note_release.testo("v1.0.0", "mzCommons/mzlab", "**Known problems:**\n- x\n")
    assert t.count("/releases/download/") == 3
    assert "Other downloads" not in t and "mzlab-cli" not in t and "mzlab-mcp" not in t
    assert [line.split("|")[1].strip() for line in t.splitlines() if line.startswith("| ")] == [
        "System", "Windows (Intel, AMD)", "Mac", "Linux (Intel, AMD)"
    ]
    for k in ("windows", "mac", "appimage"):
        assert f"https://github.com/mzCommons/mzlab/releases/download/v1.0.0/{note_release.nomi('1.0.0')[k]})" in t
    assert "\n\n**Known problems:**\n- x\n\n[All changes](https://github.com/mzCommons/mzlab/blob/v1.0.0/CHANGELOG.md)" in t      # the tag: main has the version later
    assert len(t.splitlines()) < 20 and "\n\n\n" not in note_release.testo("v1.0.0", "mzCommons/mzlab", "")


def test_the_doi_is_the_one_of_every_version():
    assert note_release.DOI in (ROOT / "CITATION.cff").read_text(encoding="utf-8")


def test_the_names_of_the_command_line_are_fixed():
    # tools/install.sh fetches them from releases/latest/download/
    n = note_release.nomi("1.0.0")
    assert n["cli_x86_64"] == "mzlab-cli-linux-x86_64" and n["cli_aarch64"] == "mzlab-cli-linux-aarch64"
    assert n["cli_mac"] == "mzlab-cli-macos-aarch64" and n["cli_mac_intel"] == "mzlab-cli-macos-x86_64"
    assert n["cli_win"] == "mzlab-cli-windows-x86_64.exe" and n["cli_win_arm"] == "mzlab-cli-windows-aarch64.exe"


def test_every_command_line_binary_has_its_compressed_name():
    import package_indexes as pk
    n = note_release.nomi("1.0.0")
    assert {n[k] for k in n if k.startswith("cli_") and k.endswith(("_xz", "_zip"))} == {pk.packed_name(c) for c in pk.CLI}


def test_the_libraries_zip_is_named():
    assert note_release.nomi("1.0.0")["librerie"] == "mzLab-libraries-1.0.0.zip"
