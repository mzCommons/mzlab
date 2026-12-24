"""tools/librerie_gnps.py: the optional packages of the other libraries deposited in GNPS, their list, their gate and what the catalog says (every value is invented)."""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import librerie_extra as extra  # noqa: E402
import librerie_gnps as gnps  # noqa: E402
import librerie_pacchetti as lp  # noqa: E402
from test_librerie_pacchetti import go, zip_path  # noqa: E402, F401


def rec(title, mode="Positive", quality="1", more=""):
    return (f"BEGIN IONS\nPEPMASS=250.1\nCHARGE=1\nMSLEVEL=2\nIONMODE={mode}\nNAME={title}\nPI=A Head\nDATACOLLECTOR=B Hand\nSMILES=CCO\nLIBRARYQUALITY={quality}\n"
            f"SPECTRUMID=CCMSLIB{title}\n{more}50.5\t10\n60.5\t20\nEND IONS\n\n")


def source(tmp_path, text, name="LIB-A.mgf"):
    f = tmp_path / name
    f.write_text(text, encoding="utf-8")
    return f


def test_the_list_has_no_default_library_no_nist_and_no_mixtures():
    names = set(gnps.LIBRARIES)
    assert len(names) == len(gnps.LIBRARIES) == 47 and list(gnps.LIBRARIES) == sorted(gnps.LIBRARIES)
    assert not names & set(extra.GNPS_LIBRARIES)
    assert not [n for n in names if "NIST" in n or n.startswith(("MASSBANK", "MONA", "HMDB", "BMDMS", "PNNL", "MCE", "GNPS-ION-MOBILITY"))]


def test_the_gate_keeps_free_ms2_of_known_polarity_and_quality(tmp_path):
    text = (rec("p") + rec("n", "Negative") + rec("low", quality="10") + rec("nc", more="LICENSE=CC BY-NC\n") + rec("odd", more="LICENSE=\n") + rec("free", more="LICENSE=CC0\n")
            + rec("unknown", "N/A").replace("CHARGE=1\n", ""))
    prov = gnps.prepare(tmp_path, [source(tmp_path, text)])
    assert {p: v["records"] for p, v in prov.items()} == {"pos": 2, "neg": 1}
    kept = (tmp_path / prov["pos"]["file"]).read_text(encoding="utf-8")
    assert "NAME=p\n" in kept and "NAME=free\n" in kept and kept.count("LICENSE=CC0") == 2 and "PI=A Head" in kept and "DATACOLLECTOR=B Hand" in kept


def test_a_failed_download_leaves_the_package_out_and_the_next_build_tries_again(tmp_path, monkeypatch):
    monkeypatch.setattr(gnps, "LIBRARIES", ("LIB-A", "LIB-B"))
    asked = []

    def fetch(url, dest, down=True):
        asked.append(url)
        if down and "LIB-B" in url:
            raise ConnectionError("no network")
        dest.write_text(rec("p"), encoding="utf-8")
        return "0" * 64
    monkeypatch.setattr(extra, "fetch", fetch)
    assert gnps.prepare(tmp_path) == {} and not (tmp_path / "complete-gnps").exists()
    monkeypatch.setattr(extra, "fetch", lambda u, d: fetch(u, d, False))
    assert gnps.prepare(tmp_path)["pos"]["records"] == 2
    n = len(asked)
    assert gnps.prepare(tmp_path)["pos"]["records"] == 2 and len(asked) == n      # the finished cache is used


def test_the_packages_are_optional_with_a_caution_and_leave_the_default_ones_alone(tmp_path, zip_path):  # noqa: F811
    src = source(tmp_path, rec("p") + rec("q").replace("250.1", "251.1") + rec("n", "Negative"))
    cat, out = go(tmp_path, zip_path, extra_cache=tmp_path / "cache", extra_sources={"msnlib": [], "gnps": [], "gnps_deposited": [src]})
    by = {x["id"]: x for x in cat["libraries"]}
    for lib_id, pol, n in (("mzlab-gnps-pos", 1, 2), ("mzlab-gnps-neg", -1, 1)):
        p = by[lib_id]
        assert p["optional"] is True and p["caution"] == "wrong_names" and p["polarity"] == pol and p["license"] == "CC0-1.0" and p["contributors"] == {"GNPS": n}
        assert "wrong best candidates" in p["description"] and "kind" not in p and p["index"] == "rebuild"
        text = (out / lib_id / "LICENSE.txt").read_text(encoding="utf-8")
        assert "CC0 1.0" in text and gnps.CAUTION in text and "- LIB-A (3 spectra, SHA-256 " in text and "CC BY-SA" not in text
    for lib_id in lp.PACKAGE_IDS:
        assert "optional" not in by[lib_id] and "caution" not in by[lib_id] and "GNPS" not in json.dumps(by[lib_id]["contributors"])
