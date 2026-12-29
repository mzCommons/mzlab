"""Quality bench of the Flow presets (tools/bench/flow_*.py): the measures on hand-made tables with a known answer, and the synthetic series. Every number is invented."""
import base64
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

import numpy as np
import pytest

from cargo_util import cli_bin

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT)); sys.path.insert(0, str(ROOT / "tools"))
from bench import dilution_quality as D  # noqa: E402
from bench import flow_identity as I  # noqa: E402
from bench import flow_study as S  # noqa: E402
from bench import flow_large as L  # noqa: E402
from bench import flow_mixtures as X  # noqa: E402
from bench import flow_names as N  # noqa: E402
from bench import flow_quality as Q  # noqa: E402
from bench import flow_series as G  # noqa: E402
from bench import flow_suite as U  # noqa: E402
from bench import flow_suspects as P  # noqa: E402
from bench import flow_tp as T  # noqa: E402
from bench import identity_series as IS  # noqa: E402
from bench import masscube_quality as C  # noqa: E402
from bench import run_flow as F  # noqa: E402

LEVELS = [0.0, 1.0, 0.5, 0.25, 0.125]
FILES = ["Blank_1", "L1", "L2", "L3", "L4"]


def _csv(path, rows, files=FILES):
    """rows: (mz, rt, [(area or None, state) per file])."""
    head = ["id", "mz", "rt"] + [f"datafile:{f}:{c}" for f in files for c in ("area", "height", "feature_state")]
    lines = [",".join(head)]
    for i, (mz, rt, cells) in enumerate(rows):
        lines.append(",".join([str(i + 1), str(mz), str(rt)] + [x for a, s in cells for x in ("" if a is None else str(a), "", s)]))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return Q.read_table(path)


def _truth(kind, comp, **k):
    return {"kind": kind, "instrument": "orbitrap", "files": [{"name": f, "level": x} for f, x in zip(FILES, LEVELS)], "compounds": comp, **k}


def _cells(areas, state="DETECTED"):
    return [(a, state if a else "UNKNOWN") for a in areas]


def test_coverage_counts_detected_cells_only_and_uses_each_row_once(tmp_path):
    comp = [{"mz": 200.1, "rt": 3.0}, {"mz": 200.1005, "rt": 3.05}, {"mz": 300.1, "rt": 5.0}, {"mz": 400.1, "rt": 7.0}]
    t = _csv(tmp_path / "t.csv", [(200.1, 3.0, _cells([None, 8, 4, 2, 1])), (300.1, 5.0, _cells([None, 8, 4, 2, 1], "ESTIMATED")), (400.1, 7.5, _cells([None, 8, 4, 2, 1]))])
    m = Q.measure(_truth("dilution", comp), t)
    assert m["coverage"] == {"found": 1, "share": 0.25}          # one row serves one compound; filled cells and a row 0.5 min away do not count


def test_a_compound_seen_only_in_the_blank_is_not_covered(tmp_path):
    t = _csv(tmp_path / "t.csv", [(200.1, 3.0, _cells([9, None, None, None, None]))])
    assert Q.measure(_truth("dilution", [{"mz": 200.1, "rt": 3.0}]), t)["coverage"]["found"] == 0


def test_linearity_known_values():
    level = np.array(LEVELS)
    assert Q.linearity(np.array([np.nan, 800, 400, 200, 100.0]), level) == pytest.approx(0.0)
    assert Q.linearity(np.array([np.nan, 800, 800, 800, 800.0]), level) > 0.5                 # a flat signal does not follow the dilution
    assert Q.linearity(np.array([np.nan, 800, 400, 200, np.nan]), level) is None              # three levels are not enough
    assert Q.linearity(np.array([5000, 800, 400, 200, 100.0]), level) == pytest.approx(0.0)   # the blank is not a level


def test_pairs_need_both_ions_at_the_same_time(tmp_path):
    comp = [{"mz": m, "rt": 3.0 + i, "mz_heavy": m + 10 * Q.C13} for i, m in enumerate((200.1, 300.1, 400.1))]
    full = _cells([None, 8, 8, 8, 8])
    t = _csv(tmp_path / "t.csv", [(200.1, 3.0, full), (200.1 + 10 * Q.C13, 3.01, full), (300.1, 4.0, full), (300.1 + 10 * Q.C13, 4.19, full), (400.1, 5.0, full),
                                  (400.1 + 9 * Q.C13, 5.0, full)])
    assert Q.measure(_truth("yeast", comp), t)["pairs"] == {"found": 1, "share": round(1 / 3, 4)}     # 0.19 min apart: no pair; the ion one 13C short: no pair


def test_unexplained_rows_and_isotopes(tmp_path):
    t = _csv(tmp_path / "t.csv", [(m, r, _cells([None, 8, 4, 2, 1])) for m, r in ((200.1, 3.0), (200.1 + Q.C13, 3.0), (500.2, 6.0), (612.3, 6.0))])
    m = Q.measure(_truth("dilution", [{"mz": 200.1, "rt": 3.0}], matrix=[[500.2, 6.0, 1e6]]), t)
    assert m["rows"] == {"rows": 4, "unexplained": 1}


def test_an_empty_table_is_a_result_not_a_crash(tmp_path):
    m = Q.measure(_truth("dilution", [{"mz": 200.1, "rt": 3.0}]), _csv(tmp_path / "t.csv", []))
    assert m["coverage"]["share"] == 0.0 and m["linearity"]["linear"] == 0


@pytest.mark.parametrize("instrument", sorted(G.INSTRUMENTS))
def test_the_series_is_the_same_for_a_seed_and_names_its_instrument(tmp_path, instrument):
    a = G.generate(tmp_path / "a", "yeast", instrument, 5, reps=1)
    G.generate(tmp_path / "b", "yeast", instrument, 5, reps=1)
    names = sorted(p.name for p in (tmp_path / "a").iterdir())
    assert names == ["Blank_1.mzML", "Sample_mix_r1.mzML", "truth.json"]
    assert all((tmp_path / "a" / n).read_bytes() == (tmp_path / "b" / n).read_bytes() for n in names)
    assert G.INSTRUMENTS[instrument]["model"][1] in (tmp_path / "a" / "Blank_1.mzML").read_text(encoding="utf-8")[:4000]
    assert all(c["mz_heavy"] - c["mz"] == pytest.approx(c["carbons"] * Q.C13, abs=2e-6) for c in a["compounds"])
    assert json.loads((tmp_path / "a" / "truth.json").read_text())["seed"] == 5


def test_masscube_counts_follow_the_rule_of_the_authors(tmp_path):
    head = "m/z,noise_level," + ",".join(f"{o}_reported_number" for o in C.OTHERS)
    (tmp_path / "inserted_single_peaks.csv").write_text(f"{head}\n2900,0,1,1,1,1\n2900.1,0,1,2,1,1\n2900.2,0.1,1,1,1,0\n", encoding="utf-8")
    (tmp_path / "Inserted_shoulder_peaks.csv").write_text(f"{head}\n1550,0,2,2,1,2\n1550.1,0,2,2,2,2\n", encoding="utf-8")
    m = C.measure({"mz": np.array([1550.001, 1549.999, 1550.1, 2900.0, 2900.1, 2900.105, 2900.211])}, tmp_path)
    assert (m["single"]["right"], m["single"]["missed"], m["single"]["too_many"]) == (0.3333, 0.3333, 0.3333)
    assert (m["double"]["right"], m["double"]["missed"], m["double"]["others"]["mzmine"]) == (0.5, 0.0, 0.5)


def test_masscube_reference_needs_two_more_programs_and_no_isotope(tmp_path):
    files = {"masscube/A.txt": "m/z\tRT\tis_isotope\tpeak_height\n200.1\t3\tFalse\t9\n201.1\t3\tTrue\t9\n300.1\t4\tFalse\t9\n400.1\t5\tFalse\t9\n",
             "msdial/A.txt": "Precursor m/z\tRT (min)\n200.1\t3\n201.1\t3\n300.1\t4\n400.1\t5\n",
             "mzmine3/A.csv": "mz,rt\n200.105,3\n201.1,3\n300.1,4.5\n400.1,5\n", "xcms/A.csv": "mz,rt\n300.2,240\n400.1,305\n"}
    for n, x in files.items():
        (tmp_path / n).parent.mkdir(exist_ok=True)
        (tmp_path / n).write_text(x, encoding="utf-8")
    assert C.agreed(tmp_path, "A")[0].tolist() == [200.1, 400.1]
    m = C.measure_file({"mz": np.array([400.1]), "rt": np.array([5.1])}, tmp_path, "A")
    assert (m["agreed"], m["share"]) == (2, 0.5)


def test_the_test_seeds_refuse_a_tuned_value(tmp_path):
    assert not set(U.SEEDS["dev"]) & set(U.SEEDS["test"])
    with pytest.raises(SystemExit):
        U.main([str(tmp_path), "--set", "test", "--param", "det.floor=1"])


def test_a_command_is_timed_where_wait4_is_missing_too(tmp_path, monkeypatch):
    """Windows has no `os.wait4`: the exit code, the seconds and the output stay, the processor time and the memory are None."""
    cmd = [sys.executable, "-c", "print('x'); raise SystemExit(3)"]
    monkeypatch.delattr(F.os, "wait4", raising=False)
    r = F._timed(cmd, tmp_path / "log")
    assert (r["code"], r["stdout"].strip(), r["cpu_s"], r["peak_mb"]) == (3, "x", None, None) and r["seconds"] >= 0


@pytest.mark.skipif(not hasattr(F.os, "wait4"), reason="no os.wait4 on Windows")
def test_the_processor_time_and_the_memory_are_measured(tmp_path):
    r = F._timed([sys.executable, "-c", "raise SystemExit(3)"], tmp_path / "log")
    assert r["code"] == 3 and r["cpu_s"] >= 0 and 1 < r["peak_mb"] < 1000


@pytest.mark.skipif(shutil.which("cargo") is None, reason="needs cargo to build mzlab-cli")
def test_the_runner_takes_the_plan_of_flow_auto_to_a_table(tmp_path):
    truth = G.generate(tmp_path / "mzml", "yeast", "orbitrap", 5, reps=1)
    doc = F.run(tmp_path / "mzml", tmp_path / "flow", cli_bin())
    assert [(g["group"], g["code"]) for g in doc["groups"]] == [("g1", 0)] and doc["set"] == []
    m = Q.measure(truth, Q.read_table(doc["groups"][0]["table"]))
    assert m["coverage"]["share"] > 0.7 and m["rows"]["unexplained"] <= m["rows"]["rows"] / 100      # a floor for the runner, not the bench


def _trace(points, mz, rt, height, scans):
    for k in range(-4, 5):
        points.append((mz, height * float(np.exp(-k * k / 8)), int(np.argmin(np.abs(scans - rt))) + k))


def _raw(ions, scans, sign=1):
    """The points of one file: a weak background and a gaussian trace of 9 scans per (m/z, rt, height)."""
    points = [(50.0 + k * 0.01, 10.0, k % len(scans)) for k in range(4000)]
    for x in ions:
        _trace(points, *x, scans)
    m, i, k = (np.array(v) for v in zip(*sorted(points)))
    return {"mz": m, "i": i, "scan": k, "rt": scans, "sign": sign, "median": float(np.median(i))}


def test_dilution_files_give_standards_lines_and_pairs(tmp_path):
    scans, level = np.arange(0, 10, 0.05), {9: 1.0, 10: 0.5, 11: 0.2, 12: 0.1}
    std = D.ion_mz(D.neutral_mass("C10H12O4"), 1)[0]                                    # a formula, not a sample
    lost = D.ion_mz(D.neutral_mass("C6H6O2"), 1)[0]
    light, heavy = (300.1, 5.0, 8e4), (300.1 + 12 * Q.C13, 5.0, 9e4)
    ions = {v: [(std, 3.0, 1e5 * f), (lost, 4.0, 5e4 * f)] for v, f in level.items()}
    ions |= {D.LIGHT: [light], D.HEAVY: [heavy], 1: [(400.2, 6.0, 1e5)], 39: [(400.2, 6.0, 9e4)]}
    files = {v: _raw(ions.get(v, []), scans) for v in (*D.LEVEL_VIALS, D.LIGHT, D.HEAVY, *D.BLANKS)}
    names = [f"x_2_{v:03d}_{v:02d}" for v in files]
    cells = lambda f: [(f(v), "DETECTED") if f(v) else (None, "UNKNOWN") for v in files]  # noqa: E731
    _csv(tmp_path / "t.csv", [(std, 3.0, cells(lambda v: 100 * level.get(v, 0))), (300.1, 5.0, cells(lambda v: 50 * (v == D.LIGHT))),
                              (heavy[0], 5.0, cells(lambda v: 50 * (v == D.HEAVY)))], names)
    m = D.measure(Q.read_table(tmp_path / "t.csv"), files, D.reference(files, ["C10H12O4", "C6H6O2", "NA"], 10), 10)
    assert m["standards"] == {"visible": 2, "found": 1, "share": 0.5, "linear": 1, "raw_linear": 2}
    assert (m["linearity"]["spike"]["rows"], m["linearity"]["spike"]["linear"], m["linearity"]["yeast"]["rows"]) == (1, 1, 0)
    assert (m["pairs"]["visible"], m["pairs"]["found"], m["pairs"]["decoy"]) == (1, 1, 0)
    assert m["cells"] == {"visible": 4, "detected": 4, "filled": 0, "empty": 0}
    assert m["labels"] == {"39": 0.9, "40": 0.0, "41": 0.0}                             # vial 39 holds the sample: its name is wrong


def test_the_points_of_an_mzml_keep_the_time_in_minutes(tmp_path):
    G.generate(tmp_path, "yeast", "orbitrap", 5, reps=1)
    path = min(tmp_path.glob("*.mzML"))
    f, kept = D.read_points(path), D.read_points(path, tmp_path)
    assert all(np.array_equal(f[k], kept[k]) for k in ("mz", "i", "scan"))
    assert f["sign"] == 1 and np.all(np.diff(f["mz"]) >= 0) and 1 < f["rt"][-1] < 60 and len(f["i"]) == len(f["scan"])


def _hit(row, key, name="x"):
    return {"query": str(row), "inchikey": key + "-UHFFFAOYSA-N" if key else "", "name": name}


def test_names_one_outcome_per_standard_and_rows_without_an_ms2_of_their_own():
    a, b, c = "AAAAAAAAAAAAAA", "BBBBBBBBBBBBBB", "CCCCCCCCCCCCCC"
    rows = [{"id": str(i), "mz": mz, "rt": rt} for i, mz, rt in ((1, 200.1, 3.0), (2, 200.1001, 3.1), (3, 300.1, 5.0), (4, 400.1, 7.0), (5, 500.1, 9.0), (6, 200.13, 3.1))]
    hits = [_hit(2, a), _hit(2, a), _hit(3, a), _hit(3, b), _hit(4, a), _hit(6, a)]
    std = [{"name": n, "mz": mz, "rt": rt, "inchikey": k} for n, mz, rt, k in
           (("first", 200.1, 3.0, a), ("second", 300.1, 5.0, b), ("bad", 400.1, 7.0, c), ("none", 500.1, 9.0, c), ("late", 500.1, 9.5, c))]
    m = N.score(rows, hits, [{"row": 2}, {"row": 3}, {"row": 4}], std)
    assert m["each"] == {"first": "top1", "second": "top5", "bad": "wrong", "none": "no_name", "late": "no_row"}   # row 2, the named one, serves "first" and not row 1
    assert (m["standards"]["precision_top1"], m["standards"]["recall_top5"]) == (0.333, 0.4)
    assert m["rows"] == {"table": 6, "named": 4, "unlinked": 1, "compounds": 1}                                    # row 6 has a name and no MS2 of its m/z
    assert N.score(rows, hits, [], std, absent=True)["standards"]["false_names"] == 0.75
    other = {**_hit(5, c), "ion": {"mz": 517.1265, "role": "adduct", "library": "[M+H]+"}}                         # the row at 500.1 is named by another of its ions
    whole = {"name": "whole", "mz": 517.1265, "rt": 9.0, "inchikey": c}
    assert N.score(rows, [other], [], [whole])["each"] == {"whole": "top1"} and N.score(rows, [], [], [whole])["each"] == {"whole": "no_row"}


def test_suspects_count_each_kind_against_its_own_answer():
    files = P.sequence()
    assert [f["name"] for f in files if f["after"]] == [f"B{b}_{n}" for b in (1, 2) for n in ("Blank_wash", "Blank_end")]
    known = [("spiked1", "spiked", True, 1.0), ("spiked2", "spiked", False, 2.0), ("contaminant1", "contaminant", False, 3.0), ("absent1", "absent", False, 4.0), ("absent2", "absent", False, 5.0)]
    truth = {"instrument": "qtof", "seed": 0, "files": files, "suspects": [{"name": n, "what": w, "carried": c, "mz": 200.0, "rt": rt} for n, w, c, rt in known]}

    def hit(row, name, rt, fold, pct=None):
        return {"feature": row, "rt": rt, "adduct": "[M+H]+", "candidates": [{"name": name}], "presence": {"blank_fold": fold, "carryover": pct and {"pct": pct}}}
    # spiked2 is found only at a wrong time, so it is not recovered; absent1 has a hit by chance
    screen = {"hits": [hit(1, "spiked1", 1.05, 60.0, 3.5), hit(2, "spiked2", 7.0, None), hit(3, "contaminant1", 3.0, 1.1), hit(4, "absent1", 4.4, None)]}
    areas = {f["name"]: 100.0 * f["spike"] for f in files}
    r = P.score(truth, screen, {str(i): areas for i in range(1, 5)})
    assert (r["recovery"], r["background_told"], r["spiked_as_background"], r["absent_with_a_hit"]) == (0.5, 1.0, 0.0, 1)
    assert (r["carried"], r["carryover_measured"], r["carryover_error_pct"]) == (1, 1, 0.5)
    assert {m: v["matrix_effect"] for m, v in r["matrices"].items()} == P.SUPPRESSION and r["broken"] == ["recovery"]


def test_a_series_copy_keeps_the_mz_and_changes_heights_and_times(tmp_path):
    b64 = lambda x, kind: base64.b64encode(np.array(x, kind).tobytes()).decode()  # noqa: E731
    mz, it = b64([100.5, 200.5], "<f8"), b64([1000, 2000], "<f4")
    spectra = "".join(
        f'<spectrum index="{i}" id="scan={i + 1}" defaultArrayLength="2"><cvParam accession="MS:1000016" name="scan start time" value="{t}" unitName="minute"/>'
        f'<binaryDataArray encodedLength="{len(mz)}"><cvParam accession="MS:1000523"/><cvParam accession="MS:1000514"/><binary>{mz}</binary></binaryDataArray>'
        f'<binaryDataArray encodedLength="{len(it)}"><cvParam accession="MS:1000521"/><cvParam accession="MS:1000515"/><binary>{it}</binary></binaryDataArray></spectrum>'
        for i, t in enumerate((1.0, 2.0)))
    src = tmp_path / "a.mzML"
    src.write_text(f"<indexedmzML>\n<mzML><run>{spectra}</run></mzML>\n<indexList/></indexedmzML>", encoding="utf-8")
    one, two = L.make(src, tmp_path / "s", 2)
    data = one.read_bytes()
    assert data != two.read_bytes() and data.count(mz.encode()) == 2 and it.encode() not in data
    at = int(re.search(rb"<indexListOffset>(\d+)", data)[1])
    assert data[at:].startswith(b"<indexList ")
    assert all(data[int(o):].startswith(b"<spectrum ") for o in re.findall(rb"<offset [^>]*>(\d+)<", data))
    end = data.index(b"<fileChecksum>") + len(b"<fileChecksum>")
    assert data[end:end + 40].decode() == hashlib.sha1(data[:end]).hexdigest()
    assert L.make(src, tmp_path / "again", 1)[0].read_bytes() == data                # same seed, same bytes


@pytest.mark.skipif(shutil.which("cargo") is None, reason="needs cargo to build mzlab-cli")
def test_the_cost_bench_reports_each_round_with_its_table(tmp_path):
    truth = G.generate(tmp_path / "mzml", "dilution", "orbitrap", 1, levels=[1.0, 0.5], reps=1)
    assert truth
    for blank in (tmp_path / "mzml").glob("*lank*"):
        blank.unlink()
    doc = L.run(tmp_path / "mzml", tmp_path / "out", [1, 2], 1, cli_bin())
    assert [(r["files"], r["state"], r["code"]) for r in doc["runs"]] == [(1, "cold", 0), (1, "warm", 0), (2, "cold", 0), (2, "warm", 0)]
    cold, warm = doc["runs"][2:]
    assert cold["tables"] == warm["tables"] and cold["tables"][0]["rows"] > 0
    assert doc == json.loads((tmp_path / "out" / "large.json").read_text(encoding="utf-8"))


def _mzfeat(path, columns, meta):
    kinds = {np.dtype(v): k for k, v in T.DTYPE.items()}
    blob, arrays = b"", []
    for name, col in columns.items():
        arrays.append({"name": name, "dtype": kinds[col.dtype], "count": len(col), "offset": len(blob)})
        blob += col.tobytes() + b"\0" * (-col.nbytes % 8)
    head = json.dumps({**meta, "arrays": arrays}).encode()
    path.write_bytes(b"MZFEAT01" + len(head).to_bytes(8, "little") + head + b"\0" * (-(16 + len(head)) % 64) + blob)


def test_flow_tp_outcomes(tmp_path):
    """Six invented rows: the parent, a product with its formula, one tied only through an isotope peak, one hidden, one formed and not linked, a contaminant that holds a product."""
    row = [(301.0, 5.0, 4), (317.0, 4.0, 0), (250.0, 6.0, 0), (333.0, 1.0, 0), (290.0, 3.0, 3), (260.0, 5.0, 1)]
    member = [[(301.0, 1)], [(317.0, 1)], [(250.0, 1), (253.0, 2)], [(333.0, 1)], [(290.0, 1)], [(260.0, 1), (287.0, 1)]]
    flat = [(m, row[r][1], k) for r, ms in enumerate(member) for m, k in ms]
    text = [json.dumps({"change": {"ion_formula": "C16H13O7", "alternatives": [{"ion_formula": "C12H17N2O8"}]}}), json.dumps({"change": None})]
    col = lambda v, t: np.array(v, t)  # noqa: E731
    _mzfeat(tmp_path / "tpl.mzfeat", {
        "id": col([1, 2, 3, 4, 5, 6], "<u4"), "mz": col([r[0] for r in row], "<f8"), "rt": col([r[1] for r in row], "<f8"), "tp_status": col([r[2] for r in row], "u1"),
        "area": col([9, 1, 0, 8, 0, 8, 4, 8, 0, 5, 7, 7], "<f8"), "state": col([0, 0, 3, 0, 3, 0, 0, 0, 3, 0, 0, 0], "u1"),
        "member_start": col(np.cumsum([0] + [len(m) for m in member]), "<u4"), "member_mz": col([m[0] for m in flat], "<f8"), "member_rt": col([m[1] for m in flat], "<f4"),
        "member_role": col([m[2] for m in flat], "u1"), "interp_id": col([2, 3], "<u4"), "interp_off": col([0, len(text[0]), len("".join(text))], "<u4"),
        "interp": np.frombuffer("".join(text).encode(), "u1")}, {"files": 2, "inputs": [{"name": "zero"}, {"name": "treated"}]})
    (tmp_path / "tpf.json").write_text(json.dumps({"stages": [{"id": "F1", "ids": [4]}]}))
    (tmp_path / "tpg.json").write_text(json.dumps({"hypotheses": [{"formula": "C16H12O7", "mz": 317.0}, {"formula": "C9H9", "mz": 253.0}, {"formula": "C8H8", "mz": 287.0}]}))
    known = [("C16H12O7", 317.0, 4.0), ("C12H16N2O8", 317.0, None), ("CH4", 317.0, 4.1), ("C9", 250.0, 6.0), ("C2", 290.0, 3.0), ("C8H8", 287.0, 5.1), ("C3", 260.0, 5.0), ("C4", 317.0, 9.0)]
    r = T.score(tmp_path, {"products": [{"formula": f, "mz": m, "rt": t} for f, m, t in known], "reference": ["zero"]})
    assert [p["outcome"] for p in r["products"]] == ["right_first", "right_in_five", "other_formula", "no_formula", "not_linked", "inside_family", "control", "no_row"]
    assert (r["searched"], r["outcomes_searched"]) == (2, {"inside_family": 1, "right_first": 1})
    assert (r["shown"], r["no_formula"], r["by_isotope"], r["like_reference"]) == (2, 1, 1, 0), "the hidden row does not count"


def test_flow_tp_reference_of_the_public_series(tmp_path):
    """A product enters if a treated file shows it three times over 0 mV and the blank; its parent only if 0 mV shows it."""
    ion = lambda f: D.neutral_mass(f) + D.MASS["H"] - D.ELECTRON  # noqa: E731
    lib = tmp_path / "lib.mgf"
    lib.write_text("".join(f"BEGIN IONS\nNAME={n}\nFORMULA={f}\nRTINSECONDS={s}\n50.0 1\nEND IONS\n" for n, f, s in [
        ("A", "C10H12O", 300), ("A_ETP_1", "C10H12O2", 303), ("A_ETP_2", "C10H10O2", 303), ("B", "C9H9N", 120), ("B_ETP_1", "C9H9NO", 120)]))

    def points(*peaks):
        order = sorted((ion(f), h) for f, h in peaks)
        return {"mz": np.array([m for m, _ in order]), "i": np.array([h for _, h in order], float), "scan": np.zeros(len(order), int), "rt": np.array([5.0]), "median": 10.0}
    files = {"0mV": points(("C10H12O", 9000), ("C10H10O2", 400)), "1000mV": points(("C10H12O2", 500), ("C10H10O2", 900), ("C9H9NO", 900))}
    got = T.etplib(T.read_library(lib), files, points(("C10H12O2", 100)))
    assert {k: [p["formula"] for p in v["products"]] for k, v in got.items()} == {"A": ["C10H12O2"]}


def _identity_case():
    """Two molecules and their rows: one named, with its sodium ion joined; one with no record that got the name of an isomer, and its sodium ion as a row."""
    a, b = "AAAAAAAAAAAAAA-UHFFFAOYSA-N", "BBBBBBBBBBBBBB-UHFFFAOYSA-N"
    comp = [{"id": "1", "class": "weak", "formula": "C9H9NO", "inchikey": a, "mz": 200.1, "rt": 3.0, "ions": [{}, {"mz": 222.08, "adduct": "[M+Na]+"}]},
            {"id": "2", "class": "absent", "formula": "C8H9NO2", "inchikey": b, "mz": 300.1, "rt": 5.0, "ions": [{}, {"mz": 322.08, "adduct": "[M+Na]+"}]}]
    rows = [{"id": i, "mz": mz, "rt": rt, "state": {"r1": "DETECTED", "r2": last}} for i, mz, rt, last in (("1", 200.1, 3.0, "UNKNOWN"), ("2", 300.1, 5.0, "DETECTED"), ("3", 322.08, 5.0, "DETECTED"))]
    hits = [{**_hit(1, "A" * 14), "formula": "C9H9NO"}, {**_hit(2, "C" * 14), "formula": "C8H9NO2"}]
    ions = {"id": ["1", "2", "3"], "ion": ["[M+H]+", "[M+K]+", None]}
    m = I.score({"instrument": "orbitrap", "compounds": comp, "files": ["r1", "r2"]}, rows, hits, [{"id": "1", "level": "3"}, {"id": "2", "level": "2a"}], ions,
                {"1": ["C1", "C9H9NO"], "2": ["C1"]}, {"1": ["C9H9NO"], "2": ["C1"]})
    return {"series": "s", "instrument": "orbitrap", **m}


def test_identity_counts_names_false_names_formulas_ions_and_gaps():
    m = _identity_case()
    assert m["names"] == {"weak": {"top1": 1}} and m["false"] == {"count": 1, "isomer": 1, "sure": 1} and m["false_names"] == 1.0
    assert (m["formulas"]["ms1"], m["formulas"]["ms2"]) == ({"count": 2, "top1": 0.0, "top5": 0.5}, {"count": 2, "top1": 0.5, "top5": 0.5})
    assert m["ions"] == {"count": 2, "joined": 1, "loose": 1} and m["false_labels"] == 1 and m["gaps"] == {"empty": 1}


def test_identity_limits_name_the_series_and_what_could_not_be_measured():
    m = _identity_case()
    said = " ".join(I.failed(m))
    assert all(k in said for k in ("s: false_names 1.0", "twins_kept None", "ions_joined 0.5", "ms2_top5 0.5")) and "recall_top5" not in said and "gaps" not in said
    good = {**m, "false_names": 0.0, "twins": {"count": 2, "kept": 2}, "ions": {"count": 2, "joined": 2}, "false_labels": 0, "formulas": {k: {"count": 2, "top1": 1.0, "top5": 1.0} for k in ("ms1", "ms2")}}
    assert I.failed(good) == [] and I.failed({**good, "gaps": {"detected": 1}}) and I.failed({"series": "s", "error": "no table"}) == ["s: no table"]


@pytest.mark.skipif(shutil.which("cargo") is None, reason="needs cargo to build mzlab-cli")
def test_identity_runs_the_same_mixture_in_dda_and_in_dia(tmp_path, monkeypatch):
    monkeypatch.setattr(IS, "COUNT", {"known": 6, "twin": 1, "coeluting": 1, "weak": 1, "absent": 2, "absent_isomer": 1})
    done = I.one(tmp_path, "orbitrap", 1, cli_bin())
    assert [r["mode"] for r in done] == ["dda", "dia"] and not any("error" in r for r in done), done
    for r in done:
        assert r["false_names"] == 0 and r["recall_top5"] >= 0.8 and r["formulas"]["ms2"]["count"] >= 11, r
    truth = json.loads((tmp_path / "orbitrap-1" / "truth.json").read_text(encoding="utf-8"))
    assert IS.build("orbitrap", 1)[0]["compounds"] == truth["compounds"]                                       # same seed, same mixture


def _mixture_trace(mz, apex, height=5000.0):
    """Points of one file: an ion that elutes at `apex` (min) over 120 scans, and a second one far away that gives the median."""
    rt = np.arange(120) / 60
    y = height * np.exp(-0.5 * ((rt - apex) / 0.03) ** 2)
    n = len(rt)
    return {"mz": np.tile([mz, 900.0], n), "i": np.column_stack([y, np.full(n, 10.0)]).ravel(), "scan": np.repeat(np.arange(n), 2), "rt": rt, "sign": 1, "median": 10.0}


def test_a_mixture_gives_the_time_of_its_standards_and_a_shifted_series_its_own():
    std = lambda mix, name, formula, key: {"mix": mix, "name": name, "formula": formula, "inchikey": key}  # noqa: E731
    standards = [std("1", "a", "C10H12N2O", "AAAA-X-N"), std("2", "b", "C9H10O3", "BBBB-X-N"), std("2", "c", "C9H10O3", "CCCC-X-N"), std("4", "d", "C8H8O", "DDDD-X-N")]
    mz = X.ion_mz("C10H12N2O")
    assert mz == pytest.approx(177.1022, abs=1e-4)
    files = {"PestMix1_1ng": _mixture_trace(mz, 1.0), "PestMix2_1ng": _mixture_trace(X.ion_mz("C9H10O3"), 0.5), "Blank": _mixture_trace(400.0, 1.0)}
    a, b, c = X.times(standards, files)
    assert a["rt"] == pytest.approx(1.0, abs=0.02) and not a["isomers"] and b["isomers"] and c["isomers"] and b["rt"] is None
    assert X.times(standards, {**files, "Blank": _mixture_trace(mz, 1.0)})[0]["rt"] is None                  # as high in the blank: no time
    late, same = X.shifted([a, b], [_mixture_trace(mz, 1.3)])
    assert late["rt"] == pytest.approx(1.3, abs=0.02) and same["rt"] is None
    assert X.shifted([a], [_mixture_trace(mz, 1.7)])[0]["rt"] == a["rt"]                                      # too far: another compound


def test_a_time_of_the_authors_counts_only_when_the_ion_is_seen_there_and_not_in_a_blank():
    std = lambda name, key, formula, rt: {"name": name, "formula": formula, "inchikey": key, "rt": rt}  # noqa: E731
    standards = [std("a", "AAAAAAAAAAAAAA-X-N", "C10H12N2O", "1.0"), std("b", "BBBBBBBBBBBBBB-X-N", "C9H10O3", "1.0"), std("c", "CCCCCCCCCCCCCC-X-N", "C9H10O3", "1.2")]
    mz = X.ion_mz("C10H12N2O", negative=True)
    assert mz == pytest.approx(175.0877, abs=1e-4)
    files = {"mix": _mixture_trace(mz, 1.05), "Blank": _mixture_trace(400.0, 1.0)}
    a, b, c = X.given(standards, files, True)
    assert a["rt"] == pytest.approx(1.05, abs=0.02) and not a["isomers"] and b["isomers"] and c["isomers"] and b["rt"] is None
    assert X.given(standards, {**files, "Blank": _mixture_trace(mz, 1.05)}, True)[0]["rt"] is None


def test_the_library_without_the_standards_keeps_the_other_isomers(tmp_path):
    rec = lambda name, key, formula: f"Name: {name}\nPrecursor_type: [M+H]+\nSpectrum_type: MS2\nInChIKey: {key}\nFormula: {formula}\nNum Peaks: 1\n50 1\n"  # noqa: E731
    lib = tmp_path / "l.msp"
    lib.write_text("\n".join([rec("a", "AAAAAAAAAAAAAA-X-N", "C2H6O"), rec("isomer", "ZZZZZZZZZZZZZZ-X-N", "C2H6O"), rec("no key", "", "C2H6O"), rec("other", "", "CH4")]), encoding="utf-8")
    inside = X.split_library(lib, [{"inchikey": "AAAAAAAAAAAAAA-Y-N", "formula": "C2H6O"}, {"inchikey": "QQQQQQQQQQQQQQ-Y-N", "formula": "C3H8"}], tmp_path / "bare.msp")
    assert inside == {"A" * 14}
    assert [r["name"] for _, r in X.records(tmp_path / "bare.msp")] == ["isomer", "other"]


def _study_run(name, before, after, protocol="p", **over):
    side = lambda v, m: {"version": v, "sha256": v, "run": {"code": 0, "seconds": 1.0, "cpu_s": 1.0, "peak_mb": 10.0},  # noqa: E731
                         "measure": {"rows": 9, "standards": {"visible": 100, "found": m[0], "raw_linear": 50, "linear": m[1]}, "pairs": {"visible": 200, "found": m[2], "decoy": 4},
                                     "cells": {"visible": 4, "detected": 2, "filled": 1, "empty": 1}}}
    return {"format": "flow-study-run/1", "protocol": protocol, "series": name, "sides": {"base": side("1", before), "candidate": side("2", after), **over}}


STUDY = {"format": "flow-study-protocol/1", "id": "p", "max_drop_pp": 2, "limits": {"orbitrap": {"found": 90, "linear": 60, "pairs": 45}}, "ppm": {"orbitrap": 10},
         "series": [{"id": "a", "instrument": "orbitrap", "split": "dev"}, {"id": "b", "instrument": "orbitrap", "split": "holdout"}]}


def test_a_study_falls_only_past_the_limits_of_its_protocol():
    good = (90, 30, 90)                                                      # the limits themselves: 90 %, 60 %, 45 %
    r = S.compare(STUDY, [_study_run("a", (50, 10, 50), (48, 9, 46)), _study_run("b", good, good)])
    assert r["verdict"] == "pass" and r["series"][0]["shares"]["linear"]["delta_pp"] == -2.0 and r["series"][0]["shares"]["found"]["limit_pct"] is None
    r = S.compare(STUDY, [_study_run("a", (50, 10, 50), (47, 8, 45)), _study_run("b", (89, 29, 89), (89, 29, 89))])
    assert [x["failures"] for x in r["series"]] == [["found fell", "linear fell", "pairs fell"], ["found under the limit", "linear under the limit", "pairs under the limit"]]


def test_a_study_never_drops_a_missing_or_failed_series():
    full = _study_run("a", (90, 30, 90), (90, 30, 90))
    r = S.compare(STUDY, [full, _study_run("b", (90, 30, 90), (0, 0, 0), candidate={"version": "2", "sha256": "2", "error": "no table"})])
    assert r["verdict"] == "fail" and r["series"][1]["failures"] == ["candidate run failed"]
    assert S.compare(STUDY, [full])["series"][1]["failures"] == ["not run"]
    late = _study_run("b", (90, 30, 90), (90, 30, 90))                       # the table was written, then a later step failed
    late["sides"]["candidate"]["run"]["code"] = 1
    row = S.compare(STUDY, [full, late])["series"][1]
    assert row["failures"] == ["candidate run ended with exit 1"] and row["shares"]["found"]["candidate"] == 90


@pytest.mark.parametrize("runs", [
    [_study_run("a", (1, 1, 1), (1, 1, 1), protocol="other")],
    [_study_run("z", (1, 1, 1), (1, 1, 1))],
    [_study_run("a", (1, 1, 1), (1, 1, 1))] * 2,
    [_study_run("a", (1, 1, 1), (1, 1, 1)), _study_run("b", (1, 1, 1), (1, 1, 1), base={"version": "0", "sha256": "0", "error": "x"})],
])
def test_a_study_refuses_runs_it_cannot_compare(runs):
    with pytest.raises(ValueError):
        S.compare(STUDY, runs)


def test_the_frozen_study_has_a_limit_for_each_instrument_and_a_held_out_series():
    p = S.load_protocol(ROOT / "tools" / "bench" / "studies" / "pr002464-1.json")
    assert {s["instrument"] for s in p["series"] if s["split"] == "holdout"} == set(p["limits"]) == set(p["ppm"])
    assert all(set(x) == set(S.SHARES) for x in p["limits"].values())
