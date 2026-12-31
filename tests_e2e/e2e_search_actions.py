"""Search box row actions (SEARCH-ROW-ACTIONS): Tab or → on a result opens its actions (copy m/z, copy as a text line, ...), ← goes back; the ☆ pins a search
(first when the field is empty, survives a reload, moved and removed with its own actions, only in localStorage); «Copy» on a group title gives the group as TSV."""
# covers: mzlab/web/search-actions.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8903, wd="/tmp/wd_search_actions")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        pg.context.grant_permissions(["clipboard-read", "clipboard-write"])
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-30min.mzML")])
        pg.click("#opbtn"); ready(pg)
        def opn():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
            wait_for_js(pg, "!!window.SEARCHACT && !!document.querySelector('#pal-pin')")
        def typ(q, want):
            pg.fill("#pal-in", q); wait_for_js(pg, f"document.querySelector('#pal-l').innerText.includes({want!r})")
        def clip(start=None):      # the write is asynchronous: read once the text is not the old one
            if start is not None: wait_for_js(pg, f"navigator.clipboard.readText().then(v => v !== {start!r})")
            return pg.evaluate("navigator.clipboard.readText()")
        def mark_row(text):
            for _ in range(30):
                if text in (pg.locator("#pal-l [aria-selected=true]").first.inner_text() or ""): return
                pg.keyboard.press("ArrowDown")
            raise AssertionError("no row with " + text)
        def tab_actions():
            opn(); typ("C9H8O4 [M-H]-", "m/z"); mark_row("M-H")
            pg.keyboard.press("Tab"); wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Copy m/z')")
            t = pg.inner_text("#pal-l"); assert "Copy as text line" in t and "Copy formula" in t, t
            pg.locator("#pal-l li[role=option]", has_text="Copy m/z").first.click(); wait_for_js(pg, "document.querySelector('#paletta').hidden")
            v = clip(""); assert re.fullmatch(r"\d+(\.\d+)?", v) and abs(float(v) - 179.035) < 0.6, v      # the example files are low resolution: the row shows 179
        import re
        step("Tab on an ion row shows its actions; «Copy m/z» puts the m/z in the clipboard", tab_actions)
        def line_and_back():
            opn(); typ("C9H8O4 [M-H]-", "m/z"); mark_row("M-H"); pg.keyboard.press("ArrowRight") if False else pg.keyboard.press("Tab")
            wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Copy as text line')")
            pg.locator("#pal-l li[role=option]", has_text="Copy as text line").first.click(); wait_for_js(pg, "document.querySelector('#paletta').hidden")
            v = clip("179"); assert re.fullmatch(r"C9H8O4 \[M-H\]- 179(\.\d+)?", v), v
            opn(); typ("C9H8O4 [M-H]-", "m/z"); mark_row("M-H"); pg.keyboard.press("Tab"); wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Copy m/z')")
            pg.keyboard.press("ArrowLeft"); wait_for_js(pg, "!document.querySelector('#pal-l').innerText.includes('Copy m/z')")
            assert "M-H" in pg.locator("#pal-l [aria-selected=true]").first.inner_text(), "← goes back to the same row"
            pg.keyboard.press("Escape")
        step("«Copy as text line» gives formula, adduct and m/z; ← goes back to the row", line_and_back)
        def group_tsv():
            opn(); typ("C9H8O4 [M-H]-", "m/z")
            btn = pg.locator("#pal-l li.pal-h .combo-hb").first; assert btn.count() == 1, "a Copy button on the group title"
            prev = clip(); btn.click(); v = clip(prev).split("\n")
            assert v[0] == "kind\tname\tformula\tadduct\tm/z\tdetail" and len(v) >= 2 and all(len(x.split("\t")) == 6 for x in v), v
            pg.keyboard.press("Escape")
        step("«Copy» on a group title gives the group as TSV with its header line", group_tsv)
        def keyboard_pin():
            opn(); typ("dark", "Theme: Dark")
            focus = lambda: pg.evaluate("document.activeElement.id")
            pg.keyboard.press("Shift+Tab")
            assert focus() == "pal-pin"
            pg.keyboard.press("Tab")
            assert focus() == "pal-in"
            pg.keyboard.press("ArrowDown")
            pg.keyboard.press("Shift+Tab")
            assert focus() == "pal-in"
            for key, state in [("Enter", "true"), ("Space", "false")]:
                pg.keyboard.press("Shift+Tab")
                assert focus() == "pal-pin"
                pg.keyboard.press(key)
                assert pg.get_attribute("#pal-pin", "aria-pressed") == state
                assert focus() == "pal-in" and pg.input_value("#pal-in") == "dark"
            pg.keyboard.press("Escape")
            opn()
            assert pg.input_value("#pal-in") == "" and not pg.is_visible("#pal-pin")
            pg.keyboard.press("Escape")
        step("Shift+Tab from the first result reaches the star and the keyboard pins and unpins the query", keyboard_pin)
        def pins():
            opn(); typ("18", "H2O"); pg.click("#pal-pin"); assert pg.get_attribute("#pal-pin", "aria-pressed") == "true"
            pg.fill("#pal-in", "63.04"); wait_for_js(pg, "document.querySelector('#pal-pin').getAttribute('aria-pressed') === 'false'"); pg.click("#pal-pin")
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.pal.pins'))") == ["18", "63.04"]
            pg.reload(); ready(pg) if False else None
            pg.wait_for_selector("#opbtn", state="attached"); opn()
            wait_for_js(pg, "document.querySelector('#pal-l').innerText.toLowerCase().includes('pinned searches')")
            first = pg.locator("#pal-l li[role=option]").first.inner_text(); assert first.strip() == "18", first
            assert "mzlab.pal.pins" not in pg.evaluate("JSON.stringify(Object.keys(sessionStorage))")
        step("a pinned search survives a reload and comes first when the field is empty", pins)
        def pin_actions():
            mark_row("63.04"); pg.keyboard.press("Tab"); wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Move up')")
            t = pg.inner_text("#pal-l"); assert "Remove pin" in t and "Move down" not in t, t
            pg.locator("#pal-l li[role=option]", has_text="Move up").first.click()
            wait_for_js(pg, "JSON.parse(localStorage.getItem('mzlab.pal.pins'))[0] === '63.04'")
            assert pg.locator("#pal-l li[role=option]").first.inner_text().strip() == "63.04"
            mark_row("18"); pg.keyboard.press("Tab"); wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Remove pin')")
            pg.locator("#pal-l li[role=option]", has_text="Remove pin").first.click()
            wait_for_js(pg, "JSON.parse(localStorage.getItem('mzlab.pal.pins')).length === 1")
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.pal.pins'))") == ["63.04"]
            pg.locator("#pal-l li[role=option]", has_text="63.04").first.click()
            wait_for_js(pg, "document.querySelector('#pal-in').value === '63.04'")
        step("a pinned search moves up and is removed with its own actions; Enter searches it", pin_actions)
        def keys_doc():
            assert pg.get_attribute("#pal-in", "aria-description") and "Tab" in pg.get_attribute("#pal-in", "aria-description")
            assert pg.get_attribute("#pal-pin", "aria-label") in ("Pin this search", "Unpin this search")
        step("the field says how to open the actions; the star has a name", keys_doc)
        print("\n".join(f"{n}: {s}" for n, s in steps))
        bad = [s for s in steps if s[1] != "ok"]
        pg.close()
finally:
    r.close()
sys.exit(1 if bad else 0)
