"""Settings are remembered by themselves (APP-SETTINGS-KEPT): theme, tint and font changed in the settings, the page reloaded, no question asked, all three still set."""
# covers: mzlab/web/settings.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8871, wd="/tmp/wd_settings_kept")
ATTRS = "(() => { const h = document.documentElement; return [h.getAttribute('data-theme'), h.getAttribute('data-tone'), h.getAttribute('data-a11y-font')]; })()"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def change():
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            for name, value, attr in (("uip-th", "dark", "data-theme"), ("uip-tone", "sage", "data-tone"), ("uip-font", "atkinson", "data-a11y-font")):
                pg.evaluate("([n, v]) => document.querySelector(`input[name='${n}'][value='${v}']`).click()", [name, value])
                wait_for_js(pg, f"document.documentElement.getAttribute('{attr}') === '{value}'")
            a = pg.evaluate(ATTRS); assert a[0] == "dark" and a[2] == "atkinson", a
        step("three settings changed in the dialog", change)
        def kept():
            pg.reload(); pg.wait_for_selector("#np-set", timeout=120000)
            wait_for_js(pg, "document.documentElement.getAttribute('data-theme') === 'dark'")
            a = pg.evaluate(ATTRS)
            assert a[0] == "dark" and a[2] == "atkinson", a
            assert pg.locator("#askdlg:visible").count() == 0, "a question was asked on reload"
            prefs = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.prefs') || '{}')")
            assert prefs.get("theme") == "dark" and prefs.get("tone") == "sage", prefs
        step("after a reload the settings are still there and nothing asks", kept)
        def two_tabs():
            with r.b.new_context() as ctx:
                one, two = ctx.new_page(), ctx.new_page()
                for tab in (one, two):
                    tab.goto(f"http://127.0.0.1:{r.port}/")
                    ready(tab)
                    tab.click("#np-set")
                    tab.wait_for_selector("#uipset")
                one.locator('input[name="uip-th"][value="dark"]').evaluate("b => b.click()")
                two.locator('input[name="uip-tone"][value="sage"]').evaluate("b => b.click()")
                one.reload()
                ready(one)
                assert one.evaluate(ATTRS)[:2] == ["dark", "sage"], one.evaluate(ATTRS)
                size = lambda tab, v: tab.locator(f'input[name="uip-size"][value="{v}"]').evaluate("b => b.click()")
                size(two, "lg")
                one.click("#np-set")
                one.locator('input[name="uip-font"][value="atkinson"]').evaluate("b => b.click()")
                size(two, "xl")
                a11y = two.evaluate("JSON.parse(localStorage.getItem('mzlab.a11y'))")
                assert [a11y.get("size"), a11y.get("font")] == ["xl", "atkinson"], a11y
                two.click("#uip-reset")
                prefs = two.evaluate("JSON.parse(localStorage.getItem('mzlab.prefs'))")
                assert [prefs["theme"], prefs["tone"]] == ["light", "slate"], prefs
        step("separate tabs keep unrelated choices and explicit reset restores defaults", two_tabs)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if bad else 0)
