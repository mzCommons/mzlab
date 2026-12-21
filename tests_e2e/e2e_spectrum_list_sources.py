"""Both spectra of a synthetic DDA acquisition keep independent peak lists until the source is removed."""
# covers: mzlab/web/dda.js, mzlab/web/spectrum-list.js, mzlab/web/tabella-picchi.js, mzlab/web/lista-file.js
from lib import Run, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load, synth


def open_pair(page):
    load(page, [synth("spectrum_list_sources") / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
    page.evaluate("setTab('full')")
    ready(page)
    assert page.evaluate("""async () => {
        const panel = level => E.panels.find(p => p.type === 'spec' && p.tab === E.tab && p.level === level);
        const survey = panel(1), product = panel(2);
        window._pair = [survey, product];
        const scans = await DDA.get(survey.k);
        return DDA.selectMs2(product, scans.sid[0], {zoom:false});
    }""")
    wait_for_js(page, "_pair[1]._a?.ms2 && _pair.every(p => p._spectrumList && p._a?.data[0]?.d.mz.length)")
    ready(page)
    page.evaluate("""() => {
        for (const p of _pair) {
            p._spectrumList.setMode('both');
            Object.assign(p._tp, {thr:0, max:12, sort:'mz', lab:false});
            p._spectrumList.sync();
        }
    }""")
    ready(page)
    assert page.locator(".sl-list:visible").count() == 2


def check_rows(page):
    # Project each panel's own unscaled scan independently of TABPICCHI and the list renderer.
    rows = page.evaluate("""() => _pair.map(p => {
        const a = p._a, d = a.data[0].d, y = d.y0 || d.y;
        const dec = a.hrp ? a.dec : (p.dec ?? 2);
        const ix = Array.from(d.mz, (_,j) => j).filter(j => y[j] > 0);
        const top = ix.reduce((m,j) => Math.max(m,y[j]), 0);
        const selected = ix.sort((i,j) => y[j]-y[i]).slice(0,12).sort((i,j) => d.mz[i]-d.mz[j]);
        const expected = selected.map(j => {
            const m = d.mz[j];
            const cells = [I18N.num(m,dec), I18N.sciE(y[j],3), I18N.num(y[j]/top*100,1)];
            if (p.level === 2 && p.prec != null)
                cells.push(I18N.num(m-p.prec,dec), I18N.num(p.prec-m,dec));
            return [j, cells];
        });
        const actual = [...p.el.querySelectorAll('.sl-list tbody tr')].map(tr =>
            [+tr.dataset.j, Array.from(tr.cells, c => c.textContent)]);
        return {level:p.level, expected, actual};
    })""")
    assert [r["level"] for r in rows] == [1, 2]
    for r in rows:
        assert r["expected"] and r["actual"] == r["expected"], r
    assert rows[0]["actual"] != rows[1]["actual"]
    assert page.evaluate("""() => {
        const button = p => p.el.querySelector('.sl-list tbody th button');
        button(_pair[1]).focus();
        return _pair.every((p,i) => button(p).getAttribute('aria-pressed') === String(i === 1));
    }""")


def check_look(page):
    # the header row is neutral (not the tinted ground of a selected column), rows are compact with a mouse, the intensity shows 3 decimals and a copy keeps 5
    look = page.evaluate("""() => {
        const p = _pair[1], l = p.el.querySelector('.sl-list'), bg = e => getComputedStyle(e).backgroundColor;
        const th = l.querySelector('thead th'), row = l.querySelector('tbody tr'), td = row.cells[1];
        return {head: bg(th), ground: bg(l), headRow: bg(l.querySelector('thead')), h: row.getBoundingClientRect().height,
          shown: td.textContent, full: td.dataset.full, digits: td.textContent.split('E')[0].split('.')[1].length};
    }""")
    assert look["head"] == look["ground"] and look["headRow"] == look["ground"], look
    assert look["h"] <= 26, look
    assert look["digits"] == 3 and look["full"] and len(look["full"].split("E")[0].split(".")[1]) == 5, look


def remove_source(page):
    # A single physical DDA source has two logical files. Remove both in one undoable operation.
    page.evaluate("""() => {
        window._oldRows = _pair.map(p => p.el.querySelector('.sl-list tbody th button'));
        removeAllFiles();
    }""")
    wait_for_js(page, "E.files.every(f => f.gone) && !_pair.some(p => E.panels.includes(p))")
    assert not page.locator(".sl-list:visible tbody tr").count()
    assert page.evaluate("""() => _oldRows.every(button => {
        button.focus();
        return !button.isConnected && document.activeElement !== button;
    })"""), "A removed spectrum row can still receive keyboard actions"
    # Let the deferred close of linked panels run before the first user undo.
    page.evaluate("new Promise(resolve => setTimeout(resolve, 0))")
    page.keyboard.press("Meta+z" if page.evaluate("/Mac/.test(navigator.platform)") else "Control+z")
    assert page.evaluate("E.files.every(f => !f.gone)"), "First undo restored an orphan panel instead of its source"
    wait_for_js(page, "E.files.filter(f => !f.gone).length === 2 && [1,2].every(level => "
                "E.panels.some(p => p.type === 'spec' && p.tab === E.tab && p.level === level && p.el?.isConnected))")
    assert page.evaluate("_oldRows.every(button => !button.isConnected)"), "Undo reused stale row controls"


run = Run(port=free_port(), wd="/tmp/wd_spectrum_list_sources")
try:
    with sync_playwright() as pw:
        page = run.page(pw, flow_hidden=True, viewport={"width": 1440, "height": 900})
        open_pair(page)
        check_rows(page)
        check_look(page)
        print("OK independent MS1 and MS2 peak rows, raw intensities, percentages and selection")
        remove_source(page)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
        print("OK source removal detaches both lists and undo restores the spectrum panels")
finally:
    run.close()
