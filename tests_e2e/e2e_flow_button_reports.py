"""Guided reports on a synthetic run. Exercise the real report worker against a local module stub."""
# covers: flow/lazy/flow-evidence.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-reports.js, flow/lazy/worker-flow-reports.js, flow/lazy/flow-button-result.js
import hashlib
import json
from e2e_flow_button import BATCH, LABELS, POOL, TABLE, TEXT, ROOT, WEB, sync_playwright, expect

MODULE = """
export default async function init() {}
export class ReportSession {
 free() {}
 run(bytes) {
  const request = JSON.parse(new TextDecoder().decode(bytes));
  if (request.provenance.schema !== "prov/1" || request.samples.schema !== "samples/1") throw Error();
  if (request.samples.samples?.map(s => s.file).join() !== "a") throw Error("Wrong report samples");
  const files = [{file:"a",file_uid:"file-0",method:"A",sample_exclusion:""}];
  const rows = request.attrib.rows.map(r => ({row_uid:r.row_uid,name:r.name,cells:[
    {file_uid:"file-0",signal:"detected",area:0,detection_exclusion:""}]}));
  return JSON.stringify({schema:"flow-reports/1",inputs:{files,rows,provenance:"test"},
    nodes:Object.keys(request.reports).map(id => id==="quality" ? {id,status:"failed",reason:"invalid_settings"}
      : {id,status:"partial",missing:["order"]})});
 }
}
"""


PAYLOAD = """
export class PayloadSession {
 count = 0;
 run(readiness) {
  if (++this.count === 3) throw Error("unexpected third result");
  const result = JSON.parse(flow_report_payloads(readiness));
  result.nodes[0].payload.detected = this.count;
  return JSON.stringify(result);
 }
}
export function flow_report_payloads(readiness) {
 const result = JSON.parse(readiness);
 for (const n of result.nodes) if (n.status !== "failed")
   n.payload = {detected:1,eligible:2,method:"median",statistic:"median",rows:[]};
 const evidence = "SUMMARY";
 if (evidence) result.nodes.find(n => n.id === "blank").summary = {ran:true, evidence,
   guidance:evidence === "complete" ? [] : [{code:"missing_order", action:"Check injection order.",batch:"B1"}]};
 return JSON.stringify(result);
}
"""


def check_saved_exports(dialog, page, partial):
    def download(source, panel, label, name):
        with source.expect_download() as got:
            panel.get_by_text(label, exact=True).click()
        assert got.value.suggested_filename == ("partial-" if partial else "") + name
        return json.loads(got.value.path().read_text())

    report = download(page, dialog, "Full report JSON", "flow-reports.json")
    other = page.context.browser.new_page()
    unexpected = []
    serve_reports(other, [], unexpected, "partial")
    other.goto("https://example.test/?flow=1")
    stub_page(other)
    other.locator("#flow-start").click()
    panel = other.locator("#flow-review")
    panel.get_by_role("tab", name="Export").click()
    panel.get_by_text("Optional reports", exact=True).click()
    panel.get_by_text("Files in JSON", exact=True).click()
    pick = panel.get_by_label("Open a saved report (JSON)")
    pick.set_input_files({"name": "renamed.json", "mimeType": "application/json", "buffer": json.dumps(report).encode()})
    expect(panel).to_contain_text("Saved report: renamed.json")
    assert download(other, panel, "Full report JSON", "flow-reports.json") == report
    for query, count in [("uid17", 1), ("no-row-found", 0)]:
        panel.get_by_role("searchbox").fill(query)
        evidence = download(other, panel, "Export filtered evidence", "flow-evidence.json")
        assert evidence["scope"]["included"] == len(evidence["rows"]) == count
    assert not unexpected, unexpected
    other.close()


def check_evidence(dialog, page, partial):
    expect(dialog).to_contain_text("101 / 101")
    dialog.get_by_text("Next page", exact=True).click()
    expect(dialog.get_by_text("Signal 25, uid25", exact=True)).to_be_visible()
    dialog.get_by_text("Previous page", exact=True).click()
    dialog.get_by_text("Next page", exact=True).press("Enter")
    expect(dialog.get_by_text("Signal 25, uid25", exact=True)).to_be_focused()
    dialog.get_by_text("Previous page", exact=True).press("Enter")
    expect(dialog.get_by_text("Signal 0, uid0", exact=True)).to_be_focused()
    search = dialog.get_by_role("searchbox")
    search.fill("uid17")
    expect(dialog).to_contain_text("1 / 101")
    dialog.get_by_text("Alpha, uid17", exact=True).click()
    dialog.get_by_text("Reverse order", exact=True).click()
    expect(dialog.get_by_text("Alpha, uid17", exact=True)).to_have_attribute("aria-expanded", "true")
    check_open(dialog, page)
    with page.expect_download() as download:
        dialog.get_by_text("Export filtered evidence", exact=True).click()
    assert download.value.suggested_filename == ("partial-" if partial else "") + "flow-evidence.json"
    exported = json.loads(download.value.path().read_text())
    assert exported["scope"]["included"] == 1 and exported["rows"][0]["cells"][0]["area"] == 0


def check_open(dialog, page):
    """The evidence of an injection opens from the result: the XIC at the m/z of the row, the spectrum at its RT, the QC trace of the file."""
    for name in ("XIC", "Spectrum", "QC trace"):
        expect(dialog.get_by_role("button", name=name, exact=True)).to_be_visible()
    dialog.get_by_role("button", name="XIC", exact=True).click()
    page.wait_for_function("window.calls.some(c => c[0] === 'rt')")
    assert page.evaluate("window.calls") == [["xic", 117.12345, True, 3], ["rt", 1.2345]]
    page.evaluate("window.calls.length = 0; document.getElementById('v-flow').hidden = false")  # the Data view took the page
    dialog.get_by_role("button", name="Spectrum", exact=True).click()
    page.wait_for_function("window.calls.some(c => c[0] === 'rt')")
    assert [c[0] for c in page.evaluate("window.calls")] == ["spec", "rt"]  # the panel of the XIC is used again
    page.evaluate("window.calls.length = 0; document.getElementById('v-flow').hidden = false")
    dialog.get_by_role("button", name="QC trace", exact=True).click()
    assert page.evaluate("window.calls") == [["qc", "a"]]
    page.evaluate("document.getElementById('v-flow').hidden = false")
    # a file that is not open, or open twice, is never guessed; without an m/z only the QC trace is offered
    kinds = page.evaluate("""() => {
      const k = at => QTOOLS.guided.evidence.kinds(at), one = k({file: "a", mz: 5}), none = k({file: "zz", mz: 5}), qc = k({file: "a"});
      E.files.push({file: "a", k: 4});
      const twice = k({file: "a", mz: 5});
      E.files.pop();
      return [one, none, qc, twice]; }""")
    assert kinds == [["xic", "spectrum", "qc"], [], ["qc"], []]


def serve_reports(page, requests, unexpected, evidence):
    nav = (WEB / "index.html").read_text().split('<nav id="nav">')[1].split("</nav>")[0]
    html = f"""<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="/app-phone.css"><link rel="stylesheet" href="/app-flow-results.css">
    <nav id="nav">{nav}</nav><script>window.MZLAB_BROWSER=true;window.E={{files:[]}};
    window.goToFileTab=f=>window.selectedFile=f.file;
    window.I18N={{add:(_,d)=>window.labels=Object.assign(window.labels||{{}},d),{TEXT},fix:(x,d)=>Number(x).toFixed(d),sciE:x=>x.toExponential(3).replace('e+','E+0')}};</script>
    <script src="/labels.js"></script><script src="/kmd-calc.js"></script><script src="/sito.js"></script><script src="/tpmine-loader.js"></script>"""
    # The initial plan has no usable samples. Both consumers must take the final pass.
    batch = BATCH.replace('record:{prov:', 'samples:JSON.stringify({schema:"samples/1",samples:[{file:"a"}]}),record:{prov:')
    table = TABLE.replace('const rows=', 'if (JSON.parse(samples).samples?.map(s=>s.file).join() !== "a") throw Error(); const rows=')

    def serve(route):
        url = route.request.url
        if not url.startswith("https://example.test/"):
            unexpected.append(url)
            return route.abort()
        name = url.split("?")[0].split("/")[-1]
        requests.append(name)
        if not name:
            return route.fulfill(body=html, content_type="text/html")
        if name == "labels.js":
            return route.fulfill(body=LABELS + "".join((WEB / f"lang/en/{part}.js").read_text(encoding="utf-8") for part in ("flow-report-counts", "flow-report-emerging", "errors-n-w")), content_type="text/javascript")
        if name == "indice.json":
            return route.fulfill(json={"js": ["engine.js"]})
        if name == "worker-flow-reports.js":
            script = (ROOT / "flow/lazy" / name).read_text()
            # Suspend the third request to make cancellation deterministic.
            return route.fulfill(body=script + """
const dispatch = self.onmessage;
let attempts = 0;
self.onmessage = e => { if (++attempts !== 3) dispatch(e); };
""", content_type="text/javascript")
        if name == "manifest.json":
            return route.fulfill(json={"table": {"js": "table.js", "wasm": "test"},
                                       "flowtab": {"js": "report.js", "wasm": "fixture.wasm",
                                                   "sha256": hashlib.sha256(b"fixture").hexdigest()}})
        if name == "fixture.wasm":
            return route.fulfill(body=b"fixture", content_type="application/wasm")
        scripts = {"engine.js": batch, "feat-desktop-pool.js": POOL, "table.js": table, "report.js": MODULE + PAYLOAD.replace("SUMMARY", evidence)}
        if name == "report.js" and requests.count("report.js") > 2:      # after the worker of the check and the one of the reports
            scripts[name] = scripts[name].replace("async function init() {}", "async function init() { await new Promise(() => {}); }")
        if name in scripts:
            return route.fulfill(body=scripts[name], content_type="text/javascript")
        path = ROOT / "flow/lazy" / name if name.startswith(("flow-button", "flow-evidence", "flow-report", "worker-flow")) else WEB / name
        return route.fulfill(path=path) if path.is_file() else route.abort()

    page.context.route("**/*", serve)


def stub_page(page):
    """One open file, and the calls the page makes to Data kept in window.calls and window.selectedView."""
    page.evaluate("""() => { E.files=[{file:"a",k:3,vis:true}]; E.panels=[]; window.calls=[];
      window.soloFile = f => window.calls.push(["qc", f.file]);
      window.openXic = async (_, o) => { window.calls.push(["xic", o.mz, o.diretto, o.file]); E.panels.push({_a:true}); };
      window.apexSpectrum = async () => window.calls.push(["apex"]);
      window.newSpec = () => { window.calls.push(["spec"]); return {}; };
      window.reveal = () => {};
      window.ricGoRt = rt => window.calls.push(["rt", rt]);
      document.dispatchEvent(new Event("filelist")); }""")
    page.evaluate("""() => { window.setView = v => {
      window.selectedView = v;
      document.getElementById("v-flow").hidden = v !== "flow";
      document.dispatchEvent(new CustomEvent("tpview", {detail: {view: v}})); }; }""")


def run(browser, width, height, touch, theme, contrast, evidence, heading):
    page = browser.new_page(viewport={"width": width, "height": height}, has_touch=touch,
                            color_scheme=theme, forced_colors=contrast)
    errors, requests, unexpected = [], [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, requests, unexpected, evidence)
    page.goto("https://example.test/?flow=1")
    stub_page(page)
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("tab", name="Export").click()
    summary = dialog.get_by_text("Optional reports", exact=True)
    expect(summary).to_be_visible()
    assert "flow-button-reports.js" not in requests
    if width == 1280:
        page.evaluate("document.documentElement.style.zoom='2'")
    if touch:
        summary.tap()
    else:
        summary.press("Enter")
    dialog.get_by_label("Blanks and carry-over").check()
    dialog.get_by_label("Batch quality").check()
    assert "fixture.wasm" not in requests
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    partial = evidence == "partial"
    if partial:
        page.evaluate("""window.outcome = {state:"partial", files:[{file:"a",state:"done"},
          {file:"b",state:"error",step:"det",error_key:"flow.start.no.space"}]}""")
    page.evaluate("window.finish()")
    expect(dialog.get_by_text("Report run complete", exact=True)).to_be_visible(timeout=12000)
    expect(dialog).to_contain_text("Batch quality: Report unavailable")
    expect(dialog.get_by_role("heading", name="Blanks and carry-over: " + heading, exact=True)).to_be_visible()
    if evidence in ("partial", "missing"):
        dialog.get_by_text("Check injection order.", exact=True).click()
        expect(dialog).to_contain_text("batch: B1")
        expect(dialog).to_contain_text("code: missing_order")
    dialog.get_by_text("Supply input: order").click()
    expect(dialog).to_contain_text("unique injection order")
    dialog.get_by_text("Results and methods").click()
    expect(dialog).to_contain_text("eligible: 2")
    expect(dialog).to_contain_text("method: median")
    if evidence in ("partial", "complete"):
        check_saved_exports(dialog, page, partial)
    check_evidence(dialog, page, partial)
    summary.click()
    summary.click()
    run_reports = dialog.get_by_role("button", name="Run selected reports", exact=True)
    run_reports.press("Enter")
    expect(dialog.get_by_text("Report run complete", exact=True)).to_be_visible()
    expect(run_reports).to_be_focused()
    dialog.get_by_text("Results and methods").click()
    expect(dialog).to_contain_text("detected: 2")
    dialog.get_by_text("Alpha, uid17", exact=True).click()
    expect(dialog).to_contain_text("101 / 101")
    assert requests.count("fixture.wasm") == 2      # the check of what is missing, then the reports
    dialog.get_by_text("Run selected reports", exact=True).click()
    cancel = dialog.get_by_role("button", name="Cancel", exact=True)
    expect(cancel).to_be_focused()
    cancel.click(timeout=4000)
    expect(run_reports).to_be_focused()
    expect(dialog).to_contain_text("Report run cancelled")
    dialog.get_by_role("button", name="a", exact=True).click()
    assert page.evaluate("window.selectedView") == "data"
    assert dialog.evaluate("d => d.open")
    page.locator("#flow-start").click()
    expect(dialog).to_contain_text("Report run cancelled")
    assert page.evaluate("window.selectedFile") == "a"
    if partial:
        expect(dialog.get_by_role("heading", name="Partial results")).to_be_visible()
        expect(dialog).to_contain_text("File omitted, b, det, The browser has no space left.")
        page.evaluate("window.outcome = null; window.finish = null")
        dialog.get_by_role("button", name="Retry with the same settings").click()
        page.wait_for_function("typeof window.finish === 'function'")
        page.evaluate("window.finish()")
        dialog.get_by_text("All (101)", exact=True).click()
        expect(dialog.get_by_text("Signal 0", exact=True).first).to_be_visible()
        expect(dialog).not_to_contain_text("Partial results")
        expect(dialog).not_to_contain_text("File omitted")
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for config in [(1280, 800, False, "light", "none", "", "Partial"),
                       (1440, 900, False, "dark", "none", "complete", "Complete evidence"),
                       (820, 1180, True, "light", "active", "missing", "No usable evidence"),
                       (1180, 820, True, "dark", "none", "partial", "Partial evidence")]:
            run(browser, *config)
            print("OK", config)
