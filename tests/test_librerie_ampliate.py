"""Optional MS2 profiles must never alter the default source list."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import librerie_ampliate as expanded  # noqa: E402
import librerie_extra as extra  # noqa: E402


def test_replicates_and_energy_groups_have_distinct_ids_and_polarities(tmp_path):
    src = tmp_path / "collection_pos_ms2.mgf"
    src.write_text("".join(f"BEGIN IONS\nPEPMASS=110\nSPECTYPE={t}\n50 60\nEND IONS\n" for t in expanded.TYPES), encoding="utf-8")
    meta = extra.prepare(tmp_path / "filtered", {"msnlib": [src]}, expanded=True)
    inputs = [(src, 30)]
    parts = [{"source": "GNPS", "attribution": extra.GNPS_ATTRIBUTION}]
    plans = list(expanded.profiles("pos", inputs, parts, tmp_path / "filtered", meta["packages"]))
    assert [plan[2] for plan in plans] == ["expanded", "single", "best", "same", "pseudo"]
    assert len({plan[0] for plan in plans}) == 5
    assert plans[0][3] == [(src, None)] and inputs == [(src, 30)]
    assert "repeats merged" not in plans[0][4][0]["attribution"]
    assert parts[0]["attribution"] == extra.GNPS_ATTRIBUTION
    for name, _, tag, files, people in plans[1:]:
        assert name.endswith("-pos") and people[0]["records"] == 1
        text = files[0][0].read_text(encoding="utf-8")
        assert text.count("BEGIN IONS") == 1 and "LICENSE=CC-BY-4.0" in text
        assert ("PSEUDO" in text) == (tag == "pseudo")
    assert not list(expanded.profiles("neg", [], [], tmp_path, meta["packages"]))
    assert not list(expanded.profiles("ei", inputs, parts, tmp_path, meta["packages"]))
