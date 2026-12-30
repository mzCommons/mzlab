"""The cards of the Flow settings: the choice on a card and the panel of its step write the same edit, Identify can be left out of a run, and the row fits a desktop, a tablet and a phone."""
# covers: flow/lazy/flow-button-picks.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-steps.js, flow/lazy/flow-button-files.js, flow/lazy/flow-button-setup-css.js, flow/lazy/flow-form.js, flow/lazy/flow-button-figures.js
import re

from playwright.sync_api import expect, sync_playwright

from lib import ROOT, Run, build_feat, free_port, loaded

static = ROOT / "site" / "static"
manifest = static / "wasm-feat" / "manifest.json"
if not (manifest.is_file() and '"feat"' in manifest.read_text(encoding="utf-8")):
    build_feat(static)
DEMO = ROOT / "mzlab" / "web" / "esempi"
# what the settings ask the engine for, at each check of the plan
SPY = """() => { const b = FLOW.batch, was = b.preflight; b.preflight = q => { window.asked = { sets: q.sets, tp: !!q.tp, profile: q.tp?.profile }; return was(q); }; }"""
FITS = """() => { const r = document.querySelector('#flow-review'), row = [...document.querySelectorAll('.flow-steps [role=tab]')].map(e => e.getBoundingClientRect());
  const picks = [...document.querySelectorAll('.flow-pick')].map(e => e.getBoundingClientRect());
  return { over: Math.max(document.documentElement.scrollWidth - innerWidth, r.scrollWidth - r.clientWidth), apart: Math.max(...row.map((b, i) => Math.abs(b.top - picks[i].top) + Math.abs(b.height - picks[i].height))) }; }"""

r = Run(port=free_port(), wd="/tmp/wd_flow_setup")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1440, "height": 900})
        pg.set_input_files("#pick", [DEMO / f"FullScan-{t}min.mzML" for t in (0, 5, 30)])
        pg.wait_for_function("ST.files.length === 3")
        loaded(pg)
        pg.locator("#flow-start").click()
        review = pg.locator("#flow-review")
        start = review.get_by_role("button", name="Start", exact=True)
        find, align = review.get_by_label("How to find the signals"), review.get_by_label("Widest RT gap in a row")
        identify = review.locator(".flow-pick select").nth(2)
        molecule = review.get_by_role("combobox", name="Molecule to study")
        expect(start).to_be_enabled(timeout=60000)
        pg.evaluate(SPY)

        # Align: the card and the field of the panel are one setting
        expect(align).to_have_value("")
        align.select_option("0.2")
        pg.wait_for_function("window.asked?.sets.includes('ali.rt_gap=0.2')")
        review.locator("#flow-step-align").click()
        gap = review.locator("#flow-panel-align").get_by_label("RT gap (min)", exact=True)
        expect(gap).to_have_value("0.2")
        gap.fill("0.3")
        gap.press("Tab")
        expect(align).to_have_value("0.3")
        align.select_option("")
        pg.wait_for_function("!window.asked.sets.length")
        expect(gap).to_have_value("0.1")

        # Find peaks: by hand opens the settings of the step; Automatic takes the edits away
        find.select_option("hand")
        panel = review.locator("#flow-panel-find")
        expect(panel).to_be_visible()
        assert panel.evaluate("p => p.contains(document.activeElement)"), "the first setting has the focus"
        height = panel.get_by_label("Minimum height (counts)", exact=True)
        # the main settings in view, the rest under «More», the chromatogram of the time zero beside them
        more, chart = panel.locator("details[data-more]").first, panel.get_by_role("img", name=re.compile("^FullScan-0min.mzML, Base peak chromatogram"))
        expect(panel.get_by_role("heading", name="FullScan-0min", exact=True)).to_be_visible()
        expect(panel.get_by_label("Algorithm", exact=True)).to_be_hidden()
        expect(chart).to_be_visible()
        expect(chart.locator(".level")).to_have_count(0)
        height.fill("50000000")
        height.press("Tab")
        expect(chart.locator(".level")).to_have_count(1)        # a height typed is a line on the signal
        more.locator("> summary").click()
        points = panel.get_by_label("Minimum points", exact=True)
        points.fill("4")
        points.press("Tab")
        expect(find.locator("option:checked")).to_have_text("2 settings changed")
        expect(points).to_be_visible()      # an edit does not close «More»
        panel.get_by_role("button", name="Back to default: Minimum points").click()
        height.fill("5000")
        height.press("Tab")
        expect(find.locator("option:checked")).to_have_text("1 setting changed")
        find.select_option("auto")
        pg.wait_for_function("!window.asked.sets.length")

        # Identify: the card and the answers beside the files are the same
        expect(identify.locator("option:checked")).not_to_have_text("All signals")
        review.locator("#flow-step-files").click()
        expect(molecule).to_be_visible()
        identify.select_option("all")
        pg.wait_for_function("window.asked.tp === false")
        expect(review.get_by_role("radio", name="All signals")).to_be_checked()
        identify.select_option("1")
        pg.wait_for_function("window.asked.tp && window.asked.profile")
        expect(molecule).to_be_visible()
        expect(identify).to_be_focused()
        review.locator("#flow-step-identify").click()
        expect(molecule).to_be_visible()      # the one box of the molecule is in the panel that is open
        # The unit of a row of Identify stays beside its number, in a narrow column too
        UNITS = """() => [...document.querySelectorAll('#flow-panel-identify .flow-rows > div')].filter(d => d.querySelector('input[type=number]') && d.lastElementChild.matches('span') && d.offsetParent)
          .map(d => d.lastElementChild.getBoundingClientRect().left - d.querySelector('input[type=number]').getBoundingClientRect().right)"""
        for size in ((820, 1180), (1440, 900)):
            pg.set_viewport_size({"width": size[0], "height": size[1]})
            gaps = pg.evaluate(UNITS)
            assert gaps and min(gaps) >= 0, (size, gaps)

        # Arrows move along the cards, and the choice of a card is a control of its own
        review.locator("#flow-step-identify").press("ArrowRight")
        expect(review.locator("#flow-step-export")).to_be_focused()

        tabs = review.get_by_role("tablist")
        def selected(step):
            tab = review.locator("#flow-step-" + step)
            expect(tab).to_be_focused()
            expect(tab).to_have_attribute("aria-selected", "true")
            expect(review.locator("#flow-panel-" + step)).to_be_visible()

        pg.set_viewport_size({"width": 720, "height": 450})
        expect(tabs).to_have_attribute("aria-orientation", "vertical")
        selected("export")
        pg.keyboard.press("ArrowDown")
        selected("files")
        pg.keyboard.press("ArrowUp")
        selected("export")
        pg.keyboard.press("Home")
        selected("files")
        pg.keyboard.press("ArrowRight")
        selected("files")
        pg.set_viewport_size({"width": 820, "height": 1180})
        expect(tabs).to_have_attribute("aria-orientation", "horizontal")
        selected("files")
        pg.keyboard.press("ArrowRight")
        selected("find")
        pg.keyboard.press("ArrowLeft")
        selected("files")

        for width, height_ in ((1920, 1080), (1280, 800), (1180, 820), (820, 1180), (390, 800)):
            pg.set_viewport_size({"width": width, "height": height_})
            pg.wait_for_function(f"({FITS})().apart < 2")
            fit = pg.evaluate(FITS)
            assert fit["over"] <= 0, (width, fit)
        pg.set_viewport_size({"width": 1440, "height": 900})

        # Without Identify: no molecule goes to the engine, and the run ends with its table
        use = review.get_by_role("checkbox", name="Use Identify in this run")
        use.uncheck()
        pg.wait_for_function("window.asked.tp === false")
        expect(review.locator("#flow-step-identify")).to_contain_text("Off")
        expect(identify).to_be_disabled()
        review.locator("#flow-step-files").click()
        expect(molecule).to_be_disabled()
        review.get_by_role("button", name="Reset", exact=True).click()
        expect(use).to_be_checked()
        expect(molecule).to_be_enabled()
        use.uncheck()
        expect(review.locator("#flow-step-identify")).to_contain_text("Off")
        expect(start).to_be_enabled()
        start.click()
        expect(pg.locator("#flow-review tbody tr").first).to_be_visible(timeout=180000)
        errors = [e for e in r.errs if e[0] != "console.warning"]
        assert not errors, errors
        print("Flow setup cards passed")
finally:
    r.close()
