"""tools/library_build_audit.py: the audit of the filtered GNPS/MSnLib files, their provenance and the published catalog."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import librerie_extra as ex  # noqa: E402
import library_build_audit as au  # noqa: E402
from test_librerie_extra import gnps_file, msnlib_file  # noqa: E402


def built(tmp_path):
    cache = tmp_path / "cache"
    ex.prepare(cache, {"msnlib": [msnlib_file(tmp_path, "pos")], "gnps": [gnps_file(tmp_path)]})
    return cache


def test_a_clean_build_has_no_problem(tmp_path):
    lines, problems, kept = au.audit_cache(built(tmp_path))
    assert problems == []
    assert kept["msnlib-pos"] == 2 and kept["gnps-pos"] == 2 and kept["gnps-neg"] == 1
    assert any(line.startswith("| gnps-neg | CC0-1.0 | 1 |") for line in lines)


def test_foreign_terms_and_wrong_counts_are_problems(tmp_path):
    cache = built(tmp_path)
    mgf = cache / "gnps-neg.mgf"
    mgf.write_text(mgf.read_text(encoding="utf-8").replace("LICENSE=CC0", "LICENSE=CC BY-NC 4.0"), encoding="utf-8")
    prov = json.loads((cache / "provenance.json").read_text(encoding="utf-8"))
    prov["packages"]["gnps-pos"]["records"] += 1
    (cache / "provenance.json").write_text(json.dumps(prov), encoding="utf-8")
    problems = au.audit_cache(cache)[1]
    assert any("gnps-neg: 1 kept records carry terms" in p for p in problems)
    assert any("gnps-pos: provenance says 3" in p for p in problems)


def test_missing_provenance(tmp_path):
    assert au.audit_cache(tmp_path)[1]


def test_catalog_licence_classes():
    cat = {"libraries": [{"id": "a", "spectra": 3, "licenses": {"CC0": 2, "CC BY-SA 4.0": 1}, "contributors": {"GNPS": 3}, "license_file": "a/LICENSE.txt"},
                         {"id": "b", "spectra": 2, "licenses": {"CC BY-NC 4.0": 2}, "license_file": ""}]}
    lines, problems = au.audit_catalog(cat, {"gnps-pos": 3})
    assert len(problems) == 2 and "NC" in problems[0] and "no LICENSE.txt" in problems[1]
    assert any("Rebuilt from the sources" in line for line in lines)


def test_the_nist_terms_are_accepted_only_in_the_exact_words_of_the_builder():
    lib = {"id": "mzlab-neg", "spectra": 3, "license_file": "x"}
    assert au.audit_catalog({"libraries": [{**lib, "licenses": {"NIST open licence": 3}}]}, {})[1] == []
    assert len(au.audit_catalog({"libraries": [{**lib, "licenses": {"NIST": 1, "NIST open licence, no changes": 2}}]}, {})[1]) == 2


def test_repeated_accessions_are_only_a_note(tmp_path):
    cache = built(tmp_path)
    mgf = cache / "gnps-pos.mgf"
    text = mgf.read_text(encoding="utf-8").replace("NAME=Gamma", "SPECTRUMID=X1\nNAME=Gamma")
    mgf.write_text(text, encoding="utf-8")
    notes: list[str] = []
    _, problems, _ = au.audit_cache(cache, notes)
    assert problems == [] and any("accessions repeat" in n for n in notes)
