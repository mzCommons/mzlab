"""The vendor-reference harness (tools/external_reference.py): its manifest is valid and public-only, its mzML reader and
comparison catch the differences they are meant to catch on synthetic files, and without data it says so and exits 0."""
import base64
import importlib.util
import json
import os
import struct
import sys
import zlib
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("external_reference", ROOT / "tools" / "external_reference.py")
re_ = importlib.util.module_from_spec(spec)
spec.loader.exec_module(re_)
import external_mzml  # noqa: E402  (the harness puts tools/ on the path)
MANIFEST = json.loads((ROOT / "tools" / "external_reference.json").read_text())
TOL = MANIFEST["tolerances"]


def _arr(acc: str, vals, f64=True, z=True) -> str:
    raw = struct.pack(f"<{len(vals)}{'d' if f64 else 'f'}", *vals)
    raw = zlib.compress(raw) if z else raw
    enc = "MS:1000523" if f64 else "MS:1000521"
    comp = "MS:1000574" if z else "MS:1000576"
    return (f'<binaryDataArray><cvParam accession="{enc}"/><cvParam accession="{comp}"/><cvParam accession="{acc}"/>'
            f'<binary>{base64.b64encode(raw).decode()}</binary></binaryDataArray>')


def _mzml(tmp: Path, name: str, pol="MS:1000130", rt="60", unit="UO:0000010", target="400.1", ce="30",
          mz=(100.0, 200.0), q1="350.2", q3="120.05", trace=(0.0, 5.0, 7.0)) -> Path:
    spec2 = (f'<spectrum id="s2" index="1"><cvParam accession="MS:1000511" value="2"/><cvParam accession="{pol}"/>'
             f'<cvParam accession="MS:1000127"/><scanList><scan><cvParam accession="MS:1000016" value="{rt}" '
             f'unitAccession="{unit}"/></scan></scanList><precursorList><precursor><isolationWindow>'
             f'<cvParam accession="MS:1000827" value="{target}"/><cvParam accession="MS:1000828" value="0.5"/>'
             f'<cvParam accession="MS:1000829" value="0.5"/></isolationWindow><selectedIonList><selectedIon>'
             f'<cvParam accession="MS:1000744" value="{target}"/></selectedIon></selectedIonList><activation>'
             f'<cvParam accession="MS:1000133"/><cvParam accession="MS:1000045" value="{ce}"/></activation></precursor>'
             f'</precursorList><binaryDataArrayList>{_arr("MS:1000514", mz)}{_arr("MS:1000515", (10.0, 20.0), False, False)}'
             f'</binaryDataArrayList></spectrum>')
    spec1 = ('<spectrum id="s1" index="0"><referenceableParamGroupRef ref="g"/><cvParam accession="MS:1000127"/>'
             f'<scanList><scan><cvParam accession="MS:1000016" value="{rt}" unitAccession="{unit}"/></scan></scanList>'
             f'<binaryDataArrayList>{_arr("MS:1000514", mz)}{_arr("MS:1000515", (1.0, 2.0))}</binaryDataArrayList></spectrum>')
    chrom = (f'<chromatogram id="SRM Q1={q1} Q3={q3}"><cvParam accession="MS:1001473"/><cvParam accession="{pol}"/>'
             f'<precursor><isolationWindow><cvParam accession="MS:1000827" value="{q1}"/></isolationWindow></precursor>'
             f'<product><isolationWindow><cvParam accession="MS:1000827" value="{q3}"/></isolationWindow></product>'
             f'<binaryDataArrayList>{_arr("MS:1000595", (0.0, 1.0, 2.0))}{_arr("MS:1000515", trace)}</binaryDataArrayList>'
             '</chromatogram>')
    tic = (f'<chromatogram id="TIC"><cvParam accession="MS:1000235"/><binaryDataArrayList>{_arr("MS:1000595", (0.0,))}'
           f'{_arr("MS:1000515", (9.0,))}</binaryDataArrayList></chromatogram>')
    text = ('<?xml version="1.0"?><indexedmzML xmlns="http://psi.hupo.org/ms/mzml"><mzML><referenceableParamGroupList>'
            f'<referenceableParamGroup id="g"><cvParam accession="MS:1000511" value="1"/><cvParam accession="{pol}"/>'
            f'</referenceableParamGroup></referenceableParamGroupList><run><spectrumList>{spec1}{spec2}</spectrumList>'
            f'<chromatogramList>{tic}{chrom}</chromatogramList></run></mzML></indexedmzML>')
    p = tmp / name
    p.write_text(text)
    return p


def _cmp(a: Path, b: Path) -> re_.Result:
    ma, mb = re_.read_mzml(a), re_.read_mzml(b)
    res = re_.Result()
    re_.compare_spectra(ma["spectra"], mb["spectra"], TOL, res, True)
    re_.compare_chromatograms(ma["chromatograms"], mb["chromatograms"], TOL, res)
    return res


def test_manifest_is_valid_and_public_only():
    assert re_.validate_manifest(MANIFEST) == []
    assert len(MANIFEST["datasets"]) >= 10
    for d in MANIFEST["datasets"]:
        assert d["input"].startswith("dati/formati/") and d["reference"].startswith("dati/formati/"), d["name"]


def test_reader_resolves_groups_units_and_encodings(tmp_path):
    m = re_.read_mzml(_mzml(tmp_path, "a.mzML"))
    s1, s2 = m["spectra"]
    assert (s1["level"], s1["polarity"], s1["representation"]) == (1, "+", "centroid")
    assert abs(s1["rt"] - 1.0) < 1e-12 and s2["mz"] == [100.0, 200.0] and s2["intensity"] == [10.0, 20.0]
    pre = s2["precursors"][0]
    assert (pre["target"], pre["low"], pre["high"], pre["selected"], pre["ce"]) == (400.1, 0.5, 0.5, [400.1], 30.0)
    assert pre["activation"] == ["MS:1000133"]
    srm = [c for c in m["chromatograms"] if c["ms"]][0]
    assert (srm["q1"], srm["q3"], srm["polarity"]) == (350.2, 120.05, "+")


def test_identical_files_pass_every_check(tmp_path):
    res = _cmp(_mzml(tmp_path, "a.mzML"), _mzml(tmp_path, "b.mzML"))
    assert res.failed() == set()
    assert {"level", "polarity", "rt", "isolation", "activation", "mz", "intensity", "chrom_q1q3"} <= res.n.keys()


def test_each_difference_is_named(tmp_path):
    ref = _mzml(tmp_path, "ref.mzML")
    cases = {
        "polarity": dict(pol="MS:1000129"),
        "rt": dict(rt="60.1"),
        "isolation": dict(target="400.2"),
        "collision_energy": dict(ce="35"),
        "mz": dict(mz=(100.0, 200.001)),
        "chrom_q1q3": dict(q1="350.3"),
        "chrom_paired": dict(trace=(0.0, 5.0, 8.0)),
    }
    for check, kw in cases.items():
        res = _cmp(_mzml(tmp_path, f"{check}.mzML", **kw), ref)
        assert check in res.failed(), (check, res.failed())


def test_minutes_and_seconds_agree(tmp_path):
    res = _cmp(_mzml(tmp_path, "s.mzML", rt="60"), _mzml(tmp_path, "m.mzML", rt="1", unit="UO:0000031"))
    assert "rt" not in res.failed()


def test_q_classes():
    assert re_._q_class(100.0, 100.0004, TOL) == "exact"
    assert re_._q_class(100.0, 100.005, TOL) == "rounded"
    assert re_._q_class(100.0, 100.1, TOL) == "wrong"


def test_without_data_it_skips_loudly(monkeypatch, capsys):
    monkeypatch.setattr(re_.dati_percorsi, "radice", lambda: None)
    assert re_.main([]) == 0
    assert "SKIPPED: no data" in capsys.readouterr().out


def test_manifest_refuses_unexplained_entries():
    bad = json.loads(json.dumps(MANIFEST))
    d = bad["datasets"][0]
    d["expected"] = {"level": "looks wrong"}
    d["ignore"] = {"rt": ""}
    d["tolerances"] = {"rt_min": 1.0}
    d.pop("tolerances_why", None)
    errs = re_.validate_manifest(bad)
    assert any("not a review ID" in e for e in errs)
    assert any("ignored check rt" in e for e in errs)
    assert any("tolerance override rt_min" in e for e in errs)


def test_report_items_reads_the_convert_document():
    doc = {"schema": "convert/1", "dry_run": False, "out": "o", "items": [{"input": "a.raw", "output": "o/a.mzML"},
                                                                         {"input": "b.raw", "error": "err.file.raw", "cause": "x"}]}
    assert [r.get("output") for r in re_.report_items(doc)] == ["o/a.mzML", None]
    assert re_.report_items(doc["items"]) == doc["items"]
    assert re_.report_items({"schema": "convert/1"}) == []


def test_the_report_keys_read_here_are_the_ones_the_cli_documents():
    # the harness stopped working once when the report changed shape and names: its keys must stay those of `file convert --help`
    text = (ROOT / "crates" / "mzlab-cli" / "src" / "convert_help.rs").read_text()
    doc = text[text.index("--report FILE.json"):text.index("--json ")]
    for key in ("items", "output", "error", "cause"):
        assert key in doc, key


def _s(i, **more):
    return {"id": i, "level": 1, "polarity": "+", "representation": "centroid", "rt": 1.0, "precursors": [], "mz": None,
            "intensity": None, **more}


def test_spectra_pair_by_the_whole_id_when_the_two_sides_share_ids():
    mine = [_s("sample=1 cycle=1"), _s("sample=1 cycle=3")]
    ref = [_s("sample=1 cycle=1"), _s("sample=1 cycle=2"), _s("sample=1 cycle=3", rt=2.0)]
    pairs = re_.pair_spectra(mine, ref)
    assert [(a["id"], b["id"]) for a, b in pairs] == [("sample=1 cycle=1",) * 2, ("sample=1 cycle=3",) * 2]
    res = re_.Result()
    re_.compare_spectra(mine, ref, TOL, res, arrays=False)
    assert res.failed() == {"count", "rt", "paired"} and res.bad["rt"] == 1
    assert res.pairing == {"paired": 2, "by": "id", "only_reference": ["sample=1 cycle=2"], "only_mzlab": []}


def test_equal_counts_with_different_scans_are_not_parity():
    # mzLab writes scans 1 and 2, the reference 1 and 3: the counts agree but only scan 1 can be compared
    mine = [_s("controllerType=0 controllerNumber=1 scan=1"), _s("controllerType=0 controllerNumber=1 scan=2")]
    ref = [_s("controllerType=0 controllerNumber=1 scan=1"), _s("controllerType=0 controllerNumber=1 scan=3")]
    res = re_.Result()
    re_.compare_spectra(mine, ref, TOL, res, arrays=False)
    assert "count" not in res.failed() and res.failed() == {"paired"}
    assert res.n["paired"] == 4 and res.bad["paired"] == 2
    assert res.pairing["paired"] == 1
    assert res.pairing["only_reference"] == ["controllerType=0 controllerNumber=1 scan=3"]
    assert res.pairing["only_mzlab"] == ["controllerType=0 controllerNumber=1 scan=2"]


def test_a_reference_without_a_start_time_is_not_a_time_difference():
    res = re_.Result()
    re_.compare_spectra([_s("a", rt=0.0)], [_s("a", rt=None)], TOL, res, arrays=False)
    assert not res.failed() and "rt" not in res.n


def test_all_zero_traces_pair_by_their_labels():
    def c(q1, q3, y):
        return {"id": f"{q1},{q3}", "ms": True, "polarity": "+", "q1": q1, "q3": q3, "time": [0.0, 1.0], "intensity": y}
    res = re_.Result()
    re_.compare_chromatograms([c(100.0, 50.0, [0.0, 0.0]), c(200.0, 80.0, [0.0, 0.0])],
                              [c(200.0, 80.0, [0.0, 0.0]), c(100.0, 50.0, [0.0, 0.0])], TOL, res)
    assert not res.failed() and res.n["chrom_q1q3"] == 2


def test_a_trace_the_reference_lists_twice_is_compared_once():
    def c(i, y):
        return {"id": i, "ms": True, "polarity": "+", "q1": 100.0, "q3": 50.0, "time": [0.0, 1.0], "intensity": y}
    res = re_.Result()
    re_.compare_chromatograms([c("a", [1.0, 2.0])], [c("a", [1.0, 2.0]), c("a", [1.0, 2.0])], TOL, res)
    assert not res.failed()
    res = re_.Result()
    re_.compare_chromatograms([c("a", [1.0, 2.0])], [c("a", [1.0, 2.0]), c("a", [1.0, 3.0])], TOL, res)
    assert res.failed() == {"chrom_count", "chrom_paired"}


def test_a_reference_rounded_at_half_its_last_digit_is_exact():
    assert re_._q_class(1234.5675, 1234.568, TOL) == "exact"
    assert re_._q_class(876.54, 876.541, TOL) == "rounded"


def test_scan_terms_compare_where_the_reference_writes_them():
    res = re_.Result()
    re_.compare_spectra([_s("a", terms={"MS:1000800": 60000.0}), _s("b", terms={})],
                        [_s("a", terms={"MS:1000800": 60000.0, "MS:1000616": 2.0}), _s("b", terms={})], TOL, res, arrays=False)
    assert res.bad == {"scan_terms": 1} and res.n["scan_terms"] == 2


def test_two_scan_7_of_different_controllers_do_not_pair():
    mine = [_s("controllerType=0 controllerNumber=1 scan=7")]
    ref = [_s("controllerType=0 controllerNumber=2 scan=7")]
    pairs, how = re_.pair_spectra_how(mine, ref)
    assert pairs == [] and how == "controller+scan"
    res = re_.Result()
    re_.compare_spectra(mine, ref, TOL, res, arrays=False)
    assert res.failed() == {"paired"} and res.pairing["paired"] == 0


def test_the_bare_scan_number_is_reported_as_a_numeric_match():
    mine = [_s("scan=7")]
    ref = [_s("controllerType=0 controllerNumber=2 scan=7")]
    pairs, how = re_.pair_spectra_how(mine, ref)
    assert len(pairs) == 1 and how == "scan number"
    res = re_.Result()
    re_.compare_spectra(mine, ref, TOL, res, arrays=False)
    assert res.pairing["by"] == "scan number"
    assert re_.pair_spectra_how([_s("a")], [_s("b")])[1] == "position"


# --- partial conversion and expected counts (#6048, #6049) ---------------------------------------------------------

def _fake_cli(tmp_path, code, conversion):
    cli = tmp_path / "cli.py"
    cli.write_text("import json, sys\nfrom pathlib import Path\na = sys.argv\nout = Path(a[a.index('--out') + 1])\n"
                   "(out / 'x.mzML').write_text('<mzML/>')\n"
                   f"item = {{'input': 'a.raw', 'output': str(out / 'x.mzML'), 'conversion': {conversion!r}}}\n"
                   "Path(a[a.index('--report') + 1]).write_text(json.dumps({'schema': 'convert/1', 'items': [item]}))\n"
                   f"sys.exit({code})\n")
    if os.name == "nt":      # Windows starts no shell script; a .cmd passes the arguments and the exit code on
        cmd = tmp_path / "cli.cmd"
        cmd.write_text(f'@"{sys.executable}" "{cli}" %*\n@exit /b %errorlevel%\n')
        return cmd
    sh = tmp_path / "cli"
    sh.write_text(f"#!/bin/sh\nexec {sys.executable} {cli} \"$@\"\n")
    sh.chmod(0o755)
    return sh


def test_a_partial_conversion_is_kept_and_named(tmp_path):
    out = tmp_path / "o"
    out.mkdir()
    cli = _fake_cli(tmp_path, 3, {"partial": True, "declared": 10, "read": 7, "loss": "truncated"})
    path, info = re_.convert(cli, tmp_path / "in.raw", None, "file", out)
    assert path.name == "x.mzML" and info == {"exit": 3, "partial": True, "declared": 10, "read": 7, "loss": "truncated"}
    out2 = tmp_path / "o2"
    out2.mkdir()
    assert re_.convert(_fake_cli(tmp_path, 0, {}), tmp_path / "in.raw", None, "file", out2)[1] == {"exit": 0, "partial": False}


def test_the_summary_says_partial(capsys):
    base = {"name": "n", "status": "ok", "checked": {}, "failed": {}, "examples": {}, "expected": {}, "unexpected": [],
            "now_passing": [], "ignored": {}, "pairing": None}
    re_.report({**base, "partial": True, "conversion": {"exit": 3, "partial": True, "declared": 10, "read": 7, "loss": "truncated"}})
    out = capsys.readouterr().out
    assert "partial conversion" in out and "7 of 10" in out
    re_.report({**base, "partial": False, "conversion": {"exit": 0, "partial": False}})
    assert "partial" not in capsys.readouterr().out


def test_an_expected_difference_may_not_get_worse(tmp_path, monkeypatch):
    m = json.loads(json.dumps(MANIFEST))
    m["datasets"] = [dict(m["datasets"][0], expected={"level": "RE-1"}, expected_max={"level": 1})]
    assert re_.validate_manifest(m) == []
    for bad in ({"rt": 1}, {"level": -1}, {"level": True}, {"level": "1"}):
        m["datasets"][0]["expected_max"] = bad
        assert any("expected_max" in e for e in re_.validate_manifest(m)), bad
    d = {"name": "n", "input": "i", "reference": "r", "expected": {"level": "RE-1"}, "expected_max": {"level": 1}, "compare": ["spectra"]}
    for f in ("i", "r"):
        (tmp_path / f).write_text("")
    monkeypatch.setattr(re_.dati_percorsi, "percorso", lambda x: tmp_path / x)
    monkeypatch.setattr(re_, "convert", lambda *a: (tmp_path / "o.mzML", {"exit": 0, "partial": False}))
    for n_bad, fails in ((1, False), (3, True)):
        mine = {"spectra": [_s(str(i), level=2 if i < n_bad else 1) for i in range(3)], "chromatograms": [], "well_formed": True}
        ref = {"spectra": [_s(str(i)) for i in range(3)], "chromatograms": []}
        monkeypatch.setattr(re_, "read_mzml", lambda p, mine=mine, ref=ref: mine if p.name == "o.mzML" else ref)
        r = re_.run_dataset(d, TOL, tmp_path / "cli", None)
        assert r["failed"]["level"] == n_bad
        assert (r["status"] == "fail") is fails and (r["unexpected"] == ["level"]) is fails

def _ch(time, y):
    return {"id": "t", "ms": True, "polarity": "+", "q1": 100.0, "q3": 50.0, "time": time, "intensity": y}


def test_the_same_intensities_on_another_time_axis_fail():
    res = re_.Result()
    re_.compare_chromatograms([_ch([1.0, 2.0], [1.0, 2.0])], [_ch([3.0, 5.0], [1.0, 2.0])], TOL, res)
    assert res.failed() == {"chrom_time", "chrom_intensity"}
    res = re_.Result()
    re_.compare_chromatograms([_ch([1.0, 2.0], [1.0, 2.0])], [_ch([1.0, 2.0], [1.0, 2.0])], TOL, res)
    assert not res.failed()


def _sp(**more):
    return {"id": "a", "level": 2, "polarity": "+", "representation": "centroid", "rt": 1.0,
            "precursors": [], "mz": [1.0, 2.0], "intensity": [10.0, 20.0], **more}


def test_a_truncated_intensity_array_fails():
    res = re_.Result()
    re_.compare_spectra([_sp(intensity=[10.0])], [_sp()], TOL, res, arrays=True)
    assert res.failed() == {"array_length"}  # was `points`: the length check now comes first and names the cause


def test_a_different_precursor_charge_fails():
    def pre(z):
        return {"target": 5.0, "low": None, "high": None, "selected": [5.0], "charge": z, "activation": [], "ce": None}
    res = re_.Result()
    re_.compare_spectra([_sp(precursors=[pre(2)])], [_sp(precursors=[pre(3)])], TOL, res, arrays=False)
    assert res.failed() == {"charge"}


def test_milliseconds_are_minutes_after_conversion():
    assert external_mzml._minutes("90000", external_mzml.UO_MS) == 1.5
    assert external_mzml._minutes("90", external_mzml.UO_SEC) == 1.5
    assert external_mzml._minutes("1.5", external_mzml.UO_MIN) == 1.5


def test_a_short_intensity_array_is_not_hidden_by_the_zero_filter():
    # #6045 follow-up: m/z [100, 200] with intensities [10] against a reference [10, 0] became equal once the zeros were dropped
    def run(m_mz, m_it, r_mz, r_it, nonzero):
        res = re_.Result()
        re_.compare_spectra([_s("a", mz=m_mz, intensity=m_it)], [_s("a", mz=r_mz, intensity=r_it)], TOL, res, True, nonzero)
        return res
    assert "array_length" in run([100.0, 200.0], [10.0], [100.0, 200.0], [10.0, 0.0], True).failed()
    assert "array_length" in run([100.0, 200.0], [10.0, 0.0], [100.0, 200.0], [10.0], True).failed()
    assert "array_length" in run([100.0, 200.0], [10.0], [100.0, 200.0], [10.0, 0.0], False).failed()
    assert run([100.0], [10.0], [100.0], [10.0], True).failed() == set()
    assert run([100.0, 200.0], [10.0, 0.0], [100.0, 200.0], [10.0, 0.0], True).failed() == set()


# --- the parent scan of a precursor (#7384) --------------------------------------------------------------------------

THERMO = "controllerType=0 controllerNumber=1 scan="


def _parent_mzml(tmp: Path, name: str, parent: str | None, unit_ids=THERMO) -> Path:
    """Two MS1 and an MS2, invented values; `parent` is the whole `spectrumRef` of the MS2, None = no attribute."""
    def spectrum(n, level, pre=""):
        return (f'<spectrum id="{unit_ids}{n}"><cvParam accession="MS:1000511" value="{level}"/><cvParam accession="MS:1000130"/>'
                f'<cvParam accession="MS:1000127"/><scanList><scan><cvParam accession="MS:1000016" value="{n}" unitAccession="UO:0000031"/>'
                f'</scan></scanList>{pre}<binaryDataArrayList>{_arr("MS:1000514", (100.0,))}{_arr("MS:1000515", (10.0,))}'
                '</binaryDataArrayList></spectrum>')
    link = "" if parent is None else f' spectrumRef="{parent}"'
    pre = (f'<precursorList><precursor{link}><isolationWindow><cvParam accession="MS:1000827" value="300"/></isolationWindow>'
           '<selectedIonList><selectedIon><cvParam accession="MS:1000744" value="300"/></selectedIon></selectedIonList></precursor></precursorList>')
    p = tmp / name
    p.write_text(f'<mzML><run><spectrumList>{spectrum(1, 1)}{spectrum(2, 1)}{spectrum(3, 2, pre)}</spectrumList></run></mzML>')
    return p


def _parents(tmp_path, mine, ref, ids=THERMO):
    a = re_.read_mzml(_parent_mzml(tmp_path, "a.mzML", mine, ids))
    b = re_.read_mzml(_parent_mzml(tmp_path, "b.mzML", ref))
    res = re_.Result()
    re_.compare_spectra(a["spectra"], b["spectra"], TOL, res, True)
    return res


def test_the_same_parent_scan_passes_and_is_counted(tmp_path):
    res = _parents(tmp_path, THERMO + "1", THERMO + "1")
    assert not res.failed() and res.n["parent_ref"] == 1 and res.parents == {"compared": 1}


def test_another_parent_scan_fails_and_names_both(tmp_path):
    res = _parents(tmp_path, THERMO + "1", THERMO + "2")
    assert res.bad == {"parent_ref": 1}
    assert f"{THERMO}1 vs {THERMO}2" in res.ex["parent_ref"][0] and f"({THERMO}3)" in res.ex["parent_ref"][0]


def test_a_missing_and_an_unresolved_parent_are_told_apart(tmp_path):
    res = _parents(tmp_path, None, THERMO + "2")
    assert res.bad == {"parent_ref": 1} and "no link vs" in res.ex["parent_ref"][0]
    res = _parents(tmp_path, THERMO + "9", THERMO + "2")
    assert res.bad == {"parent_ref": 1} and "not a spectrum of the file" in res.ex["parent_ref"][0]


def test_a_link_that_cannot_be_compared_is_never_an_agreement(tmp_path):
    for mine, ref, ids, why in ((None, None, THERMO, "on neither side"), (THERMO + "1", None, THERMO, "not in the reference"),
                                (THERMO + "9", THERMO + "9", THERMO, "unresolved in the reference"),
                                ("scan=1", THERMO + "1", "scan=", "spectra not paired by id"),
                                ("x1", THERMO + "1", "x", "spectra not paired by id")):
        res = _parents(tmp_path, mine, ref, ids)
        assert "parent_ref" not in res.n and res.parents == {why: 1}, why


# --- the time of each chromatogram intensity (#7423) -------------------------------------------------------------------

def _pair(mine, ref):
    res = re_.Result()
    re_.compare_chromatograms(mine, ref, TOL, res)
    return res


def test_intensities_moved_in_time_on_the_same_axis_fail():
    t = [0.0, 1.0, 2.0, 3.0]
    res = _pair([_ch(t, [10.0, 20.0, 0.0, 0.0])], [_ch(t, [0.0, 10.0, 20.0, 0.0])])
    assert res.bad == {"chrom_intensity": 1} and "at 0.0 min 10.0 vs 0.0" in res.ex["chrom_intensity"][0]
    assert not _pair([_ch(t, [0.0, 10.0, 20.0, 0.0])], [_ch(t, [0.0, 10.0, 20.0, 0.0])]).failed()


def test_a_time_or_intensity_array_that_is_short_fails():
    res = _pair([_ch([0.0, 1.0, 2.0], [1.0, 2.0])], [_ch([0.0, 1.0, 2.0], [1.0, 2.0, 0.0])])
    assert res.failed() == {"chrom_length"}


def test_left_out_zeros_are_aligned_by_time_and_counted_apart():
    ref = _ch([0.0, 1.0, 2.0, 3.0], [0.0, 5.0, 0.0, 7.0])
    res = _pair([_ch([1.0, 3.0], [5.0, 7.0])], [ref])
    assert res.failed() == {"chrom_time"} and res.n["chrom_intensity"] == 1 and res.omitted_zeros == 2
    res = _pair([_ch([1.0, 2.0], [5.0, 7.0])], [ref])
    assert res.failed() == {"chrom_time", "chrom_intensity"}


def test_two_traces_with_the_same_values_at_other_times_are_two_traces():
    t = [0.0, 1.0, 2.0]
    early, late = _ch(t, [4.0, 0.0, 0.0]), _ch(t, [0.0, 0.0, 4.0])
    assert not _pair([late, early], [early, late]).failed()       # each finds the one with its data at its times
    assert _pair([early], [early, late]).failed() == {"chrom_count", "chrom_paired"}  # the second is not a repeat


# --- values that are no number (#8223) ---------------------------------------------------------------------------------

NAN, INF = float("nan"), float("inf")


def _spectra(mine: dict, ref: dict):
    res = re_.Result()
    re_.compare_spectra([_sp(**mine)], [_sp(**ref)], TOL, res, arrays=True)
    return res


@pytest.mark.parametrize("key", ["mz", "intensity"])
@pytest.mark.parametrize("mine,ref,side", [(NAN, 1.0, "mzLab"), (1.0, NAN, "reference"), (INF, 1.0, "mzLab"), (1.0, INF, "reference"),
                                           (1.0, -INF, "reference"), (NAN, NAN, "mzLab"), (INF, INF, "reference")])
def test_a_value_that_is_no_number_is_never_agreement(key, mine, ref, side):
    res = _spectra({key: [mine, 20.0]}, {key: [ref, 20.0]})
    assert res.failed() == {"finite"} and "mz" not in res.n and "intensity" not in res.n  # invalid data, not a disagreement
    name = "m/z" if key == "mz" else key
    assert f"{side} {name}: 1 of 2, point 0 is " in res.ex["finite"][0]


def test_finite_arrays_are_compared_as_before():
    res = _spectra({}, {})
    assert not res.failed() and res.n["finite"] == res.n["mz"] == res.n["intensity"] == 1
    assert _spectra({"intensity": [0.0, 20.0]}, {}).failed() == {"intensity"}
    assert _spectra({"mz": [1.1, 2.0]}, {}).failed() == {"mz"}


def test_a_nan_decoded_from_the_file_is_found(tmp_path):
    a, b = _mzml(tmp_path, "a.mzML", mz=(100.0, NAN)), _mzml(tmp_path, "b.mzML")
    res = _cmp(a, b)
    assert res.failed() == {"finite"} and res.bad["finite"] == 2 and "mzLab m/z: 1 of 2, point 1 is nan" in res.ex["finite"][0]


@pytest.mark.parametrize("mine,ref", [(NAN, 5.0), (5.0, NAN), (INF, 5.0), (5.0, INF), (INF, INF), (NAN, NAN)])
def test_a_trace_value_that_is_no_number_is_never_agreement(mine, ref):
    t = [0.0, 1.0]
    res = _pair([_ch(t, [mine, 7.0])], [_ch(t, [ref, 7.0])])
    odd = [side for side, v in (("mzLab", mine), ("reference", ref)) if v != 5.0]
    assert res.bad["chrom_finite"] == len(odd) and all(any(f"{s} intensity: 1 of 2" in x for x in res.ex["chrom_finite"]) for s in odd)
    assert res.failed() & {"chrom_paired", "chrom_intensity"}
    diff, _ = re_.compare_points(_ch(t, [mine, 7.0]), _ch(t, [ref, 7.0]), TOL)
    assert diff  # also when the two traces are given as a pair


def test_a_trace_within_the_intensity_tolerance_pairs_although_its_rounded_key_differs():
    def trace(v, q1=300.0):
        return {"id": "synthetic-srm", "ms": True, "polarity": "+", "q1": q1, "q3": 100.0,
                "time": [0.0, 1.0, 2.0], "intensity": [0.0, v, 0.0]}

    def failed(mine, ref):
        res = re_.Result()
        re_.compare_chromatograms(mine, ref, TOL, res)
        return res.failed()

    assert not failed([trace(100.0006)], [trace(100.0)])
    assert "chrom_paired" in failed([trace(100.002)], [trace(100.0)])
    assert "chrom_paired" in failed([trace(100.0006, q1=301.0)], [trace(100.0)])
    # the trace with equal data keeps it, whatever the order of the reference
    assert not failed([trace(100.0), trace(100.0006)], [trace(100.0012), trace(100.0)])


def test_rounded_keys_that_cross_do_not_swap_two_transitions():
    def trace(name, q1, q3, y):
        return {"id": name, "ms": True, "polarity": "+", "q1": q1, "q3": q3, "time": [0.0, 1.0, 2.0], "intensity": [0.0, y, 0.0]}

    def pair(a, b):
        return _pair([trace("a", 300.0, 100.0, a), trace("b", 301.0, 101.0, b)], [trace("a", 300.0, 100.0, 100.0), trace("b", 301.0, 101.0, 100.0006)])

    assert not pair(100.0, 100.0006).failed()
    assert not pair(100.0006, 100.0).failed()             # each key equals the other transition's, both are within the tolerances
    assert pair(100.002, 100.0006).failed() == {"chrom_paired"}
    assert pair(100.0006, 300.0).failed() == {"chrom_paired"}     # "a" is within the tolerances, "b" is off

    swapped = _pair([trace("a", 300.0, 100.0, 7.0), trace("b", 301.0, 101.0, 5.0)], [trace("a", 300.0, 100.0, 5.0), trace("b", 301.0, 101.0, 7.0)])
    assert swapped.bad == {"chrom_q1q3": 2}               # data under the other transition's labels: still told


def test_the_same_transition_is_paired_when_the_two_converters_name_it_differently():
    def trace(name, q1, y):
        return {"id": name, "ms": True, "polarity": "+", "q1": q1, "q3": 100.0, "time": [0.0, 1.0, 2.0], "intensity": [0.0, y, 0.0]}

    ref = [trace("SRM SIC 300,100", 300.0, 100.0), trace("SRM SIC 301,100", 301.0, 100.0006)]
    assert not _pair([trace("SRM SIC Q1=300 Q3=100", 300.0, 100.0006), trace("SRM SIC Q1=301 Q3=100", 301.0, 100.0)], ref).failed()
