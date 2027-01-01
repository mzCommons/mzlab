"""tools/librerie_ei.py: which MS-DIAL and MoNA GC-EI records go into the `mzlab-ei` package, the licence on each, the cache."""
import json
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import librerie_ei as ei  # noqa: E402

PEAKS = "Num Peaks: 2\n51\t20\n77\t999\n"


def msdial(name, ri=900, lic="CC BY-SA 4.0", extra=""):
    lic_line = f"LICENSE: {lic}\n" if lic else ""
    return f"NAME: {name}\nINCHIKEY: AAAAAAAAAAAAAA-BBBBBBBBBB-N\nRETENTIONINDEX: {ri}\nIONMODE: Positive\n{extra}{lic_line}Comment: x\n{PEAKS}\n"


def mona(name, lic='"license=CC BY-SA 4.0"', ri="Retention_index: 1200\n", mode="Ion_mode: P\n"):
    return f"Name: {name}\nInChIKey: CCCCCCCCCCCCCC-DDDDDDDDDD-N\n{mode}{ri}Comments: \"x\" {lic}\n{PEAKS}\n"


def run(tmp_path, kind, text, name="in.msp"):
    p = tmp_path / name
    p.write_text(text, encoding="utf-8")
    cache = tmp_path / "cache"
    return ei.prepare(cache, None, {kind: [p]}), cache


def test_only_free_ei_records_without_precursor_are_kept(tmp_path):
    text = (msdial("free") + msdial("no licence", lic="") + msdial("nc", lic="CC BY-NC 4.0")
            + msdial("precursor", extra="PRECURSORMZ: 250.1\n") + msdial("negative", extra="")
            .replace("Positive", "Negative") + msdial("no ri and no EI", ri=0) + msdial("zero", ri=0, lic="CC0"))
    prov, cache = run(tmp_path, "msdial", text)
    p = prov["msdial-ei"]
    assert p["records"] == 1 and p["licences"] == {"CC BY-SA": 1}
    assert p["left_out"] == {"licence none": 1, "licence NC": 1, "has a precursor": 1, "negative mode": 1, "not EI": 2}
    kept = (cache / "msdial-ei.msp").read_text(encoding="utf-8")
    assert "NAME: free" in kept and "NAME: nc" not in kept and "NAME: no licence" not in kept


def test_a_licence_in_the_comments_of_a_mona_record_becomes_its_licence_line(tmp_path):
    text = mona("a") + mona("b", lic='"license=CC0"') + mona("c", lic='"license=BY-NC"') + mona("d", lic="")
    prov, cache = run(tmp_path, "mona", text)
    assert prov["mona-ei"]["records"] == 2
    out = (cache / "mona-ei.msp").read_text(encoding="utf-8")
    assert out.count("LICENSE: CC BY-SA") == 1 and out.count("LICENSE: CC0") == 1
    assert out.index("LICENSE: CC BY-SA") < out.index("Num Peaks")      # in the header, before the peaks


def test_a_record_with_its_own_license_line_is_written_unchanged(tmp_path):
    prov, cache = run(tmp_path, "msdial", msdial("a", lic="CC BY-SA 4.0 (Kazusa)"))
    assert "LICENSE: CC BY-SA 4.0 (Kazusa)" in (cache / "msdial-ei.msp").read_text(encoding="utf-8")


def test_a_record_without_ri_is_kept_when_an_ionization_field_says_ei(tmp_path):
    text = mona("ei", ri="Ionization: EI\n") + mona("lc", ri="Ionization: ESI\n") + mona("zero", ri="Retention_index: 0\n")
    assert run(tmp_path, "mona", text)[0]["mona-ei"]["records"] == 1


def test_ei_stated_in_the_comments_counts_and_drops_the_precursor_of_a_full_scan(tmp_path):
    said = '"ionization=Electron Impact (EI)"'
    scan = "Spectrum_type: MS1\nPrecursorMZ: 250.1\n"
    text = (mona("no-field", lic=f'{said} "license=CC0"', ri="")
            + mona("full-scan", lic=f'{said} "license=CC0"', ri=scan)
            + mona("ms2", lic=f'{said} "license=CC0"', ri="Spectrum_type: MS2\nPrecursorMZ: 250.1\n")
            + mona("esi", lic='"ionization=ESI" "license=CC0"', ri=scan)
            + mona("capture", lic='"ionization=electron capture" "license=CC0"', ri="")
            + mona("unlicensed", lic=said, ri=scan))
    prov, cache = run(tmp_path, "mona", text)
    p = prov["mona-ei"]
    assert p["records"] == 2 and p["left_out"] == {"has a precursor": 2, "not EI": 1, "licence none": 1}
    kept = (cache / "mona-ei.msp").read_text(encoding="utf-8")
    assert "Name: no-field" in kept and "Name: full-scan" in kept


def test_a_precursor_stated_only_in_the_comments_counts_as_the_precursor(tmp_path):
    said = mona("lc", lic='"pepmass=250.1" "license=CC0"', ri="", mode="Ion_mode: N\n")
    assert ei.lc_verdict(said)[0] == "keep"
    assert ei.lc_verdict(mona("none", lic='"license=CC0"', ri=""))[0] == "no precursor"
    assert ei.verdict(mona("indexed", lic='"pepmass=250.1" "license=CC0"'))[0] == "has a precursor"


def test_a_mona_zip_is_read_and_a_record_with_no_peaks_is_left_out(tmp_path):
    z = tmp_path / "mona.zip"
    with zipfile.ZipFile(z, "w") as f:
        f.writestr("MoNA-export-GC-MS.msp", mona("a") + "Name: empty\nIon_mode: P\nRetention_index: 900\nComments: \"license=CC0\"\nNum Peaks: 0\n")
        f.writestr("README.md", "# not a spectrum\n")
    prov = ei.prepare(tmp_path / "cache", None, {"mona": [z]})
    assert prov["mona-ei"]["records"] == 1 and prov["mona-ei"]["left_out"] == {"no peaks": 1}


def test_a_one_byte_accent_is_decoded_not_replaced(tmp_path):
    p = tmp_path / "old.msp"
    p.write_bytes(msdial("Café").encode("cp1252"))
    ei.prepare(tmp_path / "cache", None, {"msdial": [p]})
    assert "Café" in (tmp_path / "cache" / "msdial-ei.msp").read_text(encoding="utf-8")


def test_the_download_is_cached_and_a_failed_source_only_warns(tmp_path, capsys):
    calls = []

    def fetch(url, dest, md5=None):
        calls.append(url)
        if url == ei.MONA_URL:
            raise ConnectionError("offline")
        Path(dest).write_text(msdial("a"), encoding="utf-8")
        assert md5 == ei.MSDIAL_MD5
        return "0" * 64
    cache = tmp_path / "cache"
    prov = ei.prepare(cache, fetch)
    assert list(prov) == ["msdial-ei"] and "::warning::mona-ei not built" in capsys.readouterr().out
    assert not (cache / "complete-ei").exists()                # not cached: the next build asks MoNA again
    assert ei.prepare(cache, fetch) == prov and len(calls) == 4
    ok = lambda url, dest, md5=None: (Path(dest).write_text(mona("b"), encoding="utf-8"), "0" * 64)[1]    # noqa: E731
    prov = ei.prepare(cache, lambda u, d, m=None: ok(u, d, m) if u == ei.MONA_URL else fetch(u, d, m))
    assert set(prov) == {"msdial-ei", "mona-ei"} and (cache / "complete-ei").read_text().strip() == ei.pin()
    again = len(calls)
    assert ei.prepare(cache, fetch) == prov and len(calls) == again
    assert json.loads((cache / "provenance-ei.json").read_text()) == prov


def test_a_checksum_that_does_not_match_stops_only_that_source(tmp_path, capsys):
    def fetch(url, dest, md5=None):
        raise SystemExit(f"{dest}: MD5 differs")
    assert ei.prepare(tmp_path / "cache", fetch) == {} and capsys.readouterr().out.count("::warning::") == 2


def test_a_record_after_another_without_a_blank_line_is_judged_on_its_own_licence(tmp_path):
    text = msdial("first").rstrip("\n") + "\n" + msdial("second", lic="CC BY-NC 4.0") + msdial("third", lic="CC0")
    prov, cache = run(tmp_path, "msdial", text.replace("\n\nNAME", "\nNAME"))
    out = (cache / "msdial-ei.msp").read_text(encoding="utf-8")
    assert prov["msdial-ei"]["records"] == 2 and "NAME: second" not in out and "NAME: third" in out


def test_a_licence_must_be_a_clear_grant_not_a_mention(tmp_path):
    for bad in ("Not public domain", "no CC0 here", "see public domain note", "Zero licence", "CC BY-SA excluded"):
        assert not ei.affirmative(bad), bad
    for good in ("CC0", "CC0 1.0 Universal", "CC BY 4.0", "CC-BY-SA-4.0", "CC BY-SA 4.0 (Kazusa)", "Public domain", "Creative Commons Attribution 4.0"):
        assert ei.affirmative(good), good
    text = msdial("a", lic="Not public domain") + msdial("b", lic="CC BY-SA 4.0")
    prov, _ = run(tmp_path, "msdial", text)
    assert prov["msdial-ei"]["records"] == 1 and prov["msdial-ei"]["left_out"] == {"licence not a clear grant": 1}


def test_the_polarity_is_read_as_the_engine_reads_it(tmp_path):
    def rec(name, mode="", extra=""):
        return f"Name: {name}\n{mode}{extra}Retention_index: 900\nComments: \"license=CC0\"\nNum Peaks: 1\n50 10\n\n"
    text = (rec("explicit", "Ion_mode: P\n") + rec("negative", "Ion-mode: N\n") + rec("adduct", extra="Precursor_type: [M]+\n")
            + rec("negative adduct", extra="Precursor_type: [M-H]-\n") + rec("unknown"))
    prov, cache = run(tmp_path, "mona", text)
    assert prov["mona-ei"]["records"] == 2 and prov["mona-ei"]["left_out"] == {"negative mode": 2, "no polarity": 1}


def test_a_hyphenated_precursor_key_is_a_precursor(tmp_path):
    text = mona("a").replace("Name: a\n", "Name: a\nPrecursor-mz: 500\n")
    assert run(tmp_path, "mona", text)[0]["mona-ei"]["left_out"] == {"has a precursor": 1}


def test_the_licence_line_copies_the_text_the_record_names_with_its_version(tmp_path):
    prov, cache = run(tmp_path, "mona", mona("a"))
    assert "LICENSE: CC BY-SA 4.0\n" in (cache / "mona-ei.msp").read_text(encoding="utf-8")


def test_a_restriction_inside_a_quoted_licence_value_is_not_cut_off(tmp_path):
    text = mona("a", lic='"license=CC BY, non-commercial"') + mona("b", lic='"license=CC BY 4.0 pending review"') + mona("c")
    prov, _ = run(tmp_path, "mona", text)
    p = prov["mona-ei"]
    assert p["records"] == 1 and p["left_out"] == {"licence NC": 1, "licence not a clear grant": 1}
    assert p["unclear"] == {"CC BY 4.0 pending review": 1}


def test_two_licence_fields_that_disagree_keep_the_record_out(tmp_path):
    text = msdial("a", extra="LICENCE: CC0\n", lic="CC BY-NC 4.0") + msdial("b", extra="LICENCE: CC0\n", lic="CC BY-SA 4.0") + msdial("c", extra="LICENCE: CC BY-SA 4.0\n")
    prov, _ = run(tmp_path, "msdial", text)
    assert prov["msdial-ei"]["records"] == 1 and prov["msdial-ei"]["left_out"] == {"licence NC": 1, "licence conflict": 1}


def test_the_retention_index_and_the_ionization_are_read_like_the_engine_reads_them(tmp_path):
    def rec(name, fields):
        return f"Name: {name}\nIon_mode: P\n{fields}Comments: \"license=CC0\"\nNum Peaks: 1\n50 10\n\n"
    text = (rec("ok", "Retention-index: 900\n") + rec("too big", "Retention-index: 25000\n")
            + rec("first alias is zero", "RI: 0\nRetention-index: 900\n")
            + rec("first ionization is ESI", "Ionization: ESI\nIonization-type: EI\n") + rec("EI", "Ionization-type: EI-B\n")
            + rec("EI+", "Ionization: EI+\n"))
    prov, _ = run(tmp_path, "mona", text)
    assert prov["mona-ei"]["records"] == 3 and prov["mona-ei"]["left_out"] == {"not EI": 3}


def test_records_are_split_where_the_engine_splits_them(tmp_path):
    one = "Name: a\nRI: 900\nLICENSE: CC0\nIonmode: P\nNum Peaks: 1\n50 10\nNa_me: b\nRI: 901\nLICENSE: CC BY-NC 4.0\nIonmode: P\nNum Peaks: 1\n50 10\n"
    assert len(list(ei.split_msp(one))) == 2
    prov, cache = run(tmp_path, "msdial", one)
    assert prov["msdial-ei"]["records"] == 1 and "Na_me: b" not in (cache / "msdial-ei.msp").read_text(encoding="utf-8")


def test_a_licence_key_is_read_as_the_engine_reads_it(tmp_path):
    text = (msdial("a", extra="LI_CENSE: CC BY-NC 4.0\n", lic="CC0") + msdial("b", extra="Li-cence: CC BY 4.0\n", lic="CC BY 4.0"))
    prov, _ = run(tmp_path, "msdial", text)
    assert prov["msdial-ei"]["records"] == 1 and prov["msdial-ei"]["left_out"] == {"licence NC": 1}


def test_a_peak_must_have_a_positive_mass_and_a_positive_intensity(tmp_path):
    def rec(name, peaks):
        return f"NAME: {name}\nRETENTIONINDEX: 900\nIONMODE: Positive\nLICENSE: CC0\nNum Peaks: 1\n{peaks}\n\n"
    text = rec("zero", "50 0") + rec("negative", "50 -3") + rec("ok", "50 10") + rec("semicolons", "0 0; 60 7") + rec("comma", "50,5 10,5") + rec("none", "")
    prov, _ = run(tmp_path, "msdial", text)
    assert prov["msdial-ei"]["records"] == 3 and prov["msdial-ei"]["left_out"] == {"no peaks": 3}


def test_a_restriction_in_brackets_is_not_a_credit(tmp_path):
    for bad in ("CC BY 4.0 (not for redistribution)", "CC BY 4.0 (non-commercial use only)", "CC0 (permission needed)"):
        assert not ei.affirmative(bad), bad
    for good in ("CC BY-SA 4.0 (Kazusa)", "CC BY 4.0 (RIKEN, Japan)", "CC0 (https://creativecommons.org/publicdomain/zero/1.0/)"):
        assert ei.affirmative(good), good


def test_the_polarity_follows_the_engine_rule(tmp_path):
    def pol(**kv):
        return ei.polarity({k.lower().replace("_", ""): v for k, v in kv.items()})
    assert pol(Ion_mode="N-", Precursor_type="[M]+") == -1          # the mode field comes first, by its first letter
    assert pol(Ion_adduct="[M]-", Charge="1+") == -1                # the adduct before the charge
    assert pol(Charge="+1") == 1 and pol(Charge="2-") == -1 and pol() == 0
    assert pol(Precursor_type="[M+2H]2+") == 1 and pol(Precursor_type="M+H") == 0


def test_a_licence_in_a_peak_annotation_is_not_a_declaration(tmp_path):
    rec = "Name: a\nRI: 900\nIon_mode: P\nNum Peaks: 1\n50 10 \"license=CC0\"\n\n"
    prov, _ = run(tmp_path, "msdial", rec)
    assert prov["msdial-ei"]["records"] == 0 and prov["msdial-ei"]["left_out"] == {"licence none": 1}


def test_a_byte_order_mark_and_a_decimal_comma_precursor_are_read_like_the_engine(tmp_path):
    text = msdial("a") + "﻿NAME: b\nRETENTIONINDEX: 900\nIONMODE: Positive\nLICENSE: CC BY-NC 4.0\nNum Peaks: 1\n50 10\n"
    assert len(list(ei.split_msp(text.replace("\n\n﻿", "\n﻿")))) == 2
    prov, _ = run(tmp_path, "msdial", msdial("c", extra="PRECURSORMZ: 250,1\n"))
    assert prov["msdial-ei"]["records"] == 0 and prov["msdial-ei"]["left_out"] == {"has a precursor": 1}


def lc(name, lic='"license=CC BY 4.0"', prec="PrecursorMZ: 250.1\n", mode="Ion_mode: P\n", ion="", peaks=PEAKS):
    return f"Name: {name}\n{prec}{mode}{ion}Comments: \"x\" {lic}\n{peaks}\n"


def test_only_free_lc_records_with_a_precursor_are_kept_for_mona_lc(tmp_path):
    text = (lc("free") + lc("neg", mode="Ion_mode: N\n") + lc("nc", lic='"license=CC BY-NC"') + lc("none", lic="")
            + lc("gc", prec="") + lc("ei", ion="Ionization: EI\n") + lc("nopol", mode="") + lc("nopeaks", peaks="Num Peaks: 0\n"))
    p = tmp_path / "lc.msp"
    p.write_text(text, encoding="utf-8")
    prov = ei.prepare_lc(tmp_path / "cache", None, [p])["mona-lc"]
    assert prov["records"] == 2 and prov["licences"] == {"CC BY": 2}
    assert prov["left_out"] == {"licence NC": 1, "licence none": 1, "no precursor": 1, "EI": 1, "no polarity": 1, "no peaks": 1}
    out = (tmp_path / "cache" / "mona-lc.msp").read_text(encoding="utf-8")
    assert "Name: free" in out and "Name: neg" in out and "Name: nc" not in out and out.count("LICENSE: CC BY 4.0") == 2


def test_the_lc_cache_is_separate_from_the_gc_one_and_a_failed_download_only_warns(tmp_path, capsys):
    cache = tmp_path / "cache"

    def bad(url, dest, md5=None):
        raise ConnectionError("down")

    assert ei.prepare_lc(cache, bad) == {} and "mona-lc not built" in capsys.readouterr().out
    assert not (cache / "complete-lc").exists() and not (cache / "complete-ei").exists()
