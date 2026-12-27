"""llms.txt (the summary for AI assistants, llmstxt.org layout) comes from CITATION.cff, links only files that exist, and reaches the site root."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import build_site  # noqa: E402
import llms_txt  # noqa: E402


def test_the_layout_has_a_title_a_summary_and_links_to_files_that_exist():
    lines = llms_txt.render().splitlines()
    assert lines[0] == "# mzLab" and lines[2].startswith("> ")
    for _name, path, _note in llms_txt.LINKS:
        assert (ROOT / path).is_file(), path
    assert len(re.findall(r"\]\(https://github\.com/mzCommons/mzlab/blob/main/", llms_txt.render())) == len(llms_txt.LINKS)


def test_the_site_root_gets_the_licences_and_the_summary(tmp_path):
    build_site.root_files(tmp_path)
    assert sorted(p.name for p in tmp_path.iterdir()) == ["LEGAL.md", "LICENSE", "THIRD-PARTY-LICENSES.md", "THIRD-PARTY-NOTICES.txt", "llms.txt"]
    assert (tmp_path / "llms.txt").read_text(encoding="utf-8") == llms_txt.render()
