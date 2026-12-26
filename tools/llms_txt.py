"""The text of llms.txt (the llmstxt.org layout) from CITATION.cff, so the summary cannot drift from the citation file.
build_site.py writes it in the site root; `python3 tools/llms_txt.py` prints it."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BLOB = "https://github.com/mzCommons/mzlab/blob/main/"
LINKS = [
    ("README", "README.md", "What mzLab does, how to open it, and what each tab is for."),
    ("Reader coverage", "docs/reader-coverage.md", "Which vendor and open formats it reads, and how well each is tested."),
    ("Use with Claude", "docs/use-with-claude.md", "Running mzLab from an AI assistant."),
    ("Command line for agents", "docs/agenti/cli-agenti.md", "The `mzlab-cli` commands, JSON output and exit codes."),
    ("Citation", "CITATION.cff", "How to cite mzLab, with the DOI."),
]


def field(text: str, key: str) -> str:
    m = re.search(rf'^{key}:\s*"(.*)"', text, re.M)
    if not m:
        raise SystemExit(f"CITATION.cff has no {key}")
    return m.group(1)


def render() -> str:
    cff = (ROOT / "CITATION.cff").read_text(encoding="utf-8")
    abstract = field(cff, "abstract")
    first_two = " ".join(re.split(r"(?<=\.)\s+", abstract)[:2])
    doi, url = field(cff, "doi"), field(cff, "url")
    lines = ["# mzLab", "", f"> {first_two}", "", f"Web app: {url}", f"Website, download and community pages: {url}about/", ""]
    lines += ["## Documents", ""] + [f"- [{name}]({BLOB}{path}): {note}" for name, path, note in LINKS]
    lines += ["", "## Cite", "", f"Concept DOI (all versions): https://doi.org/{doi}", ""]
    return "\n".join(lines)


if __name__ == "__main__":
    print(render(), end="")
