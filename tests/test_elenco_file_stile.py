"""Side file list (explore.js, open-now.js, app.css): only the first
group is expanded by default (a choice in E._grpOpen wins), and the file name takes the row's room (a long one cut in the middle) while the meta text sits compact on the right."""
import re
from pathlib import Path

from css_all import app_css

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"


def test_only_first_group_open_by_default():
    s = (WEB / "explore.js").read_text(encoding="utf-8")
    assert "firstOpen ? t === firstKey" in s
    assert re.search(r"E\._grpOpen\[t\] !== undefined \? E\._grpOpen\[t\]", s), "a manual choice must win"


def test_short_name_keeps_the_raised_digit():
    # .nm is a flex box: a bare <sup> of EH («MS2») would become a flex item and be clipped away, so a short name has its span too
    s = (WEB / "explore.js").read_text(encoding="utf-8")
    assert 'if (s.length <= 16) return `<span class="nm-a">${EH(s)}</span>`;' in s


def test_name_gets_room_and_meta_is_compact():
    css = app_css(WEB)
    assert ".fl .nm{flex:1 1 auto;min-width:3ch;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;display:flex}" in css
    # a long name is cut in the middle: the head shrinks with an ellipsis, the tail (time point, replicate) never shrinks
    assert ".nm-a{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}" in css and ".nm-b{flex:none;white-space:pre}" in css
    meta = ";".join(re.findall(r"\.fl \.fmeta\{([^}]*)\}", css))
    assert all(x in meta for x in ("flex:0 1 auto", "margin-left:auto", "white-space:nowrap", "font-size:calc(11px*var(--tz,1))"))
    assert 'class="fmeta"' in (WEB / "explore.js").read_text(encoding="utf-8")
