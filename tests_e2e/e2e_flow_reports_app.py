"""The guided reports in the app: the page asks the native engine over `flow/reports` and loads no report module (#7518)."""
# covers: flow/lazy/flow-button-reports.js, flow/lazy/flow-reports-desktop.js
import json
from e2e_flow_button_reports import serve_reports, stub_page, sync_playwright, expect

# the engine of the app, in the page: it answers as `flow/reports` does and keeps every request it was sent
ENGINE = """() => {
  window.sent = [];
  window.MZLAB_DESKTOP = true;
  window.FLOW = Object.assign(window.FLOW || {}, { desktopRaw: async (route, body) => {
    const request = JSON.parse(new TextDecoder().decode(body));
    window.sent.push([route, request]);
    if (route !== "flow/reports") throw Error("the route of a report run is flow/reports, with op in the query: " + route);
    const files = [{ file: "a", file_uid: "file-0", method: "A", sample_exclusion: "" }];
    const rows = request.attrib.rows.map(r => ({ row_uid: r.row_uid, name: r.name,
      cells: [{ file_uid: "file-0", signal: "detected", area: 0, detection_exclusion: "" }] }));
    const nodes = Object.keys(request.reports).map(id => id === "quality"
      ? { id, status: "failed", reason: "invalid_settings" }
      : { id, status: "complete", payload: { detected: 1, eligible: 2, method: "median", statistic: "median", rows: [] } });
    return new TextEncoder().encode(JSON.stringify({ schema: "flow-reports/1",
      inputs: { files, rows, provenance: "test" }, nodes }));
  } });
}"""


def cancel_during_import(page, dialog, held):
    cancel = dialog.get_by_role("button", name="Cancel", exact=True)
    expect(cancel).to_be_visible()
    cancel.click()
    assert held and not page.evaluate("window.sent")
    for route in held:
        route.fallback()
    page.wait_for_function("window.sent.some(([route]) => route.endsWith('?op=ready'))")
    assert page.evaluate("window.sent.map(([route]) => route)") == ["flow/reports?op=ready"]
    expect(dialog).to_contain_text("Report run cancelled")
    dialog.get_by_role("button", name="Run selected reports", exact=True).click()


def run(browser, cold_cancel=False):
    page = browser.new_page(viewport={"width": 1280, "height": 800})
    errors, requests, unexpected = [], [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    serve_reports(page, requests, unexpected, "complete")
    held = []
    if cold_cancel:
        page.route("**/flow-reports-desktop.js*", lambda route: held.append(route))
    page.goto("https://example.test/?flow=1")
    stub_page(page)
    page.evaluate(ENGINE)
    page.locator("#flow-start").click()
    dialog = page.locator("#flow-review")
    dialog.get_by_role("tab", name="Export").click()
    dialog.get_by_text("Optional reports", exact=True).press("Enter")
    dialog.get_by_label("Blanks and carry-over").check()
    dialog.get_by_label("Batch quality").check()
    dialog.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    if cold_cancel:
        cancel_during_import(page, dialog, held)
    expect(dialog.get_by_text("Report run complete", exact=True)).to_be_visible(timeout=12000)
    expect(dialog).to_contain_text("Batch quality: Report unavailable")
    dialog.get_by_text("Results and methods").click()
    expect(dialog).to_contain_text("eligible: 2")

    sent = page.evaluate("window.sent")
    assert sorted(route for route, _ in sent) == ["flow/reports", "flow/reports?op=ready"], sent      # the reports, and what each one misses
    request = next(body for route, body in sent if route == "flow/reports")
    assert request["schema"] == "flow-report-input/1", request["schema"]
    assert sorted(request["reports"]) == ["blank", "quality"], request["reports"]
    assert [s["file"] for s in request["samples"]["samples"]] == ["a"], request["samples"]
    assert request["provenance"]["schema"] == "prov/1", request["provenance"]
    # no module of the reports is fetched in the app, and nothing of the worker of the browser (the table module the result still loads is another route of #7518)
    for name in ("worker-flow-reports.js", "fixture.wasm", "payload.wasm", "report.js", "payload.js"):
        assert name not in requests, (name, requests)
    routes = page.evaluate("""async () => {
      const {createReportWorker} = await import(new URL("mzfinder/lazy/flow-reports-desktop.js", window.QTOOLS.ctx.base));
      const calls = [], tick = () => new Promise(resolve => requestAnimationFrame(() => resolve()));
      const data = {reports: {emerging: {}}, supplement: {text: async () => '{"reports":{"emerging":{"campaigns":[]}}}'}};
      const bytes = value => new TextEncoder().encode(JSON.stringify(value));
      let finish, progress;
      window.FLOW.desktopRaw = async route => {
        calls.push(route);
        if (route.endsWith("progress")) return progress ?? bytes({running: true, run: 42});
        if (route === "flow/reports") return new Promise(resolve => { finish = () => resolve(bytes({inputs: {files: []}})); });
        return bytes({});
      };
      const early = createReportWorker();
      early.postMessage(data);
      early.terminate();
      await tick();
      const done = createReportWorker();
      done.postMessage({reports: {}});
      finish();
      await tick();
      done.terminate();
      await tick();
      const active = createReportWorker();
      active.postMessage(data);
      await tick();
      active.terminate();
      active.terminate();
      await tick();
      finish();
      await tick();
      const late = createReportWorker();
      late.postMessage({reports: {}});
      let resume;
      progress = new Promise(resolve => { resume = resolve; });
      late.terminate();
      finish();
      await tick();
      resume(bytes({running: true, run: 43}));
      await tick();
      return calls;
    }""")
    assert routes == ["flow/reports", "flow/reports", "flow/reports?op=progress", "flow/reports?op=cancel&run=42",
                      "flow/reports", "flow/reports?op=progress"], routes
    assert not errors and not unexpected, (errors, unexpected)
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        run(browser)
        run(browser, cold_cancel=True)
        print("OK", json.dumps({"reports": "native"}))
