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
# What every command page repeats (table headings, exit codes, the line on --json): it matches every query the same way, so it stays out of the index.
REPEATED = re.compile(r"Every command also has --json and --help; the overview lists the families\.\s*|Argument Kind Required |Flag Type Meaning |--out path output file |Exit codes: \d+ \([^)]*\)(?:, \d+ \([^)]*\))*\.\s*")


def clip(text: str, page: str) -> str:
    """The body of an entry: whole for a written page, without the repeated parts and cut at a word for a generated command page."""
    if not page.startswith("cli/ref-"):
        return text
    text = REPEATED.sub("", text).strip()
    if len(text) <= GENERATED_BODY:
        return text
    return text[:GENERATED_BODY].rsplit(" ", 1)[0] + "…"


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


HEAD = "window.MZ_DOCS="


def data_js(entries: list[list[str]]) -> str:
    """The script. A page has many entries: only its first one carries the URL and the title, the others leave them empty."""
    rows, page = [], None
    for url, *rest in entries:
        rows.append(["", rest[0], "", *rest[2:]] if url == page else [url, *rest])
        page = url
    return HEAD + json.dumps(rows, ensure_ascii=False, separators=(",", ":")) + ";\n"


def read_js(data: str) -> list[list[str]]:
    """The entries of a script written by data_js, whole again (docs/manual/search.js does the same in the browser)."""
    rows = json.loads(data.removeprefix(HEAD).rstrip(";\n"))
    for prev, row in zip(rows, rows[1:]):
        if not row[0]:
            row[0], row[2] = prev[0], prev[2]
    return rows
