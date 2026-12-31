"""Last batch tracks browser storage when returning to the Flow tab."""
# covers: mzlab/web/tpmine-loader.js
from e2e_flow_button import NO_APP, expect, sync_playwright
from e2e_flow_button_reports import serve_reports


def check(browser):
    context = browser.new_context()
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], errors, "")
    page.add_init_script(NO_APP)
    page.goto("https://example.test/?flow=1")
    page.evaluate("window.MZLAB_BROWSER = true; window.MZLAB_DESKTOP = false")
    page.locator("#flow-start").click()
    last = page.locator("#flow-last")
    expect(last).to_be_attached()
    expect(last).to_be_hidden()
    writer = context.new_page()
    writer.route("**/writer", lambda route: route.fulfill(body="<title>Writer</title>", content_type="text/html"))
    writer.goto("https://example.test/writer")
    writer.evaluate("""async () => {
      let dir = await navigator.storage.getDirectory();
      for (const name of ["mzlab", "flow", "batch"]) dir = await dir.getDirectoryHandle(name, {create:true});
      const stream = await (await dir.getFileHandle("batch.json", {create:true})).createWritable();
      await stream.write(JSON.stringify({groups:[]}));
      await stream.close();
      window.batchFolder = dir;
    }""")
    # Headless tabs can remain foregrounded simultaneously. Deliver the return event explicitly.
    page.bring_to_front()
    page.evaluate("window.dispatchEvent(new Event('focus'))")
    expect(last).to_be_visible()
    writer.bring_to_front()
    writer.evaluate("batchFolder.removeEntry('batch.json')")
    page.bring_to_front()
    page.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
    expect(last).to_be_hidden()
    assert not errors, errors
    context.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch())
