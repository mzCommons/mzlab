"""Drawing: the two rare parts of Ketcher (the macromolecules editor and the 3D viewer, tools/ketcher_on_demand.py) load on their first use or with the
tool group that shows their button, both windows work, and a part that cannot be had says so and leaves the drawing."""
# covers: mzlab/web/vendor/ketcher/assets/index-CVWz0NsB.js, mzlab/web/disegno-rari.js, mzlab/web/draw.js, tools/site_packs.py
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
SMI = "CC(N)C(=O)O"
MONOMER, VIEWER = "index.modern-55d8e3ef", "index.modern-DXch"
r = Run(port=9163, wd="/tmp/wd_rare_parts")


def opened(p, groups=None, blocked=False):
    """A new browser with the tool `groups` on, Draw open and a molecule in it: (page, names of the rare files asked)."""
    pg, asked = r.page(p), []
    pg.set_viewport_size({"width": 1440, "height": 900})
    pg.context.on("request", lambda q: asked.append(q.url.rsplit("/", 1)[-1]) if "index.modern-" in q.url else None)
    if blocked: pg.context.route("**/index.modern-*", lambda q: q.abort())
    pg.evaluate("g => { localStorage.setItem(NOMI.KEY('draw.tools'), JSON.stringify(g)); }", groups or {})
    pg.click("#nav [data-v=draw]")
    pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
    pg.evaluate("s => %s.setMolecule(s)" % KJ, SMI)
    wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 6", timeout=8000)
    return pg, asked


def viewer(pg):
    pg.frame_locator("#kframe").locator('[data-testid="3D Viewer button"]').click()


def monomer(pg):
    pg.evaluate("() => { %s.editor.selection({ atoms: [0, 1, 2, 3, 4, 5], bonds: [0, 1, 2, 3, 4] }); }" % KJ)
    pg.evaluate("() => { document.querySelector('#kframe').contentDocument.querySelector('[data-testid=\"create-monomer\"]').click(); }")


try:
    with sync_playwright() as p:
        def nothing():
            pg, asked = opened(p)
            hold(pg, 1000)
            assert not asked, ("an ordinary drawing takes neither part", asked)
            # the button is hidden, the window can still be asked for (Ctrl+M): the file comes at that moment
            monomer(pg)
            pg.frame_locator("#kframe").locator('[data-testid="monomer-creation-wizard"]').wait_for(timeout=20000)
            assert any(a.startswith(MONOMER) for a in asked) and not any(a.startswith(VIEWER) for a in asked), asked
        step("an ordinary drawing loads neither part; the monomer window loads its own when it opens", nothing)

        def ahead():
            pg, asked = opened(p, {"bio": True, "calc": True})
            wait_for_js(pg, f"(n => ['{MONOMER}', '{VIEWER}'].every(p => n.some(u => u.includes(p))))(document.querySelector('#kframe').contentWindow.performance.getEntriesByType('resource').map(e => e.name))", timeout=20000)
            assert any(a.startswith(MONOMER) for a in asked) and any(a.startswith(VIEWER) for a in asked), ("both taken ahead", asked)
            viewer(pg)
            pg.frame_locator("#kframe").locator('[class*="miewContainer"] canvas').first.wait_for(timeout=20000)
            r.errs[:] = [e for e in r.errs if "THREE.WebGLRenderer" not in str(e)]      # a notice of the viewer's own library
        step("the groups that show the buttons take the parts ahead, and the 3D viewer opens", ahead)

        def refused():
            pg, asked = opened(p, {"bio": True, "calc": True}, blocked=True)
            k = pg.frame_locator("#kframe")
            viewer(pg)
            k.get_by_role("alert").filter(has_text="could not be loaded").first.wait_for(timeout=10000)
            pg.keyboard.press("Escape"); hold(pg, 300)
            if k.locator('[data-testid="close-icon"]').count(): k.locator('[data-testid="close-icon"]').first.click()
            monomer(pg); wait_for_js(pg, "document.querySelector('#kframe').contentWindow.mzlabMonomers === -1", timeout=10000); hold(pg, 300)
            assert k.locator('[data-testid="monomer-creation-wizard"]').count() == 0, "the window closes by itself"
            assert pg.evaluate(f"{KJ}.editor.struct().atoms.size") == 6 and len(pg.evaluate(f"{KJ}.getSmiles()")) == len(SMI), "the drawing is as it was"
            # the two files refused above, and what the editor says about them
            known = ("index.modern-", "net::ERR_FAILED", "could not be loaded")
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
            r.errs[:] = [e for e in r.errs if not any(k in str(e) for k in known)]
        step("a part that cannot be had: a message, and the drawing stays", refused)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
