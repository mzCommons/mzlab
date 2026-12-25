"""tools/package_indexes.py: MCP bundles hold a runnable binary and a valid manifest; the registry entry, the Homebrew formula and the winget
manifests take every checksum from SHA256SUMS and refuse a release that lacks a file."""
import json
import stat
import sys
import tarfile
import zipfile
from pathlib import Path

import pytest
import yaml

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import package_indexes as pk  # noqa: E402

V = "9.8.7"


def fake_sums(names):
    return "\n".join(f"{i:064x}  {n}" for i, n in enumerate(names, 1)) + "\n"


def release_names():
    return list(pk.CLI) + [pk.bundle_name(V, c) for c in pk.CLI] + [f"mzLab-{V}-Windows.exe", f"mzLab-{V}-Windows-ARM64.exe"]


def test_each_cli_binary_gets_a_bundle_with_an_executable_server_and_its_platform(tmp_path):
    for c in pk.CLI:
        (tmp_path / c).write_bytes(b"\x7fELF fake")
    made = pk.build_bundles(V, tmp_path)
    assert len(made) == len(pk.CLI) and all("mcp" in p.name for p in made)
    with zipfile.ZipFile(tmp_path / pk.bundle_name(V, "mzlab-cli-windows-x86_64.exe")) as z:
        man = json.loads(z.read("manifest.json"))
        assert man["server"]["entry_point"] == "server/mzlab-cli.exe" and man["compatibility"]["platforms"] == ["win32"]
        assert man["server"]["mcp_config"]["args"] == ["mcp", "--root", "${user_config.root}"] and "icon.png" in z.namelist()
    with zipfile.ZipFile(tmp_path / pk.bundle_name(V, "mzlab-cli-macos-aarch64")) as z:
        assert stat.S_IMODE(z.getinfo("server/mzlab-cli").external_attr >> 16) == 0o755


def test_manifests_take_their_checksums_from_sha256sums(tmp_path):
    sums = pk.parse_sums(fake_sums(release_names()))
    pk.write_manifests(V, sums, tmp_path)
    server = json.loads((tmp_path / "server.json").read_text())
    assert server["name"] == pk.MCP_NAME and server["version"] == V and len(server["description"]) <= 100
    assert {p["fileSha256"] for p in server["packages"]} == {sums[pk.bundle_name(V, c)] for c in pk.CLI}
    rb = (tmp_path / "Formula" / "mzlab-cli.rb").read_text()
    assert sums["mzlab-cli-macos-aarch64"] in rb and sums["mzlab-cli-linux-x86_64"] in rb and f'version "{V}"' in rb
    inst = (tmp_path / "winget" / "manifests" / "m" / "mzCommons" / "mzLab" / V / "mzCommons.mzLab.installer.yaml").read_text()
    assert sums[f"mzLab-{V}-Windows-ARM64.exe"].upper() in inst and "InstallerType: nullsoft" in inst and "ProductCode: mzLab" in inst      # productName of tauri.conf.json


def test_each_cli_binary_gets_a_compressed_copy_with_the_same_content(tmp_path):
    for c in pk.CLI:
        (tmp_path / c).write_bytes(c.encode() * 50)
    first = {p.name: p.read_bytes() for p in pk.pack_cli(tmp_path)}
    assert {p.name: p.read_bytes() for p in pk.pack_cli(tmp_path)} == first and set(first) == {pk.packed_name(c) for c in pk.CLI}
    with tarfile.open(tmp_path / "mzlab-cli-linux-x86_64.tar.xz") as t:
        m, = t.getmembers()
        assert (m.name, m.mode, t.extractfile(m).read()) == ("mzlab-cli", 0o755, (tmp_path / "mzlab-cli-linux-x86_64").read_bytes())
    with zipfile.ZipFile(tmp_path / "mzlab-cli-windows-aarch64.zip") as z:
        assert z.namelist() == ["mzlab-cli-windows-aarch64.exe"] and z.read(z.namelist()[0]) == b"mzlab-cli-windows-aarch64.exe" * 50


def test_the_formula_takes_the_compressed_binary_when_the_release_has_it():
    names = release_names()
    old = pk.formula(V, pk.parse_sums(fake_sums(names)))
    sums = pk.parse_sums(fake_sums(names + [pk.packed_name(c) for c in pk.CLI]))
    new = pk.formula(V, sums)
    assert ".tar.xz" not in old and new.count('.tar.xz"\n') == 4 and sums["mzlab-cli-macos-aarch64.tar.xz"] in new


def test_the_release_packs_before_the_checksums():
    yml = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
    last = yml.index("mzlab-cli-windows-aarch64.exe\n")
    assert last < yml.index("package_indexes.py pack --dist dist") < yml.index("sha256sum * > SHA256SUMS")


def test_a_missing_release_file_stops_the_manifests(tmp_path):
    sums = pk.parse_sums(fake_sums(release_names()[:-1]))
    with pytest.raises(SystemExit, match="Windows-ARM64"):
        pk.write_manifests(V, sums, tmp_path)


def test_winget_files_can_be_written_alone_for_a_release_without_bundles(tmp_path):
    exes = [f"mzLab-{V}-Windows.exe", f"mzLab-{V}-Windows-ARM64.exe"]
    (tmp_path / "SUMS").write_text(fake_sums(exes))
    pk.main(["manifests", "--version", V, "--sums", str(tmp_path / "SUMS"), "--out", str(tmp_path / "out"), "--only", "winget"])
    files = [p for p in (tmp_path / "out").rglob("*") if p.is_file()]
    assert {p.name for p in files} == {f"mzCommons.mzLab{end}.yaml" for end in ("", ".installer", ".locale.en-US")}
    assert all(p.parent.name == V and b"\r" not in p.read_bytes() for p in files)
    docs = {p.name: yaml.safe_load(p.read_text(encoding="utf-8")) for p in files}      # a colon in a text needs quotes, or winget refuses the file
    assert docs["mzCommons.mzLab.locale.en-US.yaml"]["ShortDescription"] == pk.SUMMARY and len(pk.SUMMARY) <= 256
    assert {d["PackageVersion"] for d in docs.values()} == {V}


def test_the_winget_check_never_submits():
    yml = (ROOT / ".github" / "workflows" / "packaging.yml").read_text(encoding="utf-8")
    job = yml[yml.index("\n  winget:"):yml.index("\n  winget-update:")]
    assert job.count("winget validate --manifest") == 2 and "secrets." not in job and "wingetcreate" not in yml
