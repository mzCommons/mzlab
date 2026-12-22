"""The leaf of the empty file list (#fl-hint): one line drawing drawn horizontal, tinted from the accent token, inside its box in both themes; still under reduced motion (the test page)."""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_foglia.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8982, wd="/tmp/wd_foglia")
try:
    with sync_playwright() as p:
        pg = r.page(p, touch=True, viewport={"width": 1280, "height": 900})
        pg.evaluate("document.getElementById('fl-hint').hidden = false")
        S = "#fl-hint svg.leaf"
        def shape():
            assert pg.locator(S).count() == 1 and pg.locator("svg.leaf").count() == 1, "one leaf, one definition"
            wait_for_js(pg, "window.LEAFWIND && document.getElementById('fl-hint').dataset.leafLive === '1'")
            pg.evaluate("LEAFWIND.replay('ginkgo')")
            v = pg.evaluate(f"""(() => {{ const s = document.querySelector('{S}'), sw = parseFloat(getComputedStyle(s.querySelector('path:not(.lf)')).strokeWidth), r = s.getBoundingClientRect(), b = s.querySelector('.lf').getBoundingClientRect();
              return {{w: s.clientWidth, h: s.clientHeight, hid: s.getAttribute('aria-hidden'), sw, paths: s.querySelectorAll('path').length, inside: [b.left - r.left, b.top - r.top, r.right - b.right, r.bottom - b.bottom]}}; }})()""")
            assert v["w"] == 72 and v["h"] == 48 and v["hid"] == "true" and v["sw"] == 1.5, v
            assert all(x >= 0 for x in v["inside"]), ("the leaf does not fit its box", v)
            assert v["w"] > 1.4 * v["h"], ("the leaf is not drawn horizontal", v)
            for kind in pg.evaluate("window.LEAFWIND.species"):
                pg.evaluate("(k) => window.LEAFWIND.replay(k)", kind)
                box = pg.evaluate(f"""(() => {{ const s = document.querySelector('{S}'), r = s.getBoundingClientRect(), b = s.querySelector('.lf').getBoundingClientRect();
                  return [b.left - r.left, b.top - r.top, r.right - b.right, r.bottom - b.bottom]; }})()""")
                assert all(x >= 0 for x in box), (kind, box)
        step("one 72x48 svg, aria-hidden, 1.5 px stroke, every named specimen horizontal and inside box", shape)
        def still():
            v = pg.evaluate(f"""[...document.querySelectorAll('{S}, {S} *')].map(e => {{ const c = getComputedStyle(e); return [e.tagName, c.animationName, c.transitionDuration, e.getAnimations().length]; }})""")
            assert all(a[1] == "none" and set(a[2].split(", ")) <= {"0s"} and a[3] == 0 for a in v), v
            assert pg.evaluate(f"document.querySelectorAll('{S} animate, {S} animateTransform, {S} set').length") == 0
            assert pg.evaluate("window.LEAFWIND && !window.LEAFWIND.state().active")
        step("still under reduced motion: no animation, no transition, 0% CPU", still)
        def tokens():
            for th in ("light", "dark"):
                pg.evaluate(f"document.documentElement.setAttribute('data-theme', '{th}')"); frames(pg, 2)
                c = pg.evaluate(f"""(() => {{ const s = document.querySelector('{S}'), f = getComputedStyle(s.querySelector('.lf')); return [getComputedStyle(s).color, f.fill, f.fillOpacity, getComputedStyle(document.documentElement).getPropertyValue('--accent').trim()]; }})()""")
                assert c[2] and 0 < float(c[2]) <= .15 and c[1] != "none", (th, c)
        step("a faint tint of the accent token and the muted line, in the light and the dark theme", tokens)
        def guests():
            kinds = pg.evaluate("LEAFWIND.guests")
            assert len(set(kinds)) == 80
            for kind in kinds:
                pg.evaluate("k => LEAFWIND.replay(k)", kind)
                state = pg.evaluate("LEAFWIND.state()")
                assert state["kind"] == kind and not state["active"], state
                assert pg.evaluate("""() => {
                  const b = document.querySelector('#fl-hint svg.leaf').getBBox();
                  return b.x >= 0 && b.y >= 0 && b.x+b.width <= 72 && b.y+b.height <= 48;
                }"""), kind
            pg.evaluate("LEAFWIND.replay('maple')")
            assert pg.locator(S + " .lf").count() == 1
        step("all seasonal silhouettes fit, stay still and switch back to a leaf", guests)
        def cycles():
            offset, draws = pg.evaluate("""() => {
              const key = 'mzlab.home.season.' + Math.floor(((new Date().getMonth()+1)%12)/3);
              if (!sessionStorage.getItem(key)) LEAFWIND.replay();
              const remaining = sessionStorage.getItem(key).length - 1;
              return [remaining, Array.from({length: 192}, () => { LEAFWIND.replay(); return LEAFWIND.state().kind; })];
            }""")
            assert all(a != b for a,b in zip(draws, draws[1:]))
            assert all(len(set(draws[i:i+20])) == 20 for i in range(offset, offset+160, 20))
        step("all 20 seasonal drawings per shuffle, no consecutive repeats", cycles)
        def interactions():
            pg.evaluate("LEAFWIND.replay('flower-4')")
            svg = pg.locator(S)
            svg.click()
            assert not pg.evaluate("LEAFWIND.state().active"), "reduced motion"
            pg.emulate_media(reduced_motion="no-preference")
            pg.evaluate("QA11Y.apply(QA11Y.read())")
            svg.click(position={"x": 2, "y": 2})
            assert not pg.evaluate("LEAFWIND.state().active"), "empty corner"
            pg.locator("#fl-hint span[data-i18n]").dispatch_event("click")
            assert not pg.evaluate("LEAFWIND.state().active"), "only the drawing reacts"
            svg.click(position={"x": 22, "y": 24})
            wait_for_js(pg, "LEAFWIND.state().y < -12 && LEAFWIND.state().x > 0", 2000)
            wait_for_js(pg, "!LEAFWIND.state().active", 5000)
            pg.set_viewport_size({"width": 1024, "height": 768})
            svg.tap()
            wait_for_js(pg, "LEAFWIND.state().y < -12", 2000)
            pg.emulate_media(reduced_motion="reduce")
            wait_for_js(pg, "!LEAFWIND.state().active", 2000)
            assert pg.evaluate("LEAFWIND.state().y === 0")
        step("direct click and tablet tap lift the flower, respecting reduced motion", interactions)
        def pass_over():
            pg.evaluate("LEAFWIND.replay('flower-4')")
            pg.emulate_media(reduced_motion="no-preference")
            wait_for_js(pg, "document.querySelector('#fl-hint svg.leaf').style.touchAction === 'none'")
            result = pg.evaluate("""() => {
              const svg = document.querySelector('#fl-hint svg.leaf'), box = svg.getBoundingClientRect();
              const hint = svg.parentElement;
              let ms = 0;
              function move(x, y = 0, buttons = 0) {
                const event = new PointerEvent('pointermove', {pointerType:'mouse', isPrimary:true, buttons,
                  clientX:box.left + 36 + x, clientY:box.top + 24 + y});
                Object.defineProperty(event, 'timeStamp', {value:ms += 16});
                hint.dispatchEvent(event);
              }
              move(-20, -90); move(20, -90);
              hint.dispatchEvent(new PointerEvent('pointerleave'));
              move(0); move(0); move(.5); move(20, 0, 1);
              const quiet = !LEAFWIND.state().active;
              move(-20); move(0); move(20);
              return [quiet, LEAFWIND.state().active];
            }""")
            assert result == [True, True], result
            wait_for_js(pg, "LEAFWIND.state().active && 0 < LEAFWIND.state().x && LEAFWIND.state().x < 150 && LEAFWIND.state().y < 0", 2000)
            wait_for_js(pg, "!LEAFWIND.state().active", 5000)
            assert pg.evaluate("LEAFWIND.state().x === 0 && LEAFWIND.state().y === 0"), pg.evaluate("LEAFWIND.state()")
        step("a close stroke pushes the flower and it recenters, distant motion, jitter and drags do not", pass_over)
        def slow_touch():
            pg.emulate_media(reduced_motion="reduce")
            wait_for_js(pg, "!document.querySelector('#fl-hint svg.leaf').style.touchAction")
            pg.evaluate("LEAFWIND.replay('snow-18')")
            pg.emulate_media(reduced_motion="no-preference")
            wait_for_js(pg, "document.querySelector('#fl-hint svg.leaf').style.touchAction === 'none'")
            wait_for_js(pg, "!LEAFWIND.state().active", 6000)
            pg.evaluate("""() => {
              const svg = document.querySelector('#fl-hint svg.leaf'), r = svg.getBoundingClientRect();
              const x = r.left + r.width/2, y = r.top + r.height/2;
              window._beforeLeaf = document.activeElement;
              let time = 0;
              window._moveLeaf = (dx,dy) => {
                const ev = new PointerEvent('pointermove', {isPrimary:true, pointerType:'touch', buttons:1,
                  bubbles:true, clientX:x+dx, clientY:y+dy});
                Object.defineProperty(ev,'timeStamp',{value:time+=16});
                svg.dispatchEvent(ev);
              };
              window._maxLeaf = [0, 0];
              for (let i=-5; i<=5; i++) _moveLeaf(3*i, -i);
            }""")
            # Slow primary touch, still held: the object is nudged along the stroke, never attached.
            wait_for_js(pg, "LEAFWIND.state().x > 0 && LEAFWIND.state().y < 0 && LEAFWIND.state().regime === 'wind'", 2000)
            assert pg.evaluate("LEAFWIND.state().regime !== 'magnet' && _beforeLeaf === document.activeElement")
            wait_for_js(pg, "!LEAFWIND.state().active", 5000)
            assert pg.evaluate("LEAFWIND.state().x === 0 && LEAFWIND.state().y === 0"), pg.evaluate("LEAFWIND.state()")
            # A held pointer that stays still does not pull it back or drag it.
            pg.evaluate("_moveLeaf(15,-5); _moveLeaf(15,-5)")
            assert pg.evaluate("!LEAFWIND.state().active")
            pg.emulate_media(reduced_motion="reduce")
            wait_for_js(pg, "!LEAFWIND.state().active && !document.querySelector('#fl-hint svg.leaf').style.touchAction")
            pg.evaluate("_moveLeaf(0,0); _moveLeaf(4,-4)")
            assert pg.evaluate("LEAFWIND.state().regime === 'idle'")
        step("slow touch only nudges the icon, never attaches, and reduced motion stops tracking", slow_touch)
        def snow_name():
            def idle(ms):   # a wait on the clock of the page, not a fixed pause
                pg.evaluate("window._t0 = performance.now()"); wait_for_js(pg, f"performance.now() - window._t0 > {ms}", ms + 8000)
            pg.emulate_media(reduced_motion="no-preference")
            pg.evaluate("LEAFWIND.replay('snow-4')")
            wait_for_js(pg, "!LEAFWIND.state().active", 8000)
            assert pg.evaluate("document.querySelector('#fl-hint svg.leaf').dataset.tip").endswith("P1e")
            box = pg.locator("#fl-hint svg.leaf").bounding_box()
            cx, cy = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
            # short pass: in and out before the delay, no tooltip
            pg.mouse.move(cx, cy - 80); idle(150); pg.mouse.move(cx, cy); idle(300); pg.mouse.move(cx, cy - 80)
            idle(2500)
            assert pg.evaluate("document.getElementById('qtip').hidden")
            # dwell: shown after about 700 ms, with the class code. The pile (leaf-pile.js) sends the next object about 2 s after a landing, so the crystal lands again first and the whole dwell is inside that time
            pg.mouse.move(5, 5)
            pg.evaluate("LEAFWIND.replay('snow-4')")
            wait_for_js(pg, "!LEAFWIND.state().active", 8000)
            box = pg.locator("#fl-hint svg.leaf").bounding_box()
            cx, cy = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
            pg.mouse.move(cx, cy - 80); idle(150); pg.mouse.move(cx, cy, steps=10)   # in steps, as a hand arrives: the leaf may stir under it and the name comes once it rests
            assert pg.evaluate("document.getElementById('qtip').hidden")   # not at once: the delay comes first
            SNAP = pg.evaluate("""(() => { const s = document.querySelector('#fl-hint svg.leaf'), r = s.getBoundingClientRect(); return JSON.stringify({ tip: !!s.dataset.tip, box: [r.left, r.top], want: [%f, %f], st: LEAFWIND.state(), hov: s.matches(':hover'), hit: (document.elementFromPoint(%f, %f) || {}).tagName }); })()""" % (cx, cy, cx, cy))
            try: wait_for_js(pg, "!document.getElementById('qtip').hidden", 8000)
            except Exception: raise AssertionError(SNAP + ' | ' + pg.evaluate("""(() => { const s = document.querySelector('#fl-hint svg.leaf'), r = s.getBoundingClientRect(); return JSON.stringify({ tip: s.dataset.tip, box: [r.left, r.top, r.width, r.height], want: [%f, %f], st: LEAFWIND.state(), hov: s.matches(':hover'), hit: (document.elementFromPoint(%f, %f) || {}).tagName }); })()""" % (cx, cy, cx, cy)))
            assert "Ordinary dendritic crystal" in pg.evaluate("document.getElementById('qtip').textContent")
            # a replay removes the name and the tooltip with it
            pg.evaluate("LEAFWIND.replay('snow-6')")
            assert pg.evaluate("document.getElementById('qtip').hidden && !document.querySelector('#fl-hint svg.leaf').dataset.tip")
            # a tree leaf carries its common and scientific name once it rests
            pg.evaluate("LEAFWIND.replay('leaf-18')"); wait_for_js(pg, "!LEAFWIND.state().active", 8000)
            assert pg.evaluate("document.querySelector('#fl-hint svg.leaf').dataset.tip") == "Horse chestnut compound leaf · Aesculus hippocastanum"
            pg.evaluate("LEAFWIND.replay('flower-3')"); wait_for_js(pg, "!LEAFWIND.state().active", 8000)
            assert pg.evaluate("document.querySelector('#fl-hint svg.leaf').dataset.tip") == "Primrose flower · Primula vulgaris"
            pg.evaluate("LEAFWIND.replay('seed-9')"); wait_for_js(pg, "!LEAFWIND.state().active", 8000)
            assert pg.evaluate("document.querySelector('#fl-hint svg.leaf').dataset.tip") == "Sycamore double samara · Acer pseudoplatanus"
        step("a resting snow crystal shows its Magono-Lee class after 700 ms, a short pass or a replay does not", snow_name)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
