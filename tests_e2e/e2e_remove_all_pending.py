"""Remove all from the file menu while two later uploads are in flight."""
# covers: mzlab/web/lista-file.js
from pathlib import Path
from tempfile import TemporaryDirectory

from lib import Run, free_port, loaded, ready, sync_playwright
from misura_lista_molti import small_files

LIVE = "E.files.filter(f => !f.gone).map(f => f.file).sort()"

with sync_playwright() as pw, TemporaryDirectory() as tmp:
    run = Run(port=free_port(), wd="/tmp/wd_remove_all_pending")
    try:
        page = run.page(pw)
        files = small_files(Path(tmp), 4)
        page.set_input_files("#pick", files[:2])
        loaded(page)
        ready(page)
        original = page.evaluate(LIVE)
        assert len(original) == 2
        # Delay just the next two uploads so the menu can be used before either finishes.
        page.evaluate("""() => {
            const send = window.fetch;
            window.pendingUploads = [];
            window.fetch = function (url, opts) {
                if (typeof url !== 'string' || !url.startsWith('api/upload?')) return send.call(this, url, opts);
                return new Promise(resolve => pendingUploads.push(() => resolve(send.call(this, url, opts))));
            };
        }""")
        page.set_input_files("#pick", files[2:])
        page.wait_for_function("pendingUploads.length === 2")
        page.locator("#flst .fl[data-k]").first.click(button="right")
        page.get_by_text("Remove all files from session", exact=True).first.click()
        assert page.evaluate(LIVE) == []
        page.keyboard.press("Control+z")
        assert page.evaluate(LIVE) == original
        page.evaluate("pendingUploads.forEach(send => send())")
        loaded(page)
        ready(page)
        assert page.evaluate(LIVE) == original
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
