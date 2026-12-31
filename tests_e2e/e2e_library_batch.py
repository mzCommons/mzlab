"""One Libraries import keeps the results of every file until the next import."""
# covers: mzlab/web/libreria-corpo.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


def library(name, content):
    return {"name": name, "mimeType": "text/plain", "buffer": content}


bad = library("broken.msp", b"not a library\n")
good = library("demo.msp", b"Name: Synthetic\nPrecursorMZ: 200\nNum Peaks: 3\n10 20\n30 40\n50 60\n\n")
with sync_playwright() as pw:
    for width, height in [(1440, 900), (820, 1180)]:
        run = Run(port=free_port(), wd="/tmp/wd_library_batch")
        try:
            page = run.page(pw, touch=width < 1000, viewport={"width": width, "height": height})
            page.evaluate("LIB.open()")
            expect(page.locator("#lib-list")).to_contain_text("None yet", timeout=30000)
            # A small file may finish before the next Playwright call. Capture each reading label as it appears.
            page.evaluate("""() => {
                window.readingLabels = [];
                const status = document.querySelector("#lib-st");
                new MutationObserver(() => {
                    const bar = status.querySelector("progress");
                    if (bar) window.readingLabels.push(bar.labels[0]?.innerText.trim() || "");
                }).observe(status, {childList: true, subtree: true});
            }""")
            page.set_input_files("#lib-file", [bad, good])
            expect(page.locator("#lib-list [data-rm]")).to_have_count(1, timeout=30000)
            status = page.locator("#lib-st")
            expect(status).to_contain_text("demo.msp: 1 spectra")
            labels = page.evaluate("window.readingLabels")
            assert any("demo.msp" in label for label in labels) and all(labels), labels
            expect(status.locator(".err")).to_contain_text("broken.msp: No usable spectrum")
            expect(status.locator(".err")).to_be_visible()
            expect(status.get_by_role("status")).to_contain_text("broken.msp")
            expect(status.get_by_role("status")).to_contain_text("demo.msp")
            page.set_input_files("#lib-file", [library("another.msp", b"invalid\n")])
            expect(status.locator(".err")).to_contain_text("another.msp: No usable spectrum")
            expect(status).not_to_contain_text("broken.msp")
            expect(status).not_to_contain_text("demo.msp")

            accepted = "accepted-" + "a" * 150 + ".msp"
            rejected = "rejected-" + "b" * 150 + ".msp"
            page.set_input_files("#lib-file", [dict(bad, name=rejected), dict(good, name=accepted)])
            expect(status.locator(".err")).to_contain_text(rejected)
            expect(status).to_contain_text(accepted + ": 1 spectra")
            row = page.locator("#lib-list tr").filter(has_text=accepted[:-4])
            expect(row.locator("[data-rm]")).to_be_visible()
            for selector in ("#lib-list", "#lib-st"):
                assert page.locator(selector).evaluate("el => el.scrollWidth <= el.clientWidth + 1"), selector
        finally:
            run.close()
