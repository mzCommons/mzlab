"""One concept DOI everywhere: the files that print or declare the citation give the DOI of CITATION.cff, so a new DOI
cannot reach one file and miss another (tools/versione.py does the same for the version number)."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# every file that names the concept DOI for people or for metadata harvesters
FILES = ("README.md", "codemeta.json", "llms.txt", "DOWNLOAD.md", "docs/manual/about/cite.md", "docs/biotools.json",
         "crates/mzlab-core/src/cite.rs", "crates/mzlab-cli/src/citation.rs", "mzlab/web/help-about.js")
DOI = re.compile(r"10\.5281/zenodo\.(\d+)")


def concept() -> str:
    m = re.search(r'^doi:\s*"?(10\.5281/zenodo\.\d+)"?', (ROOT / "CITATION.cff").read_text(encoding="utf-8"), re.M)
    assert m, "CITATION.cff has no doi"
    return m.group(1)


def test_every_citing_file_gives_the_concept_doi_of_citation_cff():
    want = concept()
    missing = [f for f in FILES if want not in (ROOT / f).read_text(encoding="utf-8")]
    assert not missing, f"{want} (CITATION.cff) is not in: {missing}"


def test_no_other_zenodo_doi_is_given_as_the_citation():
    # the DOI of one version may appear only where it is said to be one version; elsewhere only the concept DOI
    want = concept().rsplit(".", 1)[1]
    for f in FILES:
        text = (ROOT / f).read_text(encoding="utf-8")
        others = {d for d in DOI.findall(text) if d != want}
        for d in others:
            line = next(ln for ln in text.splitlines() if f"zenodo.{d}" in ln)
            assert "version" in line.lower() or "cc by" in line.lower(), f"{f}: zenodo.{d} looks like a citation DOI: {line.strip()[:160]}"
