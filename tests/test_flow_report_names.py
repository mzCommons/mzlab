"""The Flow page offers the reports of the engine's registry, and the files that draw them exist."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PAGE = (ROOT / "flow/lazy/flow-button-reports.js").read_text(encoding="utf-8")


def registry():
    source = (ROOT / "crates/mzlab-feat/src/flow_reports/mod.rs").read_text(encoding="utf-8")
    return re.findall(r"^    (\w+) => &\[", source.split("\nreports! {", 1)[1].split("\n}", 1)[0], re.M)


def test_the_page_offers_every_report_of_the_engine():
    names = re.search(r"const names = \[(.*?)\];", PAGE)[1]
    assert sorted(re.findall(r'"(\w+)"', names)) == sorted(registry())


def test_every_view_draws_a_report_and_its_file_exists():
    files = dict(re.findall(r'(\w+) = "(flow-report-[\w-]+\.js)"', PAGE))
    views = dict(re.findall(r"(\w+): (\w+)", re.search(r"const VIEWS = .*?\(\{(.*?)\}\);", PAGE)[1]))
    assert views and set(views) <= set(registry())
    for report, file in views.items():
        source = (ROOT / "flow/lazy" / files[file]).read_text(encoding="utf-8")
        assert re.search(rf"U\.reportViews(\.{report} =|\b.*\b{report}\b.*\}}\);)", source), report
