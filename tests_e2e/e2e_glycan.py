"""Glycan compositions of a spectrum: the dialog of the spectrum menu, on an MS² scan and on an MS¹ peak, with the real engine."""
# covers: mzlab/web/glycan.js, mzlab/web/rust-glycan.js, mzlab/web/spettro.js
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load, synth

# Calculated ions of sialyllactose with a free end ([M+H]+), one peak that no fragment explains and one under the noise cut
SCAN = """async () => {
  await loadScript('panel-menu.js');
  const ms1 = E.panels.find(p => p.type === 'spec' && p.level === 1), d = await DDA.get(ms1.k);
  const p = window._product = E.panels.find(p => p.type === 'spec' && p.level === 2);
  await DDA.selectMs2(p, d.sid[0]);
  DDA.scanData = async p => {
    const mz = [90.1, 163.0601, 200.2, 274.0921, 292.1027, 454.1555], y = [0.5, 30, 12, 100, 60, 40];
    p._scan = { sid: p.sid, prec: 634.2189, mz, y };
    return { mz, y, scans: 1, scan: p._scan, sid: p.sid };
  };
  p.thr = 0; p.zoom = null;
  await draw(p);
  window._ask = (p, i) => {
    const a = p._a, m = i == null ? null : a.data[0].d.mz[i], c = { view: 'spec', p, a, has: m != null, m, lab: m == null ? '…' : m.toFixed(4), e: { clientX: 80, clientY: 60, preventDefault() {} }, px: 80, py: 60, pol: 1 };
    menu(c.e, AZIONI.forContext(c));
  };
}"""

r = Run(port=free_port(), wd="/tmp/wd_glycan")
try:
    with sync_playwright() as p:
        pg = r.page(p, flow_hidden=True, touch=True, viewport={"width": 1440, "height": 900})
        load(pg, [synth("ms2_annotations") / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        pg.evaluate("setTab('full')")
        ready(pg)
        pg.evaluate(SCAN)
        wait_for_js(pg, "_product._a.data[0].d.mz.length === 6")
        dlg = pg.locator("#glycan")
        status = dlg.locator("[role=status]")

        pg.evaluate("_ask(_product, 3)")
        pg.locator('#ctx [data-azione="menu.ms2Formulas"]').focus()
        pg.keyboard.press("ArrowRight")
        pg.locator('#ctx [data-azione="spec.glycan"]').click()
        dlg.wait_for()
        assert dlg.locator("[name=mz]").input_value().startswith("634.21")
        assert dlg.locator("[name=adducts]").evaluate("e => e === document.activeElement")
        dlg.locator("[name=adducts]").fill("[M+H]+")
        pg.keyboard.press("Enter")
        dlg.locator("tbody tr").first.wait_for()
        rows = dlg.locator("tbody tr").all_inner_texts()
        assert len(rows) == 2 and rows[0].startswith("Hex2NeuAc1") and "Fragments show every residue" in rows[0], rows
        assert "Contradicted by NeuAc" in rows[1] and "Hex2NeuAc1" in rows[1], rows  # the isomer with the same atoms stays listed, with the reason
        assert "Hex2NeuAc1 is the only composition left among the residues searched" in status.inner_text() and "linkages are not determined" in status.inner_text()
        print("MS² scan: composition, contradicted isomer and open structure OK")

        for w, hgt in [(1280, 800), (1440, 900), (1180, 820), (820, 1180), (390, 844)]:
            pg.set_viewport_size({"width": w, "height": hgt})
            box = dlg.bounding_box()
            assert box["x"] >= 0 and box["y"] >= 0 and box["x"] + box["width"] <= w and box["y"] + box["height"] <= hgt, (w, hgt, box)
            assert dlg.evaluate("e => e.scrollWidth <= e.clientWidth"), (w, hgt)
        pg.set_viewport_size({"width": 1180, "height": 820})
        dlg.locator("tbody button").first.tap()
        frag = pg.locator("#tdati")
        frag.locator("tbody tr").first.wait_for()
        text = frag.inner_text()
        assert "Hex2NeuAc1 fragments" in text and "Marker" in text and "B/Z" in text and "WURCS=2.0/" in text, text
        pg.keyboard.press("Escape")
        frag.wait_for(state="hidden")
        print("Dialog inside the window at desktop, tablet and phone size, fragments by touch OK")

        dlg.locator("[name=residues]").fill("Hex:0-3, Foo:1")
        dlg.locator("[type=submit]").click()
        wait_for_js(pg, "document.querySelector('#glycan [role=status]').textContent.includes('Foo:1')")
        assert dlg.locator("tbody tr").count() == 0
        dlg.locator("[name=residues]").fill("Hex:0-1")
        dlg.locator("[type=submit]").click()
        wait_for_js(pg, "document.querySelector('#glycan [role=status]').textContent.startsWith('No composition')")
        pg.keyboard.press("Escape")
        dlg.wait_for(state="detached")
        print("Wrong residue named, absent composition said, Escape closes OK")

        pg.evaluate("""() => {
          const q = E.panels.find(p => p.type === 'spec' && p.level === 1);
          q._a.data[0].d.mz[0] = 634.2189;
          _ask(q, 0);
        }""")
        pg.locator('#ctx [data-azione="menu.more"]').press("Enter")      # a rare command: the submenu of a long menu
        pg.locator('#ctx [data-azione="spec.glycan"]').evaluate("e => e.click()")
        dlg.wait_for()
        assert not dlg.locator("[name=ms2_tol]").is_visible()
        dlg.locator("[name=residues]").fill("Hex:0-12, HexNAc:0-10, dHex:0-5, NeuAc:0-5, NeuGc:0-5")
        dlg.locator("[name=adducts]").fill("[M+H]+")
        dlg.locator("[type=submit]").click()
        dlg.locator("tbody tr").first.wait_for()
        assert status.inner_text().startswith("2 compositions fit"), status.inner_text()
        assert all("Mass only" in t for t in dlg.locator("tbody tr").all_inner_texts())
        print("MS¹ peak: two compositions, mass only OK")
finally:
    r.close()
r.report()
