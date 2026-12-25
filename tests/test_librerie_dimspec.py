"""tools/librerie_dimspec.py: which NIST DIMSpec peaks enter the packages, the spectrum made from their scans, and what each record says. The database here is invented."""
import contextlib
import hashlib
import sqlite3
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import librerie_dimspec as dim  # noqa: E402
from test_librerie_pacchetti import go, zip_path  # noqa: E402, F401

SCHEMA = """
CREATE TABLE norm_ionization (id, acronym); INSERT INTO norm_ionization VALUES (1, 'APCI'), (5, 'ESI');
CREATE TABLE norm_polarity_types (id, name); INSERT INTO norm_polarity_types VALUES (1, 'negative'), (2, 'positive');
CREATE TABLE norm_ce_units (id, name); INSERT INTO norm_ce_units VALUES (1, 'volts'), (2, 'normalized');
CREATE TABLE norm_ion_states (id, name); INSERT INTO norm_ion_states VALUES (1, '[M]+'), (8, '[M-H]-');
CREATE TABLE norm_peak_confidence (id, level1, level2); INSERT INTO norm_peak_confidence VALUES (2, '1', 'a'), (3, '1', 'b'), (8, '3', 'b'), (11, '4', '');
CREATE TABLE norm_ms_types (id, acronym); INSERT INTO norm_ms_types VALUES (1, 'Quad'), (4, 'TOF'), (5, 'Orbi');
CREATE TABLE norm_analyte_alias_references (id, name); INSERT INTO norm_analyte_alias_references VALUES (4, 'InChI'), (5, 'InChIKey'), (7, 'SMILES'), (9, 'Alias'), (11, 'Preferred Name');
CREATE TABLE ms_methods (id, ionization, polarity, ce_value, ce_units); INSERT INTO ms_methods VALUES (1, 5, 1, '60', 1), (2, 5, 2, '30', 2), (3, 1, 1, '30', 2);
CREATE TABLE ms_descriptions (ms_methods_id, ms_types_id, vendor_model);
INSERT INTO ms_descriptions VALUES (1, 1, 'Flyer 1'), (1, 4, 'Flyer 1'), (2, 1, 'Trap 2'), (2, 5, 'Trap 2'), (3, 1, 'Trap 2'), (3, 5, 'Trap 2');
CREATE TABLE samples (id, ms_methods_id); INSERT INTO samples VALUES (1, 1), (2, 2), (3, 3);
CREATE TABLE compounds (id, name, formula); INSERT INTO compounds VALUES (1, 'raw name', 'C3HF5O2'), (2, 'only name', 'C5H6F5N');
CREATE TABLE compound_aliases (compound_id, alias_type, alias);
INSERT INTO compound_aliases VALUES (1, 9, 'other name'), (1, 11, 'Inventoic acid'), (1, 11, 'Second name'), (1, 5, 'AAAAAAAAAAAAAA-UHFFFAOYSA-N'), (1, 7, 'C(F)F');
CREATE TABLE compound_fragments (peak_id, compound_id);
CREATE TABLE peaks (id, sample_id, precursor_mz, rt_centroid, ion_state, identification_confidence);
CREATE TABLE ms_data (id INTEGER PRIMARY KEY, peak_id, ms_n, measured_mz, measured_intensity);
"""
# peak: sample, precursor, ion, confidence, compound
ROWS = {1: (1, 200.5, 8, 2, 1), 2: (2, 180.5, 1, 3, 2), 3: (1, 200.5, 8, 8, 1), 4: (1, 200.5, 8, 11, 1), 5: (3, 200.5, 8, 3, 1), 6: (1, 200.5, 8, 2, 1)}


@pytest.fixture
def database(tmp_path):
    path = tmp_path / "invented.sqlite"
    with contextlib.closing(sqlite3.connect(path)) as db:
        db.executescript(SCHEMA)
        for peak, (sample, mz, ion, level, compound) in ROWS.items():
            db.execute("INSERT INTO peaks VALUES (?, ?, ?, 7.5, ?, ?)", (peak, sample, mz, ion, level))
            db.executemany("INSERT INTO compound_fragments VALUES (?, ?)", [(peak, compound)] * 2)          # one row for each annotated fragment
            db.execute("INSERT INTO ms_data (peak_id, ms_n, measured_mz, measured_intensity) VALUES (?, 1, '200.5', '9000')", (peak,))
            if peak != 6:                                                                          # a peak without MS2 scans gives no record
                db.executemany("INSERT INTO ms_data (peak_id, ms_n, measured_mz, measured_intensity) VALUES (?, 2, ?, ?)",
                               [(peak, "80.1000 120.2000", "100 300"), (peak, "80.1020 150.3000", "100 20")])
        db.commit()
    return path


def test_scans_of_a_peak_become_one_spectrum():
    a, b, c = [(80.100, 100.0), (120.2, 300.0)], [(80.103, 300.0), (120.2, 100.0), (99.9, 5.0)], [(80.102, 200.0), (130.0, 0.0)]
    edge = [(60.0, 30.0)]                                                     # under a tenth of the strongest scan
    got = dim.consensus([a, b, c, edge])
    assert [(round(m, 5), i) for m, i in got] == [(80.10217, 600.0), (120.2, 400.0)]      # 99.9 is in one scan of three; no zero intensity
    assert dim.consensus([]) == dim.consensus([[]]) == dim.consensus([[(80.1, 0.0)]]) == []
    assert dim.consensus([a]) == a
    assert len(dim.consensus([[(80.100, 1.0), (80.110, 1.0)]])) == 2          # more than half of the window apart: two fragments


def test_a_long_run_of_close_peaks_is_not_joined_without_a_limit():
    run = [(80 + 0.004 * n, 1.0) for n in range(12)]
    assert len(dim.consensus([run])) == 2


def test_only_esi_peaks_confirmed_with_a_standard_enter(database, tmp_path):
    out = dim.convert(database, tmp_path)
    assert {pol: entry["records"] for pol, (_, entry) in out.items()} == {"pos": 1, "neg": 1}
    neg, pos = (out[pol][0].read_text(encoding="utf-8") for pol in ("neg", "pos"))
    assert "DB#: DIMSpec-PFAS-1\n" in neg and "DB#: DIMSpec-PFAS-2\n" in pos
    for line in ("Name: Inventoic acid", "InChIKey: AAAAAAAAAAAAAA-UHFFFAOYSA-N", "SMILES: C(F)F", "Formula: C3HF5O2", "Precursor_type: [M-H]-", "PrecursorMZ: 200.5", "Ion_mode: N",
                 "Instrument: Flyer 1", "Instrument_type: LC-ESI-QTOF", "Collision_energy: 60 V", "RetentionTime: 7.5", "License: NIST open licence"):
        assert line + "\n" in neg
    assert "InChI:" not in neg and neg.endswith("Num Peaks: 3\n80.10100 200.0000\n120.20000 300.0000\n150.30000 20.0000\n\n")
    assert "Name: only name\n" in pos and "InChIKey" not in pos and "Instrument_type: LC-ESI-QFT\n" in pos and "Collision_energy: 30 NCE\n" in pos


def test_each_record_names_nist_and_the_dated_change(database, tmp_path):
    path, entry = dim.convert(database, tmp_path)["neg"]
    assert f"Authors: National Institute of Standards and Technology (NIST) [changed by mzLab: {dim.CHANGE}]\n" in path.read_text(encoding="utf-8")
    assert "2026" in dim.CHANGE and dim.CHANGE in entry["attribution"] and "https://www.nist.gov/open/license" in entry["attribution"]


def test_the_same_file_gives_the_same_bytes_and_is_not_changed(database, tmp_path):
    before = database.read_bytes()
    first = {pol: p.read_bytes() for pol, (p, _) in dim.convert(database, tmp_path).items()}
    assert first == {pol: p.read_bytes() for pol, (p, _) in dim.convert(database, tmp_path).items()} and database.read_bytes() == before


def test_the_file_is_downloaded_once_and_an_unreachable_source_only_warns(database, tmp_path, monkeypatch, capsys):
    data, calls = database.read_bytes(), []
    monkeypatch.setattr(dim, "pinned", lambda: ("https://example.org/x", hashlib.sha256(data).hexdigest()))

    def download(url, dest, want):
        calls.append(url)
        dest.write_bytes(data)

    cache = tmp_path / "cache"
    cache.mkdir()
    assert set(dim.prepare(cache, tmp_path, download)) == set(dim.prepare(cache, tmp_path, download)) == {"pos", "neg"} and calls == ["https://example.org/x"]
    (cache / "dimspec_nist_pfas.sqlite").write_bytes(b"cut")

    def offline(url, dest, want):
        raise ConnectionError("no network")

    assert dim.prepare(cache, tmp_path, offline) == {} and "NIST DIMSpec not added" in capsys.readouterr().out
    assert dim.prepare(None, tmp_path, offline) == {} == dim.prepare(cache, tmp_path, offline, {"gnps": []})


def test_the_catalog_pins_the_file():
    url, sha = dim.pinned()
    assert url.startswith("https://data.nist.gov/") and len(sha) == 64


def test_the_packages_hold_the_pfas_last_with_their_terms(database, tmp_path, zip_path):     # noqa: F811
    cat, out = go(tmp_path, zip_path, extra_cache=tmp_path / "cache", extra_sources={"msnlib": [], "gnps": [], "dimspec": database})
    calls = (tmp_path / "calls.txt").read_text().splitlines()
    assert calls[0].split(" | ")[0].endswith(" dimspec-pos.msp") and calls[1].split(" | ")[0].endswith(" dimspec-neg.msp")
    for lib in cat["libraries"]:
        assert lib["contributors"]["NIST DIMSpec"] == 1 and "NIST open licence" in lib["license"]
        assert dim.CHANGE in (out / lib["id"] / "LICENSE.txt").read_text(encoding="utf-8")
    plain, _ = go(tmp_path, zip_path)
    assert all("NIST" not in lib["license"] for lib in plain["libraries"])
