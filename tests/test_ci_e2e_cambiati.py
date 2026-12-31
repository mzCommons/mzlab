"""tools/ci_e2e_cambiati.py: the job `e2e-cambiati` runs the e2e of the changed files minus the smoke round and the tests of other jobs; a core file runs a bounded safety set, documents only run none."""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import ci_e2e_cambiati as ci  # noqa: E402
import verifica  # noqa: E402


def test_documents_only_run_nothing():
    tests, why = ci.pick({"docs/agenti/test.md", "CLAUDE.md"})
    assert tests == [] and why


def test_a_core_file_runs_a_bounded_safety_set():
    tests, why = ci.pick({"tests_e2e/lib.py"})
    cost = json.loads(ci.GREEN.read_text(encoding="utf-8"))
    assert tests and tests == sorted(tests) and len(set(tests)) == len(tests) and "areas covered" in why
    assert all((ROOT / "tests_e2e" / f"{n}.py").exists() for n in tests)
    assert sum(cost[n] for n in tests) <= ci.BUDGET_S and max(cost[n] for n in tests) <= ci.TEST_CAP_S
    assert not set(tests) & (set(verifica.SMOKE) | set(verifica.SMOKE_CHROMIUM_LINUX))
    assert not any(verifica.NEEDS.get(n, set()) & ci.ELSEWHERE for n in tests)
    assert set(tests) <= set(cost)   # only what passed on the runner in the nightly


def test_the_safety_set_is_the_same_for_every_core_file():
    assert ci.pick({"tools/pre_pr.py"})[0] == ci.pick({"tests_e2e/lib.py"})[0]


def test_an_area_file_runs_its_tests_without_the_smoke_round():
    tests, why = ci.pick({"mzlab/web/draw.js"})
    assert "e2e_lingua_disegno" in tests and f"running {len(tests)}" in why
    assert not set(tests) & (set(verifica.SMOKE) | set(verifica.SMOKE_CHROMIUM_LINUX))
    assert tests == sorted(tests)


def test_tests_of_other_jobs_are_left_out():
    sito = next(n for n, need in verifica.NEEDS.items() if "sito" in need)
    tests, why = ci.pick({f"tests_e2e/{sito}.py"})
    assert tests == [] and "nothing left to run" in why


def test_tests_that_need_the_ci_wasm_are_left_out_but_run_by_verifica():
    wasm = next(n for n, need in verifica.NEEDS.items() if "wasm" in need)
    tests, why = ci.pick({f"tests_e2e/{wasm}.py"})
    assert tests == [] and "nothing left to run" in why
    assert not verifica.NEEDS[wasm] & {"sito", "dam", "veri"}          # the complete round of the night still runs it


def test_a_changed_e2e_runs_itself():
    tests, _ = ci.pick({"tests_e2e/e2e_lingua_disegno.py"})
    assert tests == ["e2e_lingua_disegno"]


def test_a_night_only_e2e_is_left_to_the_night_even_when_it_is_the_changed_file():
    slow = {n for n in (f.stem for f in (ROOT / "tests_e2e").glob("e2e_*.py")) if ci.night_only(n)}
    assert "e2e_ms2_invariante" in slow and not ci.night_only("e2e_ms2_al_rt")
    changed = {"tests_e2e/e2e_ms2_invariante.py", "tests_e2e/e2e_ms2_al_rt.py"}
    assert ci.pick(changed)[0] == ["e2e_ms2_al_rt"]
    core = set(ci.pick(changed | {"tests_e2e/lib.py"})[0])
    assert "e2e_ms2_al_rt" in core and not core & slow


def test_the_output_line(tmp_path, monkeypatch):
    out = tmp_path / "out"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    monkeypatch.chdir(ROOT)
    assert ci.main([head]) == 0 and out.read_text(encoding="utf-8").startswith("e2e=")
    assert ci.main([]) == 0


def test_the_assistant_e2e_needs_the_llm_wasm_so_the_changed_files_job_leaves_it_out():
    assert "wasm" in verifica.NEEDS["e2e_llm"]          # its site must carry wasm-feat/manifest.json `llm` (tools/build_feat_wasm.sh), which only the wasm jobs build
    tests, _ = ci.pick({"tests_e2e/e2e_llm.py", "mzlab/web/llm/llm-worker.js"})
    assert "e2e_llm" not in tests


def test_a_test_that_calls_build_feat_never_runs_in_this_job():
    """Calling build_feat() compiles the mzFinder .wasm cold when the CI did not build it: silent, and past the 30 min of the job."""
    callers = [p.stem for p in (ROOT / "tests_e2e").glob("e2e*.py") if "build_feat(" in p.read_text(encoding="utf-8")]
    assert callers and all("wasm" in ci.needs(n) for n in callers)
    builders = [f.stem for f in verifica.E2E.glob("e2e*.py") if "cargo_wasm.sh" in f.read_text(encoding="utf-8")]      # they build their module, or skip without cargo
    assert builders and all("wasm" in ci.needs(n) for n in builders), builders
    for files in ({"mzlab/web/draw.js"}, {"tools/pre_pr.py"}):
        assert not set(ci.pick(files)[0]) & set(callers)


def test_every_drawing_e2e_that_needs_the_molkit_engine_is_tagged_wasm():
    # `e2e-cambiati` builds the site without the molkit .wasm: an untagged test that needs it ("open/1 engine unavailable") is red there for no code reason
    need = ("`open/1`", "the molkit .wasm", "(molkit)", "of the molkit .wasm")
    for f in sorted((ROOT / "tests_e2e").glob("e2e_disegno_*.py")):
        head = f.read_text(encoding="utf-8").split('"""')[1] if f.read_text(encoding="utf-8").startswith('"""') else ""
        if any(k in head for k in need):
            assert verifica.NEEDS.get(f.stem, set()) & {"wasm", "sito"}, f"{f.stem} needs the molkit engine but is not tagged wasm in verifica.NEEDS"
    for f in (ROOT / "tests_e2e").glob("e2e_d*.py"):              # the formula written under a drawing is computed by molkit too
        if re.search(r"no C\d+H\d+\w* label", f.read_text(encoding="utf-8")):
            assert verifica.NEEDS.get(f.stem, set()) & {"wasm", "sito"}, f"{f.stem} waits for a formula label but is not tagged wasm in verifica.NEEDS"
    assert "wasm" in verifica.NEEDS["e2e_disegno_cdxml"]          # its drops go through `open/1`, whose docstring does not say so (PR #3586)


CORE = "tests_e2e/lib.py"   # the shared helper of every e2e (what PR #3924 changed); a file no `# covers:` prefix matches counts the same


def test_a_core_file_still_runs_the_e2e_the_pull_request_changes():
    """PR #3924: a core file next to an edited e2e ran only the safety set, and the edited test merged red."""
    assert verifica.changed_tests({CORE})[0] is None
    safety = ci.pick({"tests_e2e/lib.py"})[0]
    assert "e2e_empty_hint" not in safety                       # else the test proves nothing
    tests, why = ci.pick({CORE, "tests_e2e/e2e_empty_hint.py"})
    assert "e2e_empty_hint" in tests and set(safety) <= set(tests) and "the changed files name" in why
    assert tests == sorted(tests) and len(set(tests)) == len(tests)


def test_a_core_file_still_runs_the_e2e_that_cover_the_other_changed_files():
    area = {n for pre, n in verifica.covers() if "mzlab/web/pbar.js".startswith(pre)}
    assert "e2e_pbar_phone" in area
    tests, _ = ci.pick({CORE, "mzlab/web/pbar.js"})
    smoke = set(verifica.SMOKE) | set(verifica.SMOKE_CHROMIUM_LINUX)
    assert {n for n in area if n not in smoke and not ci.needs(n) & ci.ELSEWHERE} <= set(tests)
    assert not set(tests) & smoke and not any(ci.needs(n) & ci.ELSEWHERE for n in tests)


def test_the_parts_hold_every_test_once_and_none_is_long():
    tests, _ = ci.pick({CORE, "mzlab/web/pbar.js", "mzlab/web/eventi.js", "mzlab/web/app.css"})
    parts = [ci.shard(tests, k, ci.SHARDS) for k in range(1, ci.SHARDS + 1)]
    assert sorted(n for p in parts for n in p) == tests
    cost = json.loads(ci.GREEN.read_text(encoding="utf-8"))
    load = [sum(cost.get(n, ci.UNKNOWN_S) for n in p) for p in parts]
    full = [l for l in load if l]
    assert sum(load) > ci.SHARD_S and len(full) == min(ci.SHARDS, -(-sum(load) // ci.SHARD_S)) > 1   # a long choice opens the parts it needs, in order
    assert load[len(full):] == [0] * (ci.SHARDS - len(full))
    assert max(full) - min(full) <= 2 * ci.UNKNOWN_S, load       # spread evenly
    assert parts == [ci.shard(tests, k, ci.SHARDS) for k in range(1, ci.SHARDS + 1)]


def test_a_short_choice_is_all_in_the_first_part():
    tests, _ = ci.pick({"tests_e2e/e2e_lingua_disegno.py"})
    assert ci.shard(tests, 1, ci.SHARDS) == tests and ci.shard(tests, 2, ci.SHARDS) == [] and ci.shard([], 1, ci.SHARDS) == []


def test_the_job_matrix_has_the_parts_of_the_tool(tmp_path, monkeypatch):
    yml = (ROOT / ".github" / "workflows" / "test.yml").read_text(encoding="utf-8")
    job = yml[yml.index("  e2e-cambiati:"):yml.index("\n  javascript:")]
    every = json.dumps(list(range(1, ci.SHARDS + 1)), separators=(",", ":"))
    assert f"|| '{every}')" in job and f'--shard "${{{{ matrix.parte }}}}/{ci.SHARDS}"' in job
    assert f"--parts {ci.SHARDS} || echo 'parti={every}'" in yml and "needs.browser-site.outputs.parti != '[]'" in job
    out = tmp_path / "out"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    monkeypatch.chdir(ROOT)
    assert ci.main([head, "--shard", f"2/{ci.SHARDS}"]) == 0 and out.read_text(encoding="utf-8") == "e2e=\n"
    assert ci.main([head, "--parts", str(ci.SHARDS)]) == 0 and out.read_text(encoding="utf-8") == "e2e=\nparti=[]\n"   # no test: no part starts


def test_only_the_parts_with_a_test_start(tmp_path, monkeypatch):
    out = tmp_path / "out"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    monkeypatch.setattr(ci, "changed", lambda base: {"tests_e2e/e2e_lingua_disegno.py"})
    assert ci.main(["base", "--parts", str(ci.SHARDS)]) == 0 and out.read_text(encoding="utf-8") == "parti=[1]\n"
    monkeypatch.setattr(ci, "changed", lambda base: {"mzlab/web/app.js"})
    assert ci.main(["base", "--parts", str(ci.SHARDS)]) == 0
    parts = json.loads(out.read_text(encoding="utf-8").splitlines()[-1].removeprefix("parti="))
    tests, _ = ci.pick({"mzlab/web/app.js"})
    assert parts == [k for k in range(1, ci.SHARDS + 1) if ci.shard(tests, k, ci.SHARDS)] and parts


def test_agent_tools_do_not_expand_browser_selection():
    paths = {".coderabbit.yaml", "tools/rabbit.py", "tools/pr_reds.py", "tools/pr_queue.py", "tools/agent_merge.py"}
    assert not ci.pick(paths)[0]
    assert ci.pick(paths | {"mzlab/web/explore.js"})[0] == ci.pick({"mzlab/web/explore.js"})[0]
    assert ci.pick({"tools/rabbit.py.extra"})[0]


def test_signature_includes_base_image_selection_tree_and_modes():
    tree = b"100644 blob ab\tapp.js\0"
    sig = ci.fingerprint(tree, "main", ["a"], "image")
    for path in (b"README.md", b"AGENTS.md", b".claude/CLAUDE.md", b".github/CONTRIBUTING.md"):
        assert ci.fingerprint(tree + b"100644 blob cd\t" + path + b"\0", "main", ["a"], "image") == sig
    for extra in (b"120000 blob cd\tREADME.md", b"100644 blob cd\ttests/test_fixture.py",
                  b"100644 blob cd\tdocs/schemi/a.json", b"100644 blob cd\ttools/build.py"):
        assert ci.fingerprint(tree + extra, "main", ["a"], "image") != sig
    assert ci.fingerprint(tree.replace(b"ab", b"ef"), "main", ["a"], "image") != sig
    assert ci.fingerprint(tree, "other", ["a"], "image") != sig
    assert ci.fingerprint(tree, "main", ["b"], "image") != sig
    assert ci.fingerprint(tree, "main", ["a"], "new") != sig


def test_reuse_requires_the_same_green_pr_and_an_executed_step(monkeypatch, tmp_path):
    head = "b" * 40
    out = tmp_path / "out"
    for k, v in {"PR_NUMBER": "17", "GITHUB_EVENT_NAME": "pull_request", "ImageVersion": "ubuntu",
                 "GITHUB_OUTPUT": str(out), "GITHUB_RUN_ATTEMPT": "1", "PREVIOUS_HEAD": head}.items():
        monkeypatch.setenv(k, v)
    monkeypatch.setattr(ci.subprocess, "check_output", lambda *args: b"100644 blob aa\tfile.js\0")
    run = dict(id=45, head_sha=head, event="pull_request", conclusion="success", pull_requests=[{"number": 17}],
               created_at=ci.datetime.now(ci.timezone.utc).isoformat())
    key = ci.fingerprint(b"100644 blob aa\tfile.js\0", "base", ["a"], "ubuntu")
    step = dict(name="Verified Chromium tests " + key, conclusion="success")
    job = dict(name="e2e changed files (chromium) 1/3", conclusion="success", steps=[step])
    monkeypatch.setattr(ci, "api", lambda path: {"jobs": [job]} if "/jobs?" in path else {"workflow_runs": [run]})
    assert ci.reuse("base", ["a"], "1/3")
    assert not ci.reuse("base", ["a"], "2/3")
    assert not ci.reuse("other", ["a"], "1/3")
    for obj, field, bad in [(step, "conclusion", "skipped"), (run, "head_sha", "x"), (run, "pull_requests", []),
                            (run, "created_at", "2020-01-01T00:00:00Z"), (job, "conclusion", "failure"), (run, "conclusion", "cancelled")]:
        old = obj[field]
        obj[field] = bad
        assert not ci.reuse("base", ["a"], "1/3")
        obj[field] = old
    monkeypatch.setenv("GITHUB_RUN_ATTEMPT", "2")
    assert not ci.reuse("base", ["a"], "1/3")
    monkeypatch.setenv("GITHUB_RUN_ATTEMPT", "1")
    def offline(path):
        raise subprocess.TimeoutExpired("gh", 12)
    monkeypatch.setattr(ci, "api", offline)
    assert not ci.reuse("base", ["a"], "1/3")


def test_reuse_proof_requires_every_selected_result_to_be_ok(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    out = tmp_path / "out"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    report = tmp_path / ".verifica/ultimo.md"
    report.parent.mkdir()
    args = ["--proof", "e2e_a,e2e_b"]
    assert ci.main(args) == 0 and not out.exists()
    for other in ("", "- SKIP e2e_b: no file", "- NOTO e2e_b", "- FAIL e2e_b", "- OK   e2e_a"):
        report.write_text("- OK   e2e_a (3 s)\n" + other, encoding="utf-8")
        assert ci.main(args) == 0 and not out.exists()
    report.write_text("# Report\n- OK   e2e_b\n- OK   e2e_a (1 s)\n", encoding="utf-8")
    assert ci.main(args) == 0 and out.read_text() == "verified=true\n"


def test_an_e2e_that_runs_a_module_the_site_does_not_build_is_marked_wasm():
    """prepara_sito.py builds the engine and a few lazy modules only (ROUTES); a test that drives the others without building them itself fails in `e2e-cambiati`
    unless NEEDS has "wasm" for it. Known triggers: the PFAS run (wasm-feat/hr)."""
    triggers = {"formula": "#pfas-go"}
    for key, token in triggers.items():
        for p in sorted((ROOT / "tests_e2e").glob("e2e*.py")):
            text = p.read_text(encoding="utf-8")
            if token in text and "build_feat" not in text and "add_wasm" not in text:
                assert "wasm" in verifica.NEEDS.get(p.stem, set()), f'{p.stem} uses {token} (wasm-feat/{key}): add "{p.stem}": {{"wasm"}} to NEEDS in tools/verifica.py'


def test_built_picks_the_wasm_tests_the_changed_files_name_and_lists_the_rest(monkeypatch):
    edited = "tests_e2e/e2e_flow_compound.py"
    run, left = ci.built({edited, "mzlab/web/explore.js"}, set())
    assert run[0] == "e2e_flow_compound" and len(run) <= ci.BUILT_MAX
    assert all(ci.needs(n) & {"sito", "wasm"} and not ci.needs(n) & {"dam", "veri"} for n in run)
    assert not set(run) & set(left)
    assert "e2e_flow_compound" not in ci.built({edited}, {"e2e_flow_compound"})[0]
    monkeypatch.setattr(ci, "BUILT_MAX", 1)
    one, rest = ci.built({edited, "mzlab/web/explore.js"}, set())
    assert one == ["e2e_flow_compound"] and set(run[1:]) <= set(rest)


def test_built_writes_the_output_and_the_summary(tmp_path, monkeypatch):
    out, summary = tmp_path / "out", tmp_path / "summary"
    monkeypatch.setenv("GITHUB_OUTPUT", str(out))
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(summary))
    monkeypatch.setattr(ci, "changed", lambda base: {"tests_e2e/e2e_flow_compound.py"})
    assert ci.main(["--built", "base", "--done", "e2e13"]) == 0
    assert out.read_text(encoding="utf-8") == "e2e=e2e_flow_compound\n"
    assert "e2e_flow_compound" in summary.read_text(encoding="utf-8")


def test_sito_rust_runs_the_built_tests_on_pull_requests():
    wf = (ROOT / ".github/workflows/sito-rust.yml").read_text(encoding="utf-8")
    job = wf.split("\n  sito-e2e:\n")[1].split("\n  sito-wasm:\n")[0]
    assert "fetch-depth: 2" in job and '--built HEAD^1 --done "$SOLO"' in job and "--site-ready" in job
