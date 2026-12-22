"""`:has(... [hidden])` on the big containers of the page must look at a direct child only.

WebKit (the Mac and Linux app, Safari) tests these rules again at every change of a `hidden` attribute anywhere in the page. With a descendant
search from a container that holds the file list, one change cost about 7 ms with 100 files open, and opening 200 files took three times longer.
"""
import re
from pathlib import Path

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
BIG = {"html", "body", "#v-data", "#v-workspace", "#wdata", "#dfiles", "#sb-pane", "#sb-panels", "#sb-panel-file"}


def slow_rules(css):
    """The `:has()` tests on `hidden` that search a big container beyond its children, or that then style its siblings."""
    css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    out = []
    for m in re.finditer(r":has\(", css):
        depth, end = 1, m.end()
        while depth:
            depth += {"(": 1, ")": -1}.get(css[end], 0)
            end += 1
        arg, scope = css[m.end():end - 1].strip(), re.split(r"[\s>+~,{}]", re.sub(r"\([^()]*\)", "", re.sub(r"\([^()]*\)", "", css[max(0, m.start() - 300):m.start()])))[-1]
        name = re.match(r"[#\w-]*", scope)[0]
        if "[hidden]" not in arg or name not in BIG:
            continue
        one_step = arg.startswith(">") and not re.search(r"[\s>+~]", re.sub(r"\s*([>+~])\s*", r"\1", arg)[1:])
        if not one_step or re.match(r"\s*[~+]", css[end:]):
            out.append(css[m.start() - len(scope):end])
    return out


def test_the_check_sees_the_slow_forms():
    assert slow_rules("#v-workspace:has(#wtable:not([hidden])) #start{margin:0}")
    assert slow_rules("a{b:c}#sb-pane:has(>#sb-panels>#x[hidden]) #samptab{display:none}")
    assert slow_rules("#sb-panels:has(>#x[hidden])~#samptab{display:none}")
    assert slow_rules("#v-workspace[data-work=landing]:has(#a:disabled):has(#wdata:not([hidden])) #tools{display:none}")
    assert not slow_rules("#wdata:has(>#wtable:not([hidden])) #start{margin:0}")
    assert not slow_rules(".pnl:has(.sp-pop:not([hidden])){margin:0}")


def test_no_slow_hidden_rule():
    found = {f.name: r for f in sorted(WEB.glob("*.css")) if (r := slow_rules(f.read_text(encoding="utf-8")))}
    assert not found, f"write `#parent:has(>#child[hidden])` or a state the script already writes (data-tab, data-work): {found}"
