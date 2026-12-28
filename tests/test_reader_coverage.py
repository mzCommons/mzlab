"""The reader coverage tool (tools/reader_coverage.py): how it finds inputs, names a dataset, classifies an outcome and
decides that two readers agree; without data it says so and exits 0."""
import importlib.util
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
spec = importlib.util.spec_from_file_location("reader_coverage", ROOT / "tools" / "reader_coverage.py")
rc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rc)


def _rec(conv_exit=0, items=None, **more):
    return {"rel": "x/a.raw", "info_exit": 0, "conv_exit": conv_exit, "items": items or [{"spectra": 3}], **more}


def test_inputs_take_a_vendor_folder_whole_and_skip_companions(tmp_path):
    (tmp_path / "a" / "run.d" / "AcqData").mkdir(parents=True)
    (tmp_path / "a" / "run.d" / "AcqData" / "inner.raw").write_text("")
    (tmp_path / "_notes").mkdir()
    (tmp_path / "_notes" / "x.raw").write_text("")
    for name in ("s.wiff", "s.wiff.scan", "s.wiff2", "alone.wiff2", "t.raw", "ref.mzML"):
        (tmp_path / name).write_text("")
    got = sorted(p.relative_to(tmp_path).as_posix() for p in rc.inputs(tmp_path))
    assert got == ["a/run.d", "alone.wiff2", "s.wiff", "t.raw"]


def test_the_dataset_is_named_by_its_accession():
    assert rc.source_of("agilent/D/qqq_6460_pair_ST004922/x.d") == "ST004922"
    assert rc.source_of("sciex/wiff/qtrap5500_mrm_Z20759805/a.wiff") == "Zenodo 20759805"
    assert rc.source_of("bruker/tsf/zenodo_21104895/a.zip/a.d") == "Zenodo 21104895"
    assert rc.source_of("aperti/lettori_open_test/pwiz/Thermo/a.raw") == "ProteoWizard test data"
    assert rc.source_of("thermo/raw/MTBLS5229_run.raw") == "MTBLS5229"


def test_outcomes():
    assert rc.outcome(_rec()) == "reads"
    assert rc.outcome(_rec(3, [{"partial": True}])) == "partial"
    assert rc.outcome(_rec(1, [{"error": "err.file.brukerFtms"}])) == "refused"
    assert rc.outcome(_rec(1, [{"error": "err.file.rawTruncated"}])) == "input not whole"
    assert rc.outcome(_rec(1, [{"error": "err.file.mzmlInvalid"}])) == "fails"
    assert rc.outcome(_rec(panic=True)) == "crash"
    assert rc.outcome(_rec("timeout")) == "crash"


def test_a_refused_sciex_file_shows_the_scan_type_it_refuses():
    tof = [{"error": "err.file.wiffScanType", "cause": "err.file.wiffScanType code=8 experiment=1 type=TOF MS"}]
    assert rc.acquisition([], tof) == "TOF MS (refused)"
    assert rc.acquisition([], [{"error": "err.file.wiffNeeds2", "cause": "err.file.wiffNeeds2"}]) == "needs .wiff2 (refused)"
    assert rc.acquisition([], [{"error": "err.file.wiffNoScan", "cause": "err.file.wiffNoScan"}]) == "no .wiff.scan"
    assert rc.acquisition([], [{"error": "err.file.brukerFtms"}]) == "?"
    assert rc.acquisition([{"kind": "full", "max_level": 1}], tof) == "full"


def test_two_readers_agree_only_when_every_spectrum_does():
    sp = lambda mz: {"level": 1, "rt": 1.0, "mz": mz, "intensity": [5.0, 7.0]}  # noqa: E731
    same = rc.compare({"spectra": [sp([100.0, 200.0])]}, {"spectra": [sp([100.0, 200.00001])]})
    assert rc.agrees(same)
    doubled = rc.compare({"spectra": [sp([100.0, 200.0])]}, {"spectra": [sp([200.0, 400.0])]})
    assert not rc.agrees(doubled) and doubled["points"] == 0
    assert not rc.agrees(rc.compare({"spectra": [sp([100.0, 200.0])]}, {"spectra": []}))


def test_the_evidence_prefers_the_reference():
    by = {"a": "equal"}
    assert rc.evidence(_rec(), by) == "reference: equal"
    assert rc.evidence(_rec(rel="x/b.raw", second={"exit": 1}), by) == "none"
    agree = {"n": [1, 1], "level": 0, "points": 0, "rt": 0.0, "ppm": 0.0, "da": 0.0, "tic": 0.0}
    assert rc.evidence(_rec(rel="x/b.raw", second={"exit": 0, "compare": agree}), by) == "second reader agrees"
    other = dict(agree, da=50.0, ppm=5e5)
    assert rc.evidence(_rec(rel="x/b.raw", second={"exit": 0, "compare": other}), by) == "second reader differs: m/z"
    # a run of chromatograms only cannot be compared with a reader that writes spectra
    assert rc.evidence(_rec(rel="x/b.raw", second={"exit": 0, "compare": {"n": [0, 9]}}), by) == "none"
    assert rc.differs_in({"n": [3, 4]}) == "number of spectra"
    assert rc.differs_in(dict(agree, points=2)) == "number of points"
    assert rc.differs_in(dict(agree, tic=0.5)) == "intensities"


def test_without_data_it_skips_loudly(monkeypatch, capsys, tmp_path):
    monkeypatch.setattr(rc.dati_percorsi, "percorso", lambda _p: None)
    assert rc.main(["sweep", "--work", str(tmp_path)]) == 0
    assert "SKIPPED: no data" in capsys.readouterr().out


def test_the_evidence_prefers_the_msconvert_tree_and_the_totals_drop_its_numbers():
    tree = {"x/a.raw": [{"status": "compared", "failed": []}]}
    assert rc.evidence(_rec(), {"a": "equal"}, tree) == "reference (msconvert), 1 sample: equal"
    assert rc.evidence(_rec(), {"a": "equal"}, {}) == "reference: equal"
    assert rc.proof_class("reference (msconvert), 71 samples: equal") == "reference (msconvert): equal"
    assert rc.proof_class("reference (msconvert), 2 samples: data equal, headers differ in isolation") == "reference (msconvert): headers differ"
    assert rc.proof_class("reference (msconvert), 2 samples: 1 differ in mz") == "reference (msconvert): data differ"
    assert rc.proof_class("second reader differs: points") == "second reader differs" and rc.proof_class("none") == "none"


def test_the_matrix_counts_only_what_the_rows_prove():
    row = lambda fmt, acq, n, out, proof: f"| {fmt} | X | {acq} | D | {n} | {out} | {proof} |"  # noqa: E731
    text = "\n".join(["# T", "", "| Format | Instrument (as the file states it) | Acquisition | Dataset | Files | Outcome | Proof |", "|---|---|---|---|---|---|---|",
                      row("sciex-wiff", "ms2, MS2, NL PREC", 2, "reads", "reference (msconvert), 9 samples: data equal, headers differ in precursors"),
                      row("sciex-wiff", "mrm, MRM", 1, "reads", "reference (msconvert), 6 samples: 2 differ in chrom_paired, chrom_time"),
                      row("sciex-wiff", "mrm, MRM", 3, "reads", "none"), row("wiff", "needs .wiff2 (refused)", 1, "refused", "none")]) + "\n"
    page = rc.with_matrix(text)
    sciex = next(l for l in page.splitlines() if l.startswith("| SCIEX |"))
    assert [c.strip() for c in sciex.split("|")[2:-1]] == [
        "not tested", "not tested", "not tested", "4 read: 1 different, 3 unchecked", "not tested", "2 read: 2 equal", "2 read: 2 equal", "1"]
    assert rc.with_matrix(page) == page
    assert rc.experiments("ms2, MS2, EPI MRM") == {"Product ion (MS2)", "MRM / SRM"}
    assert [rc.verdict(p) for p in ("second reader agrees", "second reader differs: m/z", "reference: differs in count")] == ["equal", "unsettled", "different"]
    assert rc.experiments("infusion, MS2, MRM") == {"MRM / SRM"}


def test_table_counts_unreadable_peg_and_smp_files_under_leco(tmp_path, capsys):
    failed = _rec(conv_exit=1, info=[], items=[{"error": "damaged"}])
    rows = [dict(failed, rel=f"x/a.{ext}", info_exit=1) for ext in ("peg", "SMP", "raw", "d")]
    (tmp_path / "sweep.jsonl").write_text("\n".join(map(json.dumps, rows)))
    assert rc.main(["table", "--work", str(tmp_path)]) == 0
    page = capsys.readouterr().out
    leco = next(line for line in page.splitlines() if line.startswith("| LECO |"))
    assert leco.endswith(" | 2 |")
    assert "2 more inputs" in page


def test_the_public_matrix_is_the_one_of_its_rows():
    page = rc.TABLE.read_text(encoding="utf-8")
    assert rc.with_matrix(page) == page, "python3 tools/reader_coverage.py matrix --write"
