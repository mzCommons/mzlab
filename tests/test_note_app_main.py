"""tools/note_app_main.py (notes and file names of the rolling pre-release) and the shape of .github/workflows/app-main.yml:
a pre-release that cannot pass for a release, one write-access job, no secret, no version tag."""
import json
import re
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import note_app_main as n  # noqa: E402

SHA = "0123456789abcdef0123456789abcdef01234567"
WF = (ROOT / ".github/workflows/app-main.yml").read_text(encoding="utf-8")
DESKTOP = (ROOT / ".github/workflows/desktop.yml").read_text(encoding="utf-8")


def test_notes_name_the_commit_the_dates_and_the_mac_steps():
    t = n.notes("mzCommons/mzlab", SHA, "2026-11-26", "2026-11-26T10:00Z")
    assert SHA in t and f"`{SHA[:12]}`" in t and "2026-11-26T10:00Z" in t and "Commit date: 2026-11-26" in t
    assert t.startswith("**Preview build for testing.**")
    assert "[latest stable release](https://github.com/mzCommons/mzlab/releases/latest)" in t
    assert "not published" not in t
    assert "SHA256SUMS" in t and "mzLab-<version>" not in t
    assert "right-click" in t and "xattr -dr com.apple.quarantine" in t and "Open Anyway" in t
    for _, _, name in n.FILES:
        assert f"releases/download/app-prebuilt/{name}" in t
    assert "cli-prebuilt" in t and "Source and license" not in t and "Preview builds" not in t


def test_notes_refuse_a_short_commit():
    with pytest.raises(ValueError):
        n.notes("mzCommons/mzlab", "abc123", "d", "b")


def test_names_are_fixed_and_unique():
    names = [f[2] for f in n.FILES + n.UPDATE_FILES] + [n.BUILD_ASSET, n.UPDATE_ASSET]
    assert len(set(names)) == len(names) and not any(re.search(r"\d+\.\d+\.\d+", x) for x in names)
    out = subprocess.run([sys.executable, str(ROOT / "tools/note_app_main.py"), "--names"], capture_output=True, text=True, check=True).stdout
    assert out.splitlines() == ["|".join(f) for f in n.FILES + n.UPDATE_FILES]


def test_cli_exit_codes():
    run = lambda *a: subprocess.run([sys.executable, str(ROOT / "tools/note_app_main.py"), *a], capture_output=True, text=True)  # noqa: E731
    assert run("--repo", "mzCommons/mzlab", "--sha", SHA).returncode == 0
    assert run("--repo", "mzCommons/mzlab", "--sha", "nope").returncode == 2
    assert run().returncode == 2


def test_artifacts_match_what_desktop_yml_uploads():
    # the upload step names them `mzlab-desktop-<runner.os>`, or the matrix suffix (Windows ARM64 would clash with the x64 name)
    assert "name: mzlab-desktop-${{ matrix.suffix || runner.os }}" in DESKTOP and '"suffix":"Windows-arm64"' in DESKTOP
    assert {a for a, _, _ in n.FILES} == {"mzlab-desktop-macOS", "mzlab-desktop-Windows", "mzlab-desktop-Windows-arm64", "mzlab-desktop-Linux"}


def test_workflow_is_a_rolling_prerelease_not_a_release():
    assert "--prerelease --latest=false" in WF and "TAG: app-prebuilt" in WF
    assert not re.search(r"git tag|--latest(?!=false)|secrets\.", WF)
    assert "uses: ./.github/workflows/desktop.yml" in WF
    # three times a day, a version tag and by hand; never on every push to main, never a pull request
    on = WF.split("\npermissions:")[0]
    assert 'cron: "7 6,12,18 * * *"' in on and 'tags: ["v*"]' in on and "workflow_dispatch" in on
    assert "branches:" not in on and "pull_request" not in on
    # only main or a version tag publishes (a leftover test branch would fail here)
    assert "if: github.ref == 'refs/heads/main' || startsWith(github.ref, 'refs/tags/v')\n" in WF and WF.count("refs/heads/") == 1
    # the build waits for the plan
    assert "needs: plan\n    if: needs.plan.outputs.build == 'true'" in WF and "--plan --event" in WF
    # a newer run cancels a build, never a publish: no workflow-level group, one group per job
    assert not re.search(r"^concurrency:", WF, re.M)
    build, publish = WF.split("  publish:")
    assert "group: app-main-build\n      cancel-in-progress: true" in build and "group: app-main-publish\n      cancel-in-progress: false" in publish
    # only the publish job writes
    assert WF.count("contents: write") == 1 and WF.index("contents: write") > WF.index("  publish:")


def test_plan_builds_only_when_the_app_changed():
    a, b = "a" * 40, "b" * 40
    assert n.plan("workflow_dispatch", a, a) == (True, "started by hand")
    assert n.plan("schedule", a, "none")[0] and n.plan("schedule", a, "garbage")[0]
    assert n.plan("schedule", a, a) == (False, "the published build is this commit")
    assert not n.plan("schedule", a, b, diff=lambda *_: ["docs/agenti/issue-workflow.md", "tests/test_x.py"])[0]
    for f in ("crates/mzlab-core/src/lib.rs", "mzlab/web/app.js", "Cargo.lock", ".github/workflows/desktop.yml", "docs/users/download.md"):
        assert n.plan("push", a, b, diff=lambda *_, f=f: ["README.md", f])[0], f
    # git cannot compare (a commit gone after a force push, a shallow clone): build
    assert n.plan("schedule", a, b, diff=lambda *_: None)[0]


def test_plan_cli():
    run = lambda *a: subprocess.run([sys.executable, str(ROOT / "tools/note_app_main.py"), *a], capture_output=True, text=True)  # noqa: E731
    out = run("--plan", "--event", "schedule", "--head", SHA, "--last", SHA)
    assert out.returncode == 0 and out.stdout == "build=false\n" and "skip" in out.stderr
    assert run("--plan", "--event", "workflow_dispatch", "--head", SHA).stdout == "build=true\n"
    assert run("--plan", "--event", "schedule", "--head", "nope").returncode == 2


def test_desktop_yml_has_no_push_trigger_that_would_cancel_the_call():
    on = DESKTOP.split("jobs:")[0]
    assert not re.search(r"^  push:", on, re.M) and "workflow_call" in on



def test_build_asset_is_what_the_app_reads():
    # the app's opt-in notice reads exactly this asset of app-prebuilt; the workflow writes it before SHA256SUMS so it is kept and summed
    rel = (ROOT / "crates/mzlab-desktop/src/release.rs").read_text(encoding="utf-8")
    assert f'releases/download/app-prebuilt/{n.BUILD_ASSET}"' in rel
    assert n.BUILD_ASSET not in {f[2] for f in n.FILES}
    assert WF.index("--build-asset") < WF.index("sha256sum")
    run = lambda *a: subprocess.run([sys.executable, str(ROOT / "tools/note_app_main.py"), *a], capture_output=True, text=True)  # noqa: E731
    assert run("--build-asset").stdout.strip() == n.BUILD_ASSET
    out = run("--build-json", "--sha", SHA, "--commit-date", "2026-11-26")
    assert out.returncode == 0 and json.loads(out.stdout) == {"commit": SHA, "date": "2026-11-26"}
    assert run("--build-json", "--sha", "abc123", "--commit-date", "2026-11-26").returncode == 2
    assert run("--build-json", "--sha", SHA, "--commit-date", "unknown").returncode == 2


def test_a_build_is_numbered_between_its_release_and_the_next():
    assert n.build_version("4.2.9", 1893553440) == "4.2.10-main.203001020304"
    with pytest.raises(ValueError):
        n.build_version("4.2.10-main.203001020304", 1893553440)      # numbered twice
    text, version = n.numbered()
    code = json.loads((ROOT / n.CONF).read_text(encoding="utf-8"))
    new = json.loads(text)
    assert new.pop("version") == version and re.fullmatch(r"\d+\.\d+\.\d+-main\.\d{12}", version)
    assert code.pop("version") != version and new == code, "only the number changes"
    run = subprocess.run([sys.executable, str(ROOT / "tools/note_app_main.py"), "--build-version"], capture_output=True, text=True, check=True)
    assert run.stdout.strip() == version


def test_the_app_and_the_workflows_agree_on_the_list_of_the_builds():
    rust = (ROOT / "crates/mzlab-desktop/src/selfupdate_channel.rs").read_text(encoding="utf-8")
    assert f'releases/download/{n.TAG}/{n.UPDATE_ASSET}"' in rust and 'MARK: &str = "-main."' in rust
    # numbered before the installers are built and signed, only for a build of main
    stamp = DESKTOP.index("--stamp")
    assert "if: ${{ inputs.main_build }}" in DESKTOP[stamp - 200:stamp] and stamp < DESKTOP.index("cargo tauri build --features app")
    assert "main_build: true" in WF and "main_build" not in (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
    # the list is taken away before the files change and comes back after them
    away, files, back = (WF.index(x) for x in ('delete-asset "$TAG" "$list"', 'upload "$TAG" out/* ', 'upload "$TAG" "out/$list"'))
    assert away < files < back
