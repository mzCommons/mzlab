"""A rejected settings write must not discard the notebook's pending copy."""
# covers: mzlab/web/importa-dati.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

from lib import Run, free_port

archive = Path(__file__).resolve().parents[1] / "tests/data/saved_work/1.3.0.zip"
with TemporaryDirectory() as tmp, sync_playwright() as pw:
    run = Run(port=free_port(), wd=tmp)
    try:
        page = run.page(pw, viewport={"width": 1280, "height": 800})
        page.set_input_files("#pick", archive)
        restore = page.locator("#uip-import-go")
        expect(restore).to_be_visible(timeout=15000)
        pending = page.evaluate("""() => {
            const value = JSON.stringify({_t: Date.now() + 100000, memo: 'pending edit'});
            localStorage.setItem('mzlab.nbpending', value);
            const set = Storage.prototype.setItem;
            Storage.prototype.setItem = function(key, value) {
                if (key.startsWith('mzlab.')) throw new DOMException('Blocked', 'SecurityError');
                return set.call(this, key, value);
            };
            window.allowWrites = () => { Storage.prototype.setItem = set; };
            return value;
        }""")
        status = page.locator("#uip-import-st")
        restore.click()
        expect(status).to_contain_text("Restore failed", timeout=30000)
        expect(restore).to_be_enabled()
        read = "localStorage.getItem('mzlab.nbpending')"
        assert page.evaluate(read) == pending
        assert page.evaluate("QQ_RESETTING === false")
        page.evaluate("allowWrites()")
        restore.click()
        expect(status).to_contain_text("Work restored", timeout=30000)
        assert page.evaluate(read) is None
        print("OK pending notebook survives failed restore and clears after retry")
    finally:
        run.close()
