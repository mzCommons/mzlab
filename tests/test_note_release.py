"""Names of the release files and the download table of the release notes (tools/note_release.py)."""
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


def test_table_links_every_installer_and_keeps_the_changelog():
    t = note_release.testo("v1.0.0", "mzCommons/mzlab", "### Added\n- x\n")
    assert t.startswith("| Your computer | Download |")
    for k in ("windows", "windows_arm", "windows_offline", "windows_portable", "mac", "appimage", "deb"):
        assert f"https://github.com/mzCommons/mzlab/releases/download/v1.0.0/{note_release.nomi('1.0.0')[k]})" in t
    assert t.rstrip().endswith("- x")


def test_table_links_the_linux_cli_binaries():
    n = note_release.nomi("1.0.0")
    t = note_release.testo("v1.0.0", "mzCommons/mzlab", "x\n")
    # Fixed names: tools/install.sh fetches them from releases/latest/download/.
    assert n["cli_x86_64"] == "mzlab-cli-linux-x86_64" and n["cli_aarch64"] == "mzlab-cli-linux-aarch64"
    assert n["cli_mac"] == "mzlab-cli-macos-aarch64" and n["cli_mac_intel"] == "mzlab-cli-macos-x86_64"
    assert n["cli_win"] == "mzlab-cli-windows-x86_64.exe" and n["cli_win_arm"] == "mzlab-cli-windows-aarch64.exe"
    for k in ("cli_x86_64", "cli_aarch64", "cli_mac", "cli_mac_intel", "cli_win", "cli_win_arm"):
        assert f"/releases/download/v1.0.0/{n[k]})" in t


def test_table_links_the_compressed_cli_of_every_binary():
    import package_indexes as pk
    n = note_release.nomi("1.0.0")
    t = note_release.testo("v1.0.0", "mzCommons/mzlab", "x\n")
    packed = {n[k] for k in n if k.startswith("cli_") and k.endswith(("_gz", "_zip"))}
    assert packed == {pk.packed_name(c) for c in pk.CLI}
    assert all(f"/releases/download/v1.0.0/{p})" in t for p in packed)


def test_the_libraries_zip_is_named_and_linked():
    n = note_release.nomi("1.0.0")
    assert n["librerie"] == "mzLab-libraries-1.0.0.zip"
    assert "mzLab-libraries-1.0.0.zip" in note_release.testo("v1.0.0", "mzCommons/mzlab", "x\n")
