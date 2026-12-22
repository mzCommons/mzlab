"""Guided reports on a synthetic run. Exercise the real report worker against a local module stub."""
# covers: flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-reports.js, flow/lazy/worker-flow-reports.js, flow/lazy/flow-button-result.js
import hashlib
import json
from e2e_flow_button import BATCH, TABLE, TEXT, ROOT, WEB, sync_playwright, expect

MODULE = """
export default async function init() {}
export class ReportSession {
 free() {}
 run(bytes) {
  const request = JSON.parse(new TextDecoder().decode(bytes));
  if (request.provenance.schema !== "prov/1" || request.samples.schema !== "samples/1") throw Error();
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
export default async function init() {}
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
   n.payload = {detected:1,eligible:2,method:"median"};
 const evidence = "SUMMARY";
 if (evidence) result.nodes.find(n => n.id === "blank").summary = {ran:true, evidence,
   guidance:evidence === "complete" ? [] : [{code:"missing_order", action:"Check injection order.",batch:"B1"}]};
 return JSON.stringify(result);
}
"""


def check_evidence(dialog, page):
    expect(dialog).to_contain_text("101 / 101")
    dialog.get_by_text("Next page", exact=True).click()
    expect(dialog.get_by_text("Signal 25 · uid25", exact=True)).to_be_visible()
    dialog.get_by_text("Previous page", exact=True).click()
    search = dialog.get_by_role("searchbox")
    search.fill("uid17")
    expect(dialog).to_contain_text("1 / 101")
    dialog.get_by_text("Alpha · uid17", exact=True).click()
    dialog.get_by_text("Reverse order", exact=True).click()
    expect(dialog.get_by_text("Alpha · uid17", exact=True)).to_have_attribute("aria-expanded", "true")
    with page.expect_download() as download:
        dialog.get_by_text("Export filtered evidence", exact=True).click()
    exported = json.loads(download.value.path().read_text())
    assert exported["scope"]["included"] == 1 and exported["rows"][0]["cells"][0]["area"] == 0


def serve_reports(page, requests, unexpected, evidence):
    nav = (WEB / "index.html").read_text().split('<nav id="nav">')[1].split("</nav>")[0]
    html = f"""<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="/app-phone.css">
    <nav id="nav">{nav}</nav><script>window.MZLAB_BROWSER=true;window.E={{files:[]}};
    window.goToFileTab=f=>window.selectedFile=f.file;
    window.I18N={{add:(_,d)=>window.labels=d,{TEXT}}};</script>
    <script src="/labels.js"></script><script src="/sito.js"></script><script src="/tpmine-loader.js"></script>"""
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
            return route.fulfill(path=WEB / "lang/en/flow-button.js")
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
                                       "flowreports": {"js": "payload.js", "wasm": "payload.wasm",
                                                       "sha256": hashlib.sha256(b"payload").hexdigest()},
                                       "flowtab": {"js": "report.js", "wasm": "fixture.wasm",
                                                   "sha256": hashlib.sha256(b"fixture").hexdigest()}})
        if name == "payload.wasm":
            return route.fulfill(body=b"payload", content_type="application/wasm")
        if name == "fixture.wasm":
            return route.fulfill(body=b"fixture", content_type="application/wasm")
        scripts = {"engine.js": BATCH, "table.js": TABLE, "report.js": MODULE, "payload.js": PAYLOAD.replace("SUMMARY", evidence)}
        if name == "report.js" and requests.count("report.js") > 1:
            scripts[name] = MODULE.replace("async function init() {}", "async function init() { await new Promise(() => {}); }")
        if name in scripts:
            return route.fulfill(body=scripts[name], content_type="text/javascript")
        path = ROOT / "flow/lazy" / name if name.startswith(("flow-button", "worker-flow")) else WEB / name
        return route.fulfill(path=path) if path.is_file() else route.abort()

    page.context.route("**/*", serve)


def run(browser, width, height, touch, theme, contrast, evidence, heading):
    page = browser.new_page(viewport={"width": width, "height": height}, has_touch=touch,
                            color_scheme=theme, forced_colors=contrast)
    errors, requests, unexpected = [], [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, requests, unexpected, evidence)
    page.goto("https://example.test/?flow=1")
    page.evaluate("""() => { E.files=[{file:"a"}]; document.dispatchEvent(new Event("filelist")); }""")
    page.evaluate("""() => { window.setView = v => {
      window.selectedView = v;
      document.getElementById("v-flow").hidden = v !== "flow";
      document.dispatchEvent(new CustomEvent("tpview", {detail: {view: v}})); }; }""")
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
    assert "fixture.wasm" not in requests and "payload.wasm" not in requests
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    expect(dialog.get_by_text("Report run complete", exact=True)).to_be_visible(timeout=12000)
    expect(dialog).to_contain_text("Batch quality · Report unavailable")
    expect(dialog.get_by_role("heading", name="Blanks and carry-over · " + heading, exact=True)).to_be_visible()
    if evidence in ("partial", "missing"):
        dialog.get_by_text("Check injection order.", exact=True).click()
        expect(dialog).to_contain_text("batch · B1")
        expect(dialog).to_contain_text("code · missing_order")
    dialog.get_by_text("Supply input · order").click()
    expect(dialog).to_contain_text("unique injection order")
    dialog.get_by_text("Results and methods").click()
    expect(dialog).to_contain_text("eligible · 2")
    expect(dialog).to_contain_text("method · median")
    check_evidence(dialog, page)
    summary.click()
    summary.click()
    dialog.get_by_text("Run selected reports", exact=True).click()
    expect(dialog.get_by_text("Report run complete", exact=True)).to_be_visible()
    dialog.get_by_text("Results and methods").click()
    expect(dialog).to_contain_text("detected · 2")
    dialog.get_by_text("Alpha · uid17", exact=True).click()
    expect(dialog).to_contain_text("101 / 101")
    assert requests.count("fixture.wasm") == requests.count("payload.wasm") == 1
    dialog.get_by_text("Run selected reports", exact=True).click()
    dialog.get_by_role("button", name="Cancel", exact=True).click(timeout=4000)
    expect(dialog).to_contain_text("Report run cancelled")
    dialog.get_by_role("button", name="a", exact=True).click()
    assert page.evaluate("window.selectedView") == "data"
    assert dialog.evaluate("d => d.open")
    page.locator("#flow-start").click()
    expect(dialog).to_contain_text("Report run cancelled")
    assert page.evaluate("window.selectedFile") == "a"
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
