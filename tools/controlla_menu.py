"""Menu-label style check, called by tools/controlla_i18n.py: menu labels are short imperatives without articles or demonstratives.

The rule is in docs/agenti/languages.md. A label that legitimately has a determiner goes in MENU_ARTICLE_OK with the reason.
The Flow (`flow/`) writes most button texts as literals: check_flow_buttons reads them from the scripts.
"""
from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab" / "web"

# House style (docs/agenti/languages.md): menu items, palette commands and button labels are short imperative phrases, verb + object,
# without articles or demonstratives («Reset zoom», not «Reset the zoom»). Menu keys: these families, plus every key a script
# passes as `label:` / `name:` / `menuLabel:` of an entry.
MENU_KEY_RE = re.compile(r"^(ctx\.(?!.*\.(aria|prompt|tip|where|fail|number)$)|cmd\..*\.name$|files\.ctx\.|draw\.(sub\.)?ctx\.|draw\.(part|multi)\.remove$|.*\.menu(\.|$)|.*\.menu[A-Z])")
# Button labels of dialogs and side panels (and icon-only button names) that follow the same style; extend, never shrink.
BUTTON_KEYS = frozenset("""
avviso.close bn.bar.addcell bn.idn.search bn.idn.site bn.sub.add calc.back canali.manint.del.aria canali.manint.show.aria cap.browser.close conv.cancel.title
conv.q.save disp.menu.aria draw.check.run draw.props.neutral.label feat.clear feat.mzf files.up.close header.newRun.title help.header.app
hint.chiudi ibk.leg.off inf.toMean inf.toSum lib.all.max lib.all.restore lib.avail.go lib.copy lib.folder.browser
lib.folder.choose lib.folder.scan lib.pick lib.pickDir load.demo.button load.quota.first load.quota.retry load.space.restGo lst.add.importValid lst.userDelete masscal.csv
method.load methwarn.hide msngrafo.file.close msngrafo.file.open m3d.sync normative.lib.download normative.lib.import panel.dl.title
settings.close side.close sub.off.aria tour.invite.yes tour.settings.example unopen.names xic.remove.title
""".split())
# accessible names of menu entries (ctx.*.aria): as short as the visible label they stand for
MENU_ARIA_RE = re.compile(r"^ctx\..*\.aria$")
MENU_LABEL_RE = re.compile(r"""\b(?:label|name|menuLabel)\s*[:=(]\s*[^"'`\n]{0,50}?(?:I18N\.t|\bT|\bt)\(\s*["']([A-Za-z0-9_.]+)["']""")
MENU_ARTICLE_RE = re.compile(r"(?<![\w'’-])(the|this|that|these|those|a|an)(?![\w'’-])", re.I)
# key -> why a determiner is right there (the text is not a menu label, or a fixed section name shared with tabs)
MENU_ARTICLE_OK = {
    "cmd.idn.name": "section name, same text as the tab bn.i9.idn",
    "cmd.hdr.name": "section name, same text as the tab bn.i9.hdr",
    "cmd.lst.name": "section name, same text as the tab bn.i9.lst",
    "load.exp.why.name": "explains where a value came from, not a command",
    "msngrafo.str.ev.label": "describes an event in the MSn graph, not a command",
    "ctx.ask.sug.label": "heading of a suggestion list inside a dialog, not an entry",
    "ctx.spec.noPeak": "information row of the menu (a hint), not a command",
    "draw.anal.stick": "text of a table cell with a value, not a command",
    "draw.quick.label": "label of an input field, a sentence",
    "draw.sub.ev.label": "describes what the evidence shows, not a command",
    "draw.sub.source.cat": "name of a source in a dialog, not a command",
    "flow.card.pil.slotChoose": "quotes the step name «Three pillars of the link»",
}
# Flow buttons: the helpers that draw one (every literal argument is a label or an accessible name), `el("button", …)` and names set later
FLOW_BUTTON_RE = re.compile(r"""((?<![\w.$])(?:F\.btn|btn|act|tb|(?:F\.)?el(?=\(\s*["']button["']))|\.setAttribute(?=\(\s*["']aria-label["']))\(""")
FLOW_ENTRY_RE = re.compile(r"(?<![\w.$])label:")                         # an entry {label, run} of F.menu or a one-click fix, {label, name, icon} of a card
FLOW_KEY_RE = re.compile(r"""(?:\bT|\bt)\(\s*["']([A-Za-z0-9_.]+)["']""")
# where a run happens: «this» says the data stay here, it is not a needless demonstrative
FLOW_PLACE_RE = re.compile(r"\bthis (computer|browser)\b")
FLOW_ARTICLE_OK: dict[str, str] = {}                                      # literal text -> why a determiner is right there


def menu_keys(cat: dict) -> set[str]:
    keys = {k for k in cat if MENU_KEY_RE.match(k)}
    for p in WEB.glob("*.js"):
        if p.name != "elements.js":
            keys |= set(MENU_LABEL_RE.findall(p.read_text(encoding="utf-8", errors="replace")))
    keys = {k for k in keys if not k.endswith((".aria", ".tip", ".title", ".prompt"))}   # sentences, not labels
    return (keys | BUTTON_KEYS | {k for k in cat if MENU_ARIA_RE.match(k)}) & set(cat)


def check_menu_labels(cat: dict, errs: list) -> None:
    for k in sorted(menu_keys(cat)):
        plain = re.sub(r"\{[^{}]*\}|<[^>]+>", " ", cat[k])
        m = MENU_ARTICLE_RE.search(plain)
        if m and k not in MENU_ARTICLE_OK and len(cat[k]) <= 80:
            errs.append(f"menu label with «{m.group(1)}»: {k}: «{cat[k][:60]}» (short imperative, no articles or demonstratives; or list the key in MENU_ARTICLE_OK with the reason)")


def _js_spans(src: str) -> list[tuple[int, int, str]]:
    """(start, end, kind) of every string, template, comment and regex of a script, in order; kind is the opening character."""
    out, i, n, prev = [], 0, len(src), ""
    while i < n:
        c = src[i]
        if c in "\"'`":
            j, depth = i + 1, 0
            while j < n and (src[j] != c or depth):
                if src[j] == "\\":
                    j += 1
                elif c == "`" and src[j] == "{" and (depth or src[j - 1] == "$"):
                    depth += 1
                elif c == "`" and depth and src[j] == "}":
                    depth -= 1
                j += 1
            out.append((i, j + 1, c))
            i, prev = j + 1, c
        elif src.startswith(("//", "/*"), i):
            j = src.find("\n", i) if src[i + 1] == "/" else src.find("*/", i) + 2
            j = n if j < i else j
            out.append((i, j, "/"))
            i = j
        elif c == "/" and prev in "(,=:[!&|?{};":                         # a regex literal: its quotes are not strings
            j, cls = i + 1, False
            while j < n and (src[j] != "/" or cls) and src[j] != "\n":
                cls = (cls or src[j] == "[") and src[j] != "]"
                j += 2 if src[j] == "\\" else 1
            out.append((i, j + 1, "/"))
            i, prev = j + 1, "/"
        else:
            prev = prev if c.isspace() else c
            i += 1
    return out


def _js_args(src: str, at: int) -> list[str]:
    """The top-level, comma-separated parts of the bracket opened at `at`; with `at` = -1, of the bare text up to its first closing bracket."""
    skip = {a: b for a, b, _ in _js_spans(src)}
    args, depth, i, start = [], int(at < 0), max(at, 0), at + 1
    while i < len(src):
        if i in skip:
            i = skip[i]
            continue
        c = src[i]
        depth += (c in "([{") - (c in ")]}")
        if not depth:
            break
        if c == "," and depth == 1:
            args.append(src[start:i])
            start = i + 1
        i += 1
    return [a.strip() for a in [*args, src[start:i]] if a.strip()]


def _js_texts(expr: str) -> list[str]:
    """What an expression can show: its string and template literals (placeholders as spaces); a catalog key read with `T("key")` comes as «key:NAME»."""
    if "=>" in expr:                                                      # a handler, not a text
        return []
    plain = FLOW_KEY_RE.sub("T(", expr)
    return [f"key:{k}" for k in FLOW_KEY_RE.findall(expr)] + [
        re.sub(r"\$\{(?:[^{}]|\{[^{}]*\})*\}", " ", plain[a + 1:b - 1]) if kind == "`" else plain[a + 1:b - 1] for a, b, kind in _js_spans(plain) if kind != "/"]


def flow_button_texts(src: str) -> list[str]:
    """Labels and accessible names of the buttons a Flow script draws (see FLOW_BUTTON_RE and FLOW_ENTRY_RE)."""
    spans, out = _js_spans(src), []

    def element(args: list[str]) -> None:
        for prop in _js_args(args[1], 0) if len(args) > 1 and args[1].startswith("{") else []:
            m = re.match(r"""(?:["']aria-label["']|text)\s*:(.+)""", prop, re.S)
            out.extend(_js_texts(m.group(1)) if m else [])
        for child in args[2:]:                                            # a bare text or its <span>
            if re.match(r"""(?:F\.)?el\(\s*["']span["']""", child):
                element(_js_args(child, child.index("(")))
            elif child[0] in "\"'`":
                out.extend(_js_texts(child))

    for m in [*FLOW_BUTTON_RE.finditer(src), *FLOW_ENTRY_RE.finditer(src)]:
        if any(a < m.start() < b for a, b, _ in spans):
            continue
        if m.re is FLOW_ENTRY_RE:
            rest = _js_args(src[m.end():], -1)
            out.extend(_js_texts(rest[0]) if rest and any(re.match(r"(run|icon)\b\s*[:(]", r) for r in rest[1:]) else [])
        elif m.group(1).endswith("el"):
            element(_js_args(src, m.end() - 1))
        else:
            out.extend(t for a in _js_args(src, m.end() - 1) for t in _js_texts(a))
    return out


def check_flow_buttons(cat: dict, errs: list, scripts: dict[str, str] | None = None) -> None:
    """The Flow buttons follow the menu style; `scripts` (name -> text) stands in for the files of flow/ in the tests."""
    if scripts is None:
        scripts = {p.relative_to(ROOT).as_posix(): p.read_text(encoding="utf-8") for p in sorted((ROOT / "flow").rglob("*.js"))}
    for name, src in scripts.items():
        for t in dict.fromkeys(flow_button_texts(src)):
            key = t[4:] if t.startswith("key:") else ""
            text = cat.get(key, "") if key else t
            plain = FLOW_PLACE_RE.sub(" ", re.sub(r"\{[^{}]*\}|<[^>]+>", " ", text))
            m = MENU_ARTICLE_RE.search(plain)
            if m and " " in text.strip() and len(text) <= 80 and key not in MENU_ARTICLE_OK and text not in FLOW_ARTICLE_OK:
                errs.append(f"Flow button with «{m.group(1)}»: {name}: {key or 'literal'}: «{text[:60]}» (short imperative, no articles or demonstratives; "
                            "or list the key in MENU_ARTICLE_OK, the literal in FLOW_ARTICLE_OK, with the reason)")


FLOW_EL_BUTTON_RE = re.compile(r"""(?<![\w.$])(?:F\.)?el\((?=\s*["']button["'])""")
FLOW_ICON_RE = re.compile(r"(?:F\.)?icon\(|null$")                        # an icon is aria-hidden: no visible text


def label_words(text: str) -> list[str]:
    """The words axe compares for Label in Name: lower case, text in (parentheses) dropped, letters and digits only."""
    t = text.lower()
    while (u := re.sub(r"\([^()]*\)", "", t)) != t:
        t = u
    return re.findall(r"[^\W_]+", t)


def check_flow_label_in_name(cat: dict, errs: list, scripts: dict[str, str] | None = None) -> None:
    """WCAG 2.5.3 Label in Name: a Flow `el("button", …)` that shows a text and has an aria-label must start the name with that text.

    A literal name and text are compared word by word; a text or name only known at run time goes through `F.ariaName` (flow-ui.js), which
    drops the aria-label when the name does not start with the text. F.btn and the helpers like it are such buttons, so they are checked too.
    """
    if scripts is None:
        scripts = {p.relative_to(ROOT).as_posix(): p.read_text(encoding="utf-8") for p in sorted((ROOT / "flow").rglob("*.js"))}

    def literal(expr: str) -> str | None:
        texts = _js_texts(expr)
        if len(texts) != 1 or not re.fullmatch(r"""\s*(["'`]).*\1\s*|\s*(?:\bT|\bt)\(\s*["'][\w.]+["']\s*\)\s*""", expr, re.S):
            return None
        t = texts[0]
        return cat.get(t[4:], "") if t.startswith("key:") else t

    def shown_text(expr: str) -> str | None:
        """The text a child shows: a literal, a key, or a `el("span", …)` made of them; None when only known at run time."""
        if not re.match(r"""(?:F\.)?el\(\s*["']span["']""", expr):
            return literal(expr)
        args = _js_args(expr, expr.index("("))
        props = _js_args(args[1], 0) if len(args) > 1 and args[1].startswith("{") else []
        if any(re.match(r"""["']aria-hidden["']\s*:\s*["']true""", p) for p in props):
            return ""
        parts = [shown_text(p.split(":", 1)[-1].strip()) for p in props if re.match(r"text\b\s*(:|$)", p)] + [shown_text(k) for k in args[2:]]
        return None if None in parts else " ".join(parts)

    for name, src in scripts.items():
        spans = _js_spans(src)
        for m in FLOW_EL_BUTTON_RE.finditer(src):
            if any(a < m.start() < b for a, b, _ in spans):
                continue
            args = _js_args(src, m.end() - 1)
            props = _js_args(args[1], 0) if len(args) > 1 and args[1].startswith("{") else []
            aria = next((p.split(":", 1)[1].strip() for p in props if re.match(r"""["']aria-label["']\s*:""", p)), None)
            shown = [p.split(":", 1)[-1].strip() for p in props if re.match(r"text\b\s*(:|$)", p)]             # `text: x` or the shorthand `text`
            shown += [k for k in args[2:] if not FLOW_ICON_RE.match(k)]
            if aria is None or not shown or aria.startswith("F.ariaName("):
                continue
            line = src.count("\n", 0, m.start()) + 1
            texts = [shown_text(k) for k in shown]
            if aria and literal(aria) is not None and None not in texts:
                vis, nm = label_words(" ".join(t or "" for t in texts)), label_words(literal(aria) or "")
                if nm[:len(vis)] == vis:
                    continue
                errs.append(f"Flow button name without its text: {name}:{line}: «{literal(aria)}» does not start with «{' '.join(texts)}» "
                            "(WCAG 2.5.3: start the aria-label with the visible text, or drop it and keep the description in title)")
            else:
                errs.append(f"Flow button name without its text: {name}:{line}: the aria-label «{aria[:50]}» of a button with a visible text "
                            "is only known at run time: pass it through F.ariaName(name, text) (WCAG 2.5.3, docs/agenti/accessibility.md)")


def check(cat: dict, errs: list) -> None:
    """Every style check of this module, for tools/controlla_i18n.py."""
    check_menu_labels(cat, errs)
    check_flow_buttons(cat, errs)
    check_flow_label_in_name(cat, errs)
