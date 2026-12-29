"""Flow plan compiler: the flowplan .wasm (`flow_facts`, `flow_auto`, through Node) gives the bytes of `mzlab-cli flow auto --json` on the anonymous example files, for
several presets, a file order, an edit (`--set`) and a library. `FlowBatch` gives the bytes of `mzlab-cli flow batch --json`, before the start and after a run. Skipped without cargo, wasm-bindgen or node."""
import hashlib
import json
import shutil
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli, cli_argv, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
EX = ROOT / "mzlab" / "web" / "esempi"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowplan")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-flowplan-wasm")))
    steps = d / "steps.json"
    steps.write_text(cli("flow", "steps", "--json").stdout, encoding="utf-8")
    return d


def lenient(*a):
    """`flow auto` exits 1 or 3 when nothing is planned or a plan fails the check: the bytes are still the answer."""
    return subprocess.run(a, cwd=ROOT, capture_output=True, encoding="utf-8")


def infos(tmp_path, names):
    out = []
    for n in names:
        f = tmp_path / (n + ".info.json")
        f.write_text(cli("file", "info", "--json", str(EX / n)).stdout, encoding="utf-8")
        out.append({"path": str(EX / n), "info": str(f)})
    return out


CASES = [
    (["FullScan-0min.mzML", "FullScan-5min.mzML", "FullScan-10min.mzML"], "auto", [], None),
    (["FullScan-10min.mzML", "FullScan-0min.mzML", "FullScan-5min.mzML"], "auto", [], None),
    (["HRMS-0min.mzML", "HRMS-10min.mzML"], "auto", [], None),
    (["MRM-Sample-0min.mzML", "MRM-Sample-10min.mzML"], "mrm", [], None),
    (["FullScan-0min.mzML", "HRMS-0min.mzML", "GC-EI.mzML"], "auto", [], None),
    (["FullScan-0min.mzML", "FullScan-5min.mzML"], "q1", ["det.max_gap=2"], None),
    (["FullScan-0min.mzML", "FullScan-5min.mzML"], "q1", ["flt.min_detected=2", "flt.blank_ratio=3"], None),
    (["HRMS-0min.mzML", "HRMS-10min.mzML"], "hrms", [], "FullScan-0min.mzML"),
    (["HRMS-0min.mzML", "HRMS-10min.mzML", "FullScan-0min.mzML"], "auto", ["frm.tol_ppm=5"], None),
]


@pytest.mark.parametrize("names,preset,sets,lib", CASES)
def test_wasm_and_cli_give_the_same_bytes(pkg, tmp_path, names, preset, sets, lib):
    files = infos(tmp_path, names)
    args = ["flow", "auto", "--json", "--dry-run", "--preset", preset, *[x for s in sets for x in ("--set", s)], *(["--lib", str(EX / lib)] if lib else []), *[str(EX / n) for n in names]]
    want = cli(*args, runner=lenient).stdout
    libs = [{"name": lib, "sha256": hashlib.sha256((EX / lib).read_bytes()).hexdigest(), "bytes": (EX / lib).stat().st_size}] if lib else []
    job = tmp_path / "job.json"
    job.write_text(json.dumps({"files": files, "preset": preset, "libraries": libs, "sets": sets, "steps": str(pkg / "steps.json")}), encoding="utf-8")
    got = run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(job)).stdout
    assert got == want
    assert want.startswith('{"schema":"flowauto/1"')


def test_control_and_dose_names_match_across_site_cli_and_mcp(pkg, tmp_path):
    # Same synthetic names as the desktop batch test. Core tests pin the inferred roles.
    names = ["SolventBlank01.mzML", "C0__run.mzML", "40ppm_5min.mzML", "std_40ppm_10min.mzML"]
    for minute, name in zip((0, 5, 10, 15), names):
        shutil.copyfile(EX / f"FullScan-{minute}min.mzML", tmp_path / name)
    paths = [str(tmp_path / n) for n in names]
    want = cli("flow", "auto", "--json", "--dry-run", *paths).stdout
    job = tmp_path / "job.json"
    job.write_text(json.dumps({"files": infos(tmp_path, paths), "preset": "auto", "steps": str(pkg / "steps.json")}), encoding="utf-8")
    assert run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(job)).stdout == want
    args = {"args": names, "flags": {"json": True, "dry-run": True}}
    request = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "flow_auto", "arguments": args}}
    server = subprocess.run(cli_argv("mcp", "--share", "tables", "--root", str(tmp_path)), cwd=ROOT,
                            input=json.dumps(request) + "\n", capture_output=True, encoding="utf-8", check=True)
    result = json.loads(server.stdout)["result"]
    assert result["_meta"]["mzlab"]["exit_code"] == 0
    assert result["content"][0]["text"] == want.removesuffix("\n")


ROLES = {"FullScan-0min.mzML": "sample", "FullScan-5min.mzML": "blank", "FullScan-10min.mzML": "QC"}


def test_the_roles_of_the_user_give_the_same_bytes(pkg, tmp_path):
    files = [{**f, "role": ROLES[n]} for f, n in zip(infos(tmp_path, FULL), FULL)]
    want = cli("flow", "auto", "--json", "--dry-run", *[x for n in FULL for x in ("--file-role", f"{n}={ROLES[n]}")], *[str(EX / n) for n in FULL]).stdout
    job = tmp_path / "job.json"
    job.write_text(json.dumps({"files": files, "preset": "auto", "steps": str(pkg / "steps.json")}), encoding="utf-8")
    assert run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(job)).stdout == want
    roles = {r["file"]: (r["role"], r["from"]) for r in json.loads(want)["groups"][0]["roles"]}
    assert roles == {n: (ROLES[n].lower(), "user") for n in FULL}


def switching(tmp_path, name, every):
    """The example `name` with one spectrum in `every` said to be negative."""
    head, *spectra = (EX / name).read_text(encoding="utf-8").split("<spectrum ")
    neg = lambda s: s.replace("MS:1000130", "MS:1000129").replace("positive scan", "negative scan")  # noqa: E731
    out = tmp_path / name
    out.write_text("<spectrum ".join([head, *(neg(s) if k % every == 1 else s for k, s in enumerate(spectra))]), encoding="utf-8")
    return str(out)


@pytest.mark.parametrize("every,groups", [(2, 2), (40, 1)])
def test_a_file_of_both_polarities_has_a_group_for_each(pkg, tmp_path, every, groups):
    names = [switching(tmp_path, n, every) for n in FULL]
    want = cli("flow", "auto", "--json", "--dry-run", *names, runner=lenient).stdout
    job = tmp_path / "job.json"
    job.write_text(json.dumps({"files": infos(tmp_path, names), "preset": "auto", "steps": str(pkg / "steps.json")}), encoding="utf-8")
    assert run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(job)).stdout == want
    made = json.loads(want)["groups"]
    assert [g["polarity"] for g in made] == [1, -1][:groups]
    assert all(any("both polarities" in n for n in g["notes"]) for g in made)


def candidates_of(query):
    """The records the page passes with a name: the hits of `mol find` that match it exactly and are not the formula typed (what `flow auto --tp` keeps)."""
    hits = json.loads(cli("mol", "find", query, "--set", "limit=50", "--json").stdout)["hits"]
    typed = "".join(query.split())
    return [{"id": h["id"], "name": h["name"], "formula": h["formula"], "smiles": h["smiles"], "synonyms": [query]} for h in hits if h["score"] == 0 and h["formula"] != typed]


@pytest.mark.parametrize("query,adduct,limit,confirmed", [("C10H12N2O2", "", 0, False), ("caffeine", "[M+Na]+", 30, True), ("caffeine", "", 0, False), ("nosuchmolecule", "", 0, False)])
def test_the_tp_module_and_the_cli_give_the_same_bytes(pkg, tmp_path, query, adduct, limit, confirmed):
    names = FULL
    args = ["flow", "auto", "--json", "--dry-run", "--tp", query, *(["--tp-adduct", adduct] if adduct else []), *(["--tp-max", str(limit)] if limit else []), *(["--tp-confirmed"] if confirmed else []), *[str(EX / n) for n in names]]
    want = cli(*args, runner=lenient).stdout
    job = tmp_path / "job.json"
    job.write_text(json.dumps({"files": infos(tmp_path, names), "preset": "auto", "steps": str(pkg / "steps.json"), "tp": {"query": query, "candidates": candidates_of(query), "adduct": adduct, "max": limit, "confirmed": confirmed}}), encoding="utf-8")
    got = run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(job)).stdout
    if want.startswith('{"schema":"error/1"'):          # an unknown or ambiguous molecule: exit 5, the document of the plan is the `report` of the error
        assert json.loads(got) == json.loads(want)["report"]
    else:
        assert got == want
    assert '"tp":{"state":' in want


ROOM = {"budget_mb": 256, "workers": 2}


def batch(pkg, tmp_path, names, **job):
    """The answer of `FlowBatch` for the files: `steps` are the passes the page would report, in order."""
    f = tmp_path / "batch.json"
    f.write_text(json.dumps({"files": infos(tmp_path, names), "preset": "auto", "steps": str(pkg / "steps.json"), "batch": {**ROOM, **job}}), encoding="utf-8")
    return run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(f)).stdout


def cli_batch(names, *extra):
    args = ["flow", "batch", "--json", "--budget-mb", str(ROOM["budget_mb"]), "--workers", str(ROOM["workers"]), *extra, *[str(EX / n) for n in names]]
    return cli(*args, runner=lenient).stdout


FULL = ["FullScan-0min.mzML", "FullScan-5min.mzML", "FullScan-10min.mzML"]


def test_the_preflight_of_the_page_is_the_dry_run_of_the_cli(pkg, tmp_path):
    names = [*FULL, "HRMS-0min.mzML", "GC-EI.mzML"]
    want = cli_batch(names, "--dry-run")
    assert batch(pkg, tmp_path, names, passes=None) == want
    groups = json.loads(want)["groups"]
    assert len(groups) > 1 and all(g["preflight"]["budget_mb"] == ROOM["budget_mb"] for g in groups)


def test_a_finished_batch_has_the_bytes_of_the_cli(pkg, tmp_path):
    out = tmp_path / "out"
    want = cli_batch(FULL, "--out", str(out))
    doc = json.loads(want)
    (group,) = doc["groups"]
    assert group["state"] == "complete", group
    written = sorted(p.relative_to(out).as_posix() for p in out.rglob("*") if p.is_file() and p.name != "batch.json")
    # the alignment of the CLI is what the page reports of its own run (tests_e2e/e2e_flow_web_batch.py runs it)
    got = batch(pkg, tmp_path, FULL, passes=[{"errors": [], "undone": [], "stopped": False, "align": group["preflight"]["align"]}], written=written)
    assert got == want


def test_a_plan_of_the_user_has_the_bytes_of_the_cli(pkg, tmp_path):
    """`--plan`: the automatic plan with another value, a table before the gaps are filled and another role in its sample list, then a file of another group."""
    names = ["HRMS-0min.mzML", "HRMS-10min.mzML"]
    cli("flow", "auto", *[str(EX / n) for n in names], "--out", str(tmp_path / "auto"))
    home = tmp_path / "auto" / "g1"
    plan, samples = home / "mzflow.json", home / "samples.json"
    doc = json.loads(plan.read_text(encoding="utf-8"))
    next(s for s in doc["steps"] if s["id"] == "det").setdefault("params", {})["min_height"] = 12345
    doc["steps"].append({"id": "early", "step": "export.table_csv@1", "in": {"table": "ali.table", "samples": "file:samples.json"}})
    plan.write_text(json.dumps(doc), encoding="utf-8")
    text = json.loads(samples.read_text(encoding="utf-8"))
    text["samples"][1]["kind"] = "qc"
    samples.write_text(json.dumps(text), encoding="utf-8")
    own = [{"k": 0, "plan": str(plan), "samples": str(samples)}]
    want = cli_batch(names, "--dry-run", "--plan", f"g1={plan}")
    assert batch(pkg, tmp_path, names, passes=None, own=own) == want
    (group,) = json.loads(want)["groups"]
    assert group["own_plan"] is True and [f["role"] for f in group["files"]][1] == "qc" and group["state"] == "planned", group
    more = json.loads(cli_batch([*names, "GC-EI.mzML"], "--dry-run", "--plan", f"g2={plan}"))
    # the GC-MS file runs too (positive, deduced from electron ionization): a group of its own, before this one
    assert [(g["group"], g["preset"], g.get("own_plan")) for g in more["groups"]] == [("g1", "q1", None), ("g2", "hrms", True)]


def test_a_lost_file_runs_the_others_again_and_a_step_left_to_a_computer_keeps_the_table(pkg, tmp_path):
    lost = {"instance": "det", "file": FULL[1], "error_key": "err.mzidx"}
    undone = {"instance": "gap", "error_key": "err.flow.unavailable"}
    doc = json.loads(batch(pkg, tmp_path, FULL, passes=[{"errors": [lost, {**lost, "instance": "est"}]}, {"errors": [], "undone": [undone]}]))
    (group,) = doc["groups"]
    states = {f["file"]: f["state"] for f in group["files"]}
    assert group["state"] == "partial" and states.pop(FULL[1]) == "error" and set(states.values()) == {"done"}, group
    assert group["problem"]["error_key"] == "err.flow.unavailable", group


@pytest.mark.parametrize("query,adduct,limit,confirmed", [("C10H12N2O2", "", 0, False), ("caffeine", "[M+Na]+", 30, True), ("nosuchmolecule", "", 0, False)])
def test_the_tp_batch_of_the_page_is_the_tp_batch_of_the_cli(pkg, tmp_path, query, adduct, limit, confirmed):
    tp = ["--tp", query, *(["--tp-adduct", adduct] if adduct else []), *(["--tp-max", str(limit)] if limit else []), *(["--tp-confirmed"] if confirmed else [])]
    want = cli_batch(FULL, "--dry-run", *tp)
    job = {"files": infos(tmp_path, FULL), "preset": "auto", "steps": str(pkg / "steps.json"), "tp": {"query": query, "candidates": candidates_of(query), "adduct": adduct, "max": limit, "confirmed": confirmed}}

    def page(show):
        f = tmp_path / f"batch-{show or 'doc'}.json"
        f.write_text(json.dumps({**job, "batch": {**ROOM, "passes": None, **({"show": show} if show else {})}}), encoding="utf-8")
        return run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(f)).stdout

    doc = json.loads(want)
    if doc["schema"] == "error/1":          # an unknown molecule: exit 5, the document of the batch is the `report` of the error
        doc = doc["report"]
        assert json.loads(page(None)) == doc
    else:
        assert page(None) == want
    assert doc["code"] == (0 if query != "nosuchmolecule" else 5)
    # the plan and `parent.json` of each group are the files `flow auto --out` writes for the same files and options
    out = tmp_path / "plans"
    cli("flow", "auto", "--json", "--out", str(out), *tp, *[str(EX / n) for n in FULL], runner=lenient)
    for g in json.loads(page("groups")):
        mine = out / g["id"]
        assert json.loads((mine / "mzflow.json").read_text(encoding="utf-8")) == g["plan"]
        assert g.get("parent") == ((mine / "parent.json").read_text(encoding="utf-8") if (mine / "parent.json").exists() else None)


@pytest.mark.parametrize("profile", ["metabolism_I_II", "photocatalysis+nitrate_photolysis+chlorination"])
def test_the_set_of_reactions_of_the_page_is_the_flag_of_the_cli(pkg, tmp_path, profile):
    query = "C10H12N2O2"
    want = cli_batch(FULL, "--dry-run", "--tp", query, "--tp-profile", profile)
    job = {"files": infos(tmp_path, FULL), "preset": "auto", "steps": str(pkg / "steps.json"), "tp": {"query": query, "candidates": [], "adduct": "", "max": 0, "confirmed": False, "profile": profile}}

    def page(show):
        f = tmp_path / f"batch-{show or 'doc'}.json"
        f.write_text(json.dumps({**job, "batch": {**ROOM, "passes": None, **({"show": show} if show else {})}}), encoding="utf-8")
        return run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(f)).stdout

    assert page(None) == want
    out = tmp_path / "plans"
    cli("flow", "auto", "--json", "--out", str(out), "--tp", query, "--tp-profile", profile, *[str(EX / n) for n in FULL])
    for g in json.loads(page("groups")):
        text = (out / g["id"] / "parent.json").read_text(encoding="utf-8")
        assert g["parent"] == text and json.loads(text)["profile"] == profile


def test_a_molecule_absent_from_the_files_keeps_the_table_with_the_bytes_of_the_cli(pkg, tmp_path):
    names, query, out = ["HRMS-0min.mzML", "HRMS-10min.mzML"], "C10H12N2O2", tmp_path / "out"
    doc = json.loads(cli_batch(names, "--out", str(out), "--tp", query))["report"]
    (group,) = doc["groups"]
    problem = group["problem"]
    assert (group["state"], problem["error_key"], doc["code"]) == ("partial", "err.flow.link.parent", 1), group
    assert group["table"]["csv"] and problem["params"]["mz"], group
    # the table is the one of the same batch without the molecule
    plain = tmp_path / "plain"
    cli_batch(names, "--out", str(plain))
    csv = group["table"]["csv"]
    assert (out / csv).read_bytes() == (plain / csv).read_bytes()
    # the page reports the same failure of its own run
    written = sorted(p.relative_to(out).as_posix() for p in out.rglob("*") if p.is_file() and p.name != "batch.json")
    passed = {"errors": [{**problem, "file": None}], "undone": [], "stopped": False, "align": group["preflight"]["align"]}
    job = tmp_path / "job.json"
    tp = {"query": query, "candidates": candidates_of(query), "adduct": "", "max": 0, "confirmed": False}
    job.write_text(json.dumps({"files": infos(tmp_path, names), "preset": "auto", "steps": str(pkg / "steps.json"), "tp": tp, "batch": {**ROOM, "passes": [passed], "written": written}}), encoding="utf-8")
    got = run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(job)).stdout
    assert got == (out / "batch.json").read_text(encoding="utf-8")
