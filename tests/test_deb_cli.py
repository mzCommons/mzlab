"""The Linux .deb carries the plain `mzlab-cli` (a server without GTK cannot start `mzlab`): the package config, the CI build step and the container check stay in step."""
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORKFLOW = (ROOT / ".github/workflows/desktop.yml").read_text()


def test_deb_installs_plain_cli_from_the_ci_build():
    conf = json.loads((ROOT / "crates/mzlab-desktop/tauri.conf.json").read_text())
    files = conf["bundle"]["linux"]["deb"]["files"]
    assert files["/usr/bin/mzlab-cli"] == "cli-bin/mzlab-cli"
    assert "crates/mzlab-desktop/cli-bin/mzlab-cli" in WORKFLOW  # the step that creates the source file
    assert "cli-bin/" in (ROOT / ".gitignore").read_text()


def test_ci_runs_the_deb_cli_in_a_container_without_a_desktop():
    assert "dpkg-deb -x" in WORKFLOW and "ubuntu:22.04 /pkg/usr/bin/mzlab-cli commands --json" in WORKFLOW
