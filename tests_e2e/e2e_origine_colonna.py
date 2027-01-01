"""Acquisition time column of the loading table (ORIGIN-UI): the cell shows the date the file states until a value is typed, the header sorts the rows (oldest first, then newest first,
a file without a date last), the sort works with the keyboard, and the TSV carries the date. Synthetic mzML files with made-up start times; desktop 1280 and 1440, tablet both ways."""
# covers: mzlab/web/columns-samples.js, mzlab/web/app-dialogs.css
import sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
lib.AUTO_TIMES = False
from lib import *
import synth
step = steps = Steps()

def table_of(pg):
    """The sample table as the page exports it: the header and the rows by file name."""
    text = pg.evaluate("loadScript('samples-io.js').then(() => SAMPLE_IO.text(SAMPLES.files()))")
    lines = [l.split("\t") for l in text.split("\n") if l and not l.startswith("#")]
    return lines[0], {r[0]: dict(zip(lines[0], r)) for r in lines[1:]}
STAMPS = {"Alpha": "2026-03-03T10:00:00Z", "Bravo": "2026-03-01T09:00:00Z", "Charlie": None}
tmp = Path(tempfile.mkdtemp(prefix="orig_col_"))
paths = []
for k, (n, stamp) in enumerate(STAMPS.items()):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 0, seed=k)
    if stamp: p.write_text(p.read_text().replace(f'<run id="{n}"', f'<run id="{n}" startTimeStamp="{stamp}"', 1))
    paths.append(str(p))
order = lambda pg: pg.eval_on_selector_all("#flist tbody tr[data-nm]", "e => e.map(x => x.dataset.nm.replace('.mzML', ''))")
def sorted_as(pg, want):
    """The header sort reads every file first (async): wait for the rows to take the order, then check it."""
    try: pg.wait_for_function("w => [...document.querySelectorAll('#flist tbody tr[data-nm]')].map(x => x.dataset.nm.replace('.mzML', '')).join() === w", arg=",".join(want), timeout=30000)
    except Exception: pass
    assert order(pg) == want, order(pg)
r = Run(port=8830 + 160, wd="/tmp/wd_origine_colonna")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.length >= 3 && ST.files.every(f => f.prop)", timeout=30000)
        lib.show_table(pg)
        pg.wait_for_selector("#colsbtn", timeout=15000)
        def add():
            pg.click("#colsbtn"); pg.wait_for_selector("#colsdlg[open]")
            pg.check("#colsdlg [data-cc=acq]"); pg.click("#colsclose")
            pg.wait_for_function("() => document.querySelectorAll('#flist input[data-xk=acq].fromfile').length === 2", timeout=30000)
            cell = lambda n: pg.input_value(f"#flist input[data-xk=acq][data-xf='{n}.mzML']")
            assert "2026-03-03 10:00" in cell("Alpha") and "2026-03-01 09:00" in cell("Bravo"), (cell("Alpha"), cell("Bravo"))
            assert cell("Charlie") == "", "a file with no date shows nothing"
            assert order(pg) == ["Alpha", "Bravo", "Charlie"], order(pg)
        step("the cell shows the date the file states, none for a file without", add)
        def sort_up_down():
            b = "#flist th button[data-colsort=acq]"
            assert pg.get_attribute(b, "aria-description") == "Sortable"
            assert pg.evaluate("document.querySelectorAll('#flist th[aria-sort]').length") == 0, "no arrow before the first sort"
            pg.click(b); sorted_as(pg, ["Bravo", "Alpha", "Charlie"])
            assert pg.get_attribute("#flist th:has(button[data-colsort=acq])", "aria-sort") == "ascending"
            assert pg.evaluate("document.activeElement.dataset.colsort") == "acq", "the focus stays on the header button"
            assert "oldest first" in pg.inner_text("#colsort-status"), pg.inner_text("#colsort-status")
            pg.click(b); sorted_as(pg, ["Alpha", "Bravo", "Charlie"])
            assert pg.get_attribute("#flist th:has(button[data-colsort=acq])", "aria-sort") == "descending"
            assert "newest first" in pg.inner_text("#colsort-status")
            assert pg.evaluate("E.files.map(f => f.file.replace('.mzML', '')).join()").startswith("Alpha,Bravo"), "the open files follow the order of the table"
        step("the header sorts oldest first, then newest first, files without a date last", sort_up_down)
        def typed():
            c = "#flist input[data-xk=acq][data-xf='Charlie.mzML']"
            pg.fill(c, "2026-02-01"); pg.dispatch_event(c, "change")
            pg.click("#flist th button[data-colsort=acq]"); sorted_as(pg, ["Charlie", "Bravo", "Alpha"])
            assert pg.evaluate("NB.sampleEx['Charlie.mzML'].acq") == "2026-02-01"
            assert pg.evaluate("NB.sampleEx['Alpha.mzML']?.acq ?? null") is None, "a date read from the file is not saved as typed text"
        step("a typed value replaces the date of the file and sorts with it", typed)
        def keyboard():
            pg.focus("#flist th button[data-colsort=acq]")
            before = order(pg); pg.keyboard.press("Enter")
            sorted_as(pg, before[::-1]); assert order(pg) != before, "Enter on the header button sorts"
            pg.keyboard.press("Space"); sorted_as(pg, before)
            assert pg.evaluate("document.activeElement.dataset.colsort") == "acq"
        step("the sort works with the keyboard", keyboard)
        def tsv():
            assert table_of(pg)[1]["Alpha.mzML"]["acquired"] == "2026-03-03T10:00:00Z"
        step("the TSV carries the date of the file", tsv)
        def replaced():
            """Another file with the name of one that left: the cell shows the date of the new one, and the request that fails first is made again."""
            other = tmp / "other"; other.mkdir(exist_ok=True); p = other / "Alpha.mzML"; synth.write_full(p, 0, seed=9)
            p.write_text(p.read_text().replace('<run id="Alpha"', '<run id="Alpha" startTimeStamp="2026-04-04T12:30:00Z"', 1))
            c = "#flist input[data-xk=acq][data-xf='Alpha.mzML']"; assert "2026-03-03" in pg.input_value(c), pg.input_value(c)
            pg.evaluate("(async () => { const r = fileRemoval(E.files.find(f => f.file === 'Alpha.mzML')); r.take(); await r.free(); await reindexAfterFree(); })()")
            pg.wait_for_function("!E.files.some(f => f.file === 'Alpha.mzML')", timeout=30000)
            pg.evaluate("""() => { const f = window.fetch; window.failed = 0;
              window.fetch = (u, ...o) => /api.metodo/.test(String(u)) && !window.failed ? (window.failed++, Promise.reject(new TypeError('cut'))) : f(u, ...o); }""")
            pg.set_input_files("#pick", [str(p)])
            pg.wait_for_function("E.files.some(f => f.file === 'Alpha.mzML' && !f.gone) && window.failed === 1", timeout=60000)
            lib.show_table(pg); pg.evaluate("renderFiles()")
            pg.wait_for_function("c => /2026-04-04 12:30/.test(document.querySelector(c)?.value)", arg=c, timeout=30000)
            assert table_of(pg)[1]["Alpha.mzML"]["acquired"] == "2026-04-04T12:30:00Z", "the table export carries the new date"
        step("a file that takes the name of another shows its own date, also after a failed read", replaced)
        def late():
            """The answer for a file that left comes after the one for the file that took its name: it changes nothing."""
            pg.evaluate("""() => { const f = window.fetch; window.held = null;
              window.fetch = async (u, ...o) => { const r = await f(u, ...o); if (/api.metodo/.test(String(u)) && !window.held && new URL(u, location.href).searchParams.get('k') === String(E.files.find(x => x.file === 'Late.mzML')?.k)) await new Promise(go => { window.held = go; }); return r; }; }""")
            c = "#flist input[data-xk=acq][data-xf='Late.mzML']"
            for k, stamp in enumerate(("2026-05-05T08:00:00Z", "2026-06-06T09:00:00Z")):
                d = tmp / f"late{k}"; d.mkdir(exist_ok=True); p = d / "Late.mzML"; synth.write_full(p, 0, seed=20 + k)
                p.write_text(p.read_text().replace('<run id="Late"', f'<run id="Late" startTimeStamp="{stamp}"', 1))
                pg.set_input_files("#pick", [str(p)])
                pg.wait_for_function("E.files.some(f => f.file === 'Late.mzML' && !f.gone)", timeout=60000)
                lib.show_table(pg); pg.evaluate("renderFiles()")
                if k == 0:
                    pg.wait_for_function("!!window.held", timeout=30000)
                    pg.evaluate("(async () => { const r = fileRemoval(E.files.find(f => f.file === 'Late.mzML')); r.take(); await r.free(); await reindexAfterFree(); })()")
                    pg.wait_for_function("!E.files.some(f => f.file === 'Late.mzML')", timeout=30000)
            pg.wait_for_function("c => /2026-06-06 09:00/.test(document.querySelector(c)?.value)", arg=c, timeout=30000)
            pg.evaluate("window.held()"); frames(pg, 5); pg.evaluate("renderFiles()"); frames(pg, 5)
            assert "2026-06-06 09:00" in pg.input_value(c), pg.input_value(c)
        step("a late answer for the file that left does not change the date of the new one", late)
        for name, w, h in (("desktop 1280", 1280, 800), ("desktop 1440", 1440, 900), ("tablet landscape", 1024, 768), ("tablet portrait", 768, 1024)):
            def view(w=w, h=h):
                pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"() => innerWidth === {w}"); frames(pg, 2)
                bb = pg.locator("#flist th button[data-colsort=acq]").bounding_box()
                assert bb and bb["height"] >= 24 and bb["width"] >= 24, bb
                assert pg.evaluate("(() => { const t = document.querySelector('#flist table'), w = t.closest('div'); return !w || getComputedStyle(w).overflowX !== 'visible' || t.scrollWidth <= w.clientWidth + 1; })()"), "the wide table scrolls inside its box"
                assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth + 1"), "no page overflow"
            step(f"header button is a real target, no page overflow ({name})", view)
        assert not [e for e in r.errs if e[0] != "console.warning"], r.errs[:5]
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(("  ok  " if s == "ok" else " FAIL ") + n + ("" if s == "ok" else "  → " + s))
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
