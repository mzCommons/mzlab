"""The site is published after a smoke round on the very artifact `deploy` publishes (pages.yml `smoke`, tools/ci_sito_pages.py): the unpacked site is
the one the e2e open, nothing is built again, and no job waits for the other workflows of main."""
import io
import os
import sys
import tarfile
import time
from pathlib import Path

import pytest
import yaml

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import ci_sito_pages as sp  # noqa: E402
import prepara_sito  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
BUILT = ["index.html", "static/wasm/mzlab_wasm_bg.wasm", "static/wasm-lib/mzlab_lib_wasm.js", "static/wasm-lettori/manifest.json", "static/wasm-feat/flowcal/mzlab_flowcal_wasm_bg.wasm"]
OLD = 1_600_000_000  # 2020: the time the files had in the job that built them


def artifact(path: Path, names: list[str]) -> Path:
    """A tar like the one of actions/upload-pages-artifact: `./name` members with the time of their build."""
    with tarfile.open(path, "w") as t:
        for n in names:
            info = tarfile.TarInfo("./" + n)
            info.size, info.mtime = 3, OLD
            t.addfile(info, io.BytesIO(b"abc"))
    return path


@pytest.fixture
def checkout(tmp_path, monkeypatch):
    """A tree with the sources tools/prepara_sito.py compares the site with, checked out after the site was built."""
    for rel in ("Cargo.lock", "mzlab/web/index.html", "crates/x/src/lib.rs"):
        (tmp_path / rel).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / rel).write_text("x", encoding="utf-8")
        os.utime(tmp_path / rel, (time.time() - 60,) * 2)      # the clock of Windows moves by 16 ms: a file of the same instant can look newer than the site
    monkeypatch.setattr(prepara_sito, "ROOT", tmp_path)
    return tmp_path


def test_the_unpacked_artifact_is_the_site_the_e2e_open(checkout, capsys):
    assert sp.main([str(artifact(checkout / "artifact.tar", BUILT + ["static/build.json"]))]) == 0
    assert prepara_sito.up_to_date() and (checkout / "site" / "static" / "build.json").read_bytes() == b"abc"
    assert "6 files" in capsys.readouterr().out


def test_with_the_times_of_its_build_the_site_would_be_built_again(checkout):
    """Why every file gets the time of now: the checkout is newer than the build, and tools/prepara_sito.py would replace the site under test."""
    assert sp.main([str(artifact(checkout / "artifact.tar", BUILT))]) == 0
    os.utime(checkout / "site" / BUILT[1], (OLD, OLD))
    assert not prepara_sito.up_to_date()


def test_an_artifact_without_the_engine_is_refused(checkout, capsys):
    assert sp.main([str(artifact(checkout / "artifact.tar", BUILT[:1]))]) == 1
    assert "would build another one" in capsys.readouterr().err


def test_an_existing_site_is_never_mixed_with_the_artifact(checkout):
    (checkout / "site").mkdir()
    with pytest.raises(SystemExit, match="already exists"):
        sp.main([str(artifact(checkout / "artifact.tar", BUILT))])


def test_a_member_outside_the_site_is_refused(checkout):
    with pytest.raises(tarfile.FilterError):
        sp.unpack(artifact(checkout / "artifact.tar", ["../escaped.txt"]), checkout / "site")
    assert not (checkout / "escaped.txt").exists()


def jobs(rel: str = ".github/workflows/pages.yml") -> dict:
    return yaml.safe_load((ROOT / rel).read_text(encoding="utf-8"))["jobs"]


def runs(job: dict) -> list[str]:
    return [s["run"] for s in job["steps"] if "run" in s]


def test_deploy_waits_for_the_smoke_round_and_for_no_other_workflow():
    j = jobs()
    # no job that waits for other workflows; other quick trials of the assembled site may stand beside `smoke`
    assert "gate" not in j and {"assemble", "smoke"} <= set(j["deploy"]["needs"]) and j["smoke"]["needs"] == "assemble"
    assert all(j[n]["needs"] == "assemble" for n in j["deploy"]["needs"] if n != "assemble")
    cond = j["deploy"]["if"]
    assert "github.ref == 'refs/heads/main'" in cond and "needs.assemble.result == 'success'" in cond
    # green, or skipped where the job cannot run (a fork): never a red or cancelled round
    assert "(needs.smoke.result == 'success' || (needs.smoke.result == 'skipped' && !contains(fromJSON('[\"Freeesta/mzlab\",\"mzCommons/mzlab\"]'), github.repository)))" in cond
    assert j["smoke"]["if"] == "contains(fromJSON('[\"Freeesta/mzlab\",\"mzCommons/mzlab\"]'), github.repository)"


def test_the_smoke_round_opens_the_published_artifact_and_builds_nothing():
    smoke = jobs()["smoke"]
    got = [s for s in smoke["steps"] if s.get("uses", "").startswith("actions/download-artifact@")]
    assert len(got) == 1 and got[0]["with"] == {"name": "github-pages", "path": "pages-artifact"}
    cmds = runs(smoke)
    unpack = next(i for i, c in enumerate(cmds) if "tools/ci_sito_pages.py pages-artifact/artifact.tar" in c)
    tests = next(i for i, c in enumerate(cmds) if "tools/verifica.py" in c)
    assert unpack < tests and "--smoke" in cmds[tests] and "--browser chromium" in cmds[tests]
    assert not [c for c in cmds if "build_site.py" in c or "cargo " in c or "prepara_sito.py" in c or "wasm" in c]
    # it only reads: the right to publish stays with `deploy`
    assert "permissions" not in smoke and set(jobs()["deploy"]["permissions"]) >= {"pages", "id-token"}


def test_the_round_is_the_one_of_the_pull_request_browser_check():
    shard = " ".join(runs(jobs(".github/workflows/test.yml")["browser-shard"]))
    assert "tools/verifica.py --browser chromium --smoke" in shard
    assert "tools/verifica.py --browser chromium --smoke" in " ".join(runs(jobs()["smoke"]))


@pytest.mark.parametrize("wf", ["test.yml", "rust.yml", "sito-rust.yml"])
def test_main_is_still_tested_on_every_push(wf):
    """The deploy no longer waits for these workflows; a break of main must still show on main."""
    text = (ROOT / ".github" / "workflows" / wf).read_text(encoding="utf-8")
    on = text[text.index("\non:"):text.index("\npermissions:")]
    assert "  push:\n    branches: [main]\n" in on and "paths" not in on.split("  push:")[1].split("\n  pull_request")[0]


def test_no_workflow_polls_the_checks_of_main():
    for p in sorted((ROOT / ".github" / "workflows").glob("*.yml")):
        assert 'ci_cancello.py "$GITHUB_SHA"' not in p.read_text(encoding="utf-8"), p.name
