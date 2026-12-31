"""Guards for the loading table of the Data page: the last column holds the download icon + move + remove without clipping (it also stays in view when the table scrolls sideways), the headers have room, a file name is not underlined, and a maker's sample shows a real size."""
import re
from pathlib import Path

from css_all import app_css

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"


def test_last_column_fits_its_buttons():
    css = app_css(WEB)
    act = int(re.search(r"\.ldtab col\.c-act\{width:(\d+)px\}", css).group(1))
    assert act >= 113, "download icon + move + × need about 108 px, 3 px more where the arrow comes from a wider font"
    assert "position:sticky;right:0" in css, "the actions stay in view when the table scrolls sideways"
    tim = int(re.search(r"\.ldtab col\.c-tim\{width:(\d+)px\}", css).group(1)); siz = int(re.search(r"\.ldtab col\.c-siz\{width:(\d+)px\}", css).group(1))
    assert tim >= 146 and siz >= 72, "the Time header with its unit select (143 px) and the sizes are not clipped; e2e_samples_table measures it at 1280 px"
    lnk = re.search(r"\.ldtab button\.lnk\{[^}]*\}", css).group(0)
    assert "text-decoration:none" in lnk, "file names are not underlined (underscores stay readable)"
    # the file column (no width) takes what the others leave: the page asks for a table (--ldmin) that leaves it 140 px, whatever columns are shown
    col = {k: int(re.search(r"\.ldtab(?:\.tg-on)? col\.c-" + k + r"\{width:(\d+)px\}", css).group(1)) for k in ("exp", "typ", "tim", "con", "siz", "act", "x", "ord")}
    use = max(int(m) for m in re.findall(r"col\.c-use\{width:(\d+)px\}", css))
    src = re.search(r"const min = ([^;]+);", (WEB / "conversione.js").read_text(encoding="utf-8")).group(1)
    assert "var(--ldmin" in css and src == f"140 + {use} + {col['exp']} + {col['typ']} + (time ? {col['tim']} : 0) + (conc ? {col['con']} : 0) + {col['siz']} + {col['x']} * extra + {col['act']} + (order ? {col['ord']} : 0)", src


def test_native_rows_show_the_sum_of_the_members_when_the_sample_size_is_unknown():
    src = (WEB / "rust-worker.js").read_text(encoding="utf-8")
    assert "const shownSize = " in src and "st.dim != null ? st.dim : st.size" in src
    assert src.count("shownSize(st)") == 2, "lr_list and lr_entry"
    assert "st.dim != null ? st.dim : null" not in src
