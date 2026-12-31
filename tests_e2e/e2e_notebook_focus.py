"""Closing or resolving the unsaved notebook notice restores focus only if the notice held it."""
# covers: mzlab/web/nb-non-salvato.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port

run = Run(port=free_port(), wd="/tmp/wd_notebook_focus")
try:
    with sync_playwright() as pw:
        page = run.page(pw, viewport={"width": 1280, "height": 800})
        page.wait_for_function("window.qqReady")
        page.evaluate("nbEnsure()")
        worker = next(w for w in page.workers if "rust-worker.js" in w.url)
        worker.evaluate("""() => {
          const p = IDBObjectStore.prototype, put = p.put;
          p.put = function(value, key) {
            if (key === 'notebook' && !self.allowSave) throw new DOMException('test', 'QuotaExceededError');
            return put.apply(this, arguments);
          };
        }""")
        page.evaluate("""() => {
          const p = Storage.prototype, set = p.setItem;
          p.setItem = function(key, value) {
            if (key === 'mzlab.nbpending') throw new DOMException('test', 'QuotaExceededError');
            return set.apply(this, arguments);
          };
        }""")
        gear = page.locator("#np-set")
        notice = page.locator("#nb-lost")
        retry = notice.get_by_role("button", name="Try again")

        def reject_save(name):
            worker.evaluate("self.allowSave = false")
            gear.focus()
            page.evaluate("name => { NB.ket = 'synthetic'; NB.drawName = name; return nbSave(true); }", name)
            expect(notice).to_be_visible(timeout=10000)
            expect(gear).to_be_focused()

        reject_save("first")
        notice.get_by_role("button", name="Close").press("Enter")
        expect(notice).to_have_count(0)
        expect(gear).to_be_focused()

        reject_save("second")
        retry.press("Enter")
        expect(notice.locator(".nbl-state")).to_have_text("Still not saved.")
        expect(retry).to_be_focused()
        worker.evaluate("self.allowSave = true")
        retry.press("Enter")
        expect(notice).to_have_count(0)
        expect(gear).to_be_focused()

        reject_save("third")
        retry.focus()
        other = page.locator("#linkpick")
        other.focus()
        worker.evaluate("self.allowSave = true")
        page.evaluate("nbSave(true)")
        expect(notice).to_have_count(0)
        expect(other).to_be_focused()
        print("OK notebook notice focus after Close, retry and background save")
finally:
    run.close()
