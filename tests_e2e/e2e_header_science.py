"""Scientific labels survive the tablet header collapse.
Measure actual rendered labels, selection and indexing with a synthetic HR scan.
"""
# covers: mzlab/web/barra.js, mzlab/web/toolbar-groups.js, mzlab/web/app-data-toolbar.css
from lib import Run, frames, ready, sync_playwright
from lib_hr import synth


def resize(pg, w, h):
    pg.set_viewport_size({"width": w, "height": h})
    frames(pg, 5)
    assert pg.evaluate("""() => {
        const bar = document.querySelector('#stbar'), r = bar.getBoundingClientRect();
        const buttons = [...bar.querySelectorAll('button')].filter(b => b.offsetWidth);
        return buttons.filter(b => b.tabIndex === 0).length === 1 && buttons.every(b => {
            const box = b.getBoundingClientRect();
            return box.left >= r.left - 1 && box.right <= r.right + 1;
        });
    }"""), w


def labels(pg):
    return pg.locator("#stbar .tl:visible").evaluate_all(
        "ls => ls.map(l => l.parentNode.dataset.cmdMain || l.parentNode.dataset.cmd)")


r = Run(port=19087, wd="/tmp/wd_header_science")
try:
    with sync_playwright() as pw:
        pg = r.page(pw, touch=True, viewport={"width": 1440, "height": 900})
        pg.set_input_files("#pick", str(synth("header_science") / "HR_DDA-Exploris-t30.mzML"))
        pg.click("text=Load data")
        pg.wait_for_function("E.files.length >= 2 && !PROGRESSO.busy()", timeout=90000)
        ready(pg)
        pg.evaluate("""() => {
            window.selected = [E.files[E.cur], E.active, S.sess];
            window.restarted = false;
            PROGRESSO.subscribe(() => { if (PROGRESSO.busy()) window.restarted = true; });
        }""")
        for w, h in ((1440, 900), (1180, 820), (1024, 768), (820, 1180)):
            pg.evaluate("BARRA.show('file', {noFocus: true})" if w == 1180 else "BARRA.close(false)")
            resize(pg, w, h)
            visible = labels(pg)
            assert {"scan", "idn"} <= set(visible), (w, visible)
            assert "chemistry" in visible or "form" in visible, (w, visible)
            assert pg.locator("#nav button:visible").evaluate_all("bs => bs.map(b => b.dataset.v)") == ["data", "flow", "draw"]
        assert labels(pg) == ["scan", "chemistry", "idn"], labels(pg)
        trigger = pg.locator('#stbar [data-cmd=chemistry]')
        trigger.tap()
        items = pg.locator("#stmenu [data-cmd]")
        assert items.evaluate_all("bs => bs.map(b => b.dataset.cmd)") == ["addloss", "ptable", "cmp", "iso", "pep", "psea", "prot", "pdia"]
        pg.keyboard.press("Escape")
        assert trigger.evaluate("b => document.activeElement === b")
        assert set(pg.evaluate("BARRA.notInBar().map(c => c.id)")) == {"addloss", "ptable", "cmp", "iso"}
        # Wider system fonts must keep both desktop split buttons and the tablet labels.
        wide = pg.add_style_tag(content='header,header *{font-family:"DejaVu Sans",sans-serif!important}')
        resize(pg, 1500, 1000)
        assert {"scan", "form", "idn"} <= set(labels(pg)), labels(pg)
        resize(pg, 820, 1180)
        assert labels(pg) == ["scan", "chemistry", "idn"], labels(pg)
        wide.evaluate("sheet => sheet.remove()")
        # Equivalent CSS viewports for a 1440 × 900 desktop at 125% and 200%.
        for size in ((1152, 720), (720, 450), (390, 844)):
            resize(pg, *size)
        pg.evaluate("""() => {
            for (const label of document.querySelectorAll('#stbar .tl'))
                label.textContent += ' with an extended translation';
        }""")
        resize(pg, 820, 1180)
        assert pg.evaluate("""() => !window.restarted && E.files[E.cur] === selected[0] &&
            E.active === selected[1] && S.sess === selected[2]""")
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
finally:
    r.close()
    r.report()
