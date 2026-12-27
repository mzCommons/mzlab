"""Inspect grouped Flow results on both charts using invented, out-of-order injections."""
# covers: flow/lazy/flow-button-course.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-figures.js, flow/lazy/flow-button-compound.js
import json
from e2e_flow_button import BATCH, TABLE, WEB, expect, sync_playwright
from e2e_flow_button_reports import serve_reports


def open_results(browser, last_area, sparse):
    page = browser.new_page(has_touch=True)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, [], errors, "")
    injections = [("later", 17, last_area), ("second", 2, 8), ("gap", 4, None),
                  ("first", 2, 16), ("empty", 2, None), ("start", 0, 12)]
    if sparse:
        injections = [("late", 12, None), ("rise", 2, 8), ("middle", 4, None),
                      ("end", 17, 16), ("start", 0, None), ("rep", 2, None)]
    files = [dict(file=f"{name}.mzML", time=time, time_unit="h", time_min=60*time) for name, time, _ in injections]
    cells = [dict(area=v, state=("absent" if sparse else "error" if name == "gap" else "missing") if v is None else "detected") for name, _, v in injections]
    if sparse:
        files.append(dict(file="control.mzML", kind="blank", time=6, time_unit="h", time_min=360))
        cells.append(dict(area=100, state="detected"))
    samples = json.dumps(dict(schema="samples/1", samples=files))
    batch = BATCH.replace("record:{prov:", f"samples:JSON.stringify({samples}),record:{{prov:")
    table = TABLE.split('rows,files:')[0] + 'rows,files:' + json.dumps(files) + ',measures:rows.map(r=>({id:r.id,cells:' + json.dumps(cells) + '})),review:[]});}'
    page.route("**/engine.js", lambda route: route.fulfill(body=batch, content_type="text/javascript"))
    page.route("**/table.js", lambda route: route.fulfill(body=table, content_type="text/javascript"))
    page.goto("https://example.test/?flow=1")
    for style in ("app-base.css", "app-dialogs.css"):
        page.add_style_tag(path=WEB / style)
    page.evaluate("""() => { E.files=[{file:"a"}]; document.dispatchEvent(new Event("filelist")); }""")
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    dialog.get_by_text("All (101)", exact=True).click()
    return page, dialog, errors


def inspect_sparse(chart, tip):
    dots = chart.locator("circle")
    expect(dots).to_have_count(5)
    assert chart.locator("polyline").evaluate_all("ls => ls.some(l => l.points.length === 5)")
    chart.focus()
    chart.press("Home")
    for i, (time, name, value) in enumerate([(0, "start", None), (2, "rise", 8), (4, "middle", None),
                                             (12, "late", None), (17, "end", 16)]):
        if i:
            chart.press("ArrowRight")
        expect(dots.nth(i)).to_be_visible()
        assert bool(dots.nth(i).get_attribute("stroke")) == (value is None)
        expect(tip).to_contain_text(f"{time} h · ")
        expect(tip).to_contain_text(f"{name}.mzML · {value or 'not detected'}")
        if i == 1:
            expect(tip).to_contain_text("Mean area 8")
            expect(tip).to_contain_text("rep.mzML · not detected")
    chart.press("Escape")


def check(browser, last_area, peak_time, sparse=False):
    page, dialog, errors = open_results(browser, last_area, sparse)
    row = dialog.locator("tbody tr[data-uid]").first
    mini = row.get_by_role("img", name=f"Largest at {peak_time} h", exact=True)
    tip = dialog.locator(".flow-point")

    def hover_mean(chart):
        # ResizeObserver replaces the expanded SVG. Let it redraw, then allow the
        # scroll event that dismisses old tooltips to fire before moving the pointer.
        page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
        chart.evaluate("""svg => {
            svg.scrollIntoView({block: "center", inline: "center", behavior: "instant"});
            return new Promise(done => requestAnimationFrame(done));
        }""")
        chart.locator("circle").nth(1).hover()

    def inspect(chart):
        dots = chart.locator("circle")
        if sparse:
            return inspect_sparse(chart, tip)
        expect(dots.nth(2)).to_be_visible()
        assert dots.nth(2).get_attribute("stroke-dasharray")
        assert not dots.last.get_attribute("stroke")
        assert chart.locator("polyline").evaluate_all("ls => ls.every(l => l.points.length <= 2)")
        for w, h, theme in [(1280, 800, "light"), (1440, 900, "dark"), (1180, 820, "light"), (820, 1180, "dark"), (390, 844, "light")]:
            page.set_viewport_size(dict(width=w, height=h))
            page.evaluate("theme => document.documentElement.dataset.theme = theme", theme)
            page.evaluate("zoom => document.documentElement.style.zoom = zoom", 1.25 if w == 820 else 1)
            hover_mean(chart)
            expect(tip).to_contain_text("Mean area 12")
            assert tip.evaluate("el => { const r = el.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight }")
            page.keyboard.press("Escape")
        page.set_viewport_size(dict(width=1280, height=800))
        hover_mean(chart)
        for text in ["2 h · Mean area 12", "first.mzML · 16", "second.mzML · 8", "empty.mzML · Not measured"]:
            expect(tip).to_contain_text(text)
        page.keyboard.press("Escape")
        expect(tip).to_have_count(0)
        chart.focus()
        chart.press("Home")
        expect(tip).to_contain_text("start.mzML · 12")
        chart.press("ArrowRight")
        expect(tip).to_contain_text("Mean area 12")
        chart.press("ArrowRight")
        expect(tip).to_contain_text("4 h · Area Not measured")
        chart.press("End")
        expect(tip).to_contain_text(f"17 h · Area {last_area}")
        chart.press("Escape")
        expect(tip).to_have_count(0)
        chart.locator("circle").nth(1).tap()
        expect(tip).to_contain_text("second.mzML · 8")
        chart.press("Escape")
        expect(dialog).to_be_visible()

    inspect(mini)
    row.get_by_role("button").first.click()
    expanded = dialog.locator(".flow-one .flow-inspect")
    expect(dialog.locator(".flow-one").get_by_role("heading", name="Area over time", exact=True)).to_be_visible()
    inspect(expanded)
    expanded.press("Escape")
    expect(mini).to_be_visible()
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser, last_area=0, peak_time=0)
        check(browser, last_area=24, peak_time=17)
        check(browser, last_area=16, peak_time=17, sparse=True)
    print("OK Flow trend point inspection")
