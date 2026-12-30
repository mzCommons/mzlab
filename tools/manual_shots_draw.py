"""Pictures of the Draw cards of the user documentation (docs/manual/tools/draw-check.md, draw-pieces.md, draw-search.md and draw-reactivity.md).

Run through tools/manual_shots.py (names: draw-check, draw-cip, draw-search, draw-evidence, draw-cut, draw-mech, draw-reactivity). Every structure is a synthetic one written here or the
invented fixture of tests/dati/hilite_disegno.json; no file is loaded. The cards live in the panel on the left of the Drawing view: each picture is the whole window
with the card of the topic open and scrolled into view.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests_e2e"))
from lib import open_labels, wait_for_js  # noqa: E402

OUT = ROOT / "docs" / "manual" / "img"
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
# a carbon with five single bonds (a drawing mistake the check reports), as a V2000 molfile
PENTA = ("\n  test\n\n  6  5  0  0  0  0  0  0  0  0999 V2000\n"
         + "".join("%10.4f%10.4f%10.4f %-3s 0  0  0  0  0  0  0  0  0  0  0  0\n" % (x, y, 0, "C") for x, y in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (0.8, 0.8)])
         + "".join("  1%3d  1  0  0  0  0\n" % k for k in range(2, 7)) + "M  END")
FX = ROOT / "tests" / "dati" / "hilite_disegno.json"
OPEN = "(()=>{const d=document.querySelector('#kframe').contentDocument;d.body.dispatchEvent(new d.defaultView.MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:200,clientY:200}))})()"


def _open_draw(pg, card: str | None = None) -> None:
    pg.click("#nav [data-v=draw]")
    pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=90000)
    if card:
        pg.wait_for_selector(card, state="attached", timeout=60000)


def _draw(pg, mol: str) -> None:
    pg.evaluate(f"m => {KJ}.setMolecule(m)", mol)
    wait_for_js(pg, f"{KJ}.editor.struct().atoms.size > 0", 30000)
    pg.wait_for_timeout(500)


def _open_card(pg, card: str) -> None:
    """The cards of the Editor menu are folded in a closed menu: the event the program uses itself shows the menu with this card open."""
    pg.evaluate("s => document.dispatchEvent(new CustomEvent('mzlab-card-open', { detail: document.querySelector(s) }))", card)


# scrolls only the nearest scrolling box around the card (scrollIntoView also moves the whole column, and the footer lands in the middle of the picture)
SCROLL = """sel => { const c = document.querySelector(sel); if (!c) return; if (c.tagName === 'DETAILS') c.open = true;
  let b = c.parentElement; while (b && !(b.scrollHeight > b.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(b).overflowY))) b = b.parentElement;
  if (!b) return; const k = c.getBoundingClientRect(), q = b.getBoundingClientRect(); if (k.top < q.top || k.bottom > q.bottom) b.scrollTop += k.top - q.top; }"""


def _shot(pg, name: str, card: str) -> None:
    """The window with `card` open and in view, its top first when it is long; no tooltip, no focus ring from a click."""
    pg.evaluate(SCROLL, card)
    pg.mouse.move(2, 2)
    pg.wait_for_timeout(600)
    pg.screenshot(path=str(OUT / name))


def shot_check(pg) -> None:
    _open_draw(pg, "#chk-run")
    _draw(pg, PENTA)
    _open_card(pg, "#chk-card")
    pg.click("#chk-run")
    pg.wait_for_selector("#chk-list li", timeout=30000)
    pg.locator("#chk-list li .chk-why").first.click()          # the remark open on its «Why?»
    _shot(pg, "draw-check.png", "#chk-card")


def shot_cip(pg) -> None:
    _open_draw(pg, "#cip-show")
    _draw(pg, "C[C@H](N)C(=O)O.C/C=C/C")                       # one centre and one double bond
    _open_card(pg, "#cip-card")
    pg.click("#cip-show")
    pg.wait_for_function("document.querySelectorAll('#cip-list li').length >= 2", timeout=30000)
    _shot(pg, "draw-cip.png", "#cip-card")


def shot_search(pg) -> None:
    _open_draw(pg)
    _draw(pg, "c1ccccc1O")
    wait_for_js(pg, "TPDraw.menu.ids().includes('sub-find-whole')", 60000)
    for _ in range(20):                                         # one right click at a time: a newer one replaces a menu still filling
        pg.evaluate(OPEN)
        try:
            pg.wait_for_selector("#ctx:not([hidden]) [data-row=sub-find-whole]", timeout=3000)
            break
        except Exception:
            pass
    pg.locator("#ctx [data-row=sub-find-whole]").click()
    pg.wait_for_selector("#sub-run", state="visible", timeout=30000)
    pg.click("#sub-run")
    pg.wait_for_selector("#sub-list li", timeout=60000)
    _shot(pg, "draw-search.png", "#sub-card")


def shot_evidence(pg) -> None:
    _open_draw(pg)
    fx = json.loads(FX.read_text(encoding="utf-8"))["request"]
    pg.evaluate("""async ([mol, layers]) => {
      const K = %s; await K.setMolecule(mol); await new Promise(r => setTimeout(r, 300));
      K.editor.selection({atoms: [...K.editor.struct().atoms.keys()]});          // without files open the colours go on the selected atoms only
      return await TPDraw.highlight(layers);
    }""" % KJ, [fx["molfile"], fx["layers"]])
    pg.wait_for_selector("#ev-card:not([hidden])", timeout=30000)
    _shot(pg, "draw-evidence.png", "#ev-card")


# page point of an atom (or of the middle of several), and of the middle of the first bond between two element labels, from Ketcher's own coordinates
PX = """(i => { const K = %s, R = K.editor.render, o1 = R.page2obj({clientX: 0, clientY: 0}), o2 = R.page2obj({clientX: 100, clientY: 100});
  const f = document.querySelector('#kframe').getBoundingClientRect(), A = [...K.editor.struct().atoms.values()], a = i.map(k => A[k].pp);
  const x = a.reduce((s, q) => s + q.x, 0) / a.length, y = a.reduce((s, q) => s + q.y, 0) / a.length;
  return [f.left + (x - o1.x) * 100 / (o2.x - o1.x), f.top + (y - o1.y) * 100 / (o2.y - o1.y)]; })""" % KJ


def _bond_point(pg, a_lbl: str, b_lbl: str) -> list[float]:
    """Middle and direction of the first bond between two element labels (for C-N: the aryl one, whose carbon has no O neighbour)."""
    return pg.evaluate("""([a_lbl, b_lbl]) => { const K = %s, st = K.editor.struct(), R = K.editor.render, o1 = R.page2obj({clientX: 0, clientY: 0}), o2 = R.page2obj({clientX: 100, clientY: 100});
      const f = document.querySelector('#kframe').getBoundingClientRect(), px = p => [f.left + (p.x - o1.x) * 100 / (o2.x - o1.x), f.top + (p.y - o1.y) * 100 / (o2.y - o1.y)];
      const nb = n => [...st.bonds.values()].filter(x => x.begin === n || x.end === n).map(x => st.atoms.get(x.begin === n ? x.end : x.begin).label);
      for (const b of st.bonds.values()) {
        const a = st.atoms.get(b.begin), c = st.atoms.get(b.end), l = [a.label, c.label];
        if (!((l[0] === a_lbl && l[1] === b_lbl) || (l[1] === a_lbl && l[0] === b_lbl))) continue;
        if (a_lbl === 'C' && b_lbl === 'N' && nb(a.label === 'C' ? b.begin : b.end).includes('O')) continue;
        const p = px(a.pp), q = px(c.pp);
        return [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2, q[0] - p[0], q[1] - p[1]];
      }
      return null; }""" % KJ, [a_lbl, b_lbl])


def shot_cut(pg) -> None:
    """Flufenacet-like drawing cut across the aryl C-N bond: the formula and mass appear under each of the two pieces."""
    _open_draw(pg)
    wait_for_js(pg, "!!document.getElementById('cut-layer')", 60000)
    open_labels(pg)
    pg.select_option("#lb-dec", "4")
    pg.keyboard.press("Escape")                                 # closes the Editor menu
    _draw(pg, "CC(C)N(C(=O)COc1nnc(s1)C(F)(F)F)c1ccc(F)cc1")
    pg.frame_locator("#kframe").locator('[data-palette="draw.cut.heading"]').click()            # the tool of the palette turns the cut line on
    wait_for_js(pg, "document.querySelector('#cut-line').getAttribute('aria-pressed') === 'true'", 15000)
    x, y, dx, dy = _bond_point(pg, "C", "N")
    n = (dx * dx + dy * dy) ** 0.5
    ux, uy = -dy / n * 30, dx / n * 30                           # a line across the bond, perpendicular, 60 px long
    pg.mouse.move(x - ux, y - uy)
    pg.mouse.down()
    pg.mouse.move(x, y, steps=4)
    pg.mouse.move(x + ux, y + uy, steps=4)
    pg.mouse.up()
    wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 24", 15000)          # 25 bonds, one cut
    pg.keyboard.press("Escape")
    pg.wait_for_timeout(500)
    _shot(pg, "draw-cut.png", "#cut-grp")


def shot_mech(pg) -> None:
    """A half-head arrow from the radical of an ionised acetone to the C-C bond it breaks."""
    _open_draw(pg)
    wait_for_js(pg, "!!document.getElementById('mech-layer')", 60000)
    atoms = [("C", 0, 0), ("C", 1, 0), ("O", 1, 1), ("C", 2, 0)]
    mol = ("\n  test\n\n  4  3  0  0  0  0  0  0  0  0999 V2000\n"
           + "".join(f"{x:10.4f}{y:10.4f}    0.0000 {e:<3} 0  0  0  0  0  0  0  0  0  0  0  0\n" for e, x, y in atoms)
           + "  1  2  1  0\n  2  3  2  0\n  2  4  1  0\nM  CHG  1   3   1\nM  RAD  1   3   2\nM  END\n")
    pg.evaluate(f"m => {KJ}.setMolecule(m)", mol)
    wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 4", 30000)
    tool = pg.frame_locator("#kframe")
    tool.locator('[data-palette="draw.mech.heading"]').press("Alt+ArrowDown")
    tool.get_by_role("menuitem", name="Fishhook arrow").click()                 # the menu of the tool: one electron, with the arrow on
    wait_for_js(pg, "document.querySelector('#mech-arrow').getAttribute('aria-pressed') === 'true'", 15000)
    a, b = pg.evaluate(f"{PX}([2])"), pg.evaluate(f"{PX}([0, 1])")
    pg.mouse.move(*a)
    pg.mouse.down()
    pg.mouse.move((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, steps=3)
    pg.mouse.move(*b, steps=3)
    pg.mouse.up()
    wait_for_js(pg, "document.querySelectorAll('#mech-list li').length === 1", 15000)
    pg.keyboard.press("Escape")
    _shot(pg, "draw-mech.png", "#mech-grp")


def shot_reactivity(pg) -> None:
    """The Reactivity tab with the atom values of phenol: needs `chem` and `molkit` in site/static/wasm-feat."""
    _open_draw(pg)
    _draw(pg, "Oc1ccccc1")
    pg.click("#draw-reactivity")
    wait_for_js(pg, "!document.querySelector('#fk-out').hidden", 60000)
    _shot(pg, "draw-reactivity.png", "#fk-grp")


SHOTS = {"draw-check": shot_check, "draw-cip": shot_cip, "draw-search": shot_search, "draw-evidence": shot_evidence, "draw-cut": shot_cut, "draw-mech": shot_mech, "draw-reactivity": shot_reactivity}
