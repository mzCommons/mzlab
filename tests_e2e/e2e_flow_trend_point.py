"""Inspect grouped Flow results on both charts using invented, out-of-order injections."""
# covers: flow/lazy/flow-button-course.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-figures.js, flow/lazy/flow-button-compound.js
import json, os
from e2e_flow_button import BATCH, TABLE, WEB, expect, sync_playwright
from e2e_flow_button_reports import serve_reports


def open_results(browser, last_area, sparse, phased=False, two=False):
    page = browser.new_page(has_touch=True)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, [], errors, "")
    injections = [("later", 17, last_area), ("second", 2, 8), ("gap", 4, None),
                  ("first", 2, 16), ("empty", 2, None), ("start", 0, 12)]
    if sparse:
        injections = [("late", 12, None), ("rise", 2, 8), ("middle", 4, None),
                      ("end", 17, 16), ("start", 0, None), ("rep", 2, None)]
    if two:     # two experiments that share their times
        injections = [("a0", 0, 4), ("a2", 2, 8), ("a2bis", 2, 12), ("a17", 17, 20), ("b0", 0, 40), ("b2", 2, 30), ("b17", 17, 6)]
    files = [dict(file=f"{name}.mzML", time=time, time_unit="h", time_min=60*time) for name, time, _ in injections]
    cells = [dict(area=v, state=("absent" if sparse else "error" if name == "gap" else "missing") if v is None else "detected") for name, _, v in injections]
    if two:
        for f in files:
            f.update(series="ExpA" if f["file"].startswith("a") else "ExpB")
    if phased:
        for f in files:
            f.update(phase="adsorbed" if f["time"] == 0 else "light", phase_confirmed=True)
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
    # A scroll dismisses the tooltip: bring the chart into view first, or focus() scrolls after the tooltip is already open.
    chart.evaluate("""svg => {
        svg.scrollIntoView({block: "center", inline: "center", behavior: "instant"});
        return new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));
    }""")
    chart.focus()
    chart.press("Home")
    for i, (time, name, value) in enumerate([(0, "start", None), (2, "rise", 8), (4, "middle", None),
                                             (12, "late", None), (17, "end", 16)]):
        if i:
            chart.press("ArrowRight")
        expect(chart.locator("circle.flow-current")).to_have_count(1)
        expect(dots.nth(i)).to_be_visible()
        assert bool(dots.nth(i).get_attribute("stroke")) == (value is None)
        expect(tip).to_contain_text(f"{time} h · ")
        expect(tip).to_contain_text(f"{name}.mzML · {value or 'not detected'}")
        if i == 1:
            expect(tip).to_contain_text("Mean area 8")
            expect(tip).to_contain_text("rep.mzML · not detected")
    chart.press("Escape")


def check_scale(page):
    """A much larger neighbour leaves the peak of the row readable; without one, or with a peak without edges, the scale is the whole plot."""
    # a peak of `own` at 1 min in the zone 0.8 to 1.2, a neighbour of `other` at 2 min
    drawn = page.evaluate("""() => {
      const rt = Array.from({ length: 121 }, (_, i) => i / 40), hill = (at, high, t) => high * Math.exp(-(((t - at) / .06) ** 2));
      const one = (own, other, edges = true) => {
        const svg = QTOOLS.guided.figures.signal(600, 300, [{ name: "a", colour: "#000", rt, y: rt.map(t => hill(1, own, t) + hill(2, other, t)) }],
          { apexRt: 1, lo: edges ? .8 : null, hi: edges ? 1.2 : null });
        document.body.append(svg);
        const points = [...svg.querySelector("polyline").points].map(p => p.y), g = svg.querySelector("polyline").parentElement, floor = points[0];
        const id = (g.getAttribute("clip-path") || "").slice(5, -1), mark = svg.querySelector(".over");
        const out = { peak: floor - points[40], tallest: floor - Math.min(...points), clip: id ? svg.querySelector("clipPath").id === id : false, mark: mark?.firstChild.data || "", label: svg.getAttribute("aria-label") };
        svg.remove();
        return out;
      };
      return { large: one(1e4, 1e6), again: one(1e4, 1e6), near: one(1e6, 2e6), alone: one(1e6, 1e4), open: one(1e4, 1e6, false) };
    }""")
    assert drawn["large"]["peak"] > 200 and drawn["large"]["clip"] and drawn["again"]["clip"], drawn
    assert drawn["large"]["mark"] == "↑ 1.0E+06" and "larger signal at 2.00 min" in drawn["large"]["label"], drawn
    for name in ("near", "alone", "open"):
        assert not drawn[name]["clip"] and not drawn[name]["mark"] and drawn[name]["tallest"] < 260, (name, drawn)
    assert drawn["alone"]["peak"] > 200 and drawn["open"]["peak"] < 5, drawn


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
    dialog.locator(".flow-inspector").get_by_role("button", name="All details").click()
    expanded = dialog.locator(".flow-one .flow-inspect")
    expect(dialog.locator(".flow-one").get_by_role("heading", name="Area over time", exact=True)).to_be_visible()
    inspect(expanded)
    check_scale(page)
    expanded.press("Escape")
    expect(mini).to_be_visible()
    assert not errors, errors
    page.close()


def check_dark(browser):
    """With confirmed phases both time courses show where the dark ends and say it in the chart's name; without light or dark there is nothing."""
    page, dialog, errors = open_results(browser, 16, False, phased=True)
    row = dialog.locator("tbody tr[data-uid]").first
    said = "Dark up to 1 h, light after"
    mini = row.get_by_role("img", name=f"Largest at 17 h. {said}", exact=True)
    expect(mini.locator("rect")).to_have_count(1)
    row.get_by_role("button").first.click()
    dialog.locator(".flow-inspector").get_by_role("button", name="All details").click()
    expanded = dialog.locator(".flow-one .flow-inspect")
    assert said in expanded.get_attribute("aria-label")
    expect(expanded.get_by_text("dark", exact=True)).to_be_visible()
    expect(expanded.get_by_text("light", exact=True)).to_be_visible()
    assert not errors, errors
    page.close()


def settled_chart(page):
    """The compound page draws its chart again while the sections around it load, which closes the values of a focused point: wait until one drawing stays."""
    page.evaluate("""() => new Promise(done => {
        let last = null, since = 0;
        const step = () => {
            const now = document.querySelector('.flow-one .flow-inspect');
            if (now !== last) { last = now; since = performance.now(); }
            if (now && performance.now() - since > 700) done(); else requestAnimationFrame(step);
        };
        step();
    })""")


def check_two(browser):
    """Two experiments with the same times keep one curve each, never one mean, and the values of their replicates are shown on demand."""
    page, dialog, errors = open_results(browser, 0, False, two=True)
    page.set_viewport_size(dict(width=1280, height=800))
    tip = dialog.locator(".flow-point")
    row = dialog.locator("tbody tr[data-uid]").first
    mini = row.get_by_role("img", name="Largest at ExpB 0 h", exact=True)
    expect(mini.locator("polyline")).to_have_count(2)
    assert len(set(mini.locator("polyline").evaluate_all("ls => ls.map(l => getComputedStyle(l).strokeDasharray)"))) == 2
    mini.focus()
    mini.press("Home")
    mini.press("ArrowRight")
    for text in ["ExpA: 2 h · Mean area 10", "a2.mzML · 8", "a2bis.mzML · 12", "ExpB: 2 h · Area 30"]:
        expect(tip).to_contain_text(text)
    expect(mini.locator("circle.flow-current")).to_have_count(2)        # the point of each experiment at that time
    mini.press("Escape")
    row.get_by_role("button").first.click()
    inspector = dialog.locator(".flow-inspector")
    expect(inspector.locator(".flow-keys").filter(has_text="ExpA").first).to_contain_text("ExpB")
    inspector.get_by_role("button", name="All details").click()
    chart = dialog.locator(".flow-one .flow-inspect")
    expect(chart).to_be_visible()
    lines = chart.locator("polyline")
    expect(lines).to_have_count(2)
    assert len(set(lines.evaluate_all("ls => ls.map(l => l.getAttribute('stroke-dasharray') || '')"))) == 2
    label = chart.get_attribute("aria-label")
    assert "ExpA" in label and "ExpB" in label, label
    for name in ("ExpA", "ExpB"):
        expect(dialog.locator(".flow-one .flow-keys").filter(has_text="ExpA")).to_contain_text(name)
    settled_chart(page)
    chart.scroll_into_view_if_needed()
    # the scroll event comes a frame later and closes the values of a point: let it pass before the focus shows them
    page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
    chart.focus()
    chart.press("Home")
    for text in ["ExpA: 0 h · Area 4", "a0.mzML · 4", "ExpB: 0 h · Area 40", "b0.mzML · 40"]:
        expect(tip).to_contain_text(text)
    chart.press("ArrowRight")
    for text in ["ExpA: 2 h · Mean area 10", "a2.mzML · 8", "a2bis.mzML · 12", "ExpB: 2 h · Area 30", "b2.mzML · 30"]:
        expect(tip).to_contain_text(text)
    expect(tip).not_to_contain_text("Mean area 16")        # the mean of the two experiments together
    for w, h, theme in [(1280, 800, "light"), (1440, 900, "dark"), (1180, 820, "light"), (820, 1180, "dark")]:
        page.set_viewport_size(dict(width=w, height=h))
        page.evaluate("theme => document.documentElement.dataset.theme = theme", theme)
        page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
        chart = dialog.locator(".flow-one .flow-inspect")
        expect(chart.locator("polyline")).to_have_count(2)
        if os.environ.get("MZLAB_SHOTS"):
            chart.scroll_into_view_if_needed()
            chart.focus()
            chart.press("End")
            page.screenshot(path=f"{os.environ['MZLAB_SHOTS']}/two-{w}.png")
            chart.press("Escape")
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser, last_area=0, peak_time=0)
        check(browser, last_area=24, peak_time=17)
        check(browser, last_area=16, peak_time=17, sparse=True)
        page, dialog, errors = open_results(browser, 654321.12345, False)
        chart = dialog.locator("tbody tr[data-uid]").first.get_by_role("img", name="Largest at 17 h", exact=True)
        chart.press("End")
        expect(dialog.locator(".flow-point")).to_contain_text("6.543E+05")
        assert not errors, errors
        page.close()
        check_dark(browser)
        check_two(browser)
    print("OK Flow trend point inspection")
