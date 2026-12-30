"""The table bridge of mzFinder in WebAssembly (crates/mzlab-feat-table-wasm) gives the same bytes as the native example `table`: the view, the report, the CSV
full (with the words of mzmine too), the FBMN quantification table, the MGF and the SIRIUS `.ms` have the same SHA-256 through Node as natively. The series is the
synthetic one of tools/feat_mirato.py (profile `piccolo`), aligned by the native example `native`. Skipped on a machine without cargo, the wasm32 target, wasm-bindgen, node or numpy; in CI (GITHUB_ACTIONS) those are
required and a missing one fails. Run by the `solo311` shard of test.yml (tools/pytest_solo_311.txt)."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, cli_argv, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


SPEC = {"normalize": {"method": "sum"}, "filter": [{"rule": "min_detected", "value": 2}]}


def run(*a):
    return subprocess.run(a, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


def samples_json(idx, blank=None):
    rows = [{"blank_kind": None, "compound": "", "concentration": None, "concentration_unit": None, "file": Path(p).stem + ".mzML", "injection_order": i + 1, "istd": False,
             "kind": "blank" if i == blank else "sample", "note": "", "replicate": 1, "series": "", "sha256": "00" * 32, "time": None, "time_confirmed": False, "time_min": None, "time_unit": "min"} for i, p in enumerate(idx)]
    return json.dumps({"schema": "samples/1", "samples": rows})


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    try:
        import numpy  # noqa: F401  (tools/feat_mirato.py needs it)
    except ImportError:
        if CI:
            raise
        pytest.skip("numpy not available")
    root = tmp_path_factory.mktemp("table")
    ser = root / "ser"
    run("python3", "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(ser))
    idx = sorted(str(p) for p in ser.glob("*.mzidx"))
    build("-p", "mzlab-feat-wasm", "--example", "native", runner=run)
    build("-p", "mzlab-feat-table-wasm", "--example", "table", runner=run)
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-table-wasm", runner=run)
    pkg = root / "pkg"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(pkg), "target/wasm32-unknown-unknown/release/mzlab_feat_table_wasm.wasm")
    series = root / "series"
    series.mkdir()
    run("target/release/examples/native", str(series), *idx)
    (root / "samples.json").write_text(samples_json(idx))
    (root / "spec.json").write_text(json.dumps(SPEC))
    return root, idx, pkg, series / "series.mzfeat"


@pytest.mark.parametrize("spec", ["-", "spec.json"])
def test_wasm_and_native_write_the_same_files(built, spec):
    root, idx, pkg, table = built
    args = [str(table), str(root / "samples.json"), "-" if spec == "-" else str(root / spec), "1", *idx]
    outs = {}
    for name, cmd in (("nat", ["target/release/examples/table"]), ("wasm", ["node", str(ROOT / "tests/feat_table_node.js"), str(pkg)])):
        out = root / f"{name}-{spec}"
        out.mkdir()
        got = run(*cmd, str(out), *args)
        outs[name] = (got, out)
    assert outs["nat"][0] == outs["wasm"][0]
    nat, wasm = outs["nat"][1], outs["wasm"][1]
    for f in sorted(p.name for p in nat.iterdir()):
        assert (nat / f).read_bytes() == (wasm / f).read_bytes(), f
    if spec == "-":  # `table spectra` of the CLI writes the two MS2 files the site and the app give for the whole table
        for name, kind in (("ms2.mgf", "mgf"), ("sirius.ms", "sirius")):
            made = subprocess.run(cli_argv("table", "spectra", str(table), "--index", str(Path(idx[0]).parent), "--samples", str(root / "samples.json"), "--format", kind), cwd=ROOT, capture_output=True)
            assert made.returncode == 0 and made.stdout == (nat / name).read_bytes(), (kind, made.stderr[-600:])
    full = (nat / "full.csv").read_text().splitlines()
    assert full[0].startswith("id,mz,rt,") and len(full) > 10
    assert (nat / "quant.csv").read_text().splitlines()[0].startswith("row ID,row m/z,row retention time")
    # `na_state` kinds: the same bytes as the default where the table has no cell the file did not measure; with one, `NA` replaces `UNKNOWN` and nothing else
    na = (nat / "full_na.csv").read_text()
    assert na.replace(",NA", ",UNKNOWN") == "\n".join(full) + "\n"
    # `blank_fold` kind: the default file with one more column at the end of every row
    fold = (nat / "full_fold.csv").read_text().splitlines()
    assert len(fold) == len(full) and fold[0] == full[0] + ",blank_fold"
    assert all(b.startswith(a + ",") for a, b in zip(full[1:], fold[1:]))
    # `qc_rsd` kind: the default file with the QC columns at the end of every row (`qc_rsd_norm` only when the view normalises)
    qc = (nat / "full_qc.csv").read_text().splitlines()
    assert len(qc) == len(full) and qc[0].startswith(full[0] + ",qc_rsd_area,qc_rsd_height,") and qc[0].endswith(",qc_n")
    assert all(b.startswith(a + ",") for a, b in zip(full[1:], qc[1:]))
    # the sheet with the QC columns: the plain sheet with the extra cells at the end of every row
    plain_rows = json.loads((nat / "features.rows.json").read_text())["hojas"][0]["filas"]
    rows_qc = json.loads((nat / "features.rows_qc.json").read_text())["hojas"][0]["filas"]
    assert rows_qc[0][-1] == "qc_n" and len(rows_qc) == len(plain_rows)
    k = len(plain_rows[0])
    assert all(a == b[:k] for a, b in zip(plain_rows, rows_qc))
    view = json.loads((nat / "view.json").read_text()) if spec != "-" else None
    if view:
        assert view["counts"]["kept"] == len(view["rows"]) == len(full) - 1
    assert json.loads((nat / "qc.json").read_text())["schema"] == "qc/2"
    check = json.loads((nat / "check.json").read_text())
    assert check["schema"] == "tabcheck/1" and [c["id"] for c in check["checks"]][:3] == ["size", "blank", "contaminants"]
    series = json.loads((nat / "series_qc.json").read_text())
    assert series["schema"] == "series-qc/1" and series["control"]["id"] == 1 and len(series["files"]) == len(idx)
    evidence = json.loads((nat / "row_evidence.json").read_text())
    assert evidence["schema"] == "row-evidence/1" and [r["agreement"] for r in evidence["rows"]] == ["library_only", None]
    plaus = json.loads((nat / "plausible.json").read_text())
    assert plaus["schema"] == "plausible/1" and [c["id"] for c in plaus["checks"]][0] == "non_finite"
    assert (nat / "features.csv").read_text().splitlines()[0].startswith("id;mz;rt;")
    assert len(json.loads((nat / "features.rows.json").read_text())["hojas"][0]["filas"]) == len(full)
    assert json.loads((nat / "report.json").read_text())["schema"] == "report/2"


def test_wasm_and_native_give_the_same_blank_evidence_for_the_plain_ratio_filter(built):
    """AU-7 slice 2: the plain `blank` rule (default options) writes `counts.blank` too, the same bytes in the app engine and in the .wasm. The ratio is huge, so every row
    with a peak in the blank is dropped and the evidence cannot be empty."""
    root, idx, pkg, table = built
    ratio = 1e9
    (root / "samples_blank.json").write_text(samples_json(idx, blank=0))
    (root / "spec_blank.json").write_text(json.dumps({"normalize": {"method": "none"}, "filter": [{"rule": "blank", "value": ratio}]}))
    args = [str(table), str(root / "samples_blank.json"), str(root / "spec_blank.json"), "1", *idx]
    views = {}
    for name, cmd in (("nat", ["target/release/examples/table"]), ("wasm", ["node", str(ROOT / "tests/feat_table_node.js"), str(pkg)])):
        out = root / f"{name}-blank"
        out.mkdir()
        run(*cmd, str(out), *args)
        views[name] = (out / "view.json").read_bytes()
    assert views["nat"] == views["wasm"]
    blank = json.loads(views["nat"])["counts"]["blank"]
    assert blank["quantity"] == "area" and blank["fold"] == ratio and blank["groups"] == 1
    assert blank["dropped_total"] > 0 and len(blank["dropped"]) == min(blank["dropped_total"], 200)
    assert blank["truncated"] is (blank["dropped_total"] > len(blank["dropped"]))
    for rid, value, level, fold in blank["dropped"]:
        assert level > 0 and fold == pytest.approx(value / level) and fold < ratio, (rid, value, level, fold)
    assert blank["fallback_all"] == {"total": 0, "files": []} and "ungrouped_all" not in blank


def test_cli_table_row_gives_the_bytes_of_the_app_and_of_the_wasm(built):
    """TABLE-ROW-CLI: `mzlab-cli table row` prints row/2 and row_traces/2 (one per line) with the bytes of the native example (the app function) and of the .wasm, and an id the table
    does not have is exit 5."""
    root, idx, pkg, table = built
    args = [str(table), str(root / "samples.json"), "-", "1", *idx]
    outs = {}
    for name, cmd in (("nat", ["target/release/examples/table"]), ("wasm", ["node", str(ROOT / "tests/feat_table_node.js"), str(pkg)])):
        out = root / f"{name}-row"
        out.mkdir()
        run(*cmd, str(out), *args)
        outs[name] = (out / "row.json").read_text() + "\n" + (out / "row_traces.json").read_text() + "\n"
    assert outs["nat"] == outs["wasm"]
    got = cli("table", "row", str(table), "--id", "3", "--samples", str(root / "samples.json"), "--traces", "--index", str(Path(idx[0]).parent), runner=run)
    assert got == outs["nat"]
    row = json.loads(got.split("\n")[0])
    assert row["schema"] == "row/2" and row["id"] == 3 and len(row["cells"]) == len(idx)
    bad = subprocess.run([*cli_argv("table", "row", str(table), "--id", "99999999")], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert bad.returncode == 5 and json.loads(bad.stdout)["error_key"] == "error.rowNotFound"


def test_cli_table_row_set_gives_the_bytes_of_the_app_and_of_the_wasm(built):
    """PHONE-TRACES: the `row_traces_set/1` file (a header line, then one `row_traces/2` per row) is the same text from the .wasm, the native example (the app function) and
    `mzlab-cli table row --id LIST|all --traces`; its lines are the ones `--traces` prints for one id, and the header holds the SHA-256 of the table."""
    import hashlib

    root, idx, pkg, table = built
    args = [str(table), str(root / "samples.json"), "-", "1", *idx]
    outs = {}
    for name, cmd in (("nat", ["target/release/examples/table"]), ("wasm", ["node", str(ROOT / "tests/feat_table_node.js"), str(pkg)])):
        out = root / f"{name}-set"
        out.mkdir()
        run(*cmd, str(out), *args)
        outs[name] = tuple((out / f).read_text() for f in ("row_traces_set.mztraces", "row_traces_all.mztraces"))
    assert outs["nat"] == outs["wasm"]
    some, everything = outs["nat"]
    flags = ["--samples", str(root / "samples.json"), "--traces", "--index", str(Path(idx[0]).parent)]
    assert cli("table", "row", str(table), "--id", "3,1,2", *flags, runner=run) == some
    assert cli("table", "row", str(table), "--id", "all", *flags, runner=run) == everything
    head, *lines = some.splitlines()
    head = json.loads(head)
    assert head["schema"] == "row_traces_set/1" and head["ids"] == [3, 1, 2] and head["rows"] == 3 == len(lines)
    assert head["table_sha256"] == hashlib.sha256(table.read_bytes()).hexdigest()
    assert [json.loads(l)["id"] for l in lines] == [3, 1, 2] and all(json.loads(l)["schema"] == "row_traces/2" for l in lines)
    one = cli("table", "row", str(table), "--id", "3", *flags, runner=run).splitlines()[1]
    assert lines[0] == one
    n = json.loads(everything.splitlines()[0])
    assert n["rows"] == len(everything.splitlines()) - 1 and n["ids"] == list(range(1, n["rows"] + 1))


def test_the_isotope_spectra_of_rows_are_the_same_in_the_wasm_the_app_and_the_cli(built):
    """ISO-FIT-TABLE: the MS1 at the apex of each row in each file with a peak (`table row --traces --iso`, `table_row_iso_spectra`, `feat/table` `row_iso_spectra`)
    has the same bytes in the .wasm, the native example (the app function) and the CLI, and `ion fit -` reads it as a batch: one row per spectrum."""
    root, idx, pkg, table = built
    args = [str(table), str(root / "samples.json"), "-", "1", *idx]
    outs = {}
    for name, cmd in (("nat", ["target/release/examples/table"]), ("wasm", ["node", str(ROOT / "tests/feat_table_node.js"), str(pkg)])):
        out = root / f"{name}-iso"
        out.mkdir()
        run(*cmd, str(out), *args)
        outs[name] = (out / "row_iso_spectra.json").read_text()
    assert outs["nat"] == outs["wasm"]
    flags = ["--samples", str(root / "samples.json"), "--traces", "--index", str(Path(idx[0]).parent), "--iso"]
    text = cli("table", "row", str(table), "--id", "3,1,2", *flags, runner=run)
    assert text == outs["nat"]
    spectra = json.loads(text)["spectra"]
    labels = [s["label"] for s in spectra]
    assert spectra and all(len(s["mz"]) == len(s["y"]) > 0 for s in spectra), labels
    assert [int(l.split(" \u00b7 ")[0]) for l in labels] == sorted((int(l.split(" \u00b7 ")[0]) for l in labels), key=[3, 1, 2].index), labels
    # the batch: one row per spectrum, the same document from a file and from a pipe
    req = root / "iso.json"
    req.write_text(text)
    fit = json.loads(cli("ion", "fit", str(req), "--set", "formula=C10H12Cl2N2O,adduct=[M+H]+", runner=run))
    assert fit["schema"] == "iso-fit-batch/1" and len(fit["rows"]) == len(spectra), fit
    assert [r["spectrum"] for r in fit["rows"]] == labels


def test_the_wasm_the_native_example_and_the_cli_give_the_same_tables_entry(built):
    """`tables/1`: the entry of the table is the same text from the .wasm (OPFS-style reads), the native function and `mzlab-cli flow tables` over a run folder whose
    `prov.json` names the same step as the one the page passes."""
    root, idx, pkg, table = built
    args = [str(table), str(root / "samples.json"), "-", "1", *idx]
    entries = {}
    for name, cmd in (("nat", ["target/release/examples/table"]), ("wasm", ["node", str(ROOT / "tests/feat_table_node.js"), str(pkg)])):
        out = root / f"{name}-entry"
        out.mkdir()
        run(*cmd, str(out), *args)
        entries[name] = (out / "entry.json").read_text()
    assert entries["nat"] == entries["wasm"]
    folder = root / "run"
    folder.mkdir()
    (folder / "series.mzfeat").write_bytes(table.read_bytes())
    prov = {"schema": "prov/1", "entity": {}, "activity": {"series": {"step": "features.gapfill@1", "ms": 12.34, "warnings": []}}}
    (folder / "prov.json").write_text(json.dumps(prov))
    (folder / "plan.json").write_text(json.dumps({"format": "mzflow/2", "inputs": [], "steps": [], "final_table": "series"}))
    got = cli("flow", "tables", str(folder), "--json").stdout
    assert '"tables":[' + entries["nat"] + "]" in got
    entry = json.loads(entries["nat"])
    assert entry["name"] == "series.mzfeat" and entry["rows"] > 0 and entry["step"] == "features.gapfill@1" and entry["ms"] == 12.3
    assert entry["final"] is True and entry["final_by"] == "user"


def test_a_file_from_disk_has_the_same_entry_from_its_head_in_the_wasm_and_the_cli(built, tmp_path):
    """A `.mzfeat` chosen from disk: the .wasm reads only the header and the meta (the reader fails past them), `mzlab-cli flow tables FILE` reads the head of the
    file, and the app's route does the same through `entry_head`; the entry is the same text, without a step."""
    root, idx, pkg, table = built
    (tmp_path / "series.mzfeat").write_bytes(table.read_bytes())
    wasm = run("node", str(ROOT / "tests/feat_table_head_node.js"), str(pkg), str(table), "series.mzfeat")
    got = cli("flow", "tables", str(tmp_path / "series.mzfeat"), "--json").stdout
    assert '"tables":[' + wasm + "]" in got
    assert json.loads(wasm)["rows"] > 0 and "step" not in json.loads(wasm)


def test_a_kinetic_table_has_the_same_class_counts_in_the_wasm_and_the_cli(built, tmp_path):
    """`table.kinetic_class@1` with `columns` on writes the class counts into the meta of its table; the entry shows them (`kinetic`) from the head of the file in the .wasm and in
    `mzlab-cli flow tables` (file and run folder, the route of the app calls the same `entry_head`), and they are the `counts` of the `kinetic-class/1` report, never a sum made by the page."""
    root, idx, pkg, table = built
    doc = json.loads(samples_json(idx))
    for i, s in enumerate(doc["samples"]):
        s["file"] = Path(idx[i]).name  # the columns of this table are named after the .mzidx files
        s.update(kind="t0" if i == 0 else "blank" if i == 1 else "sample", series="A" if i > 1 else "", time=None if i < 2 else 10.0 * (i - 1), time_min=None if i < 2 else 10.0 * (i - 1), time_confirmed=i > 1)
    doc["samples"][0].update(time=0.0, time_min=0.0, time_confirmed=True)
    (tmp_path / "samples.json").write_text(json.dumps(doc))
    (tmp_path / "series.mzfeat").write_bytes(table.read_bytes())
    plan = {"format": "mzflow/2", "inputs": [{"name": "series.mzfeat", "type": "table"}, {"name": "samples.json", "type": "samples"}],
            "steps": [{"id": "kc", "step": "table.kinetic_class@1", "in": {"table": "file:series.mzfeat", "samples": "file:samples.json"}, "params": {"columns": "on"}}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan))
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(tmp_path / "run"))
    kin = tmp_path / "run" / "kc.features.mzfeat"
    wasm = json.loads(run("node", str(ROOT / "tests/feat_table_head_node.js"), str(pkg), str(kin), "kc.features.mzfeat"))
    from_file = json.loads(cli("flow", "tables", str(kin), "--json").stdout)["tables"][0]
    from_run = json.loads(cli("flow", "tables", str(tmp_path / "run"), "--json").stdout)["tables"][0]
    counts = json.loads((tmp_path / "run" / "kc.json").read_text())["counts"]
    assert wasm["kinetic"] == counts and sum(counts.values()) == wasm["rows"] > 0
    assert from_file["kinetic"] == wasm["kinetic"] == from_run["kinetic"]
    assert "kinetic" not in json.loads(run("node", str(ROOT / "tests/feat_table_head_node.js"), str(pkg), str(table), "series.mzfeat"))


def links_text(row):
    """An `ms2links/1` of the shape features.ms2_link writes, with one user link on `row` (written by hand: the slot only reads it)."""
    mz = round(row["mz"], 5)
    link = {"row": row["id"], "mz": mz, "rt": round(row["rt"], 4), "file": "dda.mzML", "precursor": mz, "ce": 25, "polarity": 1, "apex_rt": round(row["rt"], 4), "n_scans": 2,
            "scans": [5, 7], "dmz": 0, "drt": 0, "ion": "[M+H]+", "nominal_mass": round(mz - 1.007276), "n_parity": "even" if round(mz - 1.007276) % 2 == 0 else "odd", "by": "user"}
    files = [{"file": "dda.mzML", "sha256": "ef" * 32, "kind": "dda", "ms2_scans": 2, "linked_scans": 2, "tol": 6, "tol_unit": "ppm"}]
    return json.dumps({"schema": "ms2links/1", "params": {"tol_ppm": 6, "tol_da": None, "rt_window": 0.2}, "files": files, "links": [link], "decisions": [], "log": []})


NODE_ROW = """const [dir, table, samples, links] = process.argv.slice(2);
const w = require(dir + '/mzlab_feat_table_wasm.js'), fs = require('fs'), bytes = fs.readFileSync(table);
let out; try { out = { s: w.table_row((_, off, len) => bytes.subarray(off, off + len), bytes.length, fs.readFileSync(samples, 'utf8'), 3, links ? fs.readFileSync(links, 'utf8') : undefined) }; } catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""


def test_the_row_lists_the_ms2_links_with_the_same_bytes_in_the_wasm_and_the_cli(built):
    """MS2-LINK-SLOT: `table_row` with an ms2links/1 and `mzlab-cli table row --links` give the same row/2 (the CLI runs the app function), with the link of the row in `ms2.links`;
    without the input the .wasm gives the bytes of before, and another table's links are err.ms2links.table (exit 3)."""
    root, idx, pkg, table = built
    (root / "row.js").write_text(NODE_ROW, encoding="utf-8")
    plain = cli("table", "row", str(table), "--id", "3", "--samples", str(root / "samples.json"), runner=run)
    links = root / "links.json"
    links.write_text(links_text(json.loads(plain)))
    node = lambda *a: json.loads(run("node", str(root / "row.js"), str(pkg), str(table), str(root / "samples.json"), *a))
    assert node()["s"] + "\n" == plain
    got = node(str(links))["s"]
    assert cli("table", "row", str(table), "--id", "3", "--samples", str(root / "samples.json"), "--links", str(links), runner=run) == got + "\n"
    k = json.loads(got)["ms2"]["links"]
    assert [(x["by"], x["n_scans"], x["sha256"]) for x in k] == [("user", 2, "ef" * 32)]
    other = root / "other.json"
    other.write_text(links_text({**json.loads(plain), "mz": json.loads(plain)["mz"] + 1}))
    assert json.loads(node(str(other))["e"])["error_key"] == "err.ms2links.table"
    bad = subprocess.run([*cli_argv("table", "row", str(table), "--id", "3", "--links", str(other))], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert bad.returncode == 3 and json.loads(bad.stdout)["error_key"] == "err.ms2links.table"


def test_the_mztab_of_the_import_module_is_the_file_of_the_cli(built, _import_pkg, tmp_path):
    """The page writes the mzTab-M with the `import` .wasm: the bytes of `flow run`, with one study variable for each series and time and the state columns only on request."""
    root, idx, _, table = built
    doc = json.loads((root / "samples.json").read_text())
    for k, s in enumerate(doc["samples"]):
        s.update(series=("UV", "Cu")[k % 2], time=5.0 * (k // 2), time_min=5.0 * (k // 2), time_confirmed=True)
    samples = tmp_path / "samples.json"
    samples.write_text(json.dumps(doc))
    for state in (False, True):
        plan, out, wasm = tmp_path / "plan.json", tmp_path / f"cli-{state}", tmp_path / f"wasm-{state}"
        plan.write_text(json.dumps({"format": "mzflow/2", "inputs": [{"name": "series.mzfeat", "type": "table"}, {"name": "samples.json", "type": "samples"}],
                                    "steps": [{"id": "mz", "step": "export.mztab@1", "in": {"table": "file:series.mzfeat", "samples": "file:samples.json"}, "params": {"cell_state": state}}]}))
        cli("flow", "run", str(plan), "--in", str(table), str(samples), "--out", str(out))
        run("node", str(ROOT / "tests/mztab_node.js"), str(_import_pkg), str(wasm), str(table), str(samples), "mztab_state" if state else "mztab", *idx)
        made = (out / "mz.mzTab").read_bytes()
        assert wasm.read_bytes() == made
        text = made.decode()
        assert ("opt_assay[1]_cell_state" in text) == state
        assert "MTD\tstudy_variable[1]\tUV, 0 min\n" in text and "MTD\tstudy_variable[2]\tCu, 0 min\n" in text


def test_the_browser_gives_the_warning_of_a_gap_filled_standard(built):
    # a view without the list has none; one that lists such a file gives the key that `flow run` records
    pkg = built[2]
    js = "const w = require(process.argv[1]); process.stdout.write(w.table_view_warnings(process.argv[2]))"
    says = lambda counts: json.loads(run("node", "-e", js, str(pkg / "mzlab_feat_table_wasm.js"), json.dumps({"schema": "view/1", "counts": counts})))  # noqa: E731
    assert says({"rows": 2, "kept": 2, "discarded": []}) == []
    assert says({"rows": 2, "kept": 2, "discarded": [], "istd_filled": {"total": 1, "files": [{"id": 1, "file": "a.mzML", "ratio": 0.001}]}}) == ["warn.flow.filter.istdFilled"]


def test_qc_keeps_injection_metadata_with_table_files(built):
    root, idx, pkg, table = built
    rows = json.loads(samples_json(idx, blank=0))["samples"]
    rows[1]["kind"] = "pool"
    for order, row in enumerate(reversed(rows), 1):
        row["injection_order"] = order
    sheet = root / "reordered.json"
    sheet.write_text(json.dumps({"schema": "samples/1", "samples": rows[1:] + rows[:1]}))
    expected = [(r["file"], "qc" if r["kind"] == "pool" else r["kind"], r["injection_order"]) for r in rows]
    outputs = []
    for name, cmd in (("native", ["target/release/examples/table"]), ("wasm", ["node", str(ROOT / "tests/feat_table_node.js"), str(pkg)])):
        out = root / f"order-{name}"
        out.mkdir()
        run(*cmd, str(out), str(table), str(sheet), "-", "1", *idx)
        qc = (out / "qc.json").read_bytes()
        report = (out / "report.json").read_bytes()
        assert json.loads(report)["qc"] == json.loads(qc)
        assert [(f["file"], f["kind"], f["injection_order"]) for f in json.loads(qc)["file"]] == expected
        # the reversed order puts the blank (column 0) last: the injection before it is the file of column 1
        peaks = json.loads(qc)["blank_peaks"]
        assert peaks and all((p["column"], p["previous_column"], p["position"]) == (0, 1, 1) for p in peaks)
        outputs.append((qc, report))
    assert outputs[0] == outputs[1]
    assert cli("table", "qc", str(table), "--samples", str(sheet)).stdout.encode() == outputs[0][0] + b"\n"
