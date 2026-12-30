"""tools/peptide_skyline.py on a small Skyline document with invented values."""

import csv
import io
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "peptide_skyline.py"
PEAK = '<transition_peak replicate="r1" area="{}" retention_time="10" start_time="9.8" end_time="10.3" />'
ION = '<transition fragment_type="y" fragment_ordinal="{}" product_charge="{}"><results>' + PEAK + "</results></transition>"


def document(tmp_path: Path) -> Path:
    light = ION.format(4, 1, 100) + ION.format(3, 2, 200)
    heavy = ION.format(4, 1, 1000) + ION.format(3, 2, 2000)
    p = tmp_path / "a.sky"
    p.write_text(
        '<srm_settings><replicate name="r1"><sample_file file_path="C:\\data\\run one.raw|x" /></replicate>'
        f'<precursor charge="2" modified_sequence="AC[+57.0]DEK">{light}</precursor>'
        f'<precursor charge="2" modified_sequence="AC[+57.0]DEK[+8.0]">{heavy}</precursor>'
        f'<precursor charge="2" modified_sequence="AS[+61.0]DEK">{light}</precursor></srm_settings>',
        encoding="utf-8",
    )
    return p


def run(*args) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, str(TOOL), *map(str, args)], capture_output=True, text=True, check=True)


def test_list_names_the_modifications_and_says_what_it_leaves_out(tmp_path):
    r = run("list", document(tmp_path), "--window", 4)
    rows = list(csv.DictReader(io.StringIO(r.stdout)))
    assert [(x["peptide"], x["ion"]) for x in rows[1:3]] == [
        ("AC[Carbamidomethyl]DEK", "y3^2"),
        ("AC[Carbamidomethyl]DEK[Label:13C(6)15N(2)]", "y4"),
    ]
    assert len(rows) == 4 and rows[0]["rt"] == "10.00" and rows[0]["window"] == "4.0"
    assert "AS[+61.0]DEK" in r.stderr


def test_compare_takes_out_one_factor_for_each_run(tmp_path):
    out = tmp_path / "own.csv"
    head = "file,peptide,charge,ion,state,area,rt\n"
    light, heavy = "AC[Carbamidomethyl]DEK", "AC[Carbamidomethyl]DEK[Label:13C(6)15N(2)]"
    # every area is half of the document, but one light ion is a fifth higher than that
    rows = [(light, "y4", 60), (light, "y3^2", 100), (heavy, "y4", 500), (heavy, "y3^2", 1000)]
    out.write_text(head + "".join(f"run one.raw,{p},2,{i},detected,{a},10.1\n" for p, i, a in rows), encoding="utf-8")
    r = json.loads(run("compare", document(tmp_path), out, "--json").stdout)
    assert r["peaks"] == {"same": 1, "other": 0, "none": 0}
    assert r["area"]["median"] == -0.5 and r["factors"] == {"run one": 0.5}
    assert r["area_one_factor_per_run"]["within"] == 1.0
    assert r["ratio"]["n"] == 1 and abs(r["ratio"]["median"] - 0.0667) < 1e-3
