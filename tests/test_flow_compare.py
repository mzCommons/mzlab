"""Compare complete synthetic studies, including failures a median could hide."""
import json

import pytest

from tools.bench.flow_compare import compare, main


def _study(split="dev"):
    rows = []
    for kind in ("dilution", "yeast"):
        for instrument, ppm in (("orbitrap", 10), ("qtof", 25)):
            for seed in ((1, 2, 3) if split == "dev" else (7, 11, 13)):
                row = dict(series=f"{kind}-{instrument}-{seed}", kind=kind, instrument=instrument,
                           seed=seed, ppm=ppm, rt_tol=0.2, compounds=100, coverage=dict(found=90, share=0.9),
                           rows=dict(rows=200, unexplained=1), run=dict(seconds=2, cpu_s=3, peak_mb=80))
                if kind == "dilution":
                    row["linearity"] = dict(linear=72, share_of_found=0.8, too_few_levels=1,
                                            median_residual=0.1, detected_cells=0.83)
                else:
                    row["pairs"] = dict(found=80, share=0.8)
                rows.append(row)
    return dict(format="flow-quality/1", version="synthetic", set=split, param=[], results=rows)


@pytest.mark.parametrize("metric", ["coverage", "linear", "pairs"])
@pytest.mark.parametrize("drop, verdict", [(2, "pass"), (3, "fail")])
def test_one_series_can_fail_despite_unchanged_median(metric, drop, verdict):
    candidate = _study()
    row = candidate["results"][6 if metric == "pairs" else 0]
    if metric == "linear":
        row["linearity"].update(linear=72 - drop, share_of_found=round((72 - drop) / 90, 4))
    else:
        n = row[metric]["found"] - drop
        row[metric].update(found=n, share=n / 100)
        if metric == "coverage":
            row["linearity"]["share_of_found"] = round(72 / n, 4)
    candidate["results"].reverse()
    report = compare(_study(), candidate)
    assert report["format"] == "flow-comparison/1"
    assert report["verdict"] == verdict
    assert len(report["results"]) == 12


@pytest.mark.parametrize("damage", [
    lambda d: d["results"].pop(),
    lambda d: d["results"].__setitem__(1, d["results"][0]),
    lambda d: d["results"][0].update(seed=7),
    lambda d: d["results"][0].update(ppm=25),
    lambda d: d["results"][0].update(rt_tol=0.5),
    lambda d: d["results"][0].update(error="missing table"),
    lambda d: d["results"][0]["coverage"].update(found=101),
    lambda d: d["results"][0]["linearity"].update(linear=91),
    lambda d: d["results"][-1]["pairs"].update(found=91),
    lambda d: d["results"][0]["rows"].update(unexplained=201),
    lambda d: d["results"][0]["run"].update(seconds=-1),
    lambda d: d["results"][0]["run"].update(peak_mb=float("nan")),
])
def test_invalid_study_cannot_receive_a_verdict(damage):
    doc = _study()
    damage(doc)
    with pytest.raises(ValueError):
        compare(_study(), doc)
    with pytest.raises(ValueError):
        compare(doc, _study())


def test_splits_cannot_be_mixed():
    with pytest.raises(ValueError):
        compare(_study(), _study("test"))


def test_cli_strict_unexplained_limit_and_invalid_input(tmp_path, capsys):
    baseline, candidate = tmp_path / "base.json", tmp_path / "candidate.json"
    paths = [str(baseline), str(candidate)]
    doc = _study("test")
    baseline.write_text(json.dumps(doc))
    for unexplained, status, verdict in [(1, 0, "pass"), (2, 1, "fail")]:
        doc["results"][-1]["rows"]["unexplained"] = unexplained
        candidate.write_text(json.dumps(doc))
        assert main(paths) == status
        assert json.loads(capsys.readouterr().out)["verdict"] == verdict
    doc["results"].pop()
    candidate.write_text(json.dumps(doc))
    assert main(paths) == 2


def test_missingness_and_unavailable_resource_counters():
    doc = _study()
    doc["results"][0]["run"].update(cpu_s=None, peak_mb=None)
    rows = compare(_study(), doc)["results"]
    first = rows[0]["candidate"]
    assert first["run"] == dict(seconds=2, cpu_s=None, peak_mb=None)
    assert first["missing_cell_share"] == 0.17
    assert rows[-1]["candidate"]["missing_cell_share"] is None


def test_no_parameter_overrides_on_held_out_split():
    doc = _study("test")
    doc["param"] = ["custom=true"]
    with pytest.raises(ValueError):
        compare(_study("test"), doc)
