"""The calculations of the search box (crates/mzlab-core/src/search_box/{calc,convert,series}.rs): every key the engine can send has its text in
lang/en/palette.js, and the page knows the verbs and the list the engine asks for. The numbers are tested in Rust (calc_tests.rs, parity_search.rs)."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BOX = ROOT / "crates" / "mzlab-core" / "src" / "search_box"
LANG = (ROOT / "mzlab" / "web" / "lang" / "en" / "palette.js").read_text(encoding="utf-8")
PAGE = (ROOT / "mzlab" / "web" / "ricerca.js").read_text(encoding="utf-8")


def engine_keys():
    keys = set()
    for name in ("calc.rs", "convert.rs", "series.rs"):
        keys |= set(re.findall(r'"(pal\.(?:calc|res\.calc|k\.calc)[A-Za-z_.]*)"', (BOX / name).read_text(encoding="utf-8")))
    return keys


def test_every_key_of_the_engine_has_its_text():
    keys = engine_keys()
    assert len(keys) > 25
    missing = sorted(k for k in keys if f'"{k}":' not in LANG)
    assert not missing, missing


def test_the_conversion_rule_keys_built_in_rust_exist():
    # convert.rs builds «pal.calc.conv.» + m|r + «», w, t or k
    for suffix in ("r", "rw", "rt", "rk", "m", "mw", "mt", "mk"):
        assert f'"pal.calc.conv.{suffix}":' in LANG, suffix


def test_the_page_runs_the_copy_verb_and_asks_for_the_catalogue():
    assert 'act.verb === "copy"' in PAGE
    assert 'n === "catalogue"' in PAGE
    assert "calc:" in PAGE and "pal.k.calc" in LANG


def test_the_series_xic_passes_its_members_to_the_xic_window():
    assert "mzs: a.mzs" in PAGE
    rs = (BOX / "series.rs").read_text(encoding="utf-8")
    assert "MAX_TRACES: usize = 10" in rs
    js = (ROOT / "mzlab" / "web" / "pannelli.js").read_text(encoding="utf-8")
    assert "XIC_MAXROWS = 10" in js


def test_the_kmd_row_opens_the_statistics_tab_on_the_unit_typed():
    kmd = (ROOT / "mzlab/web/kmd.js").read_text(encoding="utf-8")
    rs = (BOX / "series.rs").read_text(encoding="utf-8")
    assert "KMD.setUnit(a.unit)" in PAGE
    assert "KMD.setPin" in PAGE and "_kmdOpen" in PAGE
    assert "setUnit: id =>" in kmd and "setPin" in kmd and "_kmdOpen" in kmd
    assert '\\"unit\\"' in rs and '\\"mz\\"' in rs and '\\"km\\"' in rs and '\\"kmd\\"' in rs

