"""Empty file list: every drawing rests with its lowest point on the floor (the shadow), and about 2 s after a landing the next object, of another kind and from another place, comes down and stays; every object is solid (the drawings of the pile never enter one another) and the pile grows up to the top of the box, then fades out and starts again; reduced motion keeps one still object."""
# covers: mzlab/web/leaf-pile.js, mzlab/web/leaf-solid.js, mzlab/web/leaf-wind.js
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

GAP = """(k) => { LEAFWIND.replay(k); const s = document.querySelector('#fl-hint svg.leaf'), b = s.getBBox(), r = s.getBoundingClientRect(),
  sh = document.querySelector('#fl-hint .leaf-sh').getBoundingClientRect(); return sh.top + sh.height / 2 - (r.top + b.y + b.height); }"""
# the drawing itself (points along its lines, turned and moved as shown), not the 72 x 48 frame: the frame may reach past the box where the drawing is small
DRAWN = """(s) => { const m = s.getScreenCTM(), xs = [], ys = [];
  for (const q of s.querySelectorAll('path')) { const n = q.getTotalLength(); for (let d = 0; d <= n; d += n / 120) { const p = q.getPointAtLength(d).matrixTransform(m); xs.push(p.x); ys.push(p.y); } }
  return { left: Math.min(...xs), right: Math.max(...xs), top: Math.min(...ys) }; }"""
PILE = """() => { const drawn = """ + DRAWN + """, h = document.getElementById('fl-hint').getBoundingClientRect(), l =document.querySelector('#fl-hint > .leaf-pile');
  const live = document.querySelector('#fl-hint > svg.leaf');
  return { kinds: [...(l ? l.querySelectorAll('svg') : [])].map(s => s.dataset.kind).concat(document.getElementById('fl-hint').dataset.leafKind),
    inside: [...(l ? l.querySelectorAll('svg') : [])].every(s => { const r = drawn(s); return r.left >= h.left && r.right <= h.right && r.top >= h.top; }),
    tips: [...(l ? l.querySelectorAll('[data-tip]') : [])].length, hidden: l ? l.getAttribute('aria-hidden') : null, op: l ? l.style.opacity : null, n: l ? l.children.length : 0, live: !!live }; }"""
# how deep a drawn line of one object enters the solid outline of another (px), and the free height left above the pile
SOLID = """async () => { const base = document.querySelector('script[src*="leaf-wind"]'), { hull } = await import(base ? base.src.replace('leaf-wind', 'leaf-solid') : new URL('static/leaf-solid.js', document.baseURI).href);
  const items = [...document.querySelectorAll('#fl-hint > .leaf-pile > svg')].map(s => { const m = s.getScreenCTM(), pts = [];
    for (const q of s.querySelectorAll('path')) { const n = q.getTotalLength(); for (let d = 0; d <= n; d += n / 120) { const p = q.getPointAtLength(d).matrixTransform(m); pts.push([p.x, p.y]); } }
    return { pts, h: hull(pts, 0) }; });
  let deep = 0;
  for (const a of items) for (const b of items) if (a !== b) for (const p of a.pts)
    deep = Math.max(deep, Math.min(...b.h.map((q, i) => { const e = b.h[(i + 1) % b.h.length]; return ((e[0] - q[0]) * (p[1] - q[1]) - (e[1] - q[1]) * (p[0] - q[0])) / Math.hypot(e[0] - q[0], e[1] - q[1]); })));
  return { deep, free: Math.min(...items.flatMap(i => i.pts.map(p => p[1]))) - document.getElementById('fl-hint').getBoundingClientRect().top, n: items.length }; }"""
r = Run(port=8984, wd="/tmp/wd_foglia_pila")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1280, "height": 900})
        wait_for_js(pg, "window.LEAFWIND && document.querySelector('#fl-hint svg.leaf') && document.getElementById('fl-hint').dataset.leafLive === '1'")
        gaps = {k: pg.evaluate(GAP, k) for k in pg.evaluate("[...LEAFWIND.species, ...LEAFWIND.guests]")}
        bad = {k: g for k, g in gaps.items() if not -1.3 <= g <= 1.3}
        assert len(gaps) == 87 and not bad, ("a drawing does not touch the floor", bad)
        assert pg.evaluate("LEAFWIND.state().pile") == 0 and pg.evaluate(PILE)["n"] == 0, "reduced motion: one still object, no pile"
        print("OK every drawing rests on the floor")
        pg.emulate_media(reduced_motion="no-preference")
        pg.evaluate("QA11Y.apply(QA11Y.read())")
        pg.clock.install()
        pg.evaluate("LEAFWIND.replay('snow-3')")
        seen, rest_at, next_at = {}, None, None
        t = 0
        for _ in range(900):
            pg.clock.run_for(250); t += 250
            s = pg.evaluate("LEAFWIND.state()")
            if rest_at is None and s["pile"] == 0 and s["regime"] == "idle": rest_at = t
            if next_at is None and s["pile"] == 1: next_at = t
            if s["pile"] >= 3 and s["regime"] == "idle" and "three" not in seen: seen["three"] = pg.evaluate(PILE)
            if "three" in seen and next_at: break
        assert 1250 <= next_at - rest_at <= 2500, ("the next object starts about 2 s after the landing", rest_at, next_at)
        v = seen["three"]
        assert len(v["kinds"]) == 4 and len(set(v["kinds"])) == 4, ("each one is another kind", v)
        assert v["inside"] and v["tips"] == 0 and v["hidden"] == "true", v
        assert pg.evaluate(SOLID)["deep"] < .3, "the first ones do not overlap"
        print("OK next object after about 2 s, another kind, inside the box")
        faded = None
        for _ in range(900):
            pg.clock.run_for(500)
            v = pg.evaluate(PILE)
            if v["op"] == "0": faded = v; break
        assert faded and faded["n"] >= 20 and faded["inside"], ("a full pile fades out softly", faded)
        solid = pg.evaluate(SOLID)
        assert solid["deep"] < .3, ("an object enters another one", solid)
        assert 0 <= solid["free"] <= 30, ("the pile reaches the top of the box", solid)
        for _ in range(20):
            pg.clock.run_for(100)
            v = pg.evaluate(PILE)
            if v["op"] == "": break
        assert v["op"] == "" and v["live"] and pg.evaluate("LEAFWIND.state().pile") == 0 and v["n"] == 0, v
        print("OK full pile fades and starts again")
finally:
    r.close()
    r.report()
