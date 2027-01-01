"""Keyboard focus after opening a saved Flow result on the built site."""
# covers: flow/lazy/flow-button.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port

run = Run(port=free_port(), wd="/tmp/wd_flow_review_focus")
try:
    with sync_playwright() as pw:
        page = run.page(pw)
        page.locator('#nav button[data-v="flow"]').press("Enter")
        title = page.locator("#flow-review-title")

        def open_result():
            with page.expect_file_chooser() as picker:
                page.locator("#flow-open").press("Enter")
            picker.value.set_files({"name": "example.flowpkg", "mimeType": "application/octet-stream",
                                    "buffer": b"invalid synthetic package"})

        for attempt in range(2):
            open_result()
            expect(page.locator("#flow-review")).to_contain_text("The result could not be opened.")
            expect(title).to_be_focused()

        # The file can become unreadable before the package worker starts.
        page.evaluate("""() => {
            File.prototype.arrayBuffer = async () => {
                throw new DOMException("Synthetic read failure", "NotReadableError");
            };
        }""")
        open_result()
        expect(page.locator("#flow-review")).to_contain_text(
            "The part of Flow that saves and opens results could not load.")
        expect(page.locator("#flow-review")).not_to_contain_text("Synthetic read failure")
        expect(title).to_be_focused()
        page.evaluate("delete File.prototype.arrayBuffer")

        # A site without the optional package reader must offer recovery, not a raw worker error.
        manifest = "**/wasm-feat/manifest.json*"
        page.context.route(manifest, lambda route: route.fulfill(json={}))
        open_result()
        expect(page.locator("#flow-review")).to_contain_text(
            "The part of Flow that saves and opens results could not load.")
        expect(title).to_be_focused()
        page.context.unroute(manifest)

        # Control completion of a successful read independently of the keyboard.
        page.evaluate("""() => {
            QTOOLS.guided.package.open = () => new Promise(resolve => {
                window.finishRead = () => resolve({});
            });
            QTOOLS.guided.results = body => { body.textContent = "Synthetic result"; };
        }""")
        for moved in (False, True):
            open_result()
            page.wait_for_function("typeof window.finishRead === 'function'")
            advanced = page.locator("#flow-advanced")
            if moved:
                advanced.focus()
            page.evaluate("window.finishRead(); delete window.finishRead")
            expect(page.locator("#flow-review")).to_contain_text("Synthetic result")
            expect(advanced if moved else title).to_be_focused()
finally:
    run.close()
    run.report()
