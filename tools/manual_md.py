"""The small Markdown subset of the user documentation (docs/manual/), turned into HTML with the standard library only.

Blocks: headings (# to ####, with an id), paragraphs, `-` and `1.` lists (one level, wrapped lines continue the item), fenced code,
tables, `>` notes, a line holding only an image (a figure with its caption), `---`. Inline: `code`, **bold**, *italic*, [text](url), ![alt](src).
Anything else is plain text, escaped: a page never carries raw HTML, so the only scripts of the documentation are its two search files and its CSP allows no inline code.
"""
from __future__ import annotations

import html
import re

INLINE = re.compile(r"`([^`]+)`|!\[([^\]]*)\]\(([^)\s]+)\)|\[([^\]]+)\]\(([^)\s]+)\)|\*\*(.+?)\*\*|\*(.+?)\*")
HEADING = re.compile(r"^(#{1,4})\s+(.*)$")
ITEM = re.compile(r"^(-|\d+\.)\s+(.*)$")
IMAGE_LINE = re.compile(r"^!\[([^\]]*)\]\(([^)\s]+)\)$")


def slug(text: str) -> str:
    """The id of a heading: lower case words joined by hyphens, the same rule the links between pages use."""
    s = re.sub(r"[^a-z0-9]+", "-", re.sub(r"[`*]", "", text).lower()).strip("-")
    return s or "section"


def href(url: str) -> str:
    """A link to another page is written to its .md source and served as .html; a link that leaves the site is kept as is."""
    if re.match(r"^[a-z]+:", url) or url.startswith("#"):
        return url
    path, _, frag = url.partition("#")
    if path.endswith(".md"):
        path = path[:-3] + ".html"
    return path + ("#" + frag if frag else "")


def inline(text: str, links: list[str]) -> str:
    """Escapes the text and applies the inline marks; every link target is recorded in `links` for the build's link check."""
    out, pos = [], 0
    for m in INLINE.finditer(text):
        out.append(html.escape(text[pos:m.start()], quote=False))
        code, alt, src, label, url, bold, ital = m.groups()
        if code is not None:
            out.append(f"<code>{html.escape(code, quote=False)}</code>")
        elif src is not None:
            links.append(src)
            out.append(f'<img src="{html.escape(src)}" alt="{html.escape(alt)}" loading="lazy">')
        elif url is not None:
            links.append(url)
            ext = re.match(r"^https?:", url) is not None
            rel = ' rel="noopener"' if ext else ""
            out.append(f'<a href="{html.escape(href(url))}"{rel}>{inline(label, links)}</a>')
        elif bold is not None:
            out.append(f"<strong>{inline(bold, links)}</strong>")
        else:
            out.append(f"<em>{inline(ital, links)}</em>")
        pos = m.end()
    out.append(html.escape(text[pos:], quote=False))
    return "".join(out)


def table(rows: list[str], links: list[str]) -> str:
    """A pipe table: the first row is the header, the second (dashes) is skipped."""
    # `\\|` is a bar inside a cell, not the end of it
    cells = [[c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", re.sub(r"(?<!\\)\|$", "", r.strip().removeprefix("|")))] for r in rows]
    head = "".join(f"<th>{inline(c, links)}</th>" for c in cells[0])
    body = "".join("<tr>" + "".join(f"<td>{inline(c, links)}</td>" for c in r) + "</tr>" for r in cells[2:])
    return f'<div class="tw"><table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table></div>'


def render(text: str) -> tuple[str, str, list[tuple[int, str, str]], list[str]]:
    """Markdown -> (title, body HTML, headings as (level, id, text), link targets). The title is the first `#` heading."""
    lines = text.replace("\r\n", "\n").split("\n")
    out: list[str] = []
    heads: list[tuple[int, str, str]] = []
    links: list[str] = []
    title = ""
    seen: dict[str, int] = {}
    i = 0
    while i < len(lines):
        line = lines[i]
        s = line.strip()
        if not s:
            i += 1
            continue
        if s.startswith("```"):
            j = i + 1
            while j < len(lines) and not lines[j].strip().startswith("```"):
                j += 1
            out.append("<pre><code>" + html.escape("\n".join(lines[i + 1:j]), quote=False) + "</code></pre>")
            i = j + 1
            continue
        m = HEADING.match(s)
        if m:
            level, words = len(m.group(1)), m.group(2).strip()
            if level == 1 and not title:
                title = words
                out.append(f"<h1>{inline(words, links)}</h1>")
            else:
                hid = slug(words)
                seen[hid] = seen.get(hid, 0) + 1
                if seen[hid] > 1:
                    hid = f"{hid}-{seen[hid]}"
                heads.append((level, hid, words))
                out.append(f'<h{level} id="{hid}">{inline(words, links)}</h{level}>')
            i += 1
            continue
        if s == "---":
            out.append("<hr>")
            i += 1
            continue
        m = IMAGE_LINE.match(s)
        if m:
            links.append(m.group(2))
            out.append(f'<figure><img src="{html.escape(m.group(2))}" alt="{html.escape(m.group(1))}" loading="lazy">'
                       f"<figcaption>{inline(m.group(1), [])}</figcaption></figure>")
            i += 1
            continue
        if s.startswith("|"):
            j = i
            while j < len(lines) and lines[j].strip().startswith("|"):
                j += 1
            out.append(table(lines[i:j], links))
            i = j
            continue
        if s.startswith(">"):
            j, buf = i, []
            while j < len(lines) and lines[j].strip().startswith(">"):
                buf.append(lines[j].strip()[1:].strip())
                j += 1
            out.append(f'<aside class="note"><p>{inline(" ".join(buf), links)}</p></aside>')
            i = j
            continue
        if ITEM.match(s):
            i = list_block(lines, i, out, links)
            continue
        j, buf = i, []
        while j < len(lines) and lines[j].strip() and not starts_block(lines[j].strip()):
            buf.append(lines[j].strip())
            j += 1
        out.append(f"<p>{inline(' '.join(buf), links)}</p>")
        i = j
    return title, "\n".join(out), heads, links


def starts_block(s: str) -> bool:
    return bool(HEADING.match(s) or ITEM.match(s) or IMAGE_LINE.match(s)) or s.startswith(("```", "|", ">")) or s == "---"


def list_block(lines: list[str], i: int, out: list[str], links: list[str]) -> int:
    """One list: items start with `-` or `1.`; an indented or plain line that follows an item continues it."""
    ordered = ITEM.match(lines[i].strip()).group(1) != "-"
    items: list[list[str]] = []
    while i < len(lines):
        s = lines[i].strip()
        m = ITEM.match(s)
        if m and (m.group(1) == "-") != ordered:
            items.append([m.group(2)])
        elif s and items and not starts_block(s):
            items[-1].append(s)
        else:
            break
        i += 1
    tag = "ol" if ordered else "ul"
    out.append(f"<{tag}>" + "".join(f"<li>{inline(' '.join(it), links)}</li>" for it in items) + f"</{tag}>")
    return i
