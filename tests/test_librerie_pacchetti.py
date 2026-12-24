"""tools/librerie_pacchetti.py: which MassBank records go into the public packages, the pieces and the catalog (with a stand-in for the Rust builder)."""
import hashlib
import json
import struct
import sys
import zipfile
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import librerie_pacchetti as lp  # noqa: E402
from librerie_stand_in import stand_in  # noqa: E402


def record(acc, lic, mode="POSITIVE", ms="MS2", ion="ESI", peaks=True):
    body = ("PK$PEAK: m/z int. rel.int.\n  100.1 100 999\n  150.2 50 500\n//\n" if peaks else "//\n")
    return (f"ACCESSION: {acc}\nRECORD_TITLE: x; LC-ESI-QTOF; {ms}\nAUTHORS: A B\nLICENSE: {lic}\nCH$NAME: n{acc}\n"
            f"AC$MASS_SPECTROMETRY: MS_TYPE {ms}\nAC$MASS_SPECTROMETRY: ION_MODE {mode}\nAC$MASS_SPECTROMETRY: IONIZATION {ion}\n"
            f"MS$FOCUSED_ION: PRECURSOR_M/Z 200.1\nPK$NUM_PEAK: 2\n{body}")


def ei_record(acc, lic, mode="POSITIVE", ri=None):
    chrom = f"AC$CHROMATOGRAPHY: KOVATS_RI {ri}\n" if ri else ""
    return (f"ACCESSION: {acc}\nRECORD_TITLE: x; GC-EI-TOF; MS\nAUTHORS: A B\nLICENSE: {lic}\nCH$NAME: n{acc}\n"
            f"AC$MASS_SPECTROMETRY: MS_TYPE MS\nAC$MASS_SPECTROMETRY: ION_MODE {mode}\nAC$MASS_SPECTROMETRY: IONIZATION EI\n{chrom}"
            "PK$NUM_PEAK: 2\nPK$PEAK: m/z int. rel.int.\n  91.05 100 999\n  65.04 30 300\n//\n")


EI_RECORDS = {
    "GCEI/MSBNK-GCEI-20.txt": ei_record("20", "CC BY"),
    "GCEI/MSBNK-GCEI-21.txt": ei_record("21", "CC0", ri=1234),
    "GCEI/MSBNK-GCEI-22.txt": ei_record("22", "CC BY-NC"),                  # NC: never
    "GCEI/MSBNK-GCEI-23.txt": ei_record("23", "CC BY", mode="NEGATIVE"),    # EI is positive
    "GCEI/MSBNK-GCEI-24.txt": ei_record("24", "dl-de/by-2-0"),
}

RECORDS = {
    "Eawag/MSBNK-Eawag-1.txt": record("1", "CC BY"),
    "Eawag/MSBNK-Eawag-2.txt": record("2", "CC BY", mode="NEGATIVE"),
    "RIKEN/MSBNK-RIKEN-3.txt": record("3", "CC0"),
    "RIKEN/MSBNK-RIKEN-4.txt": record("4", "CC BY-SA", mode="NEGATIVE"),
    "KEIO/MSBNK-KEIO-5.txt": record("5", "CC BY-NC"),            # NC: never in the site
    "KEIO/MSBNK-KEIO-6.txt": record("6", "CC BY-NC-SA"),
    "BAFG/MSBNK-BAFG-7.txt": record("7", "dl-de/by-2-0"),        # the German data licence of the BfG records: kept, with its attribution
    "Eawag/MSBNK-Eawag-8.txt": record("8", "CC BY", ms="MS3"),    # not MS2
    "Eawag/MSBNK-Eawag-9.txt": record("9", "CC BY", ion="EI"),    # not ESI
    "Eawag/MSBNK-Eawag-10.txt": record("10", "CC BY", peaks=False),
    "Eawag/MSBNK-Eawag-11.txt": record("11", "CC BY", mode="NEGATIVE"),
    "Eawag/readme.txt": "not a record",
}


@pytest.fixture
def zip_path(tmp_path):
    p = tmp_path / "mb.zip"
    with zipfile.ZipFile(p, "w") as z:
        for k, v in RECORDS.items():
            z.writestr("MassBank-MassBank-data-abc/" + k, v)
    return p


@pytest.fixture
def ei_zip_path(tmp_path):
    p = tmp_path / "mb-ei.zip"
    with zipfile.ZipFile(p, "w") as z:
        for k, v in {**RECORDS, **EI_RECORDS}.items():
            z.writestr("MassBank-MassBank-data-abc/" + k, v)
    return p


def go(tmp_path, zip_path, size=0, **kw):
    """lp.run with the stand-ins of the builder and the completer; returns the catalog and the output folder."""
    builder, completer = stand_in(tmp_path, size)
    out = tmp_path / "out"
    return lp.run(out, zip_path, builder, completer=completer, **kw), out


def n_lab(pol):
    return sum(1 for f in lp.MERGED_DIR.glob("MSBNK-UniTO-*.txt") if (("NEGATIVE" in f.read_text(encoding="utf-8")) == (pol == "neg")))


def test_one_package_per_polarity_holds_the_lab_standards_and_the_open_licensed_esi_ms2_records(tmp_path, zip_path):
    cat, _ = go(tmp_path, zip_path)
    by = {x["id"]: x for x in cat["libraries"]}
    assert list(by) == ["mzlab-pos", "mzlab-neg"] == list(lp.PACKAGE_IDS)
    # MassBank: 3 positive (CC BY, CC0, DL-DE-BY-2.0) and 3 negative (CC BY twice, CC BY-SA); NC, MS3, EI and records without peaks stay out
    assert by["mzlab-pos"]["contributors"] == {"Lab standards": n_lab("pos"), "MassBank Europe": 3}
    assert by["mzlab-neg"]["contributors"] == {"Lab standards": n_lab("neg"), "MassBank Europe": 3}
    assert by["mzlab-pos"]["spectra"] == n_lab("pos") + 3
    assert "NC" not in json.dumps([x["licenses"] for x in cat["libraries"]])


def test_free_gc_ei_records_make_a_package_of_their_own(tmp_path, ei_zip_path):
    cat, out = go(tmp_path, ei_zip_path)
    by = {x["id"]: x for x in cat["libraries"]}
    assert list(by) == ["mzlab-pos", "mzlab-neg", "mzlab-ei"]
    ei = by["mzlab-ei"]
    assert ei["spectra"] == 3 and ei["polarity"] == 1 and ei["name"] == "mzLab GC-EI" and ei["source"] == "MassBank Europe"
    assert ei["contributors"] == {"MassBank Europe": 3} and ei["index"] == "rebuild"
    assert ei["optional"] is True and "optional" not in by["mzlab-pos"] and "optional" not in by["mzlab-neg"]     # the default pick never takes it
    assert by["mzlab-pos"]["contributors"]["MassBank Europe"] == 3 and by["mzlab-neg"]["contributors"]["MassBank Europe"] == 3     # no EI record leaks into the ESI packages
    assert "energies" not in ei and "energies" in by["mzlab-pos"]     # electron ionisation has no collision energy
    text = (out / "mzlab-ei" / "LICENSE.txt").read_text(encoding="utf-8")
    assert "GNPS spectra were cut" not in text and "BfG" in text
    assert lp.keep(ei_record("1", "CC BY")) == ("ei", "CC BY") and lp.keep(ei_record("1", "CC BY-NC")) is None
    src = {f["id"]: f for f in cat["sources"]}["mzlab-ei"]
    assert src["tech"] == "gc_ei" and src["mode"] == "site" and src["size"] == ei["size"]
    calls = (tmp_path / "calls.txt").read_text().splitlines()
    assert calls[-1] == "ei.txt | --dedup --near --slim"


def test_ms_dial_and_mona_gc_ei_records_join_the_massbank_ones_in_one_optional_package(tmp_path, ei_zip_path):
    ms = tmp_path / "ms-dial.msp"
    ms.write_text("NAME: A\nRETENTIONINDEX: 900\nIONMODE: Positive\nLICENSE: CC BY-SA 4.0\nNum Peaks: 1\n50\t10\n\nNAME: B\nRETENTIONINDEX: 950\nIONMODE: Positive\nLICENSE: CC BY-SA 4.0\nNum Peaks: 1\n50\t10\n", encoding="utf-8")
    mo = tmp_path / "mona.msp"
    mo.write_text('Name: C\nIon_mode: P\nRetention_index: 1000\nComments: "license=CC0"\nNum Peaks: 1\n50 10\n', encoding="utf-8")
    cat, out = go(tmp_path, ei_zip_path, extra_cache=tmp_path / "cache", extra_sources={"msnlib": [], "gnps": [], "msdial": [ms], "mona": [mo]})
    by = {x["id"]: x for x in cat["libraries"]}
    ei = by["mzlab-ei"]
    assert ei["contributors"] == {"MassBank Europe": 3, "MS-DIAL public GC-MS library": 2, "MoNA": 1} and ei["spectra"] == 6
    assert ei["optional"] is True and "MS-DIAL" in ei["attribution"] and "CC BY-SA" in ei["attribution"]
    assert "ms-dial" not in json.dumps({k: v for k, v in by.items() if k != "mzlab-ei"})          # nothing leaks into the ESI packages
    assert (tmp_path / "calls.txt").read_text().splitlines()[-1] == "ei.txt msdial-ei.msp mona-ei.msp | --dedup --near --slim"
    assert "CC BY-SA 4.0" in (out / "mzlab-ei" / "LICENSE.txt").read_text(encoding="utf-8")


def test_a_gc_ei_package_is_built_from_ms_dial_alone_when_massbank_has_no_free_ei_record(tmp_path, zip_path):
    ms = tmp_path / "ms-dial.msp"
    ms.write_text("NAME: A\nRETENTIONINDEX: 900\nIONMODE: Positive\nLICENSE: CC BY-SA 4.0\nNum Peaks: 1\n50\t10\n", encoding="utf-8")
    cat, _ = go(tmp_path, zip_path, extra_cache=tmp_path / "cache", extra_sources={"msnlib": [], "gnps": [], "msdial": [ms]})
    ei = {x["id"]: x for x in cat["libraries"]}["mzlab-ei"]
    assert ei["contributors"] == {"MS-DIAL public GC-MS library": 1} and ei["source"] == "MS-DIAL public GC-MS library"


def test_no_gc_ei_record_means_no_gc_ei_package(tmp_path, zip_path):
    cat, _ = go(tmp_path, zip_path)
    assert "mzlab-ei" not in {x["id"] for x in cat["libraries"]}
    assert "mzlab-ei" not in {f["id"] for f in cat["sources"]}


def test_the_builder_gets_the_inputs_in_order_of_trust_and_the_flags_of_a_slim_package(tmp_path, zip_path):
    go(tmp_path, zip_path)
    calls = (tmp_path / "calls.txt").read_text().splitlines()
    assert calls[0] == "unito-pos.txt pos.txt | --dedup --near --slim" and calls[1] == "unito-neg.txt neg.txt | --dedup --near --slim"


def test_the_german_data_licence_is_named_with_provider_licence_link_record_link_and_the_change(tmp_path, zip_path):
    cat, out = go(tmp_path, zip_path)
    by = {x["id"]: x for x in cat["libraries"]}
    for lic in ("dl-de/by-2-0", "DL-DE-BY-2.0", "Data licence Germany - attribution - Version 2.0"):
        assert lp.licence_of(record("1", lic)) == lp.DLDE and lp.keep(record("1", lic)) == ("pos", lp.DLDE)
    text = (out / "mzlab-pos" / "LICENSE.txt").read_text(encoding="utf-8")
    assert "BfG" in text and "MassBank Europe" in text and "Data licence Germany" in text
    assert "https://www.govdata.de/dl-de/by-2-0" in text and "RecordDisplay?id=<accession>" in text and "Changed by mzLab" in text
    assert "DL-DE-BY-2.0" in by["mzlab-pos"]["license"]
    # a package without BfG records does not carry the German licence text
    assert "govdata" not in (out / "mzlab-neg" / "LICENSE.txt").read_text(encoding="utf-8")


def test_the_lab_standards_are_named_in_the_package_and_its_licence_file(tmp_path, zip_path):
    cat, out = go(tmp_path, zip_path)
    p = {x["id"]: x for x in cat["libraries"]}["mzlab-pos"]
    assert "Cristaudo" in p["attribution"] and "CC BY 4.0" in p["attribution"]
    text = (out / "mzlab-pos" / "LICENSE.txt").read_text(encoding="utf-8")
    assert "Lab standards" in text and "MSBNK-" in text and "CC BY-SA 4.0" in text


def test_pieces_are_checked_and_rebuild_the_slim_package_and_the_catalog_names_the_complete_file(tmp_path, zip_path):
    cat, out = go(tmp_path, zip_path, size=lp.PIECE * 2 + 1000)
    lib = {x["id"]: x for x in cat["libraries"]}["mzlab-pos"]
    assert len(lib["pieces"]) == 3 and lib["pieces"][0]["size"] == lp.PIECE
    whole = hashlib.sha256()
    for p in lib["pieces"]:
        b = (out / p["file"]).read_bytes()
        assert len(b) == p["size"] and hashlib.sha256(b).hexdigest() == p["sha256"]
        whole.update(b)
    assert whole.hexdigest() == lib["sha256"] and sum(p["size"] for p in lib["pieces"]) == lib["size"]
    # the download is the slim file (format 3, minimum reader 3: an old reader refuses it); `full` is the file after the index (here: 100 bytes more)
    assert lib["reader_min"] == 3 and lib["peaks"] == 2 * lib["spectra"]
    assert lib["index"] == "rebuild" and lib["full"]["size"] == lib["size"] + 100 and len(lib["full"]["sha256"]) == 64 and lib["full"]["sha256"] != lib["sha256"]


def test_the_catalog_file_and_the_external_sources(tmp_path, zip_path):
    _, out = go(tmp_path, zip_path)
    cat = json.loads((out / "catalogo.json").read_text(encoding="utf-8"))
    assert cat["format"] == "libraries/2" and cat["piece"] == lp.PIECE
    assert {"gnps-cc0", "massbank-msp"} <= {e["id"] for e in cat["external"]}
    assert all(e["url"].startswith("https://") for e in cat["external"])
    modes = {f["id"]: f["mode"] for f in cat["sources"]}
    assert modes["mzlab-pos"] == "site" and modes["massbank-msp"] == "external" and modes["mona-gcms"] == "link"
    site = [f for f in cat["sources"] if f["mode"] == "site"]
    assert {f["id"] for f in site} <= {p["id"] for p in cat["libraries"]} and all(f["sha256"] and f["size"] for f in site)
    assert len(lp.ZIP_SHA256) == 64 and lp.VERSION in lp.ZIP_URL


def test_every_source_and_every_package_has_the_one_line_of_the_window(tmp_path, zip_path):
    _, out = go(tmp_path, zip_path)
    cat = json.loads((out / "catalogo.json").read_text(encoding="utf-8"))
    line = {f["id"]: f["description"] for f in cat["sources"]}
    assert all(line.values()) and len(line) == len(cat["sources"])
    # a package says the same as its source: the window, the app and `mzlab-cli lib default` all read the line from the package
    assert cat["libraries"] and all(p["description"] == line[p["id"]] for p in cat["libraries"])


def test_a_wrong_download_hash_stops_the_build(tmp_path, monkeypatch):
    def fake(url, dest, want):
        dest.write_bytes(b"not the release")
        got = hashlib.sha256(dest.read_bytes()).hexdigest()
        raise SystemExit(f"{dest.name}: SHA-256 {got} is not the expected {want}")
    monkeypatch.setattr(lp, "download", fake)
    with pytest.raises(SystemExit):
        lp.run(tmp_path / "out", None, stand_in(tmp_path)[0], completer=stand_in(tmp_path)[1])


def test_an_unreachable_source_publishes_nothing_and_does_not_fail(tmp_path, monkeypatch, capsys):
    def offline(url, dest, want):
        raise ConnectionError("offline")
    monkeypatch.setattr(lp, "download", offline)
    assert lp.run(tmp_path / "out", None, stand_in(tmp_path)[0]) is None
    assert "::warning::" in capsys.readouterr().out
    assert not (tmp_path / "out").exists()


def test_the_hand_written_catalog_passes_its_check_and_the_check_catches_mistakes():
    sources = lp.load_sources()
    assert lp.check_sources(sources) == []
    first = sources[0]
    for change, text in (({"mode": "site", "license": "CC-BY-NC-4.0"}, "free licence"), ({"mode": "external", "download": None}, "https download"),
                         ({"verified": None}, "date"), ({"id": sources[1]["id"]}, "repeated"), ({"sha256": "abc"}, "malformed"),
                         ({"description": ""}, "description"), ({"description": "Two lines.\nHere they are, really."}, "description"), ({"description": "No full stop at the end of this line"}, "description")):
        bad = lp.check_sources([{**first, **change}, *sources[1:]])
        assert any(text in b for b in bad), (change, bad)
    assert lp.check_sources([{k: v for k, v in first.items() if k != "kind"}]) != []


def test_a_record_withdrawn_by_massbank_stays_out():
    """`DEPRECATED:` marks a wrong measurement or structure: such a record is in the release, never in a package."""
    for text in (record("1", "CC BY"), ei_record("2", "CC BY")):
        gone = text.replace("RECORD_TITLE:", "DEPRECATED: 2020-01-01 wrong annotation\nRECORD_TITLE:")
        assert lp.keep(text) and lp.keep(gone) is None
        assert lp.reject_reason(gone) == "withdrawn by MassBank"


def test_reject_reason_names_why_a_record_stays_out():
    """One record per reason (#5441); a kept record has no reason, and `keep` and `reject_reason` agree on every one."""
    base = ei_record("1", "CC BY")
    cases = {
        base: None,
        ei_record("2", "CC BY 4.0"): "licence text `CC BY 4.0`",
        ei_record("3", "CC BY-NC"): "licence NC",
        ei_record("4", "CC BY", mode="NEGATIVE"): "EI, negative mode",
        base.replace("ION_MODE POSITIVE", "ION_MODE UNKNOWN"): "ion mode `UNKNOWN`",
        base.replace("MS_TYPE MS\n", "MS_TYPE MS2\n"): "EI, MS_TYPE `MS2`",
        base.replace("PK$PEAK:", "PK$X:"): "no peaks",
        base.replace("IONIZATION EI", "IONIZATION APCI"): "ionisation `APCI`, MS_TYPE `MS`, instrument `NONE`",
    }
    for rec, why in cases.items():
        assert lp.reject_reason(rec) == why
        assert (lp.keep(rec) is None) == (why is not None)


def test_gc_ei_records_without_an_ionisation_line_are_kept_with_one(tmp_path):
    """1,280 free MassBank GC-EI records name the technique only in AC$INSTRUMENT_TYPE (#5441): kept, and written with the line the engine reads."""
    def bare(acc, inst):
        r = ei_record(acc, "CC BY").replace("AC$MASS_SPECTROMETRY: IONIZATION EI\n", "")
        return r.replace("AUTHORS:", f"AC$INSTRUMENT_TYPE: {inst}\nAUTHORS:")
    for inst in ("GC-EI-TOF", "GC-EI-FT", "GC-EI-QQ", "EI-B"):
        assert lp.keep(bare("1", inst)) == ("ei", "CC BY") and lp.reject_reason(bare("1", inst)) is None
    for inst in ("LC-ESI-QTOF", "GC-CI-QQ", "APCI-ITFT"):                  # not electron ionisation: still out, with the instrument in the reason
        assert lp.keep(bare("1", inst)) is None and f"instrument `{inst}`" in lp.reject_reason(bare("1", inst))
    assert lp.keep(ei_record("1", "CC BY").replace("IONIZATION EI", "IONIZATION CI")) is None      # a named ionisation is never overruled by the instrument
    zp = tmp_path / "bare.zip"
    with zipfile.ZipFile(zp, "w") as z:
        z.writestr("MassBank-data/GCEI/MSBNK-GCEI-30.txt", bare("30", "GC-EI-TOF"))
    work = tmp_path / "w"
    work.mkdir()
    stats = lp.filter_zip(zp, work)
    kept = (work / "ei.txt").read_text(encoding="utf-8")
    assert stats["ei"]["n"] == 1 and kept.count("IONIZATION EI") == 1 and kept.index("ION_MODE POSITIVE") < kept.index("IONIZATION EI") < kept.index("PK$NUM_PEAK")


def test_free_mona_lc_records_make_an_optional_package_of_both_polarities(tmp_path, zip_path):
    mo = tmp_path / "mona-lc.msp"
    mo.write_text('Name: P\nPrecursorMZ: 250.1\nIon_mode: P\nComments: "license=CC BY 4.0"\nNum Peaks: 1\n50 10\n\n'
                  'Name: N\nPrecursorMZ: 251.1\nIon_mode: N\nComments: "license=CC0"\nNum Peaks: 1\n50 10\n\n'
                  'Name: X\nPrecursorMZ: 252.1\nIon_mode: P\nComments: "license=CC BY-NC"\nNum Peaks: 1\n50 10\n', encoding="utf-8")
    cat, out = go(tmp_path, zip_path, extra_cache=tmp_path / "cache", extra_sources={"msnlib": [], "gnps": [], "mona_lc": [mo]})
    by = {x["id"]: x for x in cat["libraries"]}
    m = by["mzlab-mona"]
    assert m["spectra"] == 2 and m["polarity"] == 0 and m["optional"] is True and m["contributors"] == {"MoNA": 2} and m["index"] == "rebuild"
    assert "optional" not in by["mzlab-pos"] and "MoNA" not in json.dumps(by["mzlab-pos"]["contributors"])      # nothing leaks into the ESI packages
    assert "CC BY-SA 4.0" in (out / "mzlab-mona" / "LICENSE.txt").read_text(encoding="utf-8")
    assert {f["id"]: f for f in cat["sources"]}["mzlab-mona"]["size"] == m["size"]


def test_expanded_preserves_replicates_without_changing_defaults(tmp_path, zip_path):
    cat, _ = go(tmp_path, zip_path, expanded=True)
    calls = (tmp_path / "calls.txt").read_text().splitlines()
    for i in (0, 2):
        assert calls[i].endswith("--dedup --near --slim")
        assert calls[i + 1] == calls[i].replace("--dedup --near ", "")
    by = {x["id"]: x for x in cat["libraries"]}
    assert by["mzlab-pos"]["replicates"] == "merged" and by["mzlab-expanded-pos"]["replicates"] == "kept"
    assert by["mzlab-pos"]["energies"] == {"one": by["mzlab-pos"]["spectra"], "several": 0, "unstated": 0}      # the counts of the builder
