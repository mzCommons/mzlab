"""Transformation branches and acquisition controls with invented samples and duplicate labels."""
# covers: flow/lazy/flow-button-overview.js, mzlab/web/app-flow-results.css
from e2e_flow_button import WEB, expect, sync_playwright
from e2e_flow_button_reports import serve_reports


def check(browser):
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], errors, "")
    page.goto("https://example.test/?flow=1")
    page.add_style_tag(path=WEB / "app-base.css")
    page.add_style_tag(path=WEB / "app-flow-results.css")
    page.evaluate("""() => { E.files=[{file:"a"}]; document.dispatchEvent(new Event("filelist")); }""")
    page.locator("#flow-start").click()
    expect(page.locator("#flow-review")).to_be_visible()   # it opens only once all the scripts of the page are there
    page.evaluate("""async () => {
      await TPLAZY.load("flow-button-overview.js");
      const U = QTOOLS.guided, host = document.querySelector("#flow-review");
      const rows = Array.from({length:8}, (_, id) => ({id, tp:id ? "tp" : "parent", name:id ? "Candidate" : "Parent"}));
      const csv = ['from,to,from_row,to_row,reaction,delta_formula,delta_mass,delta_mass_observed,delta_rt_min,source,rule_origin,generation,kinetics,ms2_equal,ms2_shifted,level,main',
        ['"Parent, A"', 'Candidate', 0, 6, ...Array(12).fill(""), "yes"].join(",")].join("\\n");
      const map = U.overview.overview(rows, rows[0], csv, r=>r.name);
      const table = document.createElement("table");
      for (const r of rows) {
        const b = U.button(r.name, ()=>{});
        table.insertRow().insertCell().append(b);
        map.bind(r,b);
      }
      map.refresh(rows, ()=>{throw Error("unexpected page")});
      host.replaceChildren(map.box,table);
      for (const polarity of ["positive","negative"]) {
        const samples = ["positive","negative"].flatMap(p=>["sample","blank","blank"].map((kind,i)=>({file:p+i,kind,time_min:0,polarity:p})));
        const cells = [0,12,9,null,3,7].map(area=>({area,state:area===null?"absent":"detected"}));
        const line = U.overview.controls(samples, JSON.stringify({samples}), new Map([[1,cells]]), polarity);
        host.append(line(rows[1]));
      }
    }""")
    controls = page.locator(".tp-controls")
    for i, (word, value, maximum) in enumerate([("positive", "0", 12), ("negative", "not detected", 7)]):
        line = controls.nth(i)
        expect(line.locator("summary")).to_have_text(f"t₀ {value} · Blank max {maximum}")
        line.locator("summary").press("Enter")
        assert [word + str(k) for k in range(3)] == [s.split(" · ")[1] for s in line.locator("div").all_text_contents()]
    compact = page.evaluate("""() => {
      const controls = QTOOLS.guided.overview.controls;
      const samples = ["positive","negative"].flatMap(p => ["sample","blank","blank"].map(
        (kind,i) => ({file:p+i,kind,time_min:0,polarity:p})));
      const row = {id:1};
      const cells = [0,12,9,null,3,7].map(area=>({area,state:area===null?"absent":"detected"}));
      const read = (files, values, polarity) => controls(files,JSON.stringify({samples}),new Map([[1,values]]),polarity);
      const absent = {area:null,state:"absent"};
      const none = read(samples,[absent,absent,{}],"positive");
      const partial = read(samples.slice(0,1),[absent],"positive");
      const empty = read([],[],"negative");
      return [read(samples,cells,"positive").summaryOf(row), read(samples,cells,"negative").summaryOf(row),
              none.summaryOf(row), none.missing, none(row).lastChild.textContent,
              partial.summaryOf(row), partial.missing, empty(row) === null];
    }""")
    assert compact == ["t₀ 0 · Blank max 12", "Blank max 7", "", "", "Blank · positive2 · Not measured",
                       "", "Blank · Not measured", True], compact
    box = page.locator(".tp-map")
    expect(box).to_contain_text("Parent → Candidate")
    box.locator("[aria-expanded]").press("Enter")
    for width, theme, zoom in [(1280, "light", 1), (820, "dark", 1.25), (390, "light", 1)]:
        page.set_viewport_size({"width":width, "height":850})
        page.evaluate("([t,z])=>{document.documentElement.dataset.theme=t;document.documentElement.style.zoom=z}", [theme, zoom])
        assert box.evaluate("b=>b.scrollWidth<=b.clientWidth+1")
        box.locator("button").nth(6).press("Enter")
        expect(page.locator("tr").nth(6).locator("button")).to_be_focused()
        page.locator("tr").nth(7).locator("button").focus()
        expect(box).to_contain_text("No assigned link")
    page.evaluate("""() => {
      const rows = [{id:1,tp:"parent"}, {id:2,tp:"tp"}];
      const old = QTOOLS.guided.overview.overview(rows, rows[0], undefined, r=>r.tp);
      old.refresh(rows, ()=>{});
      document.querySelector(".tp-map").replaceWith(old.box);
    }""")
    expect(box).to_contain_text("No transformation links available")
    expect(box.get_by_role("button")).to_have_count(2)
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch())
    print("OK Flow scheme and controls")
