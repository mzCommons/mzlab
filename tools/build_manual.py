"""Builds the user documentation (docs/manual/, Markdown) into a static site: one HTML page per source page, plus a search box (docs/manual/search.js over search-data.js) with no network use.

    python3 tools/build_manual.py --out site/docs     # what .github/workflows/pages.yml runs: published at https://mzcommons.github.io/mzlab/docs/
    python3 tools/build_manual.py --check             # only the checks, nothing written (exit 1 with the list of problems)

docs/manual/SUMMARY.md gives the order and the sections of the sidebar; every page in it must exist and every page must be in it.
The checks: links between pages and their #anchors, images present, and the words the public documentation never uses (WORDS).
Screenshots in docs/manual/img/ come from tools/manual_shots.py, never drawn by hand. The look follows the site's Slate theme.
"""
from __future__ import annotations

import argparse
import html
import re
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import manual_coverage  # noqa: E402
import manual_md  # noqa: E402
import manual_search  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "docs" / "manual"
SUMMARY = "mzLab is free, open-source software for LC-MS and GC-MS data. It opens mzML and vendor raw files in the browser, a desktop app or the command line, and your files stay on your computer."      # the one-line summary of the site, the docs and llms.txt (tests/test_ai_findable.py)
SITE = "https://mzcommons.github.io/mzlab/"
REPO = "https://github.com/mzCommons/mzlab"
# Never in the public documentation: the old name of the Flow view, refused or private names, comparisons with other software.
WORDS = [
    (re.compile(r"\bmz ?flow\b", re.I), "the view is called Flow in the program: write Flow"),
    (re.compile(r"signpath", re.I), "no SignPath"),
    (re.compile(r"\bunito\b|universit[yà] (of|di) tori?n", re.I), "no university name"),
    (re.compile(r"\bbetter than\b|\bfaster than\b|\bbest\b.*\bsoftware\b", re.I), "no comparison with other software"),
]
CSP = ("default-src 'none'; style-src 'self'; img-src 'self' data:; script-src 'self'; base-uri 'none'; "
       "form-action 'none'")


def summary() -> list[tuple[str, list[tuple[str, str]]]]:
    """SUMMARY.md: `## Section` lines, each followed by `- [Title](path.md)` lines."""
    sections: list[tuple[str, list[tuple[str, str]]]] = []
    for line in (SRC / "SUMMARY.md").read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            sections.append((line[3:].strip(), []))
        m = re.match(r"^- \[([^\]]+)\]\(([^)]+\.md)\)$", line.strip())
        if m and sections:
            sections[-1][1].append((m.group(1), m.group(2)))
    return sections


def rel(from_page: str, to: str) -> str:
    """Relative URL from one output page to a path of the docs site (both relative to its root)."""
    depth = from_page.count("/")
    return "../" * depth + to


def sidebar(page: str, sections) -> str:
    out = []
    for name, pages in sections:
        items = "".join(
            f'<li><a href="{rel(page, p[:-3] + ".html")}"{" aria-current=page" if p == page else ""}>{html.escape(t)}</a></li>'
            for t, p in pages)
        out.append(f"<h2>{html.escape(name)}</h2><ul>{items}</ul>")
    return "".join(out)


def toc(heads) -> str:
    rows = [f'<li class="l{lv}"><a href="#{hid}">{manual_md.inline(t, [])}</a></li>' for lv, hid, t in heads if lv in (2, 3)]
    return f'<nav class="toc" aria-label="On this page"><h2>On this page</h2><ul>{"".join(rows)}</ul></nav>' if len(rows) > 1 else ""


def describe(text: str) -> str:
    """The search-result line of a page: its first plain paragraphs as text, about 80-160 characters, cut at a word."""
    out = ""
    for block in re.split(r"\n\s*\n", text):
        b = block.strip()
        if not b or b[0] in "#|`-*>!<" or b[0].isdigit():
            continue
        b = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", b)
        out = (out + " " + re.sub(r"\s+", " ", re.sub(r"[`*_]", "", b))).strip()
        if len(out) >= 80:
            break
    if len(out) > 160:
        out = out[:157].rsplit(" ", 1)[0].rstrip(",;:") + "…"
    return out or SUMMARY


def canonical(page: str) -> str:
    return SITE + "docs/" + ("" if page == "index.md" else page[:-3] + ".html")


def page_html(page: str, title: str, body: str, heads, sections, order: list[tuple[str, str]], desc: str = SUMMARY) -> str:
    idx = [p for _, p in order].index(page)
    prev = order[idx - 1] if idx > 0 else None
    nxt = order[idx + 1] if idx + 1 < len(order) else None
    pn = ""
    if prev:
        pn += f'<a class="prev" href="{rel(page, prev[1][:-3] + ".html")}"><small>Previous</small>{html.escape(prev[0])}</a>'
    if nxt:
        pn += f'<a class="next" href="{rel(page, nxt[1][:-3] + ".html")}"><small>Next</small>{html.escape(nxt[0])}</a>'
    head_title = "mzLab documentation" if page == "index.md" else f"{title} · mzLab documentation"
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="description" content="{html.escape(desc)}">
<link rel="canonical" href="{canonical(page)}">
<meta http-equiv="Content-Security-Policy" content="{CSP}">
<title>{html.escape(head_title)}</title>
<script src="{rel(page, 'framed.js')}" data-root="{rel(page, '')}"></script>
<link rel="stylesheet" href="{rel(page, 'manual.css')}">
<link rel="icon" href="{rel(page, '../static/app-icon.svg')}">
<script src="{rel(page, 'search-data.js')}" defer></script>
<script src="{rel(page, 'search.js')}" data-root="{rel(page, '')}" defer></script>
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
<header class="top"><a class="brand" href="{rel(page, 'index.html')}">mzLab <span>documentation</span></a>
<a class="contents" href="#contents">Contents</a><span class="sp"></span><a href="{SITE}about/">Home</a><a href="{SITE}download/">Download</a><a href="{SITE}community/">Community</a><a class="open" href="{SITE}">Open mzLab</a><a href="{REPO}" rel="noopener">Source code</a></header>
<div class="wrap">
<main id="main">
{body}
<nav class="pn" aria-label="Previous and next page">{pn}</nav>
<footer><a href="{REPO}/blob/main/docs/manual/{page}" rel="noopener">Edit this page</a> · mzLab is free software under the MIT license.</footer>
</main>
<nav class="side" id="contents" aria-label="Documentation">{sidebar(page, sections)}</nav>
{toc(heads)}
</div>
</body>
</html>
"""


def check_words(page: str, text: str) -> list[str]:
    bad = []
    for n, line in enumerate(text.splitlines(), 1):
        for rx, why in WORDS:
            if rx.search(line):
                bad.append(f"{page}:{n}: {why}: {line.strip()[:80]}")
    return bad


def check_links(page: str, links: list[str], anchors: dict[str, set[str]]) -> list[str]:
    bad = []
    base = Path(page).parent
    for url in links:
        if re.match(r"^[a-z]+:", url):
            continue
        path, _, frag = url.partition("#")
        target = page if not path else (base / path).as_posix()
        target = str(Path(target)).replace("\\", "/")
        parts: list[str] = []
        for part in target.split("/"):
            if part == "..":
                if parts:
                    parts.pop()
            elif part != ".":
                parts.append(part)
        target = "/".join(parts)
        if target.endswith(".md"):
            if target not in anchors:
                bad.append(f"{page}: link to a missing page: {url}")
            elif frag and frag not in anchors[target]:
                bad.append(f"{page}: link to a missing anchor: {url}")
        elif not (SRC / target).is_file():
            bad.append(f"{page}: missing file: {url}")
    return bad


def build(out: Path | None) -> list[str]:
    """Renders every page; writes them under `out` when given. Returns the problems found (empty = all good)."""
    sections = summary()
    order = [(t, p) for _, pages in sections for t, p in pages]
    listed = {p for _, p in order}
    sources = {p.relative_to(SRC).as_posix() for p in SRC.rglob("*.md") if p.name != "SUMMARY.md"}
    problems = [f"{p}: not in SUMMARY.md" for p in sorted(sources - listed)]
    problems += [f"SUMMARY.md: missing page {p}" for p in sorted(listed - sources)]
    if len(listed) != len(order):
        problems.append("SUMMARY.md: a page is listed twice")
    rendered = {}
    for p in sorted(sources & listed):
        text = (SRC / p).read_text(encoding="utf-8")
        title, body, heads, links = manual_md.render(text)
        if not title:
            problems.append(f"{p}: no '# Title' line")
        problems += check_words(p, text)
        rendered[p] = (title, body, heads, links)
    anchors = {p: {h[1] for h in r[2]} for p, r in rendered.items()}
    for p, (_, _, _, links) in rendered.items():
        problems += check_links(p, links, anchors)
    problems += [f"command '{n}' (cmd.{i}.name) is named on no page" for i, n in manual_coverage.gaps(manual_coverage.pages_text())]
    if out is None or problems:
        return problems
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    for name in ("manual.css", "framed.js", "search.js"):
        shutil.copyfile(SRC / name, out / name)
    entries = [e for p in sorted(rendered) for e in manual_search.sections(p, (SRC / p).read_text(encoding="utf-8"))]
    (out / "search-data.js").write_text(manual_search.data_js(entries), encoding="utf-8")
    if (SRC / "img").is_dir():
        shutil.copytree(SRC / "img", out / "img")
    for p, (title, body, heads, _) in rendered.items():
        dest = out / (p[:-3] + ".html")
        dest.parent.mkdir(parents=True, exist_ok=True)
        desc = SUMMARY if p == "index.md" else describe((SRC / p).read_text(encoding="utf-8"))
        dest.write_text(page_html(p, title, body, heads, sections, [o for o in order if o[1] in rendered], desc), encoding="utf-8")
    return []


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", type=Path, help="output folder (e.g. site/docs)")
    ap.add_argument("--check", action="store_true", help="only check the sources, write nothing")
    a = ap.parse_args()
    if not a.check and a.out is None:
        ap.error("give --out DIR or --check")
    problems = build(None if a.check else a.out)
    for line in problems:
        print(line, file=sys.stderr)
    if problems:
        print(f"{len(problems)} problem(s) in docs/manual/", file=sys.stderr)
        return 1
    print("docs/manual: ok" if a.check else f"documentation written to {a.out}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
