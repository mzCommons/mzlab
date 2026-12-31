"""`study sheet|join` (several analyses of one study) on the invented tables of tests/data/study."""
import csv
import io
import json

from cargo_util import ROOT, cli

DATA = ROOT / "tests/data/study"
TABLES = [str(DATA / "metabolites.csv"), str(DATA / "proteins.tsv")]
SHEET = str(DATA / "samples.csv")


def joined():
    out = cli("study", "join", *TABLES, "--samples", SHEET).stdout
    cells = {}
    for row in csv.DictReader(io.StringIO(out)):
        cells.setdefault((row["table"], row["feature"]), {})[row["sample_id"]] = row
    return cells


def test_every_value_is_joined_by_its_sample():
    cells = joined()
    assert len(cells) == 10
    assert all(row["sample_id"] == sample for by in cells.values() for sample, row in by.items())


def test_the_outputs_are_versioned_and_cite():
    doc = json.loads(cli("study", "join", *TABLES, "--samples", SHEET, "--json").stdout)
    assert doc["schema"] == "study/1"
    assert [t["name"] for t in doc["tables"]] == ["metabolites.csv", "proteins.tsv"]
    assert all(len(t["sha256"]) == 64 for t in doc["tables"]) and doc["citation"]
