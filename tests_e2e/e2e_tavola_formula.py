"""Periodic table, «Build a formula»: with the toggle on a click on an element adds an atom to the formula (Shift + click, Backspace or
Delete takes one away), the formula can be typed (groups too) and its isotope pattern, asked of the engine, takes the place of the element
card as sticks beside their table. With a total m/z the formula is the known part of the ion and the rest filled in is named. The grid and
the card keep their boxes through it all; with the toggle off the table behaves as before."""
# covers: mzlab/web/tavola-periodica.js, mzlab/web/tables.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
BOXES = """()=>{const q=s=>{const e=document.querySelector('#refbody '+s);const r=e.getBoundingClientRect();return [r.x,r.y,r.width,r.height].map(v=>Math.round(v*10)/10)};
 return {pt:q('.pt'),info:q('.pt-info'),bar:q('.pt-fx'),first:q('.pt-c'),last:q('.pt-c:last-of-type')}}"""
ROWS = "[...document.querySelectorAll('#pt-info .pt-pat tr')].slice(1).map(r=>[...r.cells].map(c=>c.textContent))"
r = Run(port=8983, wd="/tmp/wd_tavola_formula")
try:
    with sync_playwright() as p:
        pg = r.page(p); ready(pg)
        pg.set_viewport_size({"width": 1440, "height": 900})
        pg.evaluate("document.querySelector('#np-pt').click()"); wait_for_js(pg, "document.querySelectorAll('#refbody .pt-c').length >= 118")
        base = pg.evaluate(BOXES)
        tile = lambda s: pg.locator(f'#refbody .pt-c[data-s="{s}"]')
        formula = lambda: pg.evaluate("document.querySelector('#pt-f').value")
        def rows(first):
            wait_for_js(pg, f"(() => {{ const r = {ROWS}; return r.length && r[0][0] === '{first}'; }})()")
            return pg.evaluate(ROWS)
        def same():
            b = pg.evaluate(BOXES); assert b == base, {k: (base[k], b[k]) for k in b if b[k] != base[k]}

        def off_first():
            assert pg.get_attribute("#pt-fb", "aria-pressed") == "false"
            tile("Zn").click(); assert "Zinc" in pg.inner_text("#pt-info") and formula() == ""
            tile("Zn").click()
        step("off: a click pins the element card and writes no formula", off_first)

        def clicks():
            pg.click("#pt-fb"); assert pg.get_attribute("#pt-fb", "aria-pressed") == "true"
            assert pg.inner_text("#pt-info").strip() == "No formula yet"
            pg.select_option("#pt-ion", "[M]+")
            tile("Zn").click(); tile("O").click(); assert formula() == "ZnO", formula()
            got = rows("79.9235"); assert got[0][1] == "100.0" and len(got) == 5, got
            assert 50 < float(got[1][1]) < 60 and got[1][0].startswith("81.92"), got
            assert pg.evaluate("[...document.querySelectorAll('#refbody .pt-c.in')].map(c=>c.dataset.s).sort().join()") == "O,Zn"
            assert pg.evaluate("document.querySelectorAll('#pt-info .pt-pat svg line:not(.ax)').length") == 5
            # no spectrum open: «On spectrum» is grey, its reason in the tooltip
            assert pg.get_attribute("#pt-spec", "aria-disabled") == "true" and pg.get_attribute("#pt-spec", "title") == "Open a spectrum first"
            same()
        step("on: Zn then O gives ZnO and its five sticks", clicks)

        def counts():
            tile("O").click(); assert formula() == "ZnO2", formula()
            tile("O").click(modifiers=["Shift"]); assert formula() == "ZnO", formula()
            tile("Zn").focus(); pg.keyboard.press("Backspace"); assert formula() == "O", formula()
            pg.keyboard.press("Enter"); assert formula() == "OZn", formula()
            pg.click("#pt-fc"); assert formula() == "" and pg.inner_text("#pt-info").strip() == "No formula yet"
            same()
        step("a second click counts, Shift + click and Backspace take an atom away, Clear empties", counts)

        def typed():
            pg.fill("#pt-f", "(ZnO)5")
            got = rows("399.6198"); assert len(got) > 10 and max(float(x[1]) for x in got) == 100.0, got
            pg.select_option("#pt-ion", "[M+H]+"); rows("400.6276")
            pg.select_option("#pt-ion", "[M]+"); rows("399.6198")
            same()
        step("a typed formula with a group and the ion chosen", typed)

        def open_group():
            pg.click("#pt-fc")
            pg.fill("#pt-f", "(ZnO"); rows("79.9235")
            ion = lambda: pg.evaluate("document.querySelector('#pt-ion').value")
            assert ion() == "[M]+", ion()  # a metal: the ion itself, with a hint
            assert pg.inner_text("#pt-info").strip().startswith("[(ZnO)]+"), pg.inner_text("#pt-info")
            assert pg.evaluate("document.querySelectorAll('#pt-info b sup').length") == 1
            pg.fill("#pt-f", "C6H12O6"); rows("181.0707")
            assert ion() == "[M+H]+", ion()
            assert pg.inner_text("#pt-info").strip().startswith("[C6H12O6+H]+")
            same()
        step("a group left open is read, and the default ion follows the formula", open_group)

        def total():
            pg.fill("#pt-f", "ZnO"); pg.fill("#pt-mass", "400")
            got = rows("400.0000"); assert got[0][1] == "100.0" and 15 < float(got[1][1]) < 25 and float(got[2][1]) > 50, got
            head = pg.inner_text("#pt-info"); assert "rest filled in: C15H20N4O4" in head and "C15H20N4O5Zn+" in head, head[:200]
            pg.fill("#pt-mass", "60"); wait_for_js(pg, "document.querySelector('#pt-info').textContent.includes('79.9235')")
            assert "total mass" in pg.inner_text("#pt-info")
            pg.fill("#pt-mass", ""); rows("79.9235")
            pg.fill("#pt-f", "Xx2"); wait_for_js(pg, "document.querySelector('#pt-info').textContent.includes('Unknown element')")
            same()
        step("ZnO as the known part of an ion at m/z 400: the rest is named, a mass too low is refused", total)

        def embedded():
            # the same text as in the search box: an adduct written after the formula wins over the ion list
            pg.fill("#pt-f", "C9H8O4 [M-H]-"); rows("179.0350")
            assert pg.evaluate("document.querySelector('#pt-ion').value") == "[M-H]-"
            pg.fill("#pt-f", "C6H12O6+Na"); rows("203.0526")
            assert pg.evaluate("document.querySelector('#pt-ion').value") == "[M+Na]+"
            pg.fill("#pt-f", "ZnO"); pg.select_option("#pt-ion", "[M]+")      # the next steps expect the ion they chose
            same()
        step("an adduct typed after the formula is read like the search box does", embedded)

        def off_again():
            # off right after a key: the drawing that the key asked for does not come later and mark the elements again
            pg.evaluate("(() => { const f = document.querySelector('#pt-f'); f.value = 'ZnO'; f.dispatchEvent(new Event('input')); document.querySelector('#pt-fb').click(); })()")
            assert pg.get_attribute("#pt-fb", "aria-pressed") == "false"; pg.evaluate("new Promise(ok => setTimeout(ok, 250))")
            assert "Carbon" in pg.inner_text("#pt-info") and not pg.evaluate("document.querySelectorAll('#refbody .pt-c.in').length")
            tile("Cl").hover(); assert "Chlorine" in pg.inner_text("#pt-info")
            pg.fill("#pt-f", "C6H5Cl"); assert pg.get_attribute("#pt-fb", "aria-pressed") == "true"; rows("112.0074")
            same()
        step("off again: the cards are back; typing a formula turns it on", off_again)

        def clean():
            bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]; assert not bad, bad[:3]
        step("no page error", clean)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
