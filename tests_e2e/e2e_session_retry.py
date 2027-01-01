"""Enter retries a failed desktop session reopen while other controls keep deliberate focus."""
# covers: crates/mzlab-desktop/shim/session-last.js
from playwright.sync_api import expect, sync_playwright
from lib import ROOT, Run, free_port


run = Run(port=free_port(), wd="/tmp/wd_session_retry")
try:
    with sync_playwright() as pw:
        page = run.page(pw, service_workers="block", viewport={"width": 1280, "height": 800})
        page.route("**/session-last-test.js", lambda route: route.fulfill(
            path=ROOT / "crates/mzlab-desktop/shim/session-last.js", content_type="application/javascript"))
        page.evaluate("""async () => {
            const m = await import('/session-last-test.js');
            window.calls = 0;
            window.refreshLast = m.mount({core: {invoke: async command => {
                if (command === "session_last") return {n: 1, names: ["Demo.mzML"], missing: []};
                if (command !== "session_reopen") throw Error(command);
                window.calls++;
                return new Promise((resolve, reject) => {
                    window.failReopen = () => reject(new Error("Synthetic failure"));
                });
            }}}, () => {}, () => {});
        }""")
        button = page.locator("#last-session button")
        other = page.locator("#np-set")
        for width, height in [(1280, 800), (820, 1180)]:
            page.set_viewport_size({"width": width, "height": height})
            button.focus()
            for move in (False, True):
                before = page.evaluate("calls")
                page.keyboard.press("Enter")
                expect(button).to_be_disabled()
                assert page.evaluate("calls") == before + 1
                if move:
                    other.focus()
                page.evaluate("refreshLast()")
                expect(button).to_be_disabled()
                button.evaluate("node => node.click()")
                assert page.evaluate("calls") == before + 1
                page.evaluate("failReopen()")
                expect(button).to_be_enabled()
                expect(other if move else button).to_be_focused()
            print("OK session retry", width)
finally:
    run.close()
