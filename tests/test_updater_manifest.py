"""tools/updater_manifest.py: latest.json of a release for the desktop app's self-update (names from tools/note_release.py)."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import note_app_main as n  # noqa: E402
import updater_manifest as um  # noqa: E402


def _dist(tmp: Path, which: list[str]) -> Path:
    for n in which:
        (tmp / (n + ".sig")).write_text(f"sig-of-{n}\n")
    return tmp


def test_every_platform_points_at_its_release_file(tmp_path, capsys):
    v = "2.5.0"
    names = [f"mzLab-{v}-Mac-aarch64.app.tar.gz", f"mzLab-{v}-Windows.exe", f"mzLab-{v}-Linux.AppImage", f"mzLab-{v}-Windows-ARM64.exe", f"mzLab-{v}-Linux.deb",
             f"mzLab-{v}-Windows-portable.zip", f"mzLab-{v}-Mac-x86_64.app.tar.gz"]
    _dist(tmp_path, names)
    assert um.main(["--tag", "v2.5.0", "--repo", "o/r", "--dist", str(tmp_path)]) == 0
    m = json.loads(capsys.readouterr().out)
    assert m["version"] == v and m["pub_date"].endswith("Z")
    base = "https://github.com/o/r/releases/download/v2.5.0/"
    # a Mac takes the program of its processor only
    assert m["platforms"]["darwin-aarch64"] == {"url": base + names[0], "signature": f"sig-of-{names[0]}"}
    assert m["platforms"]["darwin-x86_64"] == {"url": base + names[6], "signature": f"sig-of-{names[6]}"}
    assert m["platforms"]["windows-x86_64"]["url"] == base + names[1]
    assert m["platforms"]["linux-x86_64"]["signature"] == f"sig-of-{names[2]}"
    assert m["platforms"]["windows-aarch64"]["url"] == base + names[3]
    assert m["platforms"]["linux-x86_64-deb"] == {"url": base + names[4], "signature": f"sig-of-{names[4]}"}
    assert m["platforms"]["windows-x86_64-portable"]["url"] == base + names[5]
    assert sorted(m["platforms"]) == ["darwin-aarch64", "darwin-x86_64", "linux-x86_64", "linux-x86_64-deb", "windows-aarch64", "windows-x86_64", "windows-x86_64-portable"]


def test_the_app_asks_for_the_names_of_the_manifest():
    """A package with its own entry: the name built by the app must be a line of latest.json."""
    rust = (Path(__file__).resolve().parents[1] / "crates/mzlab-desktop/src/selfupdate_place.rs").read_text(encoding="utf-8")
    assert 'format!("linux-{arch}-deb")' in rust and 'format!("windows-{arch}-portable")' in rust
    assert {"linux-x86_64-deb", "windows-x86_64-portable"} <= set(um.PLATFORMS)


def test_a_build_of_main_has_its_own_list_with_the_fixed_names(tmp_path, capsys):
    names = set(n.UPDATE_NAMES.values())
    _dist(tmp_path, sorted(names))
    v = "2.5.1-main.203001020304"
    assert um.main(["--build-of-main", v, "--repo", "o/r", "--dist", str(tmp_path)]) == 0
    m = json.loads(capsys.readouterr().out)
    assert m["version"] == v and set(m["platforms"]) == set(um.PLATFORMS)
    base = "https://github.com/o/r/releases/download/app-prebuilt/"
    assert {p["url"] for p in m["platforms"].values()} == {base + x for x in names}
    assert all(p["signature"] == "sig-of-" + p["url"].removeprefix(base) for p in m["platforms"].values())
    assert m["platforms"]["linux-x86_64-deb"]["url"].endswith(".deb") and m["platforms"]["darwin-aarch64"]["url"].endswith("Mac-aarch64.app.tar.gz")
    # every one of them is a file that app-main.yml uploads
    assert names <= {f[2] for f in n.FILES + n.UPDATE_FILES}


def test_no_signature_means_no_manifest(tmp_path):
    assert um.main(["--tag", "v2.5.0", "--repo", "o/r", "--dist", str(tmp_path)]) == 3


def test_some_signatures_missing_is_an_error(tmp_path, capsys):
    _dist(tmp_path, ["mzLab-2.5.0-Windows.exe"])
    assert um.main(["--tag", "v2.5.0", "--repo", "o/r", "--dist", str(tmp_path)]) == 1
    assert "darwin-aarch64" in capsys.readouterr().err


def test_committed_config_has_no_key_and_binds_the_version():
    """The key is added only at build time (desktop.yml); the signature must name the announced version (no replay of an old file)."""
    conf = json.loads((Path(__file__).resolve().parents[1] / "crates/mzlab-desktop/tauri.conf.json").read_text())
    up = conf["plugins"]["updater"]
    assert up["pubkey"] == "" and up["requireSignedVersion"] is True
    # new owner first, old one as fallback until the move (docs/agenti/org-move.md)
    assert up["endpoints"] == [
        "https://github.com/mzCommons/mzlab/releases/latest/download/latest.json",
        "https://github.com/Freeesta/mzlab/releases/latest/download/latest.json",
    ]
    assert "createUpdaterArtifacts" not in conf["bundle"]
