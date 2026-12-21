"""Offline recovery accounting. All inputs are synthetic and pass through the real MGF filter."""
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import zipfile

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import librerie_audit_fonti as audit  # noqa: E402

KEY = "AAAAAAAAAAAAAA-BBBBBBBBBB-N"


def mgf(kind="ALL_ENERGIES", peaks=True, **fields):
    headers = {"SPECTYPE": kind, "PEPMASS": "111", "SPECTRUMID": "private-identifier", **fields}
    lines = ["BEGIN IONS"] + [f"{k}={v}" for k, v in headers.items()]
    if peaks:
        lines.extend(["41.2 12", "55.4 15"])
    return "\r\n".join([*lines, "END IONS", ""]).encode()


@pytest.fixture
def originals(tmp_path):
    msn = tmp_path / "synthetic_pos_ms2.mgf"
    msn.write_bytes(b"comment\n" + mgf(INCHIKEY=KEY) + mgf("SINGLE_SCAN", INCHIKEY=KEY)
                    + mgf("SINGLE_BEST_SCAN", INCHI="InChI=1S/example")
                    + mgf("SAME_ENERGY", LICENSE="restricted") + mgf("SAME_ENERGY")
                    + mgf("ALL_MSN_TO_PSEUDO_MS2") + mgf("unknown") + mgf(peaks=False)
                    + mgf(PEPMASS="0") + mgf(MSLEVEL="3") + mgf(LICENSE="unknown")
                    + b"BEGIN IONS\nSPECTRUMID=unfinished\n")
    gnps = tmp_path / "test.mgf"
    gnps.write_bytes((mgf(IONMODE="pos", LIBRARYQUALITY="1", INCHIKEY=KEY)
                      + mgf(IONMODE="neg", LIBRARYQUALITY="3", INCHIKEY=KEY)
                      + mgf(IONMODE="neg", LIBRARYQUALITY="4")
                      + mgf(IONMODE="neg", LIBRARYQUALITY="1", LICENCE="CC BY 4.0")
                      + mgf(LIBRARYQUALITY="1")).replace(b"\r\n", b"\r"))
    return audit.extra.prepare(tmp_path / "cache", {"msnlib": [msn], "gnps": [gnps]}, expanded=True)


def test_every_original_record_has_one_reason_and_a_byte_exact_locator(tmp_path, originals):
    ledger = io.StringIO()
    result = audit.audit(originals, tmp_path, ledger=ledger)
    assert not result["errors"]
    records = [json.loads(line) for line in ledger.getvalue().splitlines()]
    assert len(records) == 17
    files = {audit.packages.sha256_file(p): p.read_bytes() for p in tmp_path.glob("*.mgf")}
    for row in records:
        offset = row["offset"]
        raw = files[row["source_sha256"]][offset:offset + row["length"]]
        assert hashlib.sha256(raw).hexdigest() == row["record_sha256"]
        assert raw.startswith(b"BEGIN IONS")
        if row["reason"] != "incomplete":
            assert raw.rstrip().endswith(b"END IONS")
            assert row["accession_sha256"] == hashlib.sha256(b"private-identifier").hexdigest()
    assert "private-identifier" not in ledger.getvalue() + json.dumps(result)
    assert KEY not in ledger.getvalue() + json.dumps(result)
    reasons = {r["reason"]: r["records"] for r in result["stages"] if r["source"] == "msnlib"}
    assert reasons == dict.fromkeys(("baseline", "single", "same", "best", "pseudo", "terms", "optional_terms",
                                     "unknown_type", "precursor", "no_peak_lines", "level", "incomplete"), 1)
    assert sum(r["peak_lines"] for r in result["stages"]) == 30
    assert {r["reason"] for r in result["stages"] if r["source"] == "gnps"} == {"polarity", "quality", "terms", "baseline"}


def test_overlap_is_per_polarity_and_exact_identifier_namespace(tmp_path, originals):
    result = audit.audit(originals, tmp_path)
    rows = {(r["group"], r["polarity"]): r for r in result["coverage"]}
    assert rows["gnps", "pos"]["inchikey"] == {"distinct": 1, "shared_with_earlier": 1, "additional": 0}
    assert rows["gnps", "neg"]["inchikey"]["additional"] == 1
    assert rows["msnlib-best", "pos"]["inchi"]["additional"] == 1
    assert rows["msnlib-single", "pos"]["inchikey"]["additional"] == 0
    assert rows["msnlib-same", "pos"]["unresolved"] == 1
    assert rows["msnlib-pseudo", "pos"]["records"] == 1


def test_massbank_archive_and_catalog_account_for_net_build_losses(tmp_path, originals, monkeypatch):
    zpath = tmp_path / "release.zip"
    text = ("ACCESSION: synthetic\nLICENSE: CC0\nAC$MASS_SPECTROMETRY: MS_TYPE MS2\n"
            "AC$MASS_SPECTROMETRY: IONIZATION ESI\nAC$MASS_SPECTROMETRY: ION_MODE POSITIVE\n"
            f"CH$LINK: INCHIKEY {KEY}\nPK$PEAK: m/z int.\n  42 100\n//\n")
    with zipfile.ZipFile(zpath, "w") as archive:
        archive.writestr("ignore.txt", text)
        archive.writestr("a/MSBNK-1.txt", text)
        archive.writestr("b/MSBNK-2.txt", text.replace("CC0", "other"))
    monkeypatch.setattr(audit.packages, "ZIP_SHA256", audit.packages.sha256_file(zpath))
    catalog = {"libraries": [{"id": "mzlab-pos", "spectra": 2, "contributors": {"MassBank Europe": 1, "MSnLib": 1, "GNPS": 0}},
                             {"id": "msnlib-single-pos", "spectra": 1, "contributors": {"MSnLib": 1}}]}
    ledger = io.StringIO()
    report = audit.audit(originals, tmp_path, ledger=ledger, massbank=zpath, catalog=catalog)
    assert not report["errors"]
    assert report["catalog"][2] == {"package": "mzlab-pos", "source": "gnps", "before_build": 1,
                                    "published": 0, "net_removed": 1}
    assert report["catalog"][3]["source"] == "msnlib-single"
    assert report["coverage"][0]["group"] == "massbank" and report["coverage"][0]["peak_lines"] == 1
    assert report["coverage"][1]["inchikey"]["additional"] == 0
    rows = [json.loads(line) for line in ledger.getvalue().splitlines()[:2]]
    assert rows[0]["member"] == 1 and rows[0]["record_sha256"] == hashlib.sha256(text.encode()).hexdigest()
    assert rows[1]["reason"] == "terms"
    catalog["libraries"][0]["contributors"]["GNPS"] = 2
    assert len(audit.audit(originals, tmp_path, massbank=zpath, catalog=catalog)["errors"]) == 2


def test_no_unverified_source_is_counted(tmp_path, originals):
    (tmp_path / "test.mgf").unlink()
    (tmp_path / "synthetic_pos_ms2.mgf").write_bytes(mgf())
    report = audit.audit(originals, tmp_path)
    assert report["coverage"] == []
    assert any("missing" in s for s in report["errors"])
    assert any("checksum mismatch" in s for s in report["errors"])


def test_cli_checks_provenance_and_does_not_overwrite_a_ledger(tmp_path, originals):
    manifest = tmp_path / "cache" / "provenance.json"
    ledger = tmp_path / "local.jsonl"
    cmd = [sys.executable, audit.__file__, str(manifest), str(tmp_path)]
    first = subprocess.run([*cmd, "--ledger", ledger], check=True, capture_output=True)
    assert not json.loads(first.stdout)["errors"]
    saved = ledger.read_bytes()
    assert subprocess.run([*cmd, "--ledger", ledger], capture_output=True).returncode == 2
    assert ledger.read_bytes() == saved
    originals["packages"]["gnps-pos"]["sources"][0]["raw"] += 1
    manifest.write_text(json.dumps(originals))
    outcome = subprocess.run(cmd, capture_output=True)
    assert outcome.returncode == 1 and "raw mismatch" in json.loads(outcome.stdout)["errors"][0]
    originals["pin"] = "obsolete"
    assert not audit.audit(originals, tmp_path)["coverage"]
