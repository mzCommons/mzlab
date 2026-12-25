"""The style sheets say each thing once: no declaration that a later rule with the same selector always replaces, no variable that nobody defines.
Both leave text that looks alive: someone edits it and nothing changes on the page."""
import re

from css_all import WEB

LINK = re.compile(r'<link rel="stylesheet" href="static/([a-z-]+\.css)">')
SHORT = {"margin": r"margin-", "padding": r"padding-", "font": r"font-(size|weight|family|style)$|line-height$", "border-radius": r"border-.*-radius$",
         "gap": r"(row|column)-gap$", "overflow": r"overflow-[xy]$", "background": r"background-", "animation": r"animation-", "transition": r"transition-"}


def _split(text: str, sep: str) -> list[str]:
    """Splits at `sep` outside brackets and quotes."""
    out, depth, quote, last = [], 0, "", 0
    for i, c in enumerate(text):
        if quote:
            quote = "" if c == quote and text[i - 1] != "\\" else quote
        elif c in "\"'":
            quote = c
        elif c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif c == sep and not depth:
            out.append(text[last:i])
            last = i + 1
    return [p.strip() for p in out + [text[last:]] if p.strip()]


def _rules(css: str, where: str = ""):
    """(at-rule context, selectors, [(property, value, important)]) of each rule, in order."""
    css, i = re.sub(r"/\*.*?\*/", "", css, flags=re.S), 0
    while (m := re.compile(r'(?:[^{}"\']|"[^"]*"|\'[^\']*\')*\{').match(css, i)):
        head, start, depth, i = " ".join(m.group()[:-1].split()), m.end(), 1, m.end()
        for b in re.compile(r'"[^"]*"|\'[^\']*\'|[{}]').finditer(css, start):
            depth += {"{": 1, "}": -1}.get(b.group(), 0)
            if not depth:
                i = b.end()
                break
        body = css[start:i - 1]
        if head.startswith(("@keyframes", "@font-face")):
            continue
        if head.startswith("@"):
            yield from _rules(body, where + re.sub(r"\s*:\s*", ":", head))
            continue
        decls = [d.partition(":")[::2] for d in _split(body, ";")]
        yield where, [re.sub(r"\s*([>+~,()])\s*", r"\1", s) for s in _split(head, ",")], \
            [(p.strip(), v.replace("!important", "").strip(), "!important" in v) for p, v in decls]


def _sheets() -> list:
    names = LINK.findall((WEB / "index.html").read_text(encoding="utf-8"))
    assert "app.css" in names
    return [(n, *r) for n in names for r in _rules((WEB / n).read_text(encoding="utf-8"))]


def replaced(rules: list) -> list[str]:
    """Declarations that can never win: for each selector of the rule, an equal selector declares the property again later, in every condition."""
    by: dict[str, list] = {}
    for i, (_, where, sels, decls) in enumerate(rules):
        for s in sels:
            by.setdefault(s, []).append((i, where, decls))
    out = []
    for i, (name, where, sels, decls) in enumerate(rules):
        for k, (prop, value, strong) in enumerate(decls):
            def beats(j, there, others):
                return there in ("", where) and any(
                    (q == prop or q in SHORT and re.match(SHORT[q], prop)) and (hard > strong or hard == strong and (j, n) > (i, k))
                    for n, (q, _, hard) in enumerate(others))
            if prop != "content" and all(any(beats(*r) for r in by[s]) for s in sels):   # `content` is written twice for the browsers without its alt text
                out.append(f"{name}: {where} {','.join(sels)} {{{prop}:{value}}}")
    return out


def test_the_check_sees_a_replaced_declaration():
    rules = [("a.css", *r) for r in _rules(".a{color:red;top:0}@media print{.a{color:blue;margin-left:1px}}.a,.b{color:green}.b{margin:0}.a{margin:0}")]
    assert replaced(rules) == ["a.css:  .a {color:red}", "a.css: @media print .a {color:blue}", "a.css: @media print .a {margin-left:1px}"]


def test_no_declaration_is_always_replaced():
    assert replaced(_sheets()) == [], "remove the first of the two: the page never shows it"


def test_every_variable_is_defined_somewhere():
    css = "".join(p.read_text(encoding="utf-8") for p in WEB.glob("*.css"))
    used, defined = set(re.findall(r"var\((--[\w-]+)", css)), set(re.findall(r"(--[\w-]+)\s*:", css))
    code = "".join(p.read_text(encoding="utf-8") for p in [*WEB.glob("*.js"), *WEB.glob("*.html")])
    assert sorted(v for v in used - defined if v not in code) == []
