"""A top-level `const`, `let` or `class` of a page script is not a property of `window`: `window.E` is undefined in the page, and code that reads it silently takes the
"not here" path (a stub page that sets `window.E` hides it). Every such name read through `window` must be put there by a script."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = sorted((ROOT / "mzlab/web").glob("*.js"))
FLOW = sorted([*(ROOT / "flow").rglob("*.js"), *(ROOT / "TP_Mine").rglob("*.js")])
GLOBAL = r"(?:\bwindow|\bglobalThis|\((?:window|globalThis)\))"
# names of the browser that a script also uses for itself
BROWSER = {"event", "CSS"}
# read as "not here" on purpose until its issue is done: #7269
OPEN = {("flow-llm-tools.js", "AZIONI")}


def read_through_window():
    text = {p: p.read_text(encoding="utf-8") for p in WEB + FLOW}
    names = {m[1] for p in WEB for m in re.finditer(r"^(?:const|let|class) +([\w$]+)", text[p], re.M)}
    whole = "\n".join(text.values())
    on_window = {m[1] for m in re.finditer(r"\.([\w$]+)\)? *(?:\|\||\?\?)?=(?!=)", whole)}
    on_window |= {m[1] for m in re.finditer(r"defineProperty\(\w+, *[\"'](\w+)", whole)}
    for path, s in text.items():
        alias = r"|\bG\b" if re.search(r"const G = .*(?:window|globalThis)", s) else ""
        for m in re.finditer(rf"(?:{GLOBAL}{alias})\)?\??\.([A-Za-z_$][\w$]*)", s):
            if m[1] in names - on_window - BROWSER:
                yield path.name, m[1], s[:m.start()].count("\n") + 1


def test_no_page_constant_is_read_through_window():
    wrong = [f"{file}:{line} {name}" for file, name, line in read_through_window() if (file, name) not in OPEN]
    assert not wrong, "write the bare name, with `typeof NAME !== \"undefined\"` where the script can be absent: " + ", ".join(wrong)
