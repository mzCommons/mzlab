"""Flow (administrator page): the JavaScript checker of the plan agrees with the Rust checker `mzlab_core::flow::check` on the shared cases
(crates/mzlab-feat/tests/data/flow_check_cases.json, written by `cargo test -p mzlab-feat --test flow_cases`), and the model of the page behaves
(tests/flow_modello_nodo.js). Needs node."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "crates/mzlab-feat/tests/data/flow_check_cases.json"
COMPARE_CASES = ROOT / "crates/mzlab-cli/tests/data/flow_compare_cases.json"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node not available")


def node(script):
    r = subprocess.run(["node", str(ROOT / "tests" / script)], capture_output=True, text=True, check=False)
    assert r.returncode == 0, r.stderr[-2000:]
    return r.stdout


def test_the_js_checker_gives_the_answers_of_the_rust_checker():
    cases = json.loads(CASES.read_text(encoding="utf-8"))
    got = json.loads(node("flow_grafico_nodo.js"))["cases"]
    assert len(got) == len(cases) >= 10
    for case, g in zip(cases, got):
        assert g.get("parse_error") == case.get("parse_error"), case["name"]
        assert g.get("got") == case.get("expect"), case["name"]


def test_a_plan_saved_at_an_older_step_version_is_migrated_by_the_engine_not_refused_by_the_page():
    # crates/mzlab-cli/src/flow_command_tests.rs: the route the page asks (flow/line) and the command line give the same plan; here the page replays that answer
    m = json.loads(node("flow_grafico_nodo.js"))["migrate"]
    assert m["before"] == ["f||err.flow.step.version|available=2,step=table.filter,version=1"] or any("err.flow.step.version" in x for x in m["before"])
    assert m["calls"] == ["mzlab-cli flow run"]
    assert m["step"] == "table.filter@2" and m["after"] == []


def test_the_js_checker_gives_the_answers_of_the_rust_checker_for_meta_compare():
    # crates/mzlab-cli/src/flow_compare.rs `check` writes the answers (MZLAB_UPDATE_FLOW_CASES=1 cargo test -p mzlab-cli --lib the_shared_cases)
    cases = json.loads(COMPARE_CASES.read_text(encoding="utf-8"))
    got = json.loads(node("flow_grafico_nodo.js"))["compare"]
    assert len(got) == len(cases) >= 10
    for case, g in zip(cases, got):
        assert g.get("got") == case["expect"], case["name"]


def test_every_case_has_a_text():
    # the keys of the cases are the ones the page has a text for (flow-ui.js F.message)
    ui = (ROOT / "flow/lazy/flow-ui.js").read_text(encoding="utf-8")
    for case in json.loads(CASES.read_text(encoding="utf-8")) + json.loads(COMPARE_CASES.read_text(encoding="utf-8")):
        for key in [line.split("|")[2] for line in case.get("expect") or []] + [case.get("parse_error")]:
            assert key is None or f'"{key}"' in ui, key


def test_the_model_of_the_page_behaves():
    assert node("flow_modello_nodo.js").strip() == "ok"


def test_flow_is_english_only():
    # same rule and same detector as Tabui (tests/test_mzfinder_english.py): no Italian in the strings of the page, no catalogue key in lang/
    import importlib.util
    spec = importlib.util.spec_from_file_location("mzfinder_english", ROOT / "tests/test_mzfinder_english.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    bad = []
    for p in sorted((ROOT / "flow").rglob("*.js")):
        for s in mod.literals(p):
            text = " ".join(mod.re.sub(r"<[^>]*>", " ", s).split())
            if " " in text and mod.ITALIAN.search(text):
                bad.append(f"{p.relative_to(ROOT)}: {s[:80]}")
    assert not bad, bad


def test_flow_is_shipped_with_the_descriptors():
    site = (ROOT / "tools/build_site.py").read_text(encoding="utf-8")
    for name in ("steps-1.json", "steps-attributio-1.json", "steps-tabui-1.json", "steps-cli-1.json", '"flow"'):
        assert name in site, name
    tool = (ROOT / "flow/js/flow-tool.js").read_text(encoding="utf-8")
    for part in (ROOT / "flow/lazy").glob("flow-*.js"):
        assert part.name in tool, part.name


def test_the_tabui_views_read_their_files():
    assert node("flow_viste_tabui.js").strip() == "ok"


def test_the_compound_page_draws_a_zone_only_where_the_engine_declared_one():
    assert node("flow_pointed_zone.js").strip() == "ok"


def test_the_review_view_queues_and_words_the_decisions():
    assert node("flow_review.js").strip() == "ok"


def test_the_cards_of_flow_live_use_plain_words():
    assert node("flow_live_words.js").strip() == "ok"


def test_the_feature_table_view_reads_the_names_of_its_files():
    assert node("flow_feat_view.js").strip() == "ok"


def test_the_settings_digest_is_read_from_the_evidence_summary():
    assert node("flow_digest.js").strip() == "ok"


def test_every_start_template_is_a_valid_plan():
    assert node("flow_modelli_partenza.js").strip() == "ok"


def test_wiring_of_a_step_added_by_the_page():
    assert node("flow_wiring.js").strip() == "ok"


def test_the_rule_of_the_menu_that_adds_steps_together():
    assert node("flow_ready_node.js").strip() == "ok"


def test_the_tp_study_template_is_the_saved_plan():
    assert node("flow_modello_tpstudy.js").strip() == "ok"


def test_the_msn_graph_view_reads_the_modifications_and_the_ions():
    assert node("flow_msn_view.js").strip() == "ok"


def test_the_xlsx_reader_gives_the_first_sheet_of_a_workbook():
    assert node("flow_xlsx.js").strip() == "ok"


def test_the_cli_box_puts_the_folder_in_the_command_once_and_quoted():
    assert node("flow_cli_fill.js").strip() == "ok"


def test_the_rust_figure_of_the_msn_graph_has_the_labels_of_the_drawer():
    assert node("msn_figura_parita.js").strip() == "ok"


def test_the_80_ion_graph_has_a_box_for_every_ion_and_no_two_overlap_in_both_views():
    assert node("msn_layout_80.js").strip() == "ok"


def test_a_node_starts_with_what_the_open_files_say():
    assert node("flow_natura_file.js").strip() == "ok"


def test_every_registered_step_has_a_display_name():
    import re
    src = (ROOT / "flow" / "lazy" / "flow-names.js").read_text(encoding="utf-8")
    names = set(re.findall(r'^    "([a-z0-9_.]+)": \[', src, re.M))
    ids = set()
    for f in sorted((ROOT / "docs" / "schemi").glob("steps-*1.json")):
        ids |= {s["id"] for s in json.loads(f.read_text(encoding="utf-8"))}
    assert ids, "no registered step found"
    assert not ids - names, f"steps without a display name: {sorted(ids - names)}"


def test_the_class_columns_and_the_row_class_of_the_map_markers():
    assert node("flow_kin_cols.js").strip() == "ok"


def test_rows_linked_by_companion_of_form_one_rt_group():
    assert node("flow_groups.js").strip() == "ok"
