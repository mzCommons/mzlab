"""`study sheet|join|links` (several analyses of one study) against an independent numpy reference, on the invented tables of tests/data/study."""
import csv
import io
import json
import sys

from cargo_util import ROOT, cli

sys.path.insert(0, str(ROOT / "tools"))
from study_reference import benjamini_hochberg, spearman  # noqa: E402

DATA = ROOT / "tests/data/study"
TABLES = [str(DATA / "metabolites.csv"), str(DATA / "proteins.tsv")]
SHEET = str(DATA / "samples.csv")


def joined():
    out = cli("study", "join", *TABLES, "--samples", SHEET).stdout
    cells = {}
    for row in csv.DictReader(io.StringIO(out)):
        cells.setdefault((row["table"], row["feature"]), {})[row["sample_id"]] = row
    return cells


def test_the_associations_match_the_reference():
    cells = joined()
    for adjust, keys in (("none", []), ("batch", ["batch"]), ("batch,group", ["batch", "group"])):
        listed = json.loads(cli("study", "links", *TABLES, "--samples", SHEET, "--adjust", adjust, "--permutations", "0", "--json").stdout)
        rows = listed["associations"]["listed"]
        assert len(rows) == listed["associations"]["tests"] == 25
        for row in rows:
            a = cells[(row["table_a"], row["feature_a"])]
            b = cells[(row["table_b"], row["feature_b"])]
            ids = [s for s in a if s in b and a[s]["value"] and b[s]["value"]]
            assert row["n"] == len(ids)
            factors = [[a[s]["batch"] for s in ids], [b[s]["batch"] for s in ids]] if "batch" in keys else []
            factors += [[a[s]["group"] for s in ids]] if "group" in keys else []
            r, p = spearman([float(a[s]["value"]) for s in ids], [float(b[s]["value"]) for s in ids], factors)
            assert abs(row["r"] - r) < 1e-9, row
            assert abs(row["p"] - p) <= 1e-4 * p + 1e-9, row
        for row, q in zip(rows, benjamini_hochberg([row["p"] for row in rows])):
            assert abs(row["q"] - q) < 1e-12


def test_the_outputs_are_versioned_and_cite():
    doc = json.loads(cli("study", "join", *TABLES, "--samples", SHEET, "--json").stdout)
    assert doc["schema"] == "study/1"
    assert [t["name"] for t in doc["tables"]] == ["metabolites.csv", "proteins.tsv"]
    assert all(len(t["sha256"]) == 64 for t in doc["tables"]) and doc["citation"]
