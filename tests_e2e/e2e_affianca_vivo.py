# e2e_affianca_vivo: live reorder preview of the panel grip: the other panels slide aside while a panel is dragged (mouse, touch, keyboard), a dashed box marks
# the drop, Esc cancels and everything returns; at 1400 and 390 px; near the window edge the page scrolls while a panel is held (390 px, short window). MZLAB_SHOT_DIR=dir also writes the mid-drag screenshots (deviceScaleFactor 2) there.
# covers: mzlab/web/arrange.js, mzlab/web/arrange-tasti.js, mzlab/web/arrange-edge.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
SHOTS = os.environ.get("MZLAB_SHOT_DIR")
r = Run(port=8881, wd="/tmp/wd_affianca_vivo")
try:
    with sync_playwright() as p:
        pg = r.page(p, touch=True, device_scale_factor=2)
        pg.set_input_files("#pick", [mz(f) for f in FILES])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("E.panels.filter(q => q.type === 'spec').slice(1).forEach(q => q.close && q.close())"); wait_for_js(pg, "stackOrder().length === 2")
        order = lambda: pg.evaluate("stackOrder().map(q => q.id)")
        settled = "stackOrder().every(q => !q.el.style.transform && q.el.getBoundingClientRect().right <= innerWidth + 1 && Math.abs(q.el.getBoundingClientRect().top - document.querySelector('#dpanels').getBoundingClientRect().top - q.y) < 1.5) && !document.querySelector('.arrange-prev') && !document.querySelector('#dpanels.arrange-live')"
        rect = lambda i: pg.evaluate("(i) => { const r = stackOrder()[i].el.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; }", i)
        top, bot = order()
        # the middle of the handle, once it is on top and has stayed put for 12 frames: after a change of width the bars above can still wrap and push the panels down
        def grip(i):
            r = pg.evaluate("""(i) => new Promise(done => { let last = "", still = 0, n = 0; const f = () => {
              const q = stackOrder()[i]; q.el.dispatchEvent(new MouseEvent('mouseover')); const g = q.el.querySelector('.arrange-grip'), r = g.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
              const top = document.elementFromPoint(x, y), key = x + "," + y; still = key === last && (y > innerHeight || g.contains(top)) ? still + 1 : 0; last = key;
              if (still >= 12) done({ at: [x, y] }); else if (++n > 1200) done({ at: null, top: top && top.outerHTML.slice(0, 120), key }); else requestAnimationFrame(f); }; f(); })""", i)
            assert r["at"], ("the handle is covered or never stops moving", r)
            return r["at"]
        live = lambda: pg.evaluate("document.querySelector('#arrange-live').textContent")
        def shot(name):
            if SHOTS: os.makedirs(SHOTS, exist_ok=True); pg.screenshot(path=os.path.join(SHOTS, name + ".png"))
        for W in (1400, 390):
            pg.set_viewport_size({"width": W, "height": 2200}); wait_for_js(pg, settled)
            tag = f"{W}px: "
            def lower():
                wait_for_js(pg, settled); t0, b0 = rect(0), rect(1)
                g = grip(0); pg.mouse.move(*g); pg.mouse.down(); pg.mouse.move(g[0] + 20, g[1] + 20, steps=3)
                pg.mouse.move(b0[0] + b0[2] * 0.5, b0[1] + b0[3] * 0.9, steps=6)
                wait_for_js(pg, "document.querySelector('.arrange-prev') !== null")
                b1, prev, d1 = rect(1), pg.evaluate("(() => { const r = document.querySelector('.arrange-prev').getBoundingClientRect(); return [r.x, r.y, r.width, r.height] })()"), rect(0)
                assert b1[1] < b0[1] - 5, ("panel 2 did not move up during the drag", b0, b1)
                assert prev[1] >= b1[1] + b1[3] - 1, ("the placeholder is not below the panel that moved up", prev, b1)
                assert abs(prev[1] - (t0[1] + b0[3] + (b0[1] - t0[1] - t0[3]))) < 3, ("the placeholder is not at the final position", prev, t0, b0)
                assert abs(d1[1] - t0[1]) > 5, ("the dragged panel does not follow the pointer", d1, t0)
                shot(f"drag-{W}")
                pg.mouse.up(); wait_for_js(pg, settled)
                assert order() == [bot, top], order()
                assert abs(rect(1)[1] - prev[1]) < 3, ("the panel did not land at the placeholder", rect(1))
            step(tag + "TIC dragged below its spectrum: the spectrum moves up during the drag, the placeholder is at the final position, the drop lands there", lower)
            def back():
                wait_for_js(pg, settled); b0 = rect(1); g = grip(0)       # now the spectrum is first
                pg.mouse.move(*g); pg.mouse.down(); pg.mouse.move(g[0] + 20, g[1] + 20, steps=3); pg.mouse.move(b0[0] + b0[2] * 0.5, b0[1] + b0[3] * 0.9, steps=6)
                wait_for_js(pg, "document.querySelector('.arrange-prev') !== null")
                pg.keyboard.press("Escape"); wait_for_js(pg, settled); pg.mouse.up()
                assert order() == [bot, top], order()
                assert pg.evaluate("stackOrder().every(q => !q.el.style.transform && !q.el.classList.contains('arrange-drag'))")
            step(tag + "Esc during the drag puts everything back", back)
            def touch():
                wait_for_js(pg, settled); b0 = rect(1); g = grip(0); cdp = pg.context.new_cdp_session(pg)
                pt = lambda x, y: [{"x": x, "y": y, "id": 1}]
                cdp.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": pt(*g)})
                for k in range(1, 7): cdp.send("Input.dispatchTouchEvent", {"type": "touchMove", "touchPoints": pt(g[0] + (b0[0] + b0[2] * 0.5 - g[0]) * k / 6, g[1] + (b0[1] + b0[3] * 0.9 - g[1]) * k / 6)})
                wait_for_js(pg, "document.querySelector('.arrange-prev') !== null")
                cdp.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []}); wait_for_js(pg, settled)
                assert order() == [top, bot], order()
            step(tag + "touch: the same drag with a finger moves the panel back below", touch)
            def keys():
                wait_for_js(pg, settled); b0 = rect(1)
                pg.evaluate("stackOrder()[0].el.querySelector('.arrange-grip').focus()"); pg.keyboard.press("Space")
                wait_for_js(pg, "document.querySelector('#arrange-live').textContent.includes('picked up')")
                assert not pg.evaluate("document.querySelector('.arrange-menu')"), "Space opened the menu"
                pg.keyboard.press("ArrowDown"); wait_for_js(pg, "document.querySelector('.arrange-prev') !== null")
                assert rect(1)[1] < b0[1] - 5, ("the other panel did not move up", b0, rect(1))
                wait_for_js(pg, "document.querySelector('#arrange-live').textContent.includes('row')")
                shot(f"keys-{W}")
                pg.keyboard.press("Escape"); wait_for_js(pg, settled)
                assert order() == [top, bot], order(); wait_for_js(pg, "document.querySelector('#arrange-live').textContent.includes('cancelled')")
                pg.keyboard.press("Space"); pg.keyboard.press("ArrowDown"); wait_for_js(pg, "document.querySelector('.arrange-prev') !== null"); pg.keyboard.press("Space")
                wait_for_js(pg, f"stackOrder()[0].id === {bot}"); wait_for_js(pg, settled)
                assert order() == [bot, top], order()
                assert pg.evaluate("document.activeElement.classList.contains('arrange-grip')"), "focus lost"
                pg.keyboard.press("Space"); pg.keyboard.press("ArrowUp"); wait_for_js(pg, "document.querySelector('.arrange-prev') !== null"); pg.keyboard.press("Space")
                wait_for_js(pg, f"stackOrder()[0].id === {top}"); wait_for_js(pg, settled)
            step(tag + "keyboard: Space picks up (no menu), ArrowDown moves with the preview and an announcement, Escape cancels, Space drops", keys)
            def calm():
                # the test browser asks for reduced motion: the others jump, no transition
                wait_for_js(pg, settled); g = grip(0); b0 = rect(1)
                pg.mouse.move(*g); pg.mouse.down(); pg.mouse.move(g[0] + 20, g[1] + 20, steps=3); pg.mouse.move(b0[0] + b0[2] * 0.5, b0[1] + b0[3] * 0.9, steps=4)
                wait_for_js(pg, "document.querySelector('.arrange-prev') !== null")
                dur = pg.evaluate("getComputedStyle(stackOrder()[1].el).transitionDuration")
                pg.keyboard.press("Escape"); wait_for_js(pg, settled); pg.mouse.up()
                assert set(dur.split(", ")) == {"0s"}, dur
            step(tag + "reduced motion: no animation, only the jump", calm)
        def edge():
            # 390 px and a window shorter than the stack: hold the TIC near the bottom edge and keep still; the page scrolls by itself
            pg.set_viewport_size({"width": 390, "height": 560}); wait_for_js(pg, settled)
            # automatic heights shrink with the window: the user keeps two high panels
            pg.evaluate("(() => { stackOrder().forEach(p => { p.h = 420; }); relayout(); fitHost(); scrollTo(0, 0); })()"); wait_for_js(pg, settled)
            assert pg.evaluate("document.documentElement.scrollHeight > innerHeight + 200"), "the stack is not taller than the window"
            sc = lambda: pg.evaluate("document.scrollingElement.scrollTop")
            # scroll made over n frames (the edge scroll runs on FRAME: frames, not milliseconds)
            during = lambda n: pg.evaluate("(n) => new Promise(r => { const a = document.scrollingElement.scrollTop; let k = 0; const f = () => ++k < n ? FRAME.next(f) : r(document.scrollingElement.scrollTop - a); FRAME.next(f); })", n)
            end = pg.evaluate("document.scrollingElement.scrollHeight - innerHeight")           # the range before the pick-up: the scroll stops there
            g = grip(0); off = g[1] - rect(0)[1]; y = 560 - 8
            pg.mouse.move(*g); pg.mouse.down(); pg.mouse.move(g[0] + 10, g[1] + 20, steps=3); pg.mouse.move(g[0] + 10, y, steps=6)
            wait_for_js(pg, "document.scrollingElement.scrollTop > 150")
            s1 = sc(); wait_for_js(pg, f"document.scrollingElement.scrollTop > {min(s1 + 40, end - 1)}")    # still scrolling with the pointer at rest, or already at the end
            assert abs(rect(0)[1] + off - y) < 30, ("the held panel does not stay under the pointer while the page scrolls", rect(0), y)
            wait_for_js(pg, "document.querySelector('.arrange-prev') !== null")
            pg.keyboard.press("Escape"); wait_for_js(pg, settled); moved = during(8)
            assert moved == 0, ("Esc did not stop the scroll", moved)
            assert order() == [top, bot], order()
            pg.mouse.up(); pg.evaluate("scrollTo(0, 0)"); wait_for_js(pg, settled)
            # reduced motion (the test browser): the same fixed step every frame; with motion the step grows toward the edge
            # 30 px from the edge (inside the zone) the pointer ends on the bottom band of the spectrum; the scroll stops at the range of the pick-up (the floating panel does not grow the page)
            top_max = pg.evaluate("document.scrollingElement.scrollHeight - innerHeight")
            g = grip(0); pg.mouse.move(*g); pg.mouse.down(); pg.mouse.move(g[0] + 10, g[1] + 20, steps=3); pg.mouse.move(g[0] + 10, 560 - 30, steps=6)
            wait_for_js(pg, f"document.scrollingElement.scrollTop >= {top_max} - 1"); during(8)
            assert sc() <= top_max + 1, ("scrolled past the range of the pick-up", sc(), top_max)
            prev = pg.evaluate("(() => { const r = document.querySelector('.arrange-prev').getBoundingClientRect(); return [r.y, r.height] })()")
            b = rect(1); assert prev[0] >= b[1] + b[3] - 1, ("the drop place is not below the last panel after the scroll", prev, b)
            pg.mouse.up(); wait_for_js(pg, settled)
            assert order() == [bot, top], ("the drop past the visible part did not land", order())
            # back, and a step with motion: faster at the very edge than at the inner border of the zone
            # the grip of the second panel can lie below the short window: bring it to 60 px from the bottom, as a hand would
            pg.evaluate("scrollTo(0, 0)"); wait_for_js(pg, settled); pg.evaluate("(y) => scrollTo(0, Math.max(0, y - 500))", grip(1)[1]); wait_for_js(pg, settled); g = grip(1); pg.mouse.move(*g); pg.mouse.down(); pg.mouse.move(g[0] + 10, g[1] - 20, steps=3)
            pg.mouse.move(g[0] + 10, 100, steps=6); pg.mouse.up(); wait_for_js(pg, settled); assert order() == [top, bot], order()
            pg.emulate_media(reduced_motion="no-preference"); a11y = pg.evaluate("(() => { const v = document.documentElement.getAttribute('data-a11y-reduce'); document.documentElement.removeAttribute('data-a11y-reduce'); return v; })()")
            assert not pg.evaluate("FRAME.calm()"), "reduced motion still on"
            speed = []
            for yy in (560 - 44, 560 - 2):
                pg.evaluate("scrollTo(0, 0)"); wait_for_js(pg, settled); g = grip(0)
                pg.mouse.move(*g); pg.mouse.down(); pg.mouse.move(g[0] + 10, g[1] + 20, steps=3); pg.mouse.move(g[0] + 10, yy, steps=4)
                speed.append(during(6))
                pg.keyboard.press("Escape"); pg.mouse.up(); wait_for_js(pg, settled)
            pg.emulate_media(reduced_motion="reduce")
            if a11y is not None: pg.evaluate("(v) => document.documentElement.setAttribute('data-a11y-reduce', v)", a11y)
            assert 0 < speed[0] < speed[1], ("the scroll does not grow toward the edge", speed)
            assert order() == [top, bot], order()
        step("390px, short window: the page scrolls near the edge while a panel is held, the panel and the drop place follow, Esc stops it", edge)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
