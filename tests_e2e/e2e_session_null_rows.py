"""Damaged records in an otherwise valid notebook must not prevent restoring the other files and linked charts."""
# covers: mzlab/web/explore.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright
from lib import Run, free_port, ready, wait_for_js
from misura_lista_molti import small_files


with sync_playwright() as pw, TemporaryDirectory() as folder:
    run = Run(port=free_port(), wd="/tmp/wd_session_null_rows")
    try:
        page = run.page(pw)
        wait_for_js(page, "window.qqReady === true", 90000)
        page.set_input_files("#pick", small_files(Path(folder), 2))
        wait_for_js(page, "E.files.length === 2 && E.panels.length === 2 && !UPBUSY && !OPENNOW.busy()", 90000)
        ready(page)
        page.evaluate("uiSave(true)")
        wait_for_js(page, "async () => (await (await fetch('api/notebook')).json()).ui?.panels?.length === 2")
        # The second file and the chromatogram both follow an unreadable record.
        page.evaluate("""async () => {
          const nb = await (await fetch('api/notebook')).json(), u = nb.ui;
          u.files.forEach(f => { f.vis = true; });
          u.files[1].label = "Second sample";
          u.files.splice(1, 0, null); u.cur = 2;
          u.panels.unshift(null);
          u.panels[2].link = u.panels[2].src = 1;
          const response = await fetch('api/notebook', {method: 'POST', body: JSON.stringify(nb)});
          if (!response.ok) throw Error('could not store notebook');
        }""")
        page.reload()
        wait_for_js(page, "window.qqReady === true", 90000)
        ready(page)
        assert page.evaluate("E.files.length === 2 && E.cur === 1 && E.files[1].label === 'Second sample'"), page.evaluate("E.cur")
        assert page.evaluate("""() => {
          const [c, s] = E.panels;
          return E.panels.length === 2 && c.type === 'chrom' && s.type === 'spec' && s.link === c.id && s.src === c.id;
        }"""), page.evaluate("E.panels.map(p => p.type)")
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
