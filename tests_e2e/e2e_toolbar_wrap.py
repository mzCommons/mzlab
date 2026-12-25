# e2e_toolbar_wrap: the second toolbar of Data (#tools) takes no space on the empty landing and occupies ONE row with data (900-3000 px, side panel open or closed, long file names, UI zoom 1 and 1.5),
# with data its height is reserved (the work area below never moves, not after first paint, not when the panel toggles), the groups keep the order file | add | undo-redo-close ... Method, and no divider sits at a row edge
# covers: mzlab/web/app.css
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
WIDTHS = (900, 1200, 1600, 2200, 3000)
LONG = "20240912_Lab_inquinanti_FullMass_positivo_flufenacet_campione_degradato_TiO2_replica_"
# geometry of the toolbar: vertical centres of every visible control, the groups left to right, and the bottom edge of the row (= top of what follows)
PROBE = """(() => {
  const vis = e => e && !e.hidden && e.offsetParent !== null && e.getBoundingClientRect().width > 0;
  const t = document.querySelector('#tools'), tb = t.getBoundingClientRect();
  const ctl = [...t.querySelectorAll('button,select')].filter(vis).map(e => { const r = e.getBoundingClientRect(); return {id: e.id, mid: (r.top + r.bottom) / 2, left: r.left, right: r.right}; });
  const grp = ['g-file', 'g-tools', 'g-add', 'np-method'].map(id => document.getElementById(id)).filter(vis).map(e => { const r = e.getBoundingClientRect(); return {id: e.id, left: r.left, right: r.right, div: getComputedStyle(e).borderLeftWidth !== '0px' && e.id !== 'np-method'}; });
  return {top: tb.top + scrollY, bottom: tb.bottom + scrollY, h: tb.height, left: tb.left, right: tb.right, scrollW: t.scrollWidth, clientW: t.clientWidth, ctl, grp};
})()"""
def geo(pg): return pg.evaluate(PROBE)
def check_row(g, tag):
    mids = [c["mid"] for c in g["ctl"]]
    if mids: assert max(mids) - min(mids) <= 2, (tag, "controls on more than one row", [(c["id"], round(c["mid"])) for c in g["ctl"]])
    assert g["scrollW"] <= g["clientW"] + 1, (tag, "toolbar overflows its box", g["scrollW"], g["clientW"])
    ids = [x["id"] for x in g["grp"]]
    assert ids == [i for i in ("g-file", "g-tools", "g-add", "np-method") if i in ids], (tag, "group order", ids)
    for a, b in zip(g["grp"], g["grp"][1:]): assert a["right"] <= b["left"] + 1, (tag, "groups overlap", a["id"], b["id"])
    if g["grp"]:
        assert g["grp"][-1]["id"] == "np-method" and g["right"] - g["grp"][-1]["right"] < 24, (tag, "Method is not pinned right", g["grp"][-1])
        assert not g["grp"][0]["div"], (tag, "divider at the start of the row", g["grp"][0]["id"])       # a divider belongs to the group that follows another one
        for x in g["grp"][1:]: assert x["left"] > g["left"] + 40, (tag, "a divider group sits at the row start", x["id"])
r = Run(port=8854, wd="/tmp/wd_toolbarwrap")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1400, "height": 900}); pg.wait_for_selector("#tools", state="attached")
        def empty_landing():
            pg.wait_for_selector("#v-workspace[data-work=landing] #drop")
            for w in WIDTHS:
                pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 3)
                assert pg.is_hidden("#wtable") and pg.is_disabled("#np-method"), (w, "expected an empty landing")
                g = geo(pg)
                assert g["h"] == 0 and not g["ctl"], (w, "empty toolbar takes space", g)
        step("empty landing: no toolbar space at 5 widths", empty_landing)
        pg.set_input_files("#pick", [{"name": LONG + "%d.mzML" % i, "mimeType": "application/octet-stream", "buffer": open(mz("B_FullMass-t%d" % t), "rb").read()} for i, t in enumerate((0, 10, 15))])
        frames(pg, 3); pg.click("text=Load data"); ready(pg)
        def loaded():
            for z in (1, 1.5):
                pg.evaluate("z => document.documentElement.style.setProperty('--z', z)", z)
                for w in WIDTHS:
                    pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 4)
                    g = geo(pg); check_row(g, ("loaded", z, w))
                    assert g["grp"] and len(g["grp"]) == 4, (w, "groups", [x["id"] for x in g["grp"]])
                    assert abs(g["h"] - 32 * z) < 2, (z, w, "row height", g["h"])
            pg.evaluate("document.documentElement.style.removeProperty('--z')")
        step("loaded file, long names, zoom 1 and 1.5: one row, order, dividers, Method right", loaded)
        # the bottom edge of the row sampled on every frame while `fn` runs in the page (the side panel animates its width): it must be the same on all of them
        SAMPLE = """n => new Promise(ok => { const t = document.getElementById('tools'), seen = new Set(); const f = () => { const r = t.getBoundingClientRect(); seen.add(Math.round((r.top + scrollY) * 10) + ':' + Math.round(r.height * 10)); if (--n > 0) requestAnimationFrame(f); else ok([...seen]); }; document.getElementById('sb-toggle').click(); requestAnimationFrame(f); })"""
        def stable():
            for w in WIDTHS:
                pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 2)
                a = geo(pg); frames(pg, 40); b = geo(pg)            # ~600 ms of frames, not a fixed pause
                assert (a["top"], a["bottom"]) == (b["top"], b["bottom"]), (w, "the row moved after first paint", a["bottom"], b["bottom"])
                for k in ("closed", "open"):
                    seen = pg.evaluate(SAMPLE, 45); assert len(seen) == 1, (w, "the row moved while the side panel went", k, seen)
                    wait_still(pg, "#tools", 200); c = geo(pg); check_row(c, ("panel", k, w))
                    assert (c["top"], c["bottom"]) == (a["top"], a["bottom"]), (w, "the row moved when the side panel toggled", a["bottom"], c["bottom"])
        step("work area does not move after first paint nor when the side panel toggles", stable)
        def resize_sweep():
            # continuous resize: a row never doubles at any intermediate width
            for w in range(3000, 780, -111):
                pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 2)
                g = geo(pg); check_row(g, ("sweep", w)); assert g["h"] < 40, (w, "row height", g["h"])
        step("continuous resize 3000 to 800 px keeps one row", resize_sweep)
        def folded_room():
            # folded, the Add group is one «+»: it does not hold free room while the file name is cut
            seen = 0
            for w in range(1500, 780, -60):
                pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 4)
                deck, free, name, most = pg.evaluate("""(() => { const f = document.getElementById('fsel'), g = document.getElementById('g-add'), box = g.getBoundingClientRect();
                  const last = [...g.querySelectorAll('button')].filter(b => b.offsetParent).pop().getBoundingClientRect(), c = f.cloneNode(true);
                  c.style.cssText = 'position:absolute;visibility:hidden;flex:none'; f.parentNode.append(c); const most = c.offsetWidth; c.remove();
                  return [g.classList.contains('deck'), box.right - last.right, f.offsetWidth, most]; })()""")
                seen += deck; assert not deck or free < 60 or name >= most - 8, (w, "free room in the folded group", round(free), "file name", name, "of", most)
            assert seen, "the group never folded"
        step("the folded Add group leaves its room to the file name", folded_room)
        def keyboard():
            pg.set_viewport_size({"width": 900, "height": 900}); frames(pg, 3)
            pg.evaluate("window._lastAdd = [...document.querySelectorAll('#g-add button')].filter(b => b.offsetParent).pop().id"); pg.focus("#" + pg.evaluate("window._lastAdd")); frames(pg, 2)
            inview = pg.evaluate("(() => { const b = document.getElementById(window._lastAdd).getBoundingClientRect(), t = document.getElementById('tools').getBoundingClientRect(); return b.left >= t.left - 1 && b.right <= t.right + 1; })()")
            assert inview, "a focused button of the scrolling group is not brought into view"
        step("keyboard focus in the narrow row stays inside the toolbar", keyboard)
        def very_long():
            # a much longer name widens the side panel only as far as the row keeps its place (barra.js applyWidth); iPad sizes included
            add = "#addf-input" if pg.locator("#addf-input").count() else "#pick"
            pg.set_input_files(add, [{"name": LONG * 3 + "x.mzML", "mimeType": "application/octet-stream", "buffer": open(mz("B_FullMass-t60"), "rb").read()}])
            wait_for_js(pg, "E.files.filter(f => !f.gone).length >= 4", 120000); ready(pg)
            for z in (1, 1.5):
                pg.evaluate("z => document.documentElement.style.setProperty('--z', z)", z)
                for w, h in ((1024, 768), (1180, 820), (1366, 1024), (1600, 900), (3000, 900)):
                    pg.set_viewport_size({"width": w, "height": h}); frames(pg, 4)
                    # below 1100 px the panel hides by itself; opened there by hand at zoom 1.5 not even its landing width leaves the row its room
                    if (z == 1 or w >= 1100) and not pg.evaluate("document.querySelector('#v-data').classList.contains('sb-open')"): pg.click("#sb-toggle"); wait_still(pg, "#tools", 200)
                    g = geo(pg); check_row(g, ("very long name", z, w)); assert abs(g["h"] - 32 * z) < 2, (z, w, "row height", g["h"])
                    pw = pg.evaluate("document.querySelector('#v-data').classList.contains('sb-open') ? document.querySelector('#dfiles').getBoundingClientRect().width : 280")
                    assert pw >= 279, (z, w, "the panel went below its landing width", pw)
                    if z == 1 and w == 3000: assert pw > 300, ("with room to spare the names still widen the panel", pw)
            pg.evaluate("document.documentElement.style.removeProperty('--z')")
        step("a very long file name: the panel widens, the row stays one at iPad and desktop widths", very_long)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
