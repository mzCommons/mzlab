"""tools/librerie_extra.py: which MSnLib and GNPS records go into the site packages, the licence on every record and in LICENSE.txt, the cache."""
import json
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import librerie_extra as ex  # noqa: E402
import librerie_pacchetti as lp  # noqa: E402
from librerie_stand_in import stand_in  # noqa: E402

PEAKS = "91.0541 100\n119.0491 40\n"


def mgf(**kv):
    head = "\n".join(f"{k}={v}" for k, v in kv.items())
    return f"BEGIN IONS\n{head}\n{PEAKS}END IONS\n\n"


def msnlib_file(tmp_path, pol):
    p = tmp_path / f"20250101_testlib_{pol}_ms2.mgf"
    p.write_text(
        mgf(NAME="Alpha", PEPMASS="180.1019", MSLEVEL="2", SPECTYPE="ALL_ENERGIES", INCHIKEY="AAAAAAAAAAAAAA-BBBBBBBBBB-N")
        + mgf(NAME="Alpha", PEPMASS="180.1019", MSLEVEL="2", SPECTYPE="SAME_ENERGY")            # one energy: left out
        + mgf(NAME="Alpha", PEPMASS="180.1019", MSLEVEL="2", SPECTYPE="ALL_MSN_TO_PSEUDO_MS2")  # pseudo MS2: left out
        + mgf(NAME="Alpha", PEPMASS="91.0541", MSLEVEL="3", SPECTYPE="ALL_ENERGIES")            # MS3: left out
        + mgf(NAME="Beta", PEPMASS="200.1", MSLEVEL="2", SPECTYPE="ALL_ENERGIES"), encoding="utf-8")
    return p


def gnps_file(tmp_path):
    p = tmp_path / "GNPS-LIBRARY.mgf"
    p.write_text(
        mgf(NAME="Gamma", PEPMASS="250.2", IONMODE="Positive", LIBRARYQUALITY="1", MSLEVEL="2")
        + mgf(NAME="Gamma", PEPMASS="250.2", IONMODE="Positive", LIBRARYQUALITY="1", MSLEVEL="2")  # repeat: kept here, merged by the builder
        + mgf(NAME="Delta", PEPMASS="300.3", IONMODE="Negative", LIBRARYQUALITY="3", LICENSE="CC0")
        + mgf(NAME="Eps", PEPMASS="310.3", IONMODE="Positive", LIBRARYQUALITY="10")                 # quality outside 1-3: left out
        + mgf(NAME="Zeta", PEPMASS="0", IONMODE="Positive", LIBRARYQUALITY="1")                      # no precursor: left out
        + mgf(NAME="Eta", PEPMASS="320.3", LIBRARYQUALITY="1"), encoding="utf-8")                    # no polarity: left out
    return p


def test_only_merged_ms2_of_msnlib_and_measured_cc0_of_gnps_are_kept(tmp_path):
    src = {"msnlib": [msnlib_file(tmp_path, "pos"), msnlib_file(tmp_path, "neg")], "gnps": [gnps_file(tmp_path)]}
    prov = ex.prepare(tmp_path / "cache", src)["packages"]
    assert {k: v["records"] for k, v in prov.items()} == {"msnlib-pos": 2, "msnlib-neg": 2, "gnps-pos": 2, "gnps-neg": 1}
    assert prov["msnlib-pos"]["licence"] == "CC-BY-4.0" and prov["gnps-pos"]["licence"] == "CC0-1.0"
    text = (tmp_path / "cache" / "msnlib-pos.mgf").read_text(encoding="utf-8")
    assert text.count("BEGIN IONS") == 2 and "SAME_ENERGY" not in text and "PSEUDO" not in text and "MSLEVEL=3" not in text
    assert text.count("LICENSE=CC-BY-4.0") == 2
    neg = (tmp_path / "cache" / "gnps-neg.mgf").read_text(encoding="utf-8")
    assert "LICENSE=CC0\n" in neg and "LICENSE=CC0-1.0" not in neg     # a record's own licence line is kept, never doubled
    assert all(len(f["sha256"]) == 64 for f in prov["gnps-pos"]["sources"])


def test_msnlib_and_gnps_go_into_the_merged_packages_after_massbank_with_gnps_cut_to_30_peaks(tmp_path):
    zp = tmp_path / "mb.zip"
    with zipfile.ZipFile(zp, "w") as z:
        z.writestr("x/readme.txt", "no records")
    src = {"msnlib": [msnlib_file(tmp_path, "pos")], "gnps": [gnps_file(tmp_path)]}
    out = tmp_path / "out"
    builder, completer = stand_in(tmp_path)
    cat = lp.run(out, zp, builder, extra_cache=tmp_path / "cache", extra_sources=src, completer=completer)
    by = {x["id"]: x for x in cat["libraries"]}
    # no MassBank record here: the lab standards, then MSnLib, then GNPS (only the first of a repeat stays, so the order is the order of trust)
    assert set(by) == {"mzlab-pos", "mzlab-neg"}
    assert list(by["mzlab-pos"]["contributors"]) == ["Lab standards", "MSnLib", "GNPS"] and list(by["mzlab-neg"]["contributors"]) == ["Lab standards", "GNPS"]
    assert by["mzlab-pos"]["contributors"]["MSnLib"] == 2 and by["mzlab-pos"]["contributors"]["GNPS"] == 2 and by["mzlab-neg"]["contributors"]["GNPS"] == 1
    calls = (tmp_path / "calls.txt").read_text().splitlines()
    assert calls[0] == "unito-pos.txt msnlib-pos.mgf gnps-pos.mgf@30 | --dedup --near --slim"
    assert calls[1] == "unito-neg.txt gnps-neg.mgf@30 | --dedup --near --slim"
    for lib in cat["libraries"]:
        lic = (out / lib["license_file"]).read_text(encoding="utf-8")
        assert "converted and merged by mzLab" in lic and lib["name"] in lic and "30 highest peaks" in lic
    pos = (out / "mzlab-pos" / "LICENSE.txt").read_text(encoding="utf-8")
    assert "MSnLib" in pos and "CC BY 4.0" in pos and "CC0 1.0" in pos and "GNPS" in pos
    # the version changes when any source does
    assert by["mzlab-pos"]["version"].startswith(lp.VERSION + "+")
    site = {f["id"]: f for f in cat["sources"] if f["mode"] == "site"}
    assert site["mzlab-pos"]["size"] == by["mzlab-pos"]["size"]
    assert json.loads((out / "catalogo.json").read_text(encoding="utf-8"))["libraries"][-1]["id"] == "mzlab-neg"


def test_the_cache_is_reused_and_a_new_pin_rebuilds_it(tmp_path, monkeypatch):
    cache = tmp_path / "cache"
    ex.prepare(cache, {"msnlib": [msnlib_file(tmp_path, "pos")], "gnps": []})
    calls = []
    monkeypatch.setattr(ex, "_prepare_one", lambda *a, **kw: calls.append((a, kw)) or ({}, {}))
    assert ex.prepare(cache)["packages"]["msnlib-pos"]["records"] == 2 and not calls
    monkeypatch.setattr(ex, "pin", lambda: "other")
    ex.prepare(cache)
    assert len(calls) == 2


def test_an_unreachable_source_only_warns(tmp_path, monkeypatch, capsys):
    def offline(*a, **k):
        raise ConnectionError("offline")
    monkeypatch.setattr(ex, "msnlib_files", offline)
    monkeypatch.setattr(ex, "fetch", offline)
    prov = ex.prepare(tmp_path / "cache")
    assert prov["packages"] == {} and capsys.readouterr().out.count("::warning::") == 2
    assert not (tmp_path / "cache" / "complete").exists()      # not cached by the CI: the next build tries again


def test_the_log_counts_how_many_records_give_a_key_an_inchi_or_a_smiles(tmp_path, capsys):
    p = tmp_path / "GNPS-LIBRARY.mgf"
    p.write_text(
        mgf(NAME="A", PEPMASS="250.2", IONMODE="Positive", LIBRARYQUALITY="1", INCHI="InChI=1S/H2O/h1H2", SMILES="O")
        + mgf(NAME="B", PEPMASS="260.2", IONMODE="Positive", LIBRARYQUALITY="1", INCHI="N/A", INCHIKEY="XLYOFNOQVPJJNP-UHFFFAOYSA-N")
        + mgf(NAME="C", PEPMASS="270.2", IONMODE="Positive", LIBRARYQUALITY="1", INCHI="InChI=N/A", SMILES="N/A"), encoding="utf-8")
    prov = ex.prepare(tmp_path / "cache", {"msnlib": [], "gnps": [p]})
    f = prov["fields"]["gnps"]
    assert (f["kept"], f["with_key"], f["with_inchi"], f["with_smiles"]) == (3, 1, 1, 1)
    assert f["fields"]["INCHI"] == 3
    assert "with an InChIKey 1, an InChI 1, a SMILES 1" in capsys.readouterr().out


def test_a_single_byte_character_in_a_name_is_kept_not_replaced(tmp_path):
    """Old GNPS exports write «²» as the byte 0xB2: it is read as Windows-1252, never turned into U+FFFD."""
    p = tmp_path / "GNPS-LIBRARY.mgf"
    p.write_bytes(mgf(NAME="ring[7.6.1.0²]", PEPMASS="250.2", IONMODE="Positive", LIBRARYQUALITY="1").encode("latin-1"))
    outs = {"pos": open(tmp_path / "p.mgf", "w", encoding="utf-8"), "neg": open(tmp_path / "n.mgf", "w", encoding="utf-8")}
    ex.filter_file(p, outs, lambda f, rec: True, "CC0-1.0", None, {})
    for o in outs.values():
        o.close()
    assert "NAME=ring[7.6.1.0²]" in (tmp_path / "p.mgf").read_text(encoding="utf-8")


def test_a_cr_only_file_is_split_into_lines(tmp_path):
    p = tmp_path / "GNPS-LIBRARY.mgf"
    p.write_bytes(mgf(NAME="Mac", PEPMASS="250.2", IONMODE="Positive", LIBRARYQUALITY="1").replace("\n", "\r").encode("utf-8"))
    outs = {"pos": open(tmp_path / "p.mgf", "w", encoding="utf-8"), "neg": open(tmp_path / "n.mgf", "w", encoding="utf-8")}
    n = ex.filter_file(p, outs, lambda f, rec: True, "CC0-1.0", None, {})
    for o in outs.values():
        o.close()
    assert n == 1


def terms_sources(tmp_path, extra_lines, kind):
    """One approved record and one carrying `extra_lines` (raw lines) for the source `kind`."""
    ok = "NAME=Ok\nPEPMASS=180.1019\nMSLEVEL=2\n" + ("SPECTYPE=ALL_ENERGIES\n" if kind == "msnlib" else "IONMODE=Positive\nLIBRARYQUALITY=1\n")
    name = "20250101_x_pos_ms2.mgf" if kind == "msnlib" else "GNPS-LIBRARY.mgf"
    p = tmp_path / name
    rec = lambda head: f"BEGIN IONS\n{head}{PEAKS}END IONS\n\n"
    p.write_text(rec(ok) + rec(ok.replace("Ok", "Bad") + extra_lines), encoding="utf-8")
    return {kind: [p]}


import pytest  # noqa: E402


@pytest.mark.parametrize("kind,good", [("msnlib", "CC BY 4.0"), ("gnps", "cc0-1.0")])
@pytest.mark.parametrize("key", ["LICENSE", "LICENCE", "licence ", "License"])
@pytest.mark.parametrize("bad", ["CC-BY-NC-4.0", "", "N/A", "all rights reserved", "CC-BY-SA-4.0", "CC-BY-4.0 非営利", "CC-BY-4.0?", "CC0 1.0 NC"])
def test_a_record_with_other_or_unknown_terms_is_refused_in_either_spelling(tmp_path, kind, good, key, bad):
    base = ex.prepare(tmp_path / "ok", terms_sources(tmp_path, f"{key}={good}\n", kind))
    assert sum(v["records"] for v in base["packages"].values()) == 2          # approved terms (any spelling of the name) stay
    prov = ex.prepare(tmp_path / "c", terms_sources(tmp_path, f"{key}={bad}\n", kind))["packages"]
    assert sum(v["records"] for v in prov.values()) == 1
    assert max(v["refused_terms"] for v in prov.values()) == 1 and max(v["skipped"] for v in prov.values()) == 0
    assert bad not in (tmp_path / "c" / f"{kind}-pos.mgf").read_text(encoding="utf-8") or bad == ""


@pytest.mark.parametrize("kind", ["msnlib", "gnps"])
def test_conflicting_terms_in_one_record_fail_closed_and_missing_terms_take_the_package_default(tmp_path, kind):
    mixed = "LICENSE=CC0\nLICENCE=CC-BY-NC-4.0\n" if kind == "gnps" else "LICENSE=CC-BY-4.0\nLICENCE=CC-BY-NC-4.0\n"
    prov = ex.prepare(tmp_path / "c", terms_sources(tmp_path, mixed, kind))["packages"]
    assert sum(v["records"] for v in prov.values()) == 1 and max(v["refused_terms"] for v in prov.values()) == 1
    text = (tmp_path / "c" / f"{kind}-pos.mgf").read_text(encoding="utf-8")
    assert text.count("LICENSE=") == 1 and "NC" not in text                  # the kept record got the default line


def test_the_licence_rule_is_part_of_the_cache_pin(monkeypatch):
    before = ex.pin()
    monkeypatch.setattr(ex, "LICENCE_RULE", "other")
    assert ex.pin() != before


@pytest.mark.parametrize("kind,good", [("msnlib", "CC-BY-4.0"), ("gnps", "CC0")])
def test_an_accepted_value_under_a_key_the_rust_reader_misses_gets_the_default_line_and_an_alias_is_checked(tmp_path, kind, good):
    p = ex.prepare(tmp_path / "c", terms_sources(tmp_path, f"LICENSE\t={good}\n", kind))["packages"]
    text = (tmp_path / "c" / f"{kind}-pos.mgf").read_text(encoding="utf-8")
    assert sum(v["records"] for v in p.values()) == 2 and text.count("LICENSE=") == 2        # both records, each with a plain line
    hid = ex.prepare(tmp_path / "d", terms_sources(tmp_path, "LICEN-CE=CC-BY-NC-4.0\n", kind))["packages"]
    assert sum(v["records"] for v in hid.values()) == 1 and max(v["refused_terms"] for v in hid.values()) == 1


def test_a_key_is_taken_from_any_accepted_spelling_and_a_placeholder_does_not_hide_the_next(tmp_path, capsys):
    p = tmp_path / "GNPS-LIBRARY.mgf"
    p.write_text(
        mgf(NAME="A", PEPMASS="250.2", IONMODE="Positive", LIBRARYQUALITY="1", INCHIKEY="N/A", INCHI_KEY="XLYOFNOQVPJJNP-UHFFFAOYSA-N")
        + mgf(NAME="B", PEPMASS="260.2", IONMODE="Positive", LIBRARYQUALITY="1", INCHIKEYSMILES="XLYOFNOQVPJJNP-UHFFFAOYSA-N", ISOMERICSMILES="O")
        + mgf(NAME="C", PEPMASS="270.2", IONMODE="Positive", LIBRARYQUALITY="1", INCHIKEY="unknown"), encoding="utf-8")
    f = ex.prepare(tmp_path / "cache", {"msnlib": [], "gnps": [p]})["fields"]["gnps"]
    assert (f["with_key"], f["with_smiles"]) == (2, 1)


def test_a_cache_hit_prints_the_saved_field_summary(tmp_path, capsys):
    cache = tmp_path / "cache"
    p = tmp_path / "GNPS-LIBRARY.mgf"
    p.write_text(mgf(NAME="A", PEPMASS="250.2", IONMODE="Positive", LIBRARYQUALITY="1", INCHI="InChI=1S/H2O/h1H2"), encoding="utf-8")
    ex.prepare(cache, {"msnlib": [], "gnps": [p]})
    capsys.readouterr()
    ex.prepare(cache)
    assert "gnps (cached): 1 records kept; with an InChIKey 0, an InChI 1" in capsys.readouterr().out


def test_the_cache_schema_is_part_of_the_pin(monkeypatch):
    before = ex.pin()
    monkeypatch.setattr(ex, "CACHE_SCHEMA", "other")
    assert ex.pin() != before


def test_fetch_downloads_again_when_the_md5_is_wrong(tmp_path, monkeypatch):
    import hashlib
    good = b"spectra"
    calls = []

    def fake(url, dest):
        calls.append(url)
        dest.write_bytes(b"garbled" if len(calls) < 3 else good)

    monkeypatch.setattr(ex, "_download", fake)
    monkeypatch.setattr(ex.time, "sleep", lambda s: None)
    sha = ex.fetch("u", tmp_path / "f", hashlib.md5(good).hexdigest())
    assert len(calls) == 3 and sha == hashlib.sha256(good).hexdigest()


def test_fetch_stops_when_the_md5_stays_wrong(tmp_path, monkeypatch):
    import pytest
    monkeypatch.setattr(ex, "_download", lambda url, dest: dest.write_bytes(b"bad"))
    monkeypatch.setattr(ex.time, "sleep", lambda s: None)
    with pytest.raises(SystemExit):
        ex.fetch("u", tmp_path / "f", "0" * 32)
    assert not (tmp_path / "f").exists()


def test_msnlib_pin_does_not_change_with_the_gc_ei_pin(monkeypatch):
    before = ex.pin()
    monkeypatch.setattr(ex.ei, "RULES", "other rules")
    assert ex.pin() == before


def test_the_counts_read_to_kept_add_up_per_source_and_per_file(tmp_path, capsys):
    p = tmp_path / "GNPS-LIBRARY.mgf"
    p.write_text(
        mgf(NAME="A", PEPMASS="250.2", IONMODE="Positive", LIBRARYQUALITY="1")
        + mgf(NAME="B", PEPMASS="260.2", IONMODE="Positive", LIBRARYQUALITY="4")              # quality outside the kept ones
        + mgf(NAME="C", PEPMASS="270.2", IONMODE="Positive", LIBRARYQUALITY="1", LICENSE="CC-BY-NC-4.0")   # own terms differ
        + mgf(NAME="D", PEPMASS="280.2", LIBRARYQUALITY="1"), encoding="utf-8")                 # no polarity
    prov = ex.prepare(tmp_path / "cache", {"msnlib": [], "gnps": [p]})
    info = prov["fields"]["gnps"]
    assert (info["raw"], info["kept"], info["skipped_filter"], info["skipped_polarity"], info["refused_terms"]) == (4, 1, 1, 1, 1)
    assert info["raw"] == info["kept"] + info["skipped"] + info["refused_terms"] and info["skipped"] == info["skipped_filter"] + info["skipped_polarity"]
    src = prov["packages"]["gnps-pos"]["sources"][0]
    assert (src["raw"], src["kept"], src["refused_terms"]) == (4, 1, 1)
    assert "4 records read = 1 kept" in capsys.readouterr().out


def test_expanded_profile_keeps_the_usual_files_and_tracks_rejections(tmp_path):
    p = tmp_path / "synthetic_neg_ms2.mgf"
    normal = mgf(NAME="A", PEPMASS="210", SPECTYPE="ALL_ENERGIES")
    individual = mgf(NAME="B", PEPMASS="210", SPECTYPE="SINGLE_SCAN", SOURCE_SCAN_USI="synthetic", CHIMERIC="1")
    denied = mgf(NAME="C", PEPMASS="210", SPECTYPE="SINGLE_SCAN", LICENSE="CC-BY-NC-4.0")
    p.write_text(normal + individual * 2 + denied + mgf(NAME="D", PEPMASS="210", SPECTYPE="UNKNOWN"), encoding="utf-8")
    src = {"msnlib": [p]}
    cache = tmp_path / "cache"
    original = ex.prepare(cache, src)
    baseline = (cache / "msnlib-neg.mgf").read_bytes()
    assert "msnlib-single-neg" not in original["packages"]
    more = ex.prepare(cache, src, expanded=True)
    assert (cache / "msnlib-neg.mgf").read_bytes() == baseline
    assert more["packages"]["msnlib-single-neg"]["records"] == 2
    assert more["fields"]["msnlib"]["energy_rejected"] == {"terms": 1, "unclassified": 1}
    text = (cache / "msnlib-single-neg.mgf").read_text(encoding="utf-8")
    assert text.count("SOURCE_SCAN_USI=synthetic") == text.count("CHIMERIC=1") == 2
    assert "NAME=C" not in text and "NAME=D" not in text
    assert ex.prepare(cache, expanded=True) == more
