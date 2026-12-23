"""The search index of the user documentation: every page cut at its headings, as plain text, written as one small script file.

build_manual.py writes `search-data.js` (`window.MZ_DOCS=[...]`) beside the pages; docs/manual/search.js filters it in the browser.
Each entry is [page URL from the docs root, heading id, page title, heading text, plain text of the section]. No request, no library.
"""
from __future__ import annotations

import json
import re

import manual_md

MARKS = [
    (re.compile(r"!\[[^\]]*\]\([^)]*\)"), ""),        # images: the caption is not text of the page
    (re.compile(r"\[([^\]]+)\]\([^)]*\)"), r"\1"),   # links keep their label
    (re.compile(r"[`*]"), ""),
    (re.compile(r"^[>|\-]+\s*|^\d+\.\s+", re.M), ""),  # note, table and list markers at the line start
    (re.compile(r"\|"), " "),
    (re.compile(r"^\s*:?-{3,}[\s:|-]*$", re.M), ""),  # the dashes row of a table
    (re.compile(r"\s+"), " "),
]


def plain(text: str) -> str:
    for rx, to in MARKS:
        text = rx.sub(to, text)
    return text.strip()


# The generated command pages (cli/ref-*.md) are most of the index; their entries keep the heading and the first words of the text.
GENERATED_BODY = 150
# A section of a written page keeps this much text. The pages themselves hold everything; the index is one file every reader of the manual downloads,
# and its limit (tests/test_manual.py) is a size the manual must stay under as it grows. Only the longest sections of all are cut.
WRITTEN_BODY = 700
# What every command page repeats (table headings, exit codes, the line on --json): it matches every query the same way, so it stays out of the index.
REPEATED = re.compile(r"Every command also has --json and --help; the overview lists the families\.\s*|Argument Kind Required |Flag Type Meaning |--out path output file |Exit codes: \d+ \([^)]*\)(?:, \d+ \([^)]*\))*\.\s*")


def clip(text: str, page: str) -> str:
    """The body of an entry, cut at a word: at WRITTEN_BODY for a written page, and shorter for a generated command page, without the parts every one of them repeats."""
    cap = WRITTEN_BODY
    if page.startswith("cli/ref-"):
        text, cap = REPEATED.sub("", text).strip(), GENERATED_BODY
    if len(text) <= cap:
        return text
    return text[:cap].rsplit(" ", 1)[0] + "…"


def sections(page: str, source: str) -> list[list[str]]:
    """The entries of one page. Heading ids come from manual_md.render, so a result link always lands on a real anchor."""
    title, _, heads, _ = manual_md.render(source)
    url = page[:-3] + ".html"
    ids = iter(h[1] for h in heads)
    out: list[list[str]] = [[url, "", title, title, []]]  # type: ignore[list-item]
    fence, first = False, True
    for line in source.replace("\r\n", "\n").split("\n"):
        s = line.strip()
        if s.startswith("```"):
            fence = not fence
            continue
        m = None if fence else manual_md.HEADING.match(s)
        if m and len(m.group(1)) == 1 and first:
            first = False
            continue
        if m:
            out.append([url, next(ids), title, plain(m.group(2)), []])  # type: ignore[list-item]
            continue
        out[-1][4].append(line)  # type: ignore[union-attr]
    return [[u, i, t, h, clip(plain("\n".join(body)), page)] for u, i, t, h, body in out if h or body]


def data_js(entries: list[list[str]]) -> str:
    return "window.MZ_DOCS=" + json.dumps(entries, ensure_ascii=False, separators=(",", ":")) + ";\n"
