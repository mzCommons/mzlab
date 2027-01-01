"""My lab reports failed writes (CSV import, edit, Add, Remove), keeps showing the saved rows and accepts the same action after recovery."""
# covers: mzlab/web/liste-lab.js, mzlab/web/liste.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

from lib import Run, free_port

with TemporaryDirectory() as tmp, sync_playwright() as pw:
    csv = Path(tmp) / "demo.csv"
    csv.write_text("mz,name,formula,polarity,note\n100,Synthetic,,both,test\n", encoding="utf-8")
    for mode in ("full", "blocked"):
        run = Run(port=free_port(), wd=str(Path(tmp) / mode))
        try:
            page = run.page(pw, viewport={"width": 1280, "height": 800})
            page.evaluate("LIB.open()")
            page.click("#lib-tab-cont")
            page.click("#lib-cont #lst-lab summary")
            page.click("#lib-cont #lab-add")
            picker = page.locator("#lib-cont #lab-f")
            before = page.evaluate("LISTE.labRows()")
            assert len(before) == 1
            if mode == "full":
                page.evaluate("""() => {
                    let i = 0;
                    for (let n = 1048576; n >= 1; n >>= 1) {
                        try { while (i < 128) localStorage.setItem('test-pad-' + i++, 'x'.repeat(n)); }
                        catch (e) { if (e.name !== 'QuotaExceededError') throw e; }
                    }
                }""")
            else:
                page.evaluate("""() => {
                    const set = Storage.prototype.setItem;
                    Storage.prototype.setItem = function(k, v) {
                        if (k === NOMI.KEY("contaminants")) throw new DOMException("Blocked", "SecurityError");
                        return set.call(this, k, v);
                    };
                    window.restoreStorage = () => { Storage.prototype.setItem = set; };
                }""")
            picker.set_input_files(csv)
            notices = page.locator("#toast-container")
            expect(notices).to_contain_text("Import failed")
            expect(notices).not_to_contain_text("1 row imported")
            assert page.evaluate("LISTE.labRows()") == before
            if mode == "full":
                page.evaluate("Object.keys(localStorage).filter(k => k.startsWith('test-pad-')).forEach(k => localStorage.removeItem(k))")
            else:
                page.evaluate("restoreStorage()")
            picker.set_input_files(csv)
            expect(notices).to_contain_text("1 row imported")
            rows = page.evaluate("LISTE.labRows()")
            assert len(rows) == 2 and rows[0] == before[0] and rows[1]["name"] == "Synthetic"

            # a manual edit, «Add» and «Remove» that cannot be written: said, and the table keeps the saved rows
            page.evaluate("""() => {
                const set = Storage.prototype.setItem;
                Storage.prototype.setItem = function(k, v) {
                    if (k === NOMI.KEY("contaminants")) throw new DOMException("Full", "QuotaExceededError");
                    return set.call(this, k, v);
                };
                window.restoreStorage = () => { Storage.prototype.setItem = set; };
            }""")
            name = page.locator('#lib-cont [data-c="name"][data-i="1"]')
            pol = page.locator('#lib-cont [data-c="polarity"][data-i="1"]')
            unsaved = notices.get_by_text("Not saved")
            name.fill("Edited")
            name.press("Tab")
            expect(unsaved).to_have_count(1)
            expect(name).to_have_value("Synthetic")
            pol.select_option("1")
            expect(unsaved).to_have_count(2)
            expect(pol).to_have_value("0")
            page.click("#lib-cont #lab-add")
            expect(unsaved).to_have_count(3)
            page.click('#lib-cont [data-del="1"]')
            expect(unsaved).to_have_count(4)
            expect(page.locator("#lib-cont [data-del]")).to_have_count(2)
            assert page.evaluate("LISTE.labRows()") == rows
            page.evaluate("restoreStorage()")
            name.fill("Edited")
            name.press("Tab")
            assert page.evaluate("LISTE.labRows()")[1]["name"] == "Edited"
            page.click('#lib-cont [data-del="1"]')
            expect(page.locator("#lib-cont [data-del]")).to_have_count(1)
            assert page.evaluate("LISTE.labRows()") == before
        finally:
            run.close()
