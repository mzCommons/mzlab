"""The reference tree (tools/reference_tree.py): how a reference finds its sample, which pairs it builds from the two
folders and how the results of the samples of one input become the proof cell of the coverage table."""
import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
spec = importlib.util.spec_from_file_location("reference_tree", ROOT / "tools" / "reference_tree.py")
rt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rt)


def test_a_reference_finds_its_sample_by_name_and_repeats_by_number():
    names = ["Blank", "Std 1", "Blank", "Std-1 b", "Blank"]
    assert rt.sample_of("Blank", names) == 1
    assert rt.sample_of("Blank (2)", names) == 3
    assert rt.sample_of("Blank (3)", names) == 5
    assert rt.sample_of("Std 1", names) == 2
    assert rt.sample_of("Std-1_b", names) == 4  # msconvert replaces characters a file name cannot hold
    assert rt.sample_of("Other", names) is None
    assert rt.sample_of("", ["only"]) == 1 and rt.sample_of("", names) is None


def test_names_that_collide_after_cleaning_never_share_a_sample(tmp_path, monkeypatch):
    names = ["A-B", "AB"]
    assert [rt.sample_of(n, names) for n in names] == [1, 2]  # the exact name wins
    assert [rt.sample_of(n, names[::-1]) for n in names] == [2, 1]
    assert rt.sample_of("A_B", names) is None  # two samples fit once cleaned: not guessed
    assert [rt.sample_of(n, ["A", "B"]) for n in "AB"] == [1, 2]
    base, refs = tmp_path / "in", tmp_path / "ref"
    for p in (base / "x.wiff", refs / "x-A-B.mzML", refs / "x-AB.mzML", refs / "x-A_B.mzML"):
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text("")
    monkeypatch.setattr(rt, "sample_names", lambda cli, src: names)
    got = {Path(d["reference"]).name: d for d in rt.jobs(Path("cli"), base, refs)}
    assert got["x-A-B.mzML"]["sample"] == "1" and got["x-AB.mzML"]["sample"] == "2"
    assert got["x-A_B.mzML"]["skip"] == "no sample of that name"


def test_pairs_come_from_the_mirror_folder(tmp_path, monkeypatch):
    base, refs = tmp_path / "in", tmp_path / "ref"
    for p in (base / "a" / "run.wiff", base / "a" / "run.wiff.scan", base / "b" / "one.raw", base / "b" / "bare.raw",
              refs / "a" / "run-First.mzML", refs / "a" / "run-First (2).mzML", refs / "a" / "run-Gone.mzML",
              refs / "b" / "one.mzML", refs / "b" / "one-centroid.mzML"):
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text("")
    monkeypatch.setattr(rt, "sample_names", lambda cli, src: ["First", "Second", "First"])
    got = {d["name"]: d for d in rt.jobs(Path("cli"), base, refs)}
    assert sorted(got) == ["a/run.wiff #1", "a/run.wiff #2", "a/run.wiff #3", "b/one.raw"]
    assert got["a/run.wiff #2"]["sample"] == "1" and got["a/run.wiff #1"]["sample"] == "3"
    assert got["a/run.wiff #3"]["skip"] == "no sample of that name"
    assert got["b/one.raw"]["reference_arrays"].endswith("b/one-centroid.mzML") and "sample" not in got["b/one.raw"]
    monkeypatch.setattr(rt, "sample_names", lambda cli, src: None)
    assert all(d["skip"] == "refused" for d in rt.jobs(Path("cli"), base, refs) if d["name"].startswith("a/"))


def _r(failed=(), status="compared"):
    return {"status": status, "failed": list(failed)}


def test_the_proof_separates_data_from_headers():
    assert rt.proof([]) == "none" and rt.proof([_r(status="refused")]) == "none"
    assert rt.proof([_r(status="empty")]) == "reference (msconvert): no MS scan there either"
    assert rt.proof([_r(), _r()]) == "reference (msconvert), 2 samples: equal"
    assert rt.proof([_r(["isolation"]), _r(["representation"]), _r()]) == \
        "reference (msconvert), 3 samples: data equal, headers differ in isolation, representation"
    assert rt.proof([_r(["mz", "activation"]), _r()]) == "reference (msconvert), 2 samples: 1 differ in mz, activation"
    assert rt.proof([_r(["chrom_paired"])]) == "reference (msconvert), 1 sample: 1 differ in chrom_paired"


def test_without_data_it_skips_loudly(monkeypatch, capsys, tmp_path):
    monkeypatch.setattr(rt.dati_percorsi, "percorso", lambda rel: None)
    assert rt.run(tmp_path, Path("cli"), None) == 0
    assert "SKIPPED: no data" in capsys.readouterr().out
