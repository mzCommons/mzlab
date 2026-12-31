"""The app style sheet is split by area (`app-<area>.css`, then `app.css` last) so that two changes in different areas touch different files.
The cascade is the link order in index.html: parts stay whole rules, are linked once and none grows past the cap (start a new part instead)."""
import re

from css_all import WEB, app_css_names

MAX_PART = 24_000       # bytes of one part; a bigger one is split by area in the next change (limits never go up)


def _balanced(css: str) -> bool:
    css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    css = re.sub(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'', "", css)
    depth = 0
    for c in css:
        depth += (c == "{") - (c == "}")
        if depth < 0:
            return False
    return depth == 0


def test_every_part_is_linked_once_and_app_css_is_last():
    names = app_css_names()
    on_disk = sorted(p.name for p in WEB.glob("app*.css"))
    assert sorted(names) == on_disk, "every app*.css is linked in index.html, and every link has its file"
    assert len(set(names)) == len(names)
    # the desktop app puts its title-bar sheet right after app.css (prepare.py, update.rs): it must follow all the other parts
    assert names[-1] == "app.css"


def test_parts_are_whole_rules_under_the_cap():
    for n in app_css_names():
        css = (WEB / n).read_text(encoding="utf-8")
        assert _balanced(css), f"{n} cuts a rule or a block in two"
        assert len(css.encode()) <= MAX_PART, f"{n} is over {MAX_PART} bytes: split it by area into a new app-<area>.css"


def test_no_import_between_sheets():
    # @import makes a request chain that delays the first paint; the parts are plain <link> tags the browser fetches together
    for n in app_css_names():
        assert "@import" not in (WEB / n).read_text(encoding="utf-8"), n


def test_a_test_that_covers_app_css_covers_its_parts():
    # the `# covers:` prefix mzlab/web/app.css also names app-<area>.css, so a change to a part still picks its browser tests
    import sys
    sys.path.insert(0, str(WEB.parent.parent / "tools"))
    import verifica_aree
    whole = verifica_aree.named_tests({"mzlab/web/app.css"})[0]
    assert whole and verifica_aree.named_tests({"mzlab/web/app-draw.css"})[0] >= whole      # a test can also name one part alone


def test_the_built_site_serves_one_app_css(tmp_path):
    # the first paint counts its render-blocking requests (e2e_budget_avvio): the build joins the parts into static/app.css and links only it
    import shutil, sys
    sys.path.insert(0, str(WEB.parent.parent / "tools"))
    import css_join
    static = tmp_path / "static"
    shutil.copytree(WEB, static, ignore=shutil.ignore_patterns("vendor", "esempi", "fonts", "wasm*", "lang", "llm", "librerie"))
    (tmp_path / "index.html").write_text((WEB / "index.html").read_text(encoding="utf-8"), encoding="utf-8")
    want = "".join((WEB / n).read_text(encoding="utf-8") for n in app_css_names())
    assert css_join.join_app_css(tmp_path) == len(app_css_names())
    html = (tmp_path / "index.html").read_text(encoding="utf-8")
    assert html.count('rel="stylesheet" href="static/app') == 1 and (static / "app.css").read_text(encoding="utf-8") == want
    assert sorted(p.name for p in static.glob("app*.css")) == ["app.css"]
    # the sheet keeps its place among the others
    assert re.findall(r'href="static/([a-z-]+\.css)"', html)[:2] == ["impostazioni-comp.css", "app.css"]
