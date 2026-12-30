"""The optional reports of Flow as questions: the engine says what each one misses in a real run, and a file of report inputs takes away what it gives."""
# covers: flow/lazy/flow-button-reports.js, flow/lazy/worker-flow-reports.js
import json

from playwright.sync_api import expect, sync_playwright

from lib import ROOT, Run, build_feat, free_port, loaded

static = ROOT / "site" / "static"
manifest = static / "wasm-feat" / "manifest.json"
if not (manifest.is_file() and '"flowtab"' in manifest.read_text(encoding="utf-8")):
    build_feat(static)
DEMO = ROOT / "mzlab" / "web" / "esempi"

r = Run(port=free_port(), wd="/tmp/wd_flow_report_choice")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1440, "height": 900})
        pg.set_input_files("#pick", [DEMO / f"FullScan-{t}min.mzML" for t in (0, 30)])
        pg.wait_for_function("ST.files.length === 2")
        loaded(pg)
        pg.locator("#flow-start").click()
        review = pg.locator("#flow-review")
        review.get_by_role("button", name="Start", exact=True).click(timeout=60000)
        expect(review.locator("tbody tr").first).to_be_visible(timeout=180000)
        review.locator("#flow-step-export").click()
        review.get_by_text("Optional reports", exact=True).click()
        asks, more = review.locator(".flow-asks"), review.locator(".flow-asks details")
        blank = asks.get_by_label("Blanks and carry-over")
        expect(more.locator("summary")).to_have_text("More reports (12)", timeout=60000)
        expect(asks).to_contain_text("Every report needs more data")
        expect(more.locator("label").filter(has_text="Library changes").locator("small")).to_have_text("Needs a library search")      # no MS2 in these files
        expect(more.locator("label").filter(has_text="Blanks and carry-over").locator("small")).to_contain_text("Needs a blank")
        blank.focus()
        more.locator("summary").press("Enter")
        expect(blank).to_be_hidden()
        more.locator("summary").press("Enter")
        blank.focus()
        side = asks.locator("aside")
        expect(side).to_contain_text("Mark the reference blank")
        expect(side.get_by_role("button", name="Sample table")).to_be_visible()

        # the candidates come with the report inputs: the engine reads them again, and only the sample IDs are left.
        follow = asks.get_by_label("Follow-up")
        follow.focus()
        review.get_by_text("Files in JSON", exact=True).click()
        inputs = {"reports": {"follow_up": {"candidates": []}}}
        with pg.expect_file_chooser() as chooser:
            side.get_by_role("button", name="Add report inputs (JSON)").click()
        chooser.value.set_files({"name": "inputs.json", "mimeType": "application/json", "buffer": json.dumps(inputs).encode()})
        expect(more).not_to_contain_text("candidate injections")
        expect(more.locator("label").filter(has_text="Follow-up").locator("small")).to_have_text("Needs sample IDs")
        follow.press(" ")
        expect(follow).not_to_be_checked()      # grey: without sample IDs the engine has nothing to rank
        blank.check()                           # one input of two: it runs with what there is
        review.get_by_role("button", name="Run selected reports").click()
        expect(review.get_by_text("Report run complete", exact=True)).to_be_visible(timeout=60000)

        for width, height in ((1280, 800), (820, 1180), (390, 800)):
            pg.set_viewport_size({"width": width, "height": height})
            over = pg.evaluate("() => { const b = document.querySelector('.flow-asks'); return Math.max(b.scrollWidth - b.clientWidth, document.documentElement.scrollWidth - innerWidth); }")
            assert over <= 0, (width, over)
        expect(more.locator("aside")).to_be_visible()      # narrow: what a report needs is under its row
        errors = [e for e in r.errs if e[0] != "console.warning"]
        assert not errors, errors
        print("Flow report choice passed")
finally:
    r.close()
