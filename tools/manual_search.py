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
_ESC = "~"
_ALPH = "".join(chr(c) for c in range(32, 127) if chr(c) not in ('"', "\\", _ESC))
_BASE = len(_ALPH)
_IDX = {c: i for i, c in enumerate(_ALPH)}
_MAX_DIST = _BASE * _BASE
_MAX_LEN = _BASE + 3


def _lz_encode(text: str) -> str:
    """Lossless character-level LZ77 using printable ASCII except quote, backslash and `~`."""
    out: list[str] = []
    table: dict[str, list[int]] = {}
    i, n = 0, len(text)

    def index(pos: int) -> None:
        if pos + 4 <= n:
            lst = table.setdefault(text[pos : pos + 4], [])
            lst.append(pos)
            if len(lst) > 32:
                del lst[:-32]

    while i < n:
        best_len, best_dist = 0, 0
        if i + 5 <= n:
            cands = table.get(text[i : i + 4])
            if cands:
                lim = min(_MAX_LEN, n - i)
                for pos in reversed(cands):
                    dist = i - pos
                    if dist > _MAX_DIST:
                        break
                    length = 4
                    while length < lim and text[pos + length] == text[i + length]:
                        length += 1
                    if length > best_len:
                        best_len, best_dist = length, dist
                        if length == lim:
                            break
        if best_len >= 5:
            d0 = best_dist - 1
            out.append(_ESC + _ALPH[d0 // _BASE] + _ALPH[d0 % _BASE] + _ALPH[best_len - 4])
            for k in range(i, i + best_len):
                index(k)
            i += best_len
        else:
            ch = text[i]
            out.append(_ESC + _ESC if ch == _ESC else ch)
            index(i)
            i += 1
    return "".join(out)


def _lz_decode(encoded: str) -> str:
    """Inverse of `_lz_encode`, mirroring `docs/manual/search.js`."""
    out: list[str] = []
    i, n = 0, len(encoded)
    while i < n:
        ch = encoded[i]
        if ch != _ESC:
            out.append(ch)
            i += 1
        elif i + 1 < n and encoded[i + 1] == _ESC:
            out.append(_ESC)
            i += 2
        elif i + 3 < n:
            dist = _IDX[encoded[i + 1]] * _BASE + _IDX[encoded[i + 2]] + 1
            length = _IDX[encoded[i + 3]] + 4
            for _ in range(length):
                out.append(out[-dist])
            i += 4
        else:
            raise ValueError("truncated LZ77 token in manual search index")
    return "".join(out)


def data_js(entries: list[list[str]]) -> str:
    """The script. A page's URL and title are written once, then the JSON array is LZ77-packed into `window.MZ_DOCS=["..."]`."""
    rows, page = [], None
    for url, *rest in entries:
        rows.append(["", rest[0], "", *rest[2:]] if url == page else [url, *rest])
        page = url
    payload = json.dumps(rows, ensure_ascii=False, separators=(",", ":"))
    return HEAD + "[" + json.dumps(_lz_encode(payload), ensure_ascii=False) + "];\n"


def read_js(data: str) -> list[list[str]]:
    """The entries of a script written by data_js (or a legacy plain-array file), whole again."""
    raw = json.loads(data.removeprefix(HEAD).rstrip(";\n"))
    rows = json.loads(_lz_decode(raw[0])) if raw and isinstance(raw[0], str) else raw
    for prev, row in zip(rows, rows[1:]):
        if not row[0]:
            row[0], row[2] = prev[0], prev[2]
    return rows
