"""tools/pre_pr.py: fast round by default in the cloud, documents-only round, exit code of the fast round."""
import importlib.util
import os
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent


def load():
    sys.path.insert(0, str(ROOT / "tools"))
    s = importlib.util.spec_from_file_location("pre_pr", ROOT / "tools" / "pre_pr.py")
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m


def test_cloud_from_variable(monkeypatch):
    m = load()
    monkeypatch.setenv("CLAUDE_CODE_REMOTE", "true")
    assert m.in_cloud()


def test_doc_only_uses_the_ci_doc_only_list():
    m = load()
    assert m.ci_solo_doc.solo(["docs/agenti/test.md", "CLAUDE.md"])
    assert not m.ci_solo_doc.solo(["docs/agenti/test.md", "tools/pre_pr.py"])
    assert not m.ci_solo_doc.solo([])


def test_doc_only_steps_are_cheap():
    names = [n for n, _ in load().doc_only_steps()]
    assert names[:2] == ["code map", "size limits"]
    assert not any("clippy" in n or "e2e" in n for n in names)


def test_quick_tests_run_before_a_push_in_every_round():
    m = load()
    run = ["tools/ci_quick_tests.py", "--run"]
    for veloce in (True, False):
        assert [c[1:] for n, c in m.steps(False, veloce) if n.startswith("quick tests")] == [run]
    assert [c[1:] for n, c in m.doc_only_steps() if n.startswith("document tests")] == [run + ["--docs"]]


def test_fast_does_not_exit_2_for_e2e():
    text = (ROOT / "tools" / "pre_pr.py").read_text(encoding="utf-8")
    assert "--full" in text and "return 2" in text and "if veloce and not solo_doc" in text


def test_ui_paths_default_to_normal_checks():
    m = load()
    for path in ("mzlab/web/toolbar-groups.js", "mzlab/web/spectrum-list.css", "mzlab/web/modal.html",
                 "mzlab/web/lang/en/channels.js", "mzlab/web/lang/contesto/channels.json", "tests_e2e/e2e_spectrum_list.py"):
        assert m.ui_path(path), path
    for path in ("mzlab/web/index.html", "mzlab/web/app.css", "mzlab/web/explore.js", "mzlab/web/commands.js",
                 "mzlab/web/integra-batch-entry.js", "mzlab/web/rust-worker.js", "mzlab/web/unknown.js",
                 "tests_e2e/lib.py", "crates/mzlab-core/src/lib.rs", "tests_e2e/../tools/e2e_x.py", "README.md"):
        assert not m.ui_path(path), path


def test_ui_requires_explicit_local_selection(monkeypatch):
    m = load()
    for flags in ([], ["--fast"], ["--full"], ["--ui", "--full"], ["--ui", "--no-e2e"], ["--ui", "--fast"]):
        assert not m.ui_selection(flags)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert not m.ui_selection(["--ui"])


def test_ui_branch_and_working_tree(monkeypatch, tmp_path):
    m = load()
    monkeypatch.setattr(m, "ROOT", tmp_path)
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    args = ["--ui"]

    def git(*cmd):
        subprocess.run(["git", *cmd], cwd=tmp_path, check=True, capture_output=True)

    git("init", "-q")
    shared = tmp_path / "tests_e2e/lib.py"
    shared.parent.mkdir()
    shared.write_text("")
    git("add", ".")
    git("-c", "user.name=Test", "-c", "user.email=test@example.org", "commit", "-qm", "base")
    assert not m.ui_selection(args)  # missing origin/main
    git("update-ref", "refs/remotes/origin/main", "HEAD")
    assert not m.ui_selection(args)
    script = shared.with_name("e2e_probe.py")
    script.write_text("")
    assert m.ui_selection(args) == ["e2e_probe"]
    git("add", ".")
    git("-c", "user.name=Test", "-c", "user.email=test@example.org", "commit", "-qm", "test")
    assert m.ui_selection(args) == ["e2e_probe"]
    (tmp_path / "unknown").touch()
    assert not m.ui_selection(args)
    (tmp_path / "unknown").unlink()
    shared.rename(shared.with_name("e2e_shared.py"))
    assert not m.ui_selection(args)
    git("add", "-A")
    assert not m.ui_selection(args)


def test_ui_plan_preserves_guards_and_runs_named_chromium(monkeypatch):
    m = load()
    monkeypatch.setattr(m, "changed", lambda *paths: True)
    plan = dict(m.steps(True, ui=["e2e_spectrum_list"]))
    assert all(k in plan for k in ("size limits", "languages (i18n)", "JS syntax (javascript job)", "type globals", "tsc", "hash CSP"))
    assert "tests/test_comandi.py" in plan["UI guards"] and "tests/test_app_wasm_guard.py" in plan["UI guards"]
    assert plan["UI Chromium"][2:] == ["--browser", "chromium", "--only", "e2e_spectrum_list", "--show-ok"]
    assert not any("ci_quick_tests.py" in " ".join(cmd) for cmd in plan.values())


def test_ui_worktree_revert_does_not_hide_core(monkeypatch, tmp_path):
    m = load()
    monkeypatch.setattr(m, "ROOT", tmp_path)
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    script = tmp_path / "tests_e2e/e2e_probe.py"
    script.parent.mkdir()
    script.touch()
    for core in (1, 2):
        outputs = iter(["base", "tests_e2e/e2e_probe.py\0" + ("core.rs\0" if core == 1 else ""),
                        "core.rs\0" if core == 2 else "", "", ""])
        monkeypatch.setattr(subprocess, "check_output", lambda *a, **k: next(outputs))
        assert not m.ui_selection(["--ui"])


def test_ui_chromium_requires_all_results():
    m = load()
    scripts = ["e2e3", "e2e_demo"]
    assert m.chromium_complete(scripts, "- OK   e2e3 (1 s)\n- OK   e2e_demo (3 s)")
    for missing in ("", "- SKIP e2e_demo", "- NOTO e2e_demo", "- OK   e2e_demo_extra"):
        assert not m.chromium_complete(scripts, "- OK   e2e3 (1 s)\n" + missing)


def test_ui_keeps_web_smoke_and_falls_back_without_coverage(monkeypatch, tmp_path):
    m = load()
    monkeypatch.setattr(m, "ROOT", tmp_path)
    monkeypatch.delenv("CI", raising=False)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    path = "mzlab/web/tooltip.js"
    (tmp_path / path).parent.mkdir(parents=True)
    (tmp_path / path).touch()
    monkeypatch.setattr(subprocess, "check_output", lambda args, **k: path + "\0" if args[1] == "ls-files" else "base" if args[1] == "merge-base" else "")
    monkeypatch.setattr(m.verifica_aree, "covers", lambda: [])
    assert not m.ui_selection(["--ui"])
    monkeypatch.setattr(m.verifica_aree, "covers", lambda: [(path, "e2e_tooltip")])
    assert m.ui_selection(["--ui"]) == ["e2e3", "e2e_tooltip"]


def test_steps_run_without_the_git_location_variables_and_core_bare_is_watched(monkeypatch, tmp_path):
    pre_pr = load()
    monkeypatch.setenv("GIT_DIR", str(tmp_path))
    env = pre_pr.clean_env()
    assert "GIT_DIR" not in env and env["PATH"] == os.environ["PATH"]
    subprocess.run(["git", "init", "-q"], cwd=tmp_path, check=True, env=env)
    monkeypatch.setattr(pre_pr, "ROOT", tmp_path)
    assert pre_pr.bare_flag() == "false"
    subprocess.run(["git", "config", "core.bare", "true"], cwd=tmp_path, check=True, env=env)
    assert pre_pr.bare_flag() == "true"


def test_release_branch_checks_only_the_files_of_the_push(monkeypatch, tmp_path):
    m = load()
    remote, work = tmp_path / "remote.git", tmp_path / "work"
    work.mkdir()

    def git(*cmd):
        subprocess.run(["git", "-c", "user.name=Test", "-c", "user.email=test@example.org", *cmd], cwd=work, check=True, capture_output=True, env=m.clean_env())

    def commit(name):
        (work / name).write_text(name)
        git("add", name)
        git("commit", "-qm", name)

    subprocess.run(["git", "init", "--bare", "-q", str(remote)], check=True, env=m.clean_env())
    git("init", "-q")
    git("remote", "add", "origin", str(remote))
    commit("base")
    git("update-ref", "refs/remotes/origin/main", "HEAD")
    git("tag", "v1.0.0")
    git("checkout", "-qb", "release/1.0")
    commit("earlier")
    monkeypatch.setattr(m, "ROOT", work)
    monkeypatch.setattr(m.agent_checkpoint, "ROOT", work)
    monkeypatch.delenv("MZLAB_TASK", raising=False)
    monkeypatch.delenv("MZLAB_CLAIMS_DB", raising=False)
    monkeypatch.setenv("MZLAB_CLOUD", "1")
    import cloud_claims

    def claim(path):
        claims = {"OTHER": dict(branch="claude/other", owner="Claude", paths=[path], expires=2**40)}
        claims["MINE"] = dict(branch="release/1.0", owner="Claude", paths=["base", "earlier", "new", "loose"], expires=2**40, checkout="me")
        monkeypatch.setattr(cloud_claims, "read", lambda: ({}, claims))
        monkeypatch.setattr(cloud_claims, "checkout_id", lambda: "me")

    # not on GitHub yet: everything since the last release tag
    claim("earlier")
    assert m.files_cambiati() == ["earlier"]
    with pytest.raises(SystemExit, match="OTHER"):
        m.agent_checkpoint.snapshot()
    # once pushed, only the new files count, for the claim check and for the steps
    git("push", "-q", "origin", "release/1.0")
    commit("new")
    (work / "loose").touch()
    assert m.files_cambiati() == ["new", "loose"]
    assert m.changed("new") and not m.changed("earlier")
    m.agent_checkpoint.snapshot()
    for path in ("new", "loose"):
        claim(path)
        with pytest.raises(SystemExit, match="OTHER"):
            m.agent_checkpoint.snapshot()
    # any other branch still compares with origin/main
    git("checkout", "-qb", "claude/topic")
    assert m.agent_checkpoint.base_ref(work) == "origin/main"
    assert m.files_cambiati() == ["earlier", "new", "loose"]
