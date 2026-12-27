"""`feature-slots/1`, `kin-series/1` and the `feature-card/1` page of a row in the site: the lazy .wasm `slots` (mzlab-feat-table-wasm, through Node: `table_slots(read, size, samples, id, output, links, pillars)`, the call
TP_Mine/js/36_feature_qc.js makes) gives the same bytes as the native example `slots` (the app function) and as `mzlab-cli table slots`, on the synthetic series of
tools/feat_mirato.py aligned by the native example `native`. An id the table does not have is exit 5. Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI
(GITHUB_ACTIONS) those are required and a missing one fails. Run by the `rest` shards of test.yml."""
import base64, json
import subprocess
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, cli_argv, example, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, table, samples, id, output, fn] = process.argv.slice(2);
const { table_slots, table_kinetics } = require(dir + '/mzlab_feat_table_wasm.js'), fs = require('fs');
const bytes = fs.readFileSync(table);
let out; try { out = { s: (fn === 'kinetics' ? table_kinetics : table_slots)((_, off, len) => bytes.subarray(off, off + len), bytes.length, fs.readFileSync(samples, 'utf8'), Number(id), output) }; } catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""

NODE_UV = """const [dir, table, samples, id] = process.argv.slice(2);
const { table_uv_query } = require(dir + '/mzlab_feat_table_wasm.js'), fs = require('fs');
const bytes = fs.readFileSync(table);
let out; try { out = { s: table_uv_query((_, off, len) => bytes.subarray(off, off + len), bytes.length, fs.readFileSync(samples, 'utf8'), Number(id)) }; } catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""


def samples_json(idx):
    rows = [{"blank_kind": None, "compound": "", "concentration": None, "concentration_unit": None, "file": Path(p).stem + ".mzML", "injection_order": i + 1, "istd": False,
             "kind": "sample", "note": "", "replicate": 1, "series": "", "sha256": "00" * 32, "time": 10.0 * (i // 2), "time_confirmed": True, "time_min": 10.0 * (i // 2), "time_unit": "min"} for i, p in enumerate(idx)]
    return json.dumps({"schema": "samples/1", "samples": rows})


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    try:
        import numpy  # noqa: F401  (tools/feat_mirato.py needs it)
    except ImportError:
        if CI:
            raise
        pytest.skip("numpy not available")
    root = tmp_path_factory.mktemp("slots")
    ser = root / "ser"
    run("python3", "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(ser))
    idx = sorted(str(p) for p in ser.glob("*.mzidx"))
    build("-p", "mzlab-feat-wasm", "--example", "native")
    build("-p", "mzlab-feat-table-wasm", "--example", "slots")
    build("-p", "mzlab-feat-table-wasm", "--example", "kinetics")
    pkg = root / "pkg"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(pkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-table-wasm")))
    series = root / "series"
    series.mkdir()
    run("target/release/examples/native", str(series), *idx)
    (root / "samples.json").write_text(samples_json(idx))
    (root / "run.js").write_text(NODE, encoding="utf-8")
    (root / "run_uv.js").write_text(NODE_UV, encoding="utf-8")
    return root, pkg, series / "series.mzfeat"


def test_cli_table_slots_gives_the_bytes_of_the_app_and_of_the_wasm(built):
    """FEATURE-DETAIL: `mzlab-cli table slots` prints feature-slots/1 with the bytes of the native example (the app function) and of the .wasm (`table_slots`)."""
    root, pkg, table = built
    nat = example("mzlab-feat-table-wasm", "slots", str(table), str(root / "samples.json"), "3", "table.mzfeat").stdout
    got = json.loads(subprocess.run(["node", str(root / "run.js"), str(pkg), str(table), str(root / "samples.json"), "3", "table.mzfeat"], capture_output=True, encoding="utf-8", check=True).stdout)
    assert got["s"] == nat
    out = cli("table", "slots", str(table), "--id", "3", "--samples", str(root / "samples.json")).stdout
    # the example names the table "table.mzfeat"; the CLI names it after the file it was given
    assert out.replace(f'"output":"{table.name}"', '"output":"table.mzfeat"') == nat + "\n"
    doc = json.loads(out)
    assert doc["schema"] == "feature-slots/1" and doc["id"] == 3 and [s["slot"] for s in doc["slots"]][:3] == ["structure", "xic", "kinetics"]
    # SLOTS-SOURCE-STEP: the step of a source is read from the recipe of the run that wrote the table (the same bytes on the three paths above)
    filled = {s["slot"]: s["source"]["step"] for s in doc["slots"] if s["state"] == "filled"}
    assert filled.get("xic") == "features.align" and all(v in ("features.align", "features.ms2_link", "tp.generate") for v in filled.values()), filled


def test_an_id_the_table_does_not_have_is_the_same_error_everywhere(built):
    root, pkg, table = built
    bad = subprocess.run([*cli_argv("table", "slots", str(table), "--id", "99999999")], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert bad.returncode == 5 and json.loads(bad.stdout)["error_key"] == "error.rowNotFound"
    w = json.loads(subprocess.run(["node", str(root / "run.js"), str(pkg), str(table), str(root / "samples.json"), "99999999", ""], capture_output=True, encoding="utf-8", check=True).stdout)
    assert json.loads(w["e"])["error_key"] == "error.rowNotFound"


def test_cli_table_kinetics_gives_the_bytes_of_the_app_and_of_the_wasm(built):
    """FEATURE-KINETICS: `mzlab-cli table kinetics` prints kin-series/1 with the bytes of the native example (the app function) and of the .wasm (`table_kinetics`)."""
    root, pkg, table = built
    nat = example("mzlab-feat-table-wasm", "kinetics", str(table), str(root / "samples.json"), "3", "table.mzfeat").stdout
    got = json.loads(subprocess.run(["node", str(root / "run.js"), str(pkg), str(table), str(root / "samples.json"), "3", "table.mzfeat", "kinetics"], capture_output=True, encoding="utf-8", check=True).stdout)
    assert got["s"] == nat
    out = cli("table", "kinetics", str(table), "--id", "3", "--samples", str(root / "samples.json")).stdout
    assert out.replace(f'"output":"{table.name}"', '"output":"table.mzfeat"') == nat + "\n"
    doc = json.loads(out)
    assert doc["schema"] == "kin-series/1" and doc["id"] == 3 and doc["conditions"] and doc["decisions"]
    assert all(p["t"] in (0.0, 10.0, 20.0, 30.0, 40.0, 50.0) for c in doc["conditions"] for p in c["points"])


def test_an_id_the_table_does_not_have_is_the_same_error_for_kinetics(built):
    root, pkg, table = built
    bad = subprocess.run([*cli_argv("table", "kinetics", str(table), "--id", "99999999")], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert bad.returncode == 5 and json.loads(bad.stdout)["error_key"] == "error.rowNotFound"
    json.loads(subprocess.run(["node", str(root / "run.js"), str(pkg), str(table), str(root / "samples.json"), "99999999", "", "kinetics"], capture_output=True, encoding="utf-8", check=True).stdout)


NODE_TAGS = """const [dir, table, samples, request] = process.argv.slice(2);
const { table_tags } = require(dir + '/mzlab_feat_table_wasm.js'), fs = require('fs');
const bytes = fs.readFileSync(table);
let out; try { out = { s: table_tags((_, off, len) => bytes.subarray(off, off + len), bytes.length, fs.readFileSync(samples, 'utf8'), fs.readFileSync(request, 'utf8')) }; } catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""


def test_the_user_tags_of_the_rows_are_the_same_bytes_in_the_wasm_the_app_function_and_the_cli(built, tmp_path):
    """ROW-TAGS: `table_tags` of the .wasm, the native example (the app's `feat/table` `tags`) and `mzlab-cli table tag` write the same `tags/1`, edit after edit; the table is not changed;
    a row the table does not have is `error.rowNotFound` (CLI exit 5) in the three."""
    root, pkg, table = built
    (root / "run_tags.js").write_text(NODE_TAGS, encoding="utf-8")
    tpkg = root / "pkg_table"   # `table_tags` lives in the `table` .wasm (the `slots` one is at its cap)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tpkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-table-wasm")))
    before = table.read_bytes()
    tags = tmp_path / "t.tags.json"
    doc = ""
    for op, rid, word in [("add", 3, "check"), ("add", 3, "TP?"), ("add", 5, "IS"), ("remove", 3, "check"), ("undo", None, None)]:
        req = {"doc": doc, "op": op, "actor": "agent", **({"id": rid, "word": word} if rid else {})}
        (root / "req.json").write_text(json.dumps(req))
        nat = example("mzlab-feat-table-wasm", "slots", str(table), str(root / "samples.json"), "0", "table.mzfeat", "tags", str(root / "req.json")).stdout
        got = json.loads(subprocess.run(["node", str(root / "run_tags.js"), str(tpkg), str(table), str(root / "samples.json"), str(root / "req.json")], capture_output=True, encoding="utf-8", check=True).stdout)
        assert got["s"] == nat
        args = ["table", "tag", str(table), "--tags", str(tags), "--samples", str(root / "samples.json"), "--actor", "agent"]
        args += {"add": ["--id", str(rid), "--add", str(word)], "remove": ["--id", str(rid), "--remove", str(word)], "undo": ["--undo"]}[op]
        if not tags.exists():
            tags.write_text("")
        cli(*args)
        assert tags.read_text() == nat + "\n"
        doc = nat
    d = json.loads(doc)
    assert d["schema"] == "tags/1" and d["tags"] == {"3": ["TP?", "check"], "5": ["IS"]} and len(d["log"]) == 3 and table.read_bytes() == before
    (root / "req.json").write_text(json.dumps({"doc": "", "op": "add", "id": 99999999, "word": "x"}))
    w = json.loads(subprocess.run(["node", str(root / "run_tags.js"), str(tpkg), str(table), str(root / "samples.json"), str(root / "req.json")], capture_output=True, encoding="utf-8", check=True).stdout)
    assert json.loads(w["e"])["error_key"] == "error.rowNotFound"
    bad = subprocess.run([*cli_argv("table", "tag", str(table), "--id", "99999999", "--add", "x", "--tags", str(tags), "--dry-run")], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert bad.returncode == 5 and json.loads(bad.stdout)["error_key"] == "error.rowNotFound"


def answers_of_one_top(tops):
    out = []
    for a in tops:
        v = json.loads(a["answer"])
        v["rows"] = [r[:4] + [[]] for r in v["rows"]]
        out.append({"file": a["file"], "answer": json.dumps(v)})
    return out


def test_the_mobility_of_the_rows_is_the_same_bytes_in_the_wasm_and_the_app_function(built):
    """IMS-CCS-FEATURE: `table_mobility` of the .wasm and the native example (the app's `feat/table` `mobility`, the function of `mzlab-cli table mobility`) ask the same ions of the
    files and make the same `row-mobility/1` of the answers; the bridge of `api/mobility` itself is in `parity_mobility.rs`."""
    root, _, table = built
    (root / "run_mob.js").write_text(NODE_TAGS.replace("table_tags", "table_mobility"), encoding="utf-8")
    tpkg = root / "pkg_table"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tpkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-table-wasm")))

    def both(req):
        (root / "req.json").write_text(json.dumps(req))
        nat = example("mzlab-feat-table-wasm", "slots", str(table), str(root / "samples.json"), "0", "table.mzfeat", "mobility", str(root / "req.json")).stdout
        got = json.loads(subprocess.run(["node", str(root / "run_mob.js"), str(tpkg), str(table), str(root / "samples.json"), str(root / "req.json")], capture_output=True, encoding="utf-8", check=True).stdout)
        assert got["s"] == nat
        return json.loads(nat)
    files = both({"op": "ask", "z": 1})["files"]
    answers = [{"file": f["file"], "answer": json.dumps({"schema": "mobility-rows/1", "unit": "k0", "ppm": 20, "gas": 28.0134, "temp": 305, "rows": [[i[0], 1.0625, None, 210.123] for i in f["ions"]]})} for f in files]
    doc = both({"op": "join", "z": 1, "answers": answers})
    assert doc["schema"] == "row-mobility/1" and not doc["missing"] and len(doc["rows"]) == sum(len(f["ions"]) for f in files)
    # IMS-FEATURE-SPLIT: the first row has two tops, a third and two thirds of the area in every file
    first = files[0]["ions"][0][0]
    tops = [{"file": f["file"], "answer": json.dumps({"schema": "mobility-rows/1", "unit": "k0", "ppm": 20, "gas": 28.0134, "temp": 305, "rows": [[i[0], 1.0625, None, 210.123, [1.1] if i[0] == first else []] for i in f["ions"]]})} for f in files]
    asked = both({"op": "parts", "z": 1, "answers": tops})["files"]
    share = {0: 3.0, 1: 1.0, 2: 2.0}
    parts = [{"file": f["file"], "answer": json.dumps({"schema": "mobility-rows/1", "unit": "k0", "ppm": 20, "gas": 28.0134, "temp": 305, "rows": [[i[0], 1.0 + i[0] % 32 / 10, 0.02, None, share[i[0] % 32], share[i[0] % 32], 1.0] for i in f["ions"]]})} for f in asked]
    made = both({"op": "split", "z": 1, "answers": tops, "parts": parts})
    assert list(made["mobility"]["split"]) == [str(first)] and len(made["mobility"]["split"][str(first)]) == 2 and base64.b64decode(made["table"])[:8] == b"MZFEAT01"
    assert both({"op": "split", "z": 1, "answers": answers_of_one_top(tops), "parts": []})["table"] is None


def test_the_uv_slot_query_of_the_table_is_the_same_in_the_wasm_and_the_app_function(built):
    """FEATURE-UV: the table's side of the UV-Vis slot (`table_uv_query`) gives the bytes of the native example (the app's `feat/table` `uv_query`); `item_pda_uv`, `lr_pda_uv` and
    `mzlab-cli table uv` run the one `uvfeat` function on it (tests `parity_dad_uv.rs`, `table_uv_cmd_tests.rs`)."""
    root, pkg, table = built
    nat = example("mzlab-feat-table-wasm", "slots", str(table), str(root / "samples.json"), "3", "table.mzfeat", "uv_query").stdout
    got = json.loads(subprocess.run(["node", str(root / "run_uv.js"), str(pkg), str(table), str(root / "samples.json"), "3"], capture_output=True, encoding="utf-8", check=True).stdout)
    assert got["s"] == nat
    doc = json.loads(nat)
    assert doc["id"] == 3 and doc["others"][2][0] == 3 and len(doc["others"]) >= 3
    w = json.loads(subprocess.run(["node", str(root / "run_uv.js"), str(pkg), str(table), str(root / "samples.json"), "99999999"], capture_output=True, encoding="utf-8", check=True).stdout)
    assert json.loads(w["e"])["error_key"] == "error.rowNotFound"


def test_the_ms2_slot_reads_the_links_with_the_same_bytes_in_the_wasm_the_app_and_the_cli(built):
    """MS2-LINK-SLOT: with an ms2links/1 beside the table (`table_slots(..., links)`, the example `slots ... links F`, `mzlab-cli table slots --links F`) the MS2 slot lists the
    links of the row with their provenance, the same bytes in the three; `row/2` of the app function (example `row`) is the bytes of `mzlab-cli table row --links`."""
    from test_feat_table_wasm import links_text
    root, pkg, table = built
    s = str(root / "samples.json")
    plain = json.loads(example("mzlab-feat-table-wasm", "slots", str(table), s, "3", "table.mzfeat").stdout)
    links = root / "links.json"
    links.write_text(links_text(plain))
    nat = example("mzlab-feat-table-wasm", "slots", str(table), s, "3", "table.mzfeat", "links", str(links)).stdout
    js = NODE.replace("Number(id), output)", "Number(id), output, fn === 'links' ? fs.readFileSync(process.argv[8], 'utf8') : undefined)")
    (root / "run_links.js").write_text(js, encoding="utf-8")
    got = json.loads(subprocess.run(["node", str(root / "run_links.js"), str(pkg), str(table), s, "3", "table.mzfeat", "links", str(links)], capture_output=True, encoding="utf-8", check=True).stdout)
    assert got["s"] == nat
    out = cli("table", "slots", str(table), "--id", "3", "--samples", s, "--links", str(links)).stdout
    assert out.replace(f'"output":"{table.name}"', '"output":"table.mzfeat"') == nat + "\n"
    ms2 = next(x for x in json.loads(nat)["slots"] if x["slot"] == "ms2")
    assert ms2["state"] == "filled" and ms2["evidence"]["links"][0]["sha256"] == "ef" * 32 and ms2["source"]["step"] == "features.ms2_link"
    row = example("mzlab-feat-table-wasm", "slots", str(table), s, "3", "-", "row", str(links)).stdout
    assert cli("table", "row", str(table), "--id", "3", "--samples", s, "--links", str(links)).stdout == row + "\n"


@pytest.fixture(autouse=True)
def cli_build(monkeypatch):
    """The display version the CLI prints (`X.Y.Z+commit` in a dev build): the site passes its own `MZLAB_BUILD`, which must give the same card bytes."""
    monkeypatch.setenv("MZLAB_TEST_BUILD", json.loads(cli("--version", "--json").stdout)["build"])


NODE_CARD = """const [dir, fig, table, samples, id, output, traces, uv, dec, mol] = process.argv.slice(2);
const { table_card_docs } = require(dir + '/mzlab_feat_table_wasm.js'), { card_page } = require(fig + '/mzlab_msngrafo_wasm.js'), fs = require('fs');
// the user's feature-decisions/1, its structure drawn by molkit as 36_feature_qc.js does
const drawn = dec && dec !== '-' ? require(mol + '/mzlab_mol_wasm.js').card_decisions(fs.readFileSync(dec, 'utf8')) : undefined;
const bytes = fs.readFileSync(table), sha = require('crypto').createHash('sha256').update(bytes).digest('hex');
let out; try { const docs = table_card_docs((_, off, len) => bytes.subarray(off, off + len), bytes.length, fs.readFileSync(samples, 'utf8'), Number(id), output);
  out = { d: docs, s: card_page(docs, traces === '-' ? undefined : fs.readFileSync(traces, 'utf8'), uv && uv !== '-' ? fs.readFileSync(uv, 'utf8') : undefined, drawn, output, sha, process.env.MZLAB_TEST_BUILD) }; } catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""


UV_ANSWER = ('{"schema":"feature-uv/1","id":3,"rt_ms":5.4,"rt_uv":5.3,"delay":{"min":0.1,"source":"auto"},"spectrum":{"nm":[220,254,280],"mau":[2,9,3],"rt0":5.3,"rt1":5.3,"unit":"mAU"},'
             '"diff":null,"lambda_max":{"nm":254,"mau":9,"basis":"peak_edges"},"peak":{"rt_uv":5.3,"left":5.2,"right":5.4,"height":9,"snr":30},"coeluting":[],"warnings":[]}')


def without_uv(page):
    """The page less its UV-Vis section."""
    a = page.index('<section data-slot="uv"')
    return page[:a] + page[page.index("</section>", a):]


def test_the_feature_card_is_the_same_page_in_the_wasm_the_app_and_the_cli(built):
    """FEATURE-CARD-EXPORT: the site's card (`table_card_docs` of the .wasm slots, drawn by `card_page` of the .wasm msngrafo with the row_traces/2 the pool reads),
    the app function (example `slots ... card`) and `mzlab-cli table card` (`--index` reads the same traces) are the same HTML page, with and without traces;
    the table's side is the same document in the .wasm and natively; an id the table does not have is the same error. With the feature-uv/1 of Show
    (FEATURE-CARD-UV) the .wasm, the app and `mzlab-cli table card --uv` give the same page (CARD-UV-CLI)."""
    root, pkg, table = built
    s, ser = str(root / "samples.json"), str(root / "ser")
    fig = root / "fig"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(fig), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-msngrafo-wasm")))
    (root / "run_card.js").write_text(NODE_CARD, encoding="utf-8")
    row = cli("table", "row", str(table), "--id", "3", "--samples", s, "--traces", "--index", ser).stdout
    traces = root / "traces.json"
    traces.write_text(row.splitlines()[1], encoding="utf-8")
    docs = example("mzlab-feat-table-wasm", "slots", str(table), s, "3", table.name, "card_docs").stdout
    for tr, index in (("-", []), (str(traces), ["--index", ser])):
        nat = example("mzlab-feat-table-wasm", "slots", str(table), s, "3", table.name, "card", tr).stdout
        got = json.loads(subprocess.run(["node", str(root / "run_card.js"), str(pkg), str(fig), str(table), s, "3", table.name, tr], capture_output=True, encoding="utf-8", check=True).stdout)
        assert got["d"] == docs and got["s"] == nat
        assert cli("table", "card", str(table), "--id", "3", "--samples", s, *index).stdout == nat
        assert nat.startswith("<!DOCTYPE html>") and 'content="feature-card/1"' in nat and "DOI: 10.5281/zenodo.24946752" in nat
        assert ("XIC of every file on one intensity scale" in nat) == (tr != "-")
    # FEATURE-CARD-UV: the feature-uv/1 of Show fills the UV-Vis slot, the same page in the .wasm and the app; the rest of the page is unchanged
    uv = root / "uv.json"
    uv.write_text(UV_ANSWER, encoding="utf-8")
    for tr in ("-", str(traces)):
        nat = example("mzlab-feat-table-wasm", "slots", str(table), s, "3", table.name, "card", tr, str(uv)).stdout
        got = json.loads(subprocess.run(["node", str(root / "run_card.js"), str(pkg), str(fig), str(table), s, "3", table.name, tr, str(uv)], capture_output=True, encoding="utf-8", check=True).stdout)
        assert got["s"] == nat and 'data-slot="uv" data-state="filled"' in nat and "λ max 254.0 nm" in nat
        index = [] if tr == "-" else ["--index", ser]
        assert cli("table", "card", str(table), "--id", "3", "--samples", s, *index, "--uv", str(uv)).stdout == nat
        plain = example("mzlab-feat-table-wasm", "slots", str(table), s, "3", table.name, "card", tr).stdout
        assert without_uv(nat) == without_uv(plain)
    uv.write_text(UV_ANSWER.replace('"id":3', '"id":4'), encoding="utf-8")
    bad = json.loads(subprocess.run(["node", str(root / "run_card.js"), str(pkg), str(fig), str(table), s, "3", table.name, "-", str(uv)], capture_output=True, encoding="utf-8", check=True).stdout)
    assert json.loads(bad["e"])["error_key"] == "err.card.uv"
    cbad = subprocess.run([*cli_argv("table", "card", str(table), "--id", "3", "--samples", s, "--uv", str(uv))], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert cbad.returncode == 3 and "err.card.uv" in cbad.stderr
    w = json.loads(subprocess.run(["node", str(root / "run_card.js"), str(pkg), str(fig), str(table), s, "99999999", table.name, "-"], capture_output=True, encoding="utf-8", check=True).stdout)
    assert json.loads(w["e"])["error_key"] == "error.rowNotFound"


def pillars_text(row, rows):
    """A `pillars/1` of the shape tp.pillars writes, for a table of `rows` rows, with one line on `row` (written by hand: the slot only reads it)."""
    line = {"id": row["id"], "mz": row["mz"], "rt_min": row["rt"], "delta": "+O", "hidden": None, "n_supports": 1,
            "ms2": {"sign": "supports", "reason": "cosine", "ref": None, "cos_mod": 0.8, "entropy": 0.6, "equal": 3, "shifted": 2, "losses": 1},
            "rt": {"sign": "against", "reason": "other_side", "shift_min": 0.9, "observed": "less_polar", "expected": "more_polar", "rules": ["hydroxylation"]},
            "kinetics": {"sign": "no_data", "reason": "no_time_course"}}
    return json.dumps({"schema": "pillars/1", "table": {"name": "series.mzfeat", "sha256": "ab" * 32, "rows": rows, "interpreted": 1},
                       "parent": {"id": 1, "mz": 250.1, "rt_min": 5.5, "ion_formula": "C10H12NO4", "class": "decreasing", "t_half_min": 12}, "params": {}, "choices": [],
                       "counts": {"by_supports": [0, 1, 0, 0], "by_pillar": {}}, "rows": [line]})


def test_the_link_slot_reads_the_pillars_with_the_same_bytes_in_the_wasm_the_app_and_the_cli(built, tmp_path):
    """SLOTS-PILLARS: with a pillars/1 of tp.pillars beside the table (`table_slots(..., links, pillars)`, the example `slots ... pillars F`, `mzlab-cli table slots
    --pillars F`) the link slot holds the three pillars of the row, the same bytes in the three; without it the slot is empty and names tp.pillars."""
    root, pkg, table = built
    s = str(root / "samples.json")
    plain = json.loads(example("mzlab-feat-table-wasm", "slots", str(table), s, "3", "table.mzfeat").stdout)
    link0 = next(x for x in plain["slots"] if x["slot"] == "link")
    assert link0["state"] == "empty" and link0["fill"]["step"] == "tp.pillars"
    folder = tmp_path / "t"
    folder.mkdir()
    (folder / "series.mzfeat").write_bytes(table.read_bytes())
    rows = json.loads(cli("flow", "tables", str(folder / "series.mzfeat"), "--json").stdout)["tables"][0]["rows"]
    pil = root / "pillars.json"
    pil.write_text(pillars_text(plain, rows))
    nat = example("mzlab-feat-table-wasm", "slots", str(table), s, "3", "table.mzfeat", "pillars", str(pil)).stdout
    js = NODE.replace("Number(id), output)", "Number(id), output, undefined, fn === 'pillars' ? fs.readFileSync(process.argv[8], 'utf8') : undefined)")
    (root / "run_pillars.js").write_text(js, encoding="utf-8")
    got = json.loads(subprocess.run(["node", str(root / "run_pillars.js"), str(pkg), str(table), s, "3", "table.mzfeat", "pillars", str(pil)], capture_output=True, encoding="utf-8", check=True).stdout)
    assert got["s"] == nat
    out = cli("table", "slots", str(table), "--id", "3", "--samples", s, "--pillars", str(pil)).stdout
    assert out.replace(f'"output":"{table.name}"', '"output":"table.mzfeat"') == nat + "\n"
    link = next(x for x in json.loads(nat)["slots"] if x["slot"] == "link")
    assert link["state"] == "filled" and link["source"]["step"] == "tp.pillars" and link["evidence"]["n_supports"] == 1
    assert [link["evidence"][k]["sign"] for k in ("ms2", "rt", "kinetics")] == ["supports", "against", "no_data"]
    # another table's pillars: err.pillars.table in the .wasm, exit 3 on the CLI
    pil.write_text(pillars_text(plain, rows + 1))
    bad = json.loads(subprocess.run(["node", str(root / "run_pillars.js"), str(pkg), str(table), s, "3", "table.mzfeat", "pillars", str(pil)], capture_output=True, encoding="utf-8", check=True).stdout)
    assert json.loads(bad["e"])["error_key"] == "err.pillars.table"
    no = subprocess.run([*cli_argv("table", "slots", str(table), "--id", "3", "--samples", s, "--pillars", str(pil))], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert no.returncode == 3 and json.loads(no.stdout)["error_key"] == "err.pillars.table"


def semi_text(table, s, rows):
    """The CSV of quant.semi_estimate of the table, written by the CLI from two standards (the first row and the last): the slot reads only what the step wrote."""
    std = Path(table).with_name("semi_standards.csv")
    std.write_text(f"id,conc\n1,1\n{rows},4\n")
    return cli("quant", "semi", str(table), "--standards", str(std)).stdout


def test_the_semi_slot_reads_the_estimates_with_the_same_bytes_in_the_wasm_the_app_and_the_cli(built, tmp_path):
    """SEMIQUANT-TP-CARD: with the CSV of quant.semi_estimate beside the table (`table_slots(..., links, pillars, semi)`, the example `slots ... semi F`, `mzlab-cli table slots
    --estimates F`) the semi slot holds the estimate of the row with its 90 % interval and `calibrated: false`, the same bytes in the three; without it the slot is empty with `no_standards`."""
    root, pkg, table = built
    s = str(root / "samples.json")
    plain = json.loads(example("mzlab-feat-table-wasm", "slots", str(table), s, "3", "table.mzfeat").stdout)
    semi0 = next(x for x in plain["slots"] if x["slot"] == "semi")
    assert semi0["state"] == "empty" and semi0["reason"] == "no_standards" and semi0["fill"]["step"] == "quant.semi_estimate"
    folder = tmp_path / "t"
    folder.mkdir()
    (folder / "series.mzfeat").write_bytes(table.read_bytes())
    rows = json.loads(cli("flow", "tables", str(folder / "series.mzfeat"), "--json").stdout)["tables"][0]["rows"]
    csv = root / "semi.csv"
    csv.write_text(semi_text(table, s, rows))
    nat = example("mzlab-feat-table-wasm", "slots", str(table), s, "3", "table.mzfeat", "semi", str(csv)).stdout
    js = NODE.replace("Number(id), output)", "Number(id), output, undefined, undefined, fn === 'semi' ? fs.readFileSync(process.argv[8], 'utf8') : undefined)")
    (root / "run_semi.js").write_text(js, encoding="utf-8")
    node = lambda: json.loads(subprocess.run(["node", str(root / "run_semi.js"), str(pkg), str(table), s, "3", "table.mzfeat", "semi", str(csv)], capture_output=True, encoding="utf-8", check=True).stdout)
    assert node()["s"] == nat
    out = cli("table", "slots", str(table), "--id", "3", "--samples", s, "--estimates", str(csv)).stdout
    assert out.replace(f'"output":"{table.name}"', '"output":"table.mzfeat"') == nat + "\n"
    semi = next(x for x in json.loads(nat)["slots"] if x["slot"] == "semi")
    assert semi["state"] == "filled" and semi["source"]["step"] == "quant.semi_estimate" and semi["evidence"]["estimate"] > 0 and semi["evidence"]["calibrated"] is False
    # another table's CSV: err.semi.table in the .wasm, exit 3 on the CLI
    csv.write_text("\n".join(csv.read_text().splitlines()[:-1]) + "\n")
    assert json.loads(node()["e"])["error_key"] == "err.semi.table"
    no = subprocess.run([*cli_argv("table", "slots", str(table), "--id", "3", "--samples", s, "--estimates", str(csv))], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert no.returncode == 3 and json.loads(no.stdout)["error_key"] == "err.semi.table"


DECISIONS = ('{"schema":"feature-decisions/1","id":3,"level":"2b","note":"MS3 agrees","structure":{"smiles":"Oc1ccc(Cl)cc1",'
             '"drawing":{"mode":"multicenter","atoms":[1,2,3,4,6,7],"ends":[2,3],"lost":[],"label":"+O","uncertainty":"zone"}}}')
# the structure the user accepted for the row, as TPDEC.setStructure keeps it (synthetic)
ACCEPTED = '"accepted":{"smiles":"Oc1cc(Cl)ccc1O","name":"a chlorocatechol","by":"user","from":"assistant"}'


def test_the_decisions_on_the_card_are_the_same_page_in_the_wasm_and_the_cli(built):
    """FEATURE-CARD-DECISIONS: the user's feature-decisions/1 (level, note, the drawing of interp/1, the accepted structure) drawn by `card_decisions` of the .wasm molkit and put on the page by
    `card_page` of the .wasm msngrafo gives the bytes of `mzlab-cli table card --decisions` (the app runs the same native functions); another row's document is the same error."""
    root, pkg, table = built
    s = str(root / "samples.json")
    fig, mol = root / "fig2", root / "mol"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(fig), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-msngrafo-wasm")))
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(mol), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-mol-wasm")))
    (root / "run_card.js").write_text(NODE_CARD, encoding="utf-8")
    dec = root / "dec.json"
    dec.write_text(DECISIONS, encoding="utf-8")
    node = lambda f=dec: json.loads(subprocess.run(["node", str(root / "run_card.js"), str(pkg), str(fig), str(table), s, "3", table.name, "-", "-", str(f), str(mol)],
                                                   capture_output=True, encoding="utf-8", check=True).stdout)
    got = node()
    page = cli("table", "card", str(table), "--id", "3", "--samples", s, "--decisions", str(dec)).stdout
    assert got["s"] == page
    assert "Decided level: <b>L2b</b>" in page and "Note: MS3 agrees · written by the user" in page and "position: one atom of the marked ring" in page
    assert '<section data-slot="structure" data-state="filled">' in page and "#f9c98f" in page
    # CARD-ACCEPTED-STRUCTURE: the structure the user accepted (a SMILES, by the user, from the assistant's proposals) is drawn by molkit and put on the page:
    # the bytes of the CLI; the level line is the page's of before, and the accepted structure alone writes no level
    acc = root / "acc.json"
    acc.write_text(DECISIONS[:-1] + "," + ACCEPTED + "}", encoding="utf-8")
    both = cli("table", "card", str(table), "--id", "3", "--samples", s, "--decisions", str(acc)).stdout
    assert node(acc)["s"] == both and "accepted" not in page.lower()
    line = "<p>Accepted structure: <b>a chlorocatechol</b> · <code>Oc1cc(Cl)ccc1O</code> · accepted by the user · origin <code>assistant</code></p>"
    assert line in both and "C6H5ClO2, monoisotopic mass 143.9978" in both and both.replace(line, "").startswith(page[:page.index("</header>")])
    assert both.count("<svg ") == page.count("<svg ") + 1
    acc.write_text('{"schema":"feature-decisions/1","id":3,' + ACCEPTED + "}", encoding="utf-8")
    alone = cli("table", "card", str(table), "--id", "3", "--samples", s, "--decisions", str(acc)).stdout
    assert node(acc)["s"] == alone and line in alone and "Decided level" not in alone and '<section data-slot="structure" data-state="filled">' in alone
    dec.write_text(DECISIONS.replace('"id":3', '"id":4'), encoding="utf-8")
    assert json.loads(node()["e"])["error_key"] == "err.card.decisions"
    bad = subprocess.run([*cli_argv("table", "card", str(table), "--id", "3", "--samples", s, "--decisions", str(dec))], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert bad.returncode == 3


NODE_ATTRIB = NODE_TAGS.replace("table_tags", "table_attrib")


def test_the_attribution_table_is_the_same_bytes_in_the_wasm_and_the_app_function(built, tmp_path):
    """FLOW-ATTRIB: `table_attrib` of the .wasm and the native example (the app's `feat/table` `attrib`) write the same `attrib/1`, build and decision
    after decision; the table is not changed; a row the table does not have is `error.rowNotFound`."""
    root, pkg, table = built
    (root / "run_attrib.js").write_text(NODE_ATTRIB, encoding="utf-8")
    tpkg = root / "pkg_table"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tpkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-table-wasm")))
    before = table.read_bytes()
    doc = ""
    for op, rid, level in [("build", None, None), ("decide", 3, "L2"), ("decide", 5, "L3"), ("clear", 3, None)]:
        req = {"op": op, "decisions": doc, "actor": "agent", **({"id": rid} if rid else {}), **({"level": level, "reason": "RT", "date": "2026-12-21"} if level else {})}
        (root / "req.json").write_text(json.dumps(req))
        nat = example("mzlab-feat-table-wasm", "slots", str(table), str(root / "samples.json"), "0", "table.mzfeat", "attrib", str(root / "req.json")).stdout
        got = json.loads(subprocess.run(["node", str(root / "run_attrib.js"), str(tpkg), str(table), str(root / "samples.json"), str(root / "req.json")], capture_output=True, encoding="utf-8", check=True).stdout)
        assert got["s"] == nat
        doc = json.dumps(json.loads(nat)["decisions"], separators=(",", ":"))
    d = json.loads(nat)
    assert d["schema"] == "attrib/1" and [r["decided"] for r in d["review"]] == ["L3"] and table.read_bytes() == before
    (root / "req.json").write_text(json.dumps({"op": "decide", "id": 99999999, "level": "L2"}))
    w = json.loads(subprocess.run(["node", str(root / "run_attrib.js"), str(tpkg), str(table), str(root / "samples.json"), str(root / "req.json")], capture_output=True, encoding="utf-8", check=True).stdout)
    assert json.loads(w["e"])["error_key"] == "error.rowNotFound"
    # FLOW-RETURN: a SIRIUS and a GNPS2 table (invented) read back as `candidates/1`, the same bytes in the .wasm and the app function
    sirius = "mappingFeatureId\treferenceName\tsimilarity\tsharedPeaks\n1\tAlpha ref\t0.8\t5\n99999999\tNobody\t0.9\t3\n"
    gnps = "#Scan#\tCompound_Name\tMQScore\tSharedPeaks\tMassDiff\tSpecMZ\n1\tMoNA:Alpha ref_CE10\t0.9\t6\t0.0001\t150.0\n"
    (root / "req.json").write_text(json.dumps({"op": "return", "files": [sirius, gnps]}))
    nat = example("mzlab-feat-table-wasm", "slots", str(table), str(root / "samples.json"), "0", "table.mzfeat", "attrib", str(root / "req.json")).stdout
    got = json.loads(subprocess.run(["node", str(root / "run_attrib.js"), str(tpkg), str(table), str(root / "samples.json"), str(root / "req.json")], capture_output=True, encoding="utf-8", check=True).stdout)
    assert got["s"] == nat and json.loads(nat)["format"] == "candidates/1"
    assert json.loads(nat)["report"][0]["unknown"] == 1
