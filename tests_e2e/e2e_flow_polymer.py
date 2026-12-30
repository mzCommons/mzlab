"""The third answer of «What to look for»: a polymer. Its form asks for the repeat unit and the chain lengths, the run makes the table of the products and Export saves it."""
# covers: flow/lazy/flow-button-tp.js, flow/lazy/flow-web-tp.js, flow/lazy/flow-button-export.js
import re
import sys
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from lib import ROOT, Run, build_feat, free_port, loaded

static = ROOT / "site" / "static"
manifest = static / "wasm-feat" / "manifest.json"
if not (manifest.is_file() and '"feat"' in manifest.read_text(encoding="utf-8")):
    build_feat(static)
# two files with invented chains of one polymer, written as the parity test writes them
sys.path.insert(0, str(ROOT / "tests"))
from test_tp_polymer import chains, write  # noqa: E402

DATA = Path(tempfile.mkdtemp())
write(DATA / "P_t0.mzML", [], 1, 0)
write(DATA / "P_t30.mzML", list(chains().values()), 2, 40)
SPY = """() => { const b = FLOW.batch, was = b.preflight; b.preflight = q => { window.asked = { tp: q.tp }; return was(q); }; }"""
OVER = """() => { const r = document.querySelector('#flow-review'); return Math.max(document.documentElement.scrollWidth - innerWidth, r.scrollWidth - r.clientWidth); }"""

r = Run(port=free_port(), wd="/tmp/wd_flow_polymer")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1440, "height": 900})
        pg.set_input_files("#pick", [DATA / "P_t0.mzML", DATA / "P_t30.mzML"])
        pg.wait_for_function("ST.files.length === 2")
        loaded(pg)
        pg.locator("#flow-start").click()
        review = pg.locator("#flow-review")
        start = review.get_by_role("button", name="Start", exact=True)
        expect(start).to_be_enabled(timeout=60000)
        pg.evaluate(SPY)
        review.locator("#flow-step-files").click()

        review.get_by_role("radio", name="One polymer").check()
        unit, n = review.get_by_label("Repeat unit"), review.get_by_label("Chain lengths")
        expect(unit).to_be_focused()
        expect(review.get_by_role("combobox", name="Molecule to study")).to_be_hidden()
        # an empty or wrong field says so only after it was used
        expect(review.get_by_text("Write the repeat unit.")).to_be_hidden()
        unit.press("Tab")
        n.fill("eight")
        n.press("Tab")
        expect(review.get_by_text("Write a number or a range, like 3-12.")).to_be_visible()
        unit.fill("*CC(Cl)*")
        n.fill("3-5")
        n.press("Tab")
        expect(review.get_by_text("Write a number or a range, like 3-12.")).to_be_hidden()
        pg.wait_for_function("window.asked?.tp?.polymer?.smiles === '*CC(Cl)*' && window.asked.tp.polymer.n === '3-5'")
        expect(review.get_by_text("Unit *CC(Cl)*, chain lengths 3-5.")).to_be_visible(timeout=60000)

        pick = review.get_by_role("combobox", name="What to look for")
        expect(pick).to_have_value("polymer")
        for width, height in ((1440, 900), (1280, 800), (1180, 820), (820, 1180), (390, 844)):
            pg.set_viewport_size({"width": width, "height": height})
            assert pg.evaluate(OVER) <= 0, (width, pg.evaluate(OVER))
            expect(unit).to_be_visible()
            if width in (1440, 820):
                pg.screenshot(path=f"/tmp/wd_flow_polymer/form-{width}.png")
        pg.set_viewport_size({"width": 1440, "height": 900})

        expect(start).to_be_enabled(timeout=60000)
        start.click()
        expect(pg.locator("#flow-review tbody tr").first).to_be_visible(timeout=300000)
        review.get_by_role("button", name=re.compile(r"^Polymer products \(\d+\)")).click()
        for head in ("Units", "End groups", "Reaction", "Series"):
            expect(review.locator("thead").get_by_role("button", name=head)).to_be_visible()
        series = review.locator('td[data-col="chain-series"][title]').first
        expect(series).to_have_attribute("title", re.compile(r"lengths found\. Longer chains elute"))
        assert pg.evaluate(OVER) <= 0
        pg.screenshot(path="/tmp/wd_flow_polymer/table-1440.png")
        review.get_by_role("tab", name=re.compile("^Export")).click()
        with pg.expect_download() as d:
            pg.get_by_role("button", name="Save the polymer products (CSV)").click()
        head = open(d.value.path(), encoding="utf-8").readline()
        assert head.startswith("polymer,n,ends,loss,reaction,formula") and "datafile:P_t30.mzML:area" in head, head
        errors = [e for e in r.errs if e[0] != "console.warning"]
        assert not errors, errors
        print("Flow polymer form passed")
finally:
    r.close()
