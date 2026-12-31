"""The Linux .deb carries the plain `mzlab-cli` (a server without GTK cannot start `mzlab`): the package config, the CI build step and the container check stay in step."""
import json
import pathlib
import re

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


def test_a_release_package_is_built_as_a_release():
    # an `env` of release.yml is not inherited by the workflow it calls
    step = WORKFLOW.split("- name: Release build (the version without the commit)", 1)[1].split("- name:", 1)[0]
    assert "if: ${{ inputs.published && !inputs.main_build }}" in step and 'echo "MZLAB_RELEASE=1" >> "$GITHUB_ENV"' in step
    at = WORKFLOW.index("- name: Release build (the version without the commit)")
    assert WORKFLOW.index("- name: cargo test") < at < WORKFLOW.index("- name: Plain mzlab-cli for the .deb") < WORKFLOW.index("- name: Installer")
    assert not re.search(r"^\s*MZLAB_RELEASE:", WORKFLOW, re.M)      # no `env:` mapping: an empty value would still count as a release for the app
    called = (ROOT / ".github/workflows/release.yml").read_text().split("uses: ./.github/workflows/desktop.yml", 1)[1].split("\n\n", 1)[0]
    assert "published: true" in called and "main_build" not in called


def test_the_menu_entry_has_one_main_category():
    # Education and Science are both main categories; Chemistry goes under Science
    entry = (ROOT / "crates/mzlab-desktop/linux/main.desktop").read_text()
    assert "\nCategories=Science;Chemistry;\n" in entry
