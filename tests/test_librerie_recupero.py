"""MassBank records completed for the expanded packages (tools/librerie_recupero.py, #6251). Every record here is invented."""
import sys
import zipfile
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import librerie_pacchetti as lp  # noqa: E402
import librerie_recupero as rec  # noqa: E402
from test_librerie_pacchetti import go, zip_path  # noqa: E402, F401


def record(acc="1", *, lic="CC BY", inst="LC-ESI-QTOF", ion=None, mz=None, adduct="[M+H]+", mode="POSITIVE", ms="MS2", mass="300.1000", peak="120.05"):
    lines = [f"ACCESSION: {acc}", "RECORD_TITLE: x", "AUTHORS: A B", f"LICENSE: {lic}", f"CH$NAME: n{acc}", f"CH$EXACT_MASS: {mass}",
             f"AC$INSTRUMENT_TYPE: {inst}", f"AC$MASS_SPECTROMETRY: MS_TYPE {ms}", f"AC$MASS_SPECTROMETRY: ION_MODE {mode}"]
    lines += [f"AC$MASS_SPECTROMETRY: IONIZATION {ion}"] if ion else []
    lines += [f"MS$FOCUSED_ION: PRECURSOR_M/Z {mz}"] if mz else []
    return "\n".join([*lines, f"MS$FOCUSED_ION: PRECURSOR_TYPE {adduct}", "PK$NUM_PEAK: 2", "PK$PEAK: m/z int. rel.int.", "  80.05 30 300", f"  {peak} 100 999", "//", ""])


def test_a_record_without_an_ionisation_line_is_completed_from_its_instrument():
    text = record(mz="301.1073")
    assert lp.keep(text) is None
    pol, full = rec.recovered(text)
    assert pol == "pos" and lp.keep(full) == ("pos", "CC BY") and full.count("IONIZATION ESI") == 1
    assert rec.recovered(record(mz="299.0927", adduct="[M-H]-", mode="NEGATIVE"))[0] == "neg"


@pytest.mark.parametrize("adduct,mode,mz", [("[M+H]+", "POSITIVE", "301.10728"), ("[M+Na]+", "POSITIVE", "323.08922"), ("[M+NH4]+", "POSITIVE", "318.13383"),
                                            ("[M-H]-", "NEGATIVE", "299.09272"), ("[M+HCOO]-", "NEGATIVE", "345.09820")])
def test_a_missing_precursor_is_calculated_from_mass_and_adduct(adduct, mode, mz):
    for given in (None, "N/A"):
        _pol, full = rec.recovered(record(ion="ESI", mz=given, adduct=adduct, mode=mode))
        assert full.count("PRECURSOR_M/Z") == 1 and f"PRECURSOR_M/Z {mz}\n" in full


@pytest.mark.parametrize("change", [
    {"ion": "ESI", "mz": "301.1073"},                                                  # complete: a default record already
    {"mz": "301.1073", "lic": "CC BY-NC"}, {"mz": "301.1073", "lic": "none"},           # never a record that may not be redistributed
    {"mz": "301.1073", "inst": "LC-APCI-QTOF"}, {"mz": "301.1073", "ion": "APCI"},      # not ESI, and a stated ionisation is never overruled
    {"mz": "301.1073", "ms": "MS3"}, {"mz": "301.1073", "mode": "UNKNOWN"},
    {"adduct": "[2M+H]+"}, {"mass": "0"}, {"mass": "unknown"},                          # the m/z cannot be told
    {"peak": "310.20"},                                                                # a fragment above the ion: mass or adduct is wrong
])
def test_other_records_stay_out(change):
    assert rec.recovered(record(**change)) is None


def test_a_completed_record_says_what_was_added():
    esi, mz = "ESI from the instrument type", "precursor m/z from the exact mass and the adduct"
    for text, note in ((record(mz="301.1073"), esi), (record(ion="ESI"), mz), (record(), f"{esi}; {mz}")):
        assert f"AUTHORS: A B [completed by mzLab: {note}]\n" in rec.recovered(text)[1]
    assert f"AUTHORS: [completed by mzLab: {mz}]\n" in rec.recovered(record(ion="ESI").replace("AUTHORS: A B\n", ""))[1]


def test_the_packages_hold_the_completed_records_last_and_as_their_own_source(tmp_path, zip_path):     # noqa: F811
    with zipfile.ZipFile(zip_path, "a") as z:
        z.writestr("MassBank-data/Lab/MSBNK-Lab-1.txt", record("MSBNK-Lab-1"))
        z.writestr("MassBank-data/Lab/MSBNK-Lab-2.txt", record("MSBNK-Lab-2", lic="CC BY-NC"))
    cat, _out = go(tmp_path, zip_path)
    pos, neg = (tmp_path / "calls.txt").read_text().splitlines()[:2]
    assert pos.startswith("unito-pos.txt pos.txt recovered-pos.txt |") and "recovered" not in neg
    libs = {x["id"]: x for x in cat["libraries"]}
    assert "calculated from the exact mass" in libs["mzlab-pos"]["attribution"] and "calculated from" not in libs["mzlab-neg"]["attribution"]
