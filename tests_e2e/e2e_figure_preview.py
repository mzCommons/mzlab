"""Export a live demo spectrum twice. Check the downloaded PNG against its preview
and verify that Advanced, Escape and saving leave the analysis untouched."""
# covers: mzlab/web/pannelli.js, mzlab/web/figure-preview.js, mzlab/web/figure-preview.css, mzlab/web/lang/en/figure-preview.js
import hashlib
import struct

from lib import ROOT, Run, frames, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load
from synth import make_subtraction


STATE = """() => {
    const p = E.panels.find(q => q.type === 'spec' && q._a?.data?.[0]?.d?.mz?.length);
    const d = p._a.data[0].d;
    return JSON.stringify([E.cur, E.tab, EXPORTING, UIP, p.id, p.k, p.level, p.prec, p._a.dec,
        p._tp?.thr, p._tp?.max, p._tp?.sort, p._tp?.lab, p._exp, p.cv.width, p.cv.height,
        E.panels.map(q => [q.id, q.type, q.link, q.src, q.zoom, q.cur, q.r0, q.r1]),
        Array.from(d.mz), Array.from(d.y0 || d.y)]);
}"""

def open_from_menu(pg, touch):
    trigger = pg.locator('.pnl.spec:visible [data-a="dl"]:visible').first
    trigger.tap() if touch else trigger.press("Enter")
    menu = pg.locator("#ctx")
    assert menu.get_by_role("menuitem", name="Image (PNG)", exact=True).is_visible()
    preview = menu.get_by_role("menuitem", name="Export figure", exact=True)
    preview.tap() if touch else preview.press("Enter")


def save_png(pg, dialog, include_ids, identifiers, note):
    image = dialog.locator("img")
    image.wait_for()
    width, height, digest = image.evaluate("""async img => {
        const bytes = await (await fetch(img.src)).arrayBuffer();
        const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
        return [img.naturalWidth, img.naturalHeight, Array.from(hash)];
    }""")
    assert dialog.locator("[name=format]").evaluate_all("nodes => nodes.every(node => node.value === 'png')")
    assert dialog.locator("output").inner_text() == f"{width} × {height} px"
    with pg.expect_download() as download:
        dialog.get_by_role("button", name="Save PNG").click()
    assert download.value.suggested_filename == "figure.png"
    data = download.value.path().read_bytes()
    assert data.startswith(b"\x89PNG\r\n\x1a\n")
    assert struct.unpack(">II", data[16:24]) == (width, height)
    assert hashlib.sha256(data).digest() == bytes(digest), "Preview and download differ"
    assert b"discard-this-note" not in data
    assert (note.encode() in data) == include_ids
    for token in identifiers:
        assert (token.encode() in data) == include_ids, token


def check_privacy(pg):
    assert pg.evaluate("""async () => {
        const {snapshotPanel, renderFigure} = await import('/static/figure-preview.js');
        const p = E.panels.find(q => q.type === 'spec' && q._a?.data?.[0]?.d?.mz?.length);
        const ann = {text: 'sample-identifier'};
        for (const fields of [{anns: [ann]}, {_a: {lbls: [{ann}]}}]) {
            try { snapshotPanel({cv: p.cv, ...fields}); return false; }
            catch (e) { if (e.message !== I18N.t('figure.annotated')) throw e; }
        }
        async function pixels(id, file = false) {
            const snap = snapshotPanel(p, {file: id, sample: id});
            try {
                const {blob} = await renderFigure(snap, {file});
                const bmp = await createImageBitmap(blob);
                const c = document.createElement('canvas');
                c.width = bmp.width; c.height = bmp.height;
                const g = c.getContext('2d');
                g.drawImage(bmp, 0, 0);
                bmp.close();
                const data = g.getImageData(0, 0, c.width, c.height).data;
                return new Uint8Array(await crypto.subtle.digest('SHA-256', data)).join(',');
            } finally { snap.release(); }
        }
        if (await pixels('Run  A.mzML', true) === await pixels('Run A.mzML', true))
            throw new Error("Distinct file names produced identical captions");
        return await pixels('sample-A') === await pixels('sample-B');
    }"""), "Hidden identifiers changed exported pixels or annotations were accepted"


def check_plot_edges(pg, theme):
    # Test the exported pixels, independent of chart layout and font rasterisation.
    pg.evaluate("""async theme => {
        const {snapshotPanel, renderFigure} = await import('/static/figure-preview.js');
        const root = document.documentElement, old = root.dataset.theme;
        const cv = document.createElement('canvas');
        cv.width = 160; cv.height = 80;
        const g = cv.getContext('2d');
        g.fillStyle = '#3478ba';
        g.fillRect(0, 40, 160, 1);
        g.fillRect(0, 0, 2, 40);
        g.fillRect(158, 40, 2, 40);
        let snap;
        try {
            root.dataset.theme = theme;
            snap = snapshotPanel({cv}, {file: 'W'.repeat(90) + '.mzML'});
        } finally {
            if (old === undefined) delete root.dataset.theme;
            else root.dataset.theme = old;
        }
        try {
            g.clearRect(0, 0, 160, 80);
            const {blob} = await renderFigure(snap, {file: true});
            const bmp = await createImageBitmap(blob);
            cv.height = bmp.height;
            g.drawImage(bmp, 0, 0);
            bmp.close();
            const top = cv.height - 80;
            const rgb = (x,y) => g.getImageData(x,y,1,1).data.slice(0,3).join();
            if (top < 66 || rgb(0,top) !== '52,120,186' || rgb(159,cv.height-1) !== '52,120,186')
                throw new Error('Caption or signed plot clipped');
            const paper = rgb(0,0);
            if ((Number(paper.split(',')[0]) < 128) !== (theme === 'dark'))
                throw new Error('Wrong export theme');
            const pixels = g.getImageData(0,0,160,top).data;
            let ink = 0;
            for (let i = 0; i < pixels.length; i += 4) {
                if (pixels[i] === pixels[0]) continue;
                const x = (i / 4) % 160;
                if (x < 6 || x >= 154) throw new Error('Caption reached the edge');
                ink++;
            }
            if (!ink) throw new Error('Missing caption');
        } finally { snap.release(); }
    }""", theme)


def check_direct_png(pg):
    # A linked cursor changes while background data is pending. The old canvas must not be saved.
    assert pg.evaluate("""async () => {
        const p = E.panels.find(q => q.type === 'spec' && q._a?.data?.length);
        const old = {menu, info, whiteCanvas, bg: FONDOSP.bgOf, r0: p.r0};
        let png, copied = false, message;
        try {
            window.menu = (_, items) => { png = items.find(x => x.label === I18N.t('panel.dl.png')).fn; };
            window.info = text => { message = text; p.r0 = old.r0; };
            window.whiteCanvas = () => { copied = true; return {toBlob() {}}; };
            FONDOSP.bgOf = async (...args) => {
                if (p._exp) p.r0 = old.r0 + 0.1;
                return old.bg(...args);
            };
            dlMenu(p, new MouseEvent('click'));
            await png();
            return !copied && message === I18N.t('panel.dl.nodata') && !p._exp && !EXPORTING;
        } finally {
            window.menu = old.menu; window.info = old.info; window.whiteCanvas = old.whiteCanvas;
            FONDOSP.bgOf = old.bg; p.r0 = old.r0;
        }
    }"""), "Direct PNG accepted a cancelled spectrum draw"
    wait_for_js(pg, "E.panels.some(p => p.type === 'spec' && p._a?.figureToken === p._tok && p._a?.data?.length)")
    with pg.expect_download() as download:
        pg.locator('.pnl.spec:visible [data-a="dl"]:visible').first.click()
        pg.locator("#ctx").get_by_role("menuitem", name="Image (PNG)", exact=True).click()
    assert download.value.path().read_bytes().startswith(b"\x89PNG\r\n\x1a\n")


def check_scan_details(pg):
    # The canvas can still show the preceding scan while a new request is pending or has failed.
    assert pg.evaluate("""async () => {
        const {openSpectrumFigure} = await import('/static/figure-preview.js');
        const cv = document.createElement('canvas');
        const data = [{f: {}, d: {scans: 1, i0: 0}}];
        try {
            const dialog = openSpectrumFigure({cv, level: 1, si: 1, _tok: 2,
                _a: {data, figureToken: 1}}, () => {}, 0.01);
            dialog.close();
            return false;
        } catch (error) { return error.message === I18N.t('panel.dl.nodata'); }
    }"""), "New scan caption accepted on a stale spectrum"
    # A linked cursor changes the selection before the next draw increments the token.
    assert pg.evaluate("""async () => {
        const {openSpectrumFigure} = await import('/static/figure-preview.js');
        const p = E.panels.find(q => q.type === 'spec' && q._a?.data?.[0]?.d?.mz?.length);
        for (const key of ['r0', 'r1', 'si', 'level', 'prec', 'sid', 'filt', 'dda']) {
            try {
                const dialog = openSpectrumFigure({...p, [key]: (p[key] ?? 0) + 1}, () => {}, 0.01);
                dialog.close();
                return false;
            } catch (error) { if (error.message !== I18N.t('panel.dl.nodata')) throw error; }
        }
        return true;
    }"""), "Selection changed before the scheduled redraw"
    # Native DDA numbers need no offset. Do not reuse the previous panel precursor.
    for scans in (1, 3):
        pg.evaluate("""async scans => {
            const {openSpectrumFigure} = await import('/static/figure-preview.js');
            const cv = document.createElement('canvas');
            const d = {scans, i0: null, scan: {no: 45, sid: 12, prec: 421.25, lo: 421, hi: 421.5}};
            const files = [{precursors: [100, 421.25]}];
            const selection = {level: 2, prec: null};
            if (spectrumRequests(files, selection).length !== 2) throw Error("Missing precursor overlay");
            const requests = spectrumRequests(files, {...selection, dda: 0});
            if (requests.length !== 1 || requests[0].multi) throw Error("Duplicated DDA acquisition");
            openSpectrumFigure({cv, level: 2, _tok: 1, _a: {figureToken: 1,
                figureSelection: {level: 2}, data: [{...requests[0], d, prec: 100}]}}, () => {}, 0.01);
        }""", scans)
        image = pg.locator("dialog.figure-preview img")
        image.wait_for()
        caption = image.get_attribute("alt")
        if scans == 1:
            assert "scan 45" in caption and "precursor 421.25" in caption and "isolation 421–421.5" in caption, caption
        else:
            assert "average of 3 scans" in caption and "isolation" not in caption, caption
        assert "average of 1" not in caption and "precursor 100" not in caption, caption
        pg.keyboard.press("Escape")
    # One MS2 scan has one isolation window. An overlay must not inherit the first trace's window.
    for count, precursor in ((1, 391.2843), (1, "391.2843"), (2, 391.2843)):
        pg.evaluate("""async ([count, precursor]) => {
            const {openSpectrumFigure} = await import('/static/figure-preview.js');
            const cv = document.createElement('canvas');
            const trace = {f: {}, d: {scans: 1, i0: 0}, prec: precursor};
            openSpectrumFigure({cv, level: 2, _tok: 1, _a: {figureToken: 1, figureSelection: {level: 2}, data: Array(count).fill(trace)},
                _win: {lo: 390.8, hi: 391.8}, _nCont: 2}, () => {}, 0.01);
        }""", [count, precursor])
        dialog = pg.locator("dialog.figure-preview")
        image = dialog.locator("img")
        image.wait_for()
        caption = image.get_attribute("alt")
        assert ("precursor 391.2843" in caption) == (count == 1), caption
        assert ("isolation 390.8–391.8" in caption) == (count == 1), caption
        assert "2 contaminant peaks removed" in caption, caption
        pg.keyboard.press("Escape")
        dialog.wait_for(state="detached")


def check_overlay_key(pg):
    pg.evaluate("""async () => {
        const {openSpectrumFigure} = await import('/static/figure-preview.js');
        const cv = document.createElement('canvas');
        const data = ["411.1", 999, 998, 997, 996].map((prec, i) => ({
            f: {file: 'secret-' + i, label: 'hidden-' + i, color: '#000000'}, d: {}, prec
        }));
        data[1].d = {scans: 1, scan: {prec: '422.2'}};
        data[2].d = {scans: 1, scan: {prec: 995}};
        data[2].f.acq = 'DIA';
        data[3].d = {scans: 3, scan: {prec: 994}};
        data[4].f.acq = 'DIA';
        const figureColors = ['#0072b2', '#d55e00', '#009e73', '#cc79a7', '#e69f00'];
        openSpectrumFigure({cv, level: 2, _tok: 7, _a: {figureToken: 7, figureSelection: {}, data, figureColors}},
            () => {}, 0.01);
        figureColors.reverse();
    }""")
    dialog = pg.locator("dialog.figure-preview")
    img = dialog.locator("img")
    img.wait_for()
    dialog.locator("summary").click()
    key = dialog.locator("[name=legend]")
    assert not key.is_checked()
    assert "#1" not in img.get_attribute("alt") and "m/z" not in img.get_attribute("alt")
    key.check()
    img.wait_for()
    caption = img.get_attribute("alt")
    assert "#1 · m/z 411.1" in caption and "#2 · m/z 422.2" in caption, caption
    assert caption.count("m/z") == 2 and "#5" in caption, caption
    assert img.evaluate("""async img => {
        const c = document.createElement('canvas');
        c.width = img.naturalWidth; c.height = img.naturalHeight;
        const g = c.getContext('2d');
        g.drawImage(img, 0, 0);
        const rgb = y => g.getImageData(15, y, 1, 1).data.slice(0, 3).join();
        const raw = await (await fetch(img.src)).blob();
        return rgb(43) === '0,114,178' && rgb(64) === '213,94,0' && !/secret-|hidden-/.test(await raw.text());
    }""")
    key.uncheck()
    img.wait_for()
    assert "#1" not in img.get_attribute("alt")
    key.check()
    dialog.locator("[name=sample]").check()
    img.wait_for()
    caption = img.get_attribute("alt")
    assert "#1 · m/z 411.1 · hidden-0" in caption and "secret-" not in caption
    pg.keyboard.press("Escape")
    dialog.wait_for(state="detached")


def exercise(pg, touch):
    dialog = pg.locator("dialog.figure-preview")
    advanced = dialog.locator(".figure-advanced")
    summary = advanced.locator("summary")
    identifiers = pg.evaluate("""() => {
        const p = E.panels.find(q => q.type === 'spec' && q._a?.data?.[0]?.d?.mz?.length);
        const f = p._a.data[0].f;
        return [f.file.split('#')[0], f.label];
    }""")
    assert all(identifiers)
    note = "<img src=x onerror=alert(1)> " + "X" * 131
    assert len(note) == 160
    before = pg.evaluate(STATE)
    for action in ("cancel", "identified", "anonymous"):
        open_from_menu(pg, touch)
        dialog.locator("img").wait_for()
        assert dialog.evaluate("d => d.scrollWidth <= d.clientWidth + 1")
        assert not advanced.evaluate("d => d.open")
        assert advanced.locator("textarea[name=annotation]").input_value() == ""
        if touch:
            assert summary.evaluate("e => e.getBoundingClientRect().height >= 44")
        for field in ("file", "sample"):
            assert not advanced.locator(f"[name={field}]").is_checked()
        if action != "anonymous":
            summary.tap() if touch else summary.press("Enter")
            assert advanced.evaluate("d => d.open")
            editor = advanced.get_by_role("textbox", name="Annotation")
            editor.focus()
            editor.evaluate("""el => el.addEventListener('input', () => {
                el.dataset.blocked = String(el.form.querySelector('button[type=button]').disabled);
            }, {once: true})""")
            pg.keyboard.insert_text("discard-this-note" if action == "cancel" else note + "EXCESS")
            assert editor.get_attribute("data-blocked") == "true"
            if action == "identified":
                assert editor.input_value() == note
                wait_for_js(pg, "document.querySelector('.figure-preview img').alt.includes('onerror=alert')")
                assert note in dialog.locator("img").get_attribute("alt")
                assert dialog.locator("img").count() == 1
                assert dialog.evaluate("d => d.scrollWidth <= d.clientWidth + 1")
            for field in ("file", "sample"):
                advanced.locator(f"[name={field}]").check()
            dialog.locator("img").wait_for()
            summary.click()
            assert not advanced.evaluate("d => d.open")
            assert "File name" in summary.inner_text() and "Sample ID" in summary.inner_text()
        if action == "identified":
            image = dialog.locator("img")
            width = image.evaluate("img => img.naturalWidth")
            dialog.locator("[name=scale]").select_option("2")
            dialog.locator("[name=background]").select_option("transparent")
            image.wait_for()
            # The caption margin must be transparent, without the preview checkerboard.
            assert image.evaluate("""img => {
                const c = document.createElement("canvas");
                const g = c.getContext("2d");
                g.drawImage(img, 0, 0);
                return [img.naturalWidth, g.getImageData(0, 0, 1, 1).data[3]];
            }""") == [2 * width, 0]
        if action == "cancel":
            viewport = pg.viewport_size
            try:
                pg.set_viewport_size({"width": 320, "height": 640})
                frames(pg, 3)
                assert dialog.evaluate("""d => {
                    const box = name => d.querySelector('select[name=' + name + ']').getBoundingClientRect();
                    const scale = box('scale'), background = box('background');
                    return d.scrollWidth <= d.clientWidth + 1 && scale.bottom < background.top &&
                        scale.left === background.left && scale.right === background.right;
                }"""), "narrow preview controls must align without horizontal scrolling"
            finally:
                pg.set_viewport_size(viewport)
                frames(pg, 3)
            pg.keyboard.press("Escape")
        else:
            save_png(pg, dialog, action == "identified", identifiers, note)
        dialog.wait_for(state="detached")
        frames(pg, 2)
        if not touch:
            assert pg.evaluate("""document.activeElement.matches('.pnl.spec [data-a="dl"]')""")
        assert pg.evaluate(STATE) == before, f"Live state changed after {action}"


def run_case(pw, width, kind, touch):
    r = Run(port=free_port(), wd="/tmp/wd_figure_preview")
    try:
        pg = r.page(pw, flow_hidden=True, touch=touch, viewport={"width": width, "height": 920})
        load(pg, [ROOT / "mzlab/web/esempi" / f"{kind}-0min.mzML"], wait=1600, n=1)
        ready(pg)
        wait_for_js(pg, "E.panels.some(p => p.type === 'spec' && p._a?.data?.[0]?.d?.mz?.length)")
        frames(pg, 5)
        exercise(pg, touch)
        check_privacy(pg)
        check_scan_details(pg)
        check_overlay_key(pg)
        check_direct_png(pg)
        check_plot_edges(pg, "dark" if touch else "light")
        errors = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
        assert not errors, errors
        print("OK", kind, width, "figure PNG parity, identifiers and live state")
    finally:
        r.close()


def signed_case(pw, width, touch):
    # Actual sample-minus-reference rendering, with the decaying parent below zero.
    r = Run(port=free_port(), wd="/tmp/wd_figure_signed")
    try:
        pg = r.page(pw, flow_hidden=True, touch=touch, viewport={"width": width, "height": 920})
        load(pg, make_subtraction("/tmp/wd_figure_signed_files", blank=False), wait=0, n=3)
        ready(pg)
        pg.evaluate("E.browse=false; E.files.forEach(f => f.vis=true); renderNav(); renderFileList(); redrawAll()")
        ready(pg)
        pg.evaluate("SUBREF.set('full', true)")
        ready(pg)
        pg.evaluate("""sparse => {
            const p = E.panels.find(q => q.type === 'spec');
            E.browse = true;
            E.cur = p.k = E.files.find(f => f.file === 'SUB_t10.mzML').k;
            p.r0 = 5.1; p.r1 = 5.4; p.si = null;
            if (sparse) p.zoom = [252.8, 253.8];
            renderNav(); renderFileList(); ctl(p); draw(p);
        }""", touch)
        ready(pg)
        wait_for_js(pg, "E.panels.find(p => p.type === 'spec')._a?.data?.[0]?.d?.diff === true")
        ids = pg.evaluate("E.files.flatMap(f => [f.file, f.label])")
        before = pg.evaluate(STATE)
        live = "E.panels.find(q => q.type === 'spec').cv.toDataURL()"
        pixels = pg.evaluate(live)
        open_from_menu(pg, touch)
        dialog = pg.locator("dialog.figure-preview")
        image = dialog.locator("img")
        image.wait_for()
        assert all(token not in image.get_attribute("alt") for token in ids)
        count = image.evaluate("""img => {
            const p = E.panels.find(q => q.type === 'spec'), a = p._a, d = a.data[0].d;
            const y = Math.min(...d.y), mz = d.mz[d.y.indexOf(y)];
            if (!(y < 0 && Math.max(...d.y) > 0 && a.ymin < 0 && Math.abs(mz - 253.3) < 0.1))
                throw new Error('Expected the lost parent below zero in the measured difference');
            // Native-size PNG adds the caption above the plot. Check the stem near
            // its lower end, not just the zero axis or an unrelated blue label.
            const c = document.createElement('canvas'), g = c.getContext('2d');
            c.width = img.naturalWidth; c.height = img.naturalHeight;
            g.drawImage(img, 0, 0);
            const x = Math.round(a.X(mz) * p.cv.width / a.W);
            const bottom = c.height - p.cv.height + Math.round(a.Y(y) * p.cv.height / a.H);
            const rgba = g.getImageData(x - 2, bottom - 5, 5, 4).data;
            if (!rgba.some((b,i) => i % 4 === 2 && b > rgba[i-2] + 60))
                throw new Error('Negative peak missing or clipped in PNG');
            return d.mz.filter(m => m >= a.x0 && m <= a.x1).length;
        }""")
        assert (0 < count <= 5 if touch else count >= 100), count
        save_png(pg, dialog, False, ids, "private-note")
        dialog.wait_for(state="detached")
        frames(pg, 2)
        assert pg.evaluate(STATE) == before, "Export changed the signed spectrum"
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
        assert pg.evaluate(live) == pixels, "Export redrew the signed spectrum"
        print("OK signed figure", width, count, "visible peaks")
    finally:
        r.close()


with sync_playwright() as pw:
    signed_case(pw, 1440, False)
    signed_case(pw, 1024, True)
    run_case(pw, 1440, "FullScan", False)
    run_case(pw, 1024, "HRMS", True)
