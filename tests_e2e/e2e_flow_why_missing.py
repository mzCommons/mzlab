"""A search that finds no row says why the ion is missing: the sentence of the engine (`why-missing/1`) under the search, and a button to the row it names."""
# covers: flow/lazy/flow-button-result.js
import e2e_flow_button_reports as reports
from e2e_flow_button import BATCH, POOL, TABLE, expect, sync_playwright
from e2e_flow_button_reports import serve_reports

SEARCH = """
export function table_find_mass(read, size, mz, ppm, rt) {
  const rows = mz === 201 ? [{id:17,ions:[{mz:201.0001,ppm:0.5,rt:2,role:"M"}]}] : [];
  return JSON.stringify({status:"complete",rows});
}
"""
# the pool and the indexes of the open files, one with its extension and one without: what the page sends to the engine is kept for the test. The app has `rowWhy` in the place
# of the module, and takes the detections as text
TABLES = """tables:async()=>({files:["dark.mzML","light"].map(n=>({name:n+".mzidx",path:"mzlab/idx/"+n+".mzidx"})),pool:{rowWhy:a=>answer("app","rowWhy",a),ident:async (...a)=>{ if (window.MZLAB_DESKTOP) throw Error("no module in the app"); return answer(...a); }}})"""
ANSWER = """async function answer(module, op, a) {
  window.why = {module, op, request:JSON.parse(a.request), paths:a.paths, dets:a.dets.map(d=>typeof d)};
  const mz = JSON.parse(a.request).mz;
  if (mz === 999) throw Error("no engine");
  if (mz === 260) return JSON.stringify({schema:"why-missing/1",case:"below_floor",row:null,setting:{step:"det",param:"floor"},message:"The signal at m/z 260.0000 is there but small: 9 under the noise floor 70."});
  return JSON.stringify({schema:"why-missing/1",case:mz === 250 ? "not_a_peak" : "no_signal",row:mz === 250 ? 17 : null,setting:null,
    message:mz === 250 ? "A trace at m/z 250.0000 is there but it is not a peak: it is row 17 of Alpha." : "Nothing at m/z " + mz + " in the 2 files."});
}
"""


def check(browser, app):
    page = browser.new_page(viewport={"width": 820, "height": 900})
    errors, unexpected = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    reports.BATCH = BATCH.replace("tables:async()=>({pool:{},files:[]})", TABLES, 1) + ANSWER
    assert TABLES in reports.BATCH
    serve_reports(page, [], unexpected, "")
    page.route("**/table.js", lambda route: route.fulfill(body=TABLE + SEARCH, content_type="text/javascript"))
    native = POOL.replace("{table_attrib}", "{table_attrib, table_find_mass}").replace(' throw Error("No answer', ' if (kind === "find_mass") return table_find_mass(null, 0, p.mz, p.ppm, p.rt);\n throw Error("No answer')
    page.route("**/feat-desktop-pool.js", lambda route: route.fulfill(body=native, content_type="text/javascript"))
    page.goto("https://example.test/?flow=1")
    if app:
        page.evaluate("window.MZLAB_DESKTOP = true")
    page.evaluate("""() => { E.files=[{file:"a"}]; document.dispatchEvent(new Event("filelist")); }""")
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    dialog.get_by_text("All (101)", exact=True).click()
    dialog.locator(".flow-ion-search summary").first.click()
    mz = dialog.get_by_label("Ion m/z")
    rows = dialog.locator("tbody tr[data-uid]")
    # a row that is found needs no explanation
    mz.fill("201")
    mz.press("Enter")
    expect(dialog).to_contain_text("Matching rows: 1")
    assert page.evaluate("window.why") is None
    # no row: the sentence replaces "No matching ions"; the engine got the documents of the run and the two files
    mz.fill("250")
    mz.press("Enter")
    expect(dialog).to_contain_text("it is not a peak")
    expect(dialog).not_to_contain_text("No matching ions")
    sent = page.evaluate("window.why")
    assert sent["request"]["mz"] == 250 and sent["request"]["ppm"] == 5 and len(sent["request"]["estimates"]) == 2, sent
    assert [sent["module"], sent["op"]] == (["app", "rowWhy"] if app else ["feat", "flow_why"]), sent
    assert sent["paths"] == ["mzlab/idx/dark.mzML.mzidx", "mzlab/idx/light.mzidx"] and sent["dets"] == ["string" if app else "object"] * 2, sent
    expect(rows).to_have_count(0)
    # the button shows the row the sentence names
    dialog.get_by_role("button", name="Show row 17").click()
    expect(rows).to_have_count(1)
    expect(rows.first).to_have_attribute("data-uid", "uid17")
    # an ion with no row and no named row: the sentence alone
    mz.fill("300")
    mz.press("Enter")
    expect(dialog).to_contain_text("Nothing at m/z 300 in the 2 files.")
    expect(dialog.get_by_role("button", name="Show row 17")).to_have_count(0)
    # an engine that fails leaves the plain answer
    mz.fill("999")
    mz.press("Enter")
    expect(dialog).to_contain_text("No matching ions")
    # a setting that decided: its files are not open here, so the button is off and says why (with the files: e2e_flow_one_plan.py)
    mz.fill("260")
    mz.press("Enter")
    expect(dialog).to_contain_text("under the noise floor 70")
    change = dialog.get_by_role("button", name="Change det.floor")
    expect(change).to_be_disabled()
    expect(change).to_have_attribute("title", "Open the files of this result in Data first")
    expect(dialog.get_by_role("button", name="Show row 17")).to_have_count(0)
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


def check_multisample(browser):
    import hashlib, json
    page = browser.new_page(viewport={"width": 820, "height": 900})
    errors, unexpected = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    plan = json.dumps({"inputs": [{"name": "FullScan.wiff@1"}, {"name": "FullScan.wiff@2"}]})
    prov = json.dumps({"entity": {"file:FullScan.wiff@1": {"label": "dark.mzML"}, "file:FullScan.wiff@2": {"label": "light"}}})
    files_js = json.dumps({
        "one/run/plan.json": plan,
        "one/run/prov.json": prov,
        "one/run/est-FullScan-1.json": '{"sample":1}',
        "one/run/est-FullScan-2.json": '{"sample":2}',
        "one/run/det-FullScan-1.mzfeatf": "DET1",
        "one/run/det-FullScan-2.mzfeatf": "DET2",
    })
    read_stub = (
        f"read:async path=>{{ const m={files_js}; if (path in m) return new TextEncoder().encode(m[path]); "
        "if (path.endsWith('.hits.json')) throw new Error('none'); window.tableRead=path; return new Uint8Array(); },"
    )
    old_read = "read:async path=>{ if (path.endsWith('.hits.json')) throw new Error('none'); window.tableRead=path; return new Uint8Array(); },"
    old_tables = "tables:async()=>({pool:{},files:[]})"
    reports.BATCH = BATCH.replace(old_read, read_stub, 1).replace(old_tables, TABLES, 1) + ANSWER
    assert old_read in BATCH and old_tables in BATCH
    serve_reports(page, [], unexpected, "")
    page.route("**/table.js", lambda route: route.fulfill(body=TABLE + SEARCH, content_type="text/javascript"))
    page.goto("https://example.test/?flow=1")
    page.evaluate("""() => { E.files=[{file:"a"}]; document.dispatchEvent(new Event("filelist")); }""")
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    dialog.get_by_text("All (101)", exact=True).click()
    dialog.locator(".flow-ion-search summary").first.click()
    mz = dialog.get_by_label("Ion m/z")
    mz.fill("250")
    mz.press("Enter")
    expect(dialog).to_contain_text("it is not a peak")
    sent = page.evaluate("window.why")
    assert sent["request"]["estimates"] == ['{"sample":1}', '{"sample":2}'], sent
    assert sent["dets"] == ["object", "object"], sent
    # Direct unit parity checks against crates/mzlab-cli/src/flow_why.rs::FileRoots + run_sched.rs::file_roots
    h_lower = hashlib.sha256(b"run.mzML").hexdigest()[:8]
    h_upper = hashlib.sha256(b"Run.mzML").hexdigest()[:8]
    got = page.evaluate("""async () => {
      const wr = window.QTOOLS.guided.programs.whyRoots;
      return {
        multi: await wr(["t0.wiff", "t60.wiff"], JSON.stringify({inputs:[{name:"FullScan.wiff@1"},{name:"FullScan.wiff@2"}]}), JSON.stringify({entity:{"file:FullScan.wiff@1":{label:"t0.wiff"},"file:FullScan.wiff@2":{label:"t60.wiff"}}})),
        exact_input: await wr(["FullScan.wiff@2"], JSON.stringify({inputs:[{name:"FullScan.wiff@1"},{name:"FullScan.wiff@2"}]}), null),
        collision: await wr(["run.mzML", "Run.mzML"], JSON.stringify({inputs:[{name:"run.mzML"},{name:"Run.mzML"}]}), null),
        ambiguous_stem: await wr(["dup.mzML", "dup.csv"], JSON.stringify({inputs:[{name:"a.wiff@1"},{name:"a.wiff@2"}]}), JSON.stringify({entity:{"file:a.wiff@1":{label:"dup.wiff"},"file:a.wiff@2":{label:"dup.mzML"}}})),
        fallback: await wr(["dir/plain.mzML"], "{bad", "{bad"),
      };
    }""")
    assert got["multi"] == ["FullScan-1", "FullScan-2"], got
    assert got["exact_input"] == ["FullScan-2"], got
    assert got["collision"] == [f"run-{h_lower}", f"Run-{h_upper}"], got
    assert got["ambiguous_stem"] == ["a-2", ""], got
    assert got["fallback"] == ["plain"], got
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        chromium = pw.chromium.launch()
        for app in (False, True):
            check(chromium, app)
        check_multisample(chromium)
        print("OK why an ion is missing")
