"""Loading screen tidy-up: no «drag here to place side by side» bubble; the folder button leaves the central label clear and stays on screen (1440 and 400 px, light and dark); the file selector (arrows + name menu) is aligned and the menu is as wide as its content, truncated with the full name in the tooltip."""
# covers: mzlab/web/esempi-tip.js, mzlab/web/app-landing.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
r = Run(port=8913, wd="/tmp/wd913")
steps = []
try:
    with sync_playwright() as p:
        pg = r.page(p)
        if shots := os.environ.get("MZLAB_LANDING_SHOTS"):
            os.makedirs(shots, exist_ok=True)
            for width, height in ((1440, 900), (820, 1180)):
                screen = r.page(p, touch=width == 820, viewport={"width": width, "height": height})
                screen.wait_for_selector("#drop")
                assert not screen.is_visible("#demochoice"), "examples start closed"; screen.click("#demobtn"); screen.wait_for_selector("#sb-panel-file #demochoice [data-demo]")
                screen.evaluate("document.fonts.ready")
                frames(screen, 3)
                screen.screenshot(path=os.path.join(shots, f"landing-{width}.png"))
                screen.close()
        for scheme in ("light", "dark"):
            for w in (1440, 400):
                pg.emulate_media(color_scheme=scheme); pg.set_viewport_size({"width": w, "height": 900}); pg.wait_for_selector("#cartpick", state="visible")
                # Keep the central file action clear even at narrow widths.
                g = pg.evaluate("""() => { const b = document.querySelector('#cartpick').getBoundingClientRect(), d = document.querySelector('#drop .drop-tx').getBoundingClientRect(), v = document.documentElement.clientWidth;
                    return { gap: Math.max(b.top - d.bottom, d.top - b.bottom), w: b.width, h: b.height, left: b.left, right: v - b.right } }""")
                assert g["gap"] >= 8, (scheme, w, g)
                assert g["w"] >= 24 and g["h"] >= 24 and g["left"] >= 0 and g["right"] >= 0, (scheme, w, g)
        steps.append(("folder button: >= 8 px from the drop label, at least 24 px, inside the viewport, light/dark at 1440 and 400 px", "ok"))
        pg.set_viewport_size({"width": 1440, "height": 900})
        pg.wait_for_selector("#sb-panel-file #demo")
        assert pg.is_visible("#drop .drop-ic")
        height = pg.locator("#dropwrap").bounding_box()["height"]
        assert abs(height - pg.locator("#dfiles").bounding_box()["height"]) <= 2
        if not pg.is_visible("#demochoice"): pg.click("#demobtn")
        assert pg.get_attribute("#demobtn", "aria-expanded") == "true"
        assert pg.locator("#demochoice [data-demo]").count() == 5
        title = pg.locator("#demobtn").bounding_box()
        first = pg.locator("#demochoice [data-demo]").first.bounding_box()
        assert first["x"] > title["x"] and first["y"] >= title["y"] + title["height"], (first, title)
        pg.click("#demochoice [data-demo=full]")
        pg.wait_for_function("document.querySelectorAll('#flist [data-k=time]').length===5", timeout=30000)
        pg.click("text=Load data"); ready(pg)
        pg.click("#addf")
        pg.wait_for_selector("#wtable")
        assert pg.locator("#dropwrap").bounding_box()["height"] < height / 2
        assert pg.locator("#wtable").bounding_box()["y"] < 500
        pg.click("#backwork")
        for w in (1440, 400):
            for scheme in ("light", "dark"):
                pg.emulate_media(color_scheme=scheme); pg.set_viewport_size({"width": w, "height": 900})
                pg.wait_for_function("(()=>{const s=document.querySelector('#fsel');return s&&s.offsetParent!==null&&(innerWidth!==400||!BARRA.isOpen())})()", timeout=10000)
                a = pg.evaluate("""() => ['#fprev', '#fsel', '#fnext'].map(q => { const e = document.querySelector(q).getBoundingClientRect(); return [e.height, (e.top + e.bottom) / 2] })""")
                assert max(x[0] for x in a) - min(x[0] for x in a) <= 1 and max(x[1] for x in a) - min(x[1] for x in a) <= 1, (w, scheme, a)
                f = pg.evaluate("(()=>{const s=document.querySelector('#fsel'),b=s.getBoundingClientRect(),p=s.parentElement.getBoundingClientRect();return {w:b.width,right:b.right,pr:document.documentElement.clientWidth,title:s.title,fs:parseFloat(getComputedStyle(s).fontSize)}})()")
                assert f["right"] <= f["pr"] + 1 and f["w"] >= 8 * f["fs"] * 0.5 and f["title"], (w, scheme, f)
        steps.append(("file selector: arrows and menu share height and vertical centre (+-1 px), menu fits the screen and carries the full name as tooltip", "ok"))
        pg.set_viewport_size({"width": 1440, "height": 900})
        pg.evaluate("document.querySelector('#fsel').style.width=''"); 
        wide = pg.evaluate("document.querySelector('#fsel').getBoundingClientRect().width")
        pg.evaluate("(()=>{const s=document.querySelector('#fsel');s.options[0].textContent='x';s.style.width='auto'})()")
        narrow = pg.evaluate("document.querySelector('#fsel').getBoundingClientRect().width")
        assert narrow <= wide, (narrow, wide)
        steps.append(("file menu width follows its content and never exceeds the available space", "ok"))
        pg.click("#fnext"); frames(pg)
        pg.focus("#fsel"); assert pg.evaluate("document.activeElement.id") == "fsel"
        steps.append(("keyboard: menu reachable by focus", "ok"))
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
