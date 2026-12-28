"""A zoomed TIC keeps its original pixels. Only explicit choices add identifiers."""
# covers: mzlab/web/grafici.js, mzlab/web/pannelli.js, mzlab/web/figure-chrom.js, mzlab/web/figure-preview.js, mzlab/web/figure-scene.js
import hashlib
import re
import xml.etree.ElementTree as ET

from lib import ROOT, Run, frames, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load


STATE = """() => {
    const p = E.panels.find(q => q.type === 'chrom'), a = p._a;
    return JSON.stringify([E.cur, E.tab, EXPORTING, UIP, p.cv.toDataURL(), a.x0, a.x1,
        E.panels.map(q => [q.id, q.type, q.link, q.src, q.zoom, q.cur, q.r0, q.r1]),
        a.sr[0].x, a.sr[0].y]);
}"""


def open_preview(pg, touch):
    button = pg.locator('.pnl.chrom:visible [data-a="dl"]:visible').first
    button.tap() if touch else button.press("Enter")
    menu = pg.locator("#ctx")
    assert menu.get_by_role("menuitem", name="Image (PNG)", exact=True).is_visible()
    item = menu.get_by_role("menuitem", name="Export figure", exact=True)
    item.tap() if touch else item.press("Enter")
    dialog = pg.locator("dialog.figure-preview")
    dialog.locator("img").wait_for()
    assert dialog.evaluate("d => d.scrollWidth <= d.clientWidth + 1")
    return dialog


def check_export(pg, touch):
    identifiers = pg.evaluate("""async () => {
        const p = E.panels.find(q => q.type === 'chrom'), a = p._a;
        const delta = (a.x1 - a.x0) / 4;
        p.zoom = [a.x0 + delta, a.x1 - delta];
        await draw(p);
        const f = E.files[p._a.sr[0].k];
        return [f.file.split('#')[0], f.label];
    }""")
    assert all(identifiers)
    frames(pg, 6)
    assert pg.evaluate("""() => {
        const p = E.panels.find(q => q.type === 'chrom');
        return p._a.x0 === p.zoom[0] && p._a.x1 === p.zoom[1] &&
          !performance.getEntriesByType('resource').some(e => e.name.endsWith('/figure-chrom.js'));
    }""")
    before = pg.evaluate(STATE)
    for action in ("cancel", "identified", "anonymous"):
        dialog = open_preview(pg, touch)
        img = dialog.locator("img")
        for field in ("file", "sample", "legend"):
            assert not dialog.locator(f"[name={field}]").is_checked()
        if action != "anonymous":
            dialog.locator("summary").click()
            for field in ("file", "sample", "legend"):
                dialog.locator(f"[name={field}]").check()
        if action == "cancel":
            pg.keyboard.press("Escape")
        else:
            if action == "anonymous":
                dialog.locator("[name=background]").select_option("transparent")
            img.wait_for()
            if action == "anonymous":
                assert img.evaluate("""img => {
                    const cv = E.panels.find(q => q.type === 'chrom').cv;
                    const c = document.createElement('canvas');
                    c.width = img.naturalWidth; c.height = img.naturalHeight;
                    const g = c.getContext('2d');
                    g.drawImage(img, 0, 0);
                    return c.toDataURL() === cv.toDataURL();
                }"""), "The anonymous PNG must preserve every pixel of the zoomed plot"
            digest = img.evaluate("""async img => Array.from(new Uint8Array(await crypto.subtle.digest(
                'SHA-256', await (await fetch(img.src)).arrayBuffer())))""")
            with pg.expect_download() as download:
                dialog.get_by_role("button", name="Save PNG").click()
            assert download.value.suggested_filename == "figure.png"
            data = download.value.path().read_bytes()
            assert hashlib.sha256(data).digest() == bytes(digest)
            for token in identifiers:
                assert (token.encode() in data) == (action == "identified")
        dialog.wait_for(state="detached")
        assert pg.evaluate(STATE) == before, "Preview changed the plot or the linked session"
    check_vectors(pg, touch, identifiers)


def check_clipboard(pg, dialog, options):
    pg.wait_for_selector("dialog.figure-preview .figure-save:enabled")
    dimensions = dialog.locator("output").inner_text()
    # The copy button puts the SVG text on the clipboard, or says it was blocked. The dialog stays open.
    pg.evaluate("() => { window.__copied = null; navigator.clipboard.writeText = async t => { window.__copied = t; }; }")
    dialog.get_by_role("button", name="Copy SVG").click()
    pg.wait_for_function("window.__copied !== null")
    copied = pg.evaluate("window.__copied")
    pg.wait_for_function("document.querySelector('dialog.figure-preview output').textContent.startsWith('SVG copied')")
    pg.evaluate("() => { navigator.clipboard.writeText = async () => { throw new Error('no'); }; }")
    dialog.get_by_role("button", name="Copy SVG").click()
    pg.wait_for_function("document.querySelector('dialog.figure-preview output').textContent.startsWith('Copy blocked')")
    assert dialog.is_visible()
    # Repeated copies must restore the dimensions, never another transient message.
    pg.wait_for_function("s => document.querySelector('dialog.figure-preview output').innerText === s",
                         arg=dimensions, timeout=6000)
    pg.evaluate("() => { navigator.clipboard.writeText = () => new Promise(r => { window.resolveCopy = r; }); }")
    dialog.get_by_role("button", name="Copy SVG").press("Enter")
    pg.wait_for_function("!!window.resolveCopy")
    options.focus()
    pg.evaluate("window.resolveCopy()")
    pg.wait_for_function("document.querySelector('dialog.figure-preview output').textContent.startsWith('SVG copied')")
    assert options.evaluate("e => e === document.activeElement"), "Clipboard completion stole focus"
    return copied


def check_vectors(pg, touch, identifiers):
    expected = pg.evaluate("""async () => {
        const p = E.panels.find(q => q.type === 'chrom'), g = p.cv.getContext('2d');
        const {captureChromatogram} = await import('/static/figure-scene.js');
        const points = [], texts = [];
        for (const name of ['moveTo','lineTo','fillText']) {
            const original = g[name];
            g[name] = function(x, y) {
                if (name === 'fillText') texts.push(String(x));
                else if (this.lineJoin === 'round' && this.lineCap === 'round') points.push([x,y]);
                return original.apply(this, arguments);
            };
        }
        try { await draw(p); } finally { for (const name of ['moveTo','lineTo','fillText']) delete g[name]; }
        const scene = captureChromatogram(p), a = p._a;
        if (!scene) throw Error('Expected a plain TIC scene');
        const scale = g.getTransform().a;
        const visible = points.filter(([x]) => x > M.l + 1.5 && x < a.W - M.r);
        if (!visible.length) throw Error('No visible path');
        const trace = scene.primitives.filter(i => i.Polyline).at(-1).Polyline.points;
        const inner = trace.filter(([x]) => x > (M.l+1.5)*scale && x < (a.W-M.r)*scale);
        if (inner.length !== visible.length || inner.some(([x,y],i) =>
            x !== visible[i][0]*scale || y !== visible[i][1]*scale)) throw Error('Trace differs from canvas');
        const saved = a.lbls;
        try {
            a.lbls = [{text:'private',rt:1,etpk:true}];
            if (captureChromatogram(p)) throw Error('Unapproved label');
        } finally { a.lbls = saved; }
        return texts;
    }""")
    before = pg.evaluate(STATE)
    for fmt in ("svg", "pdf"):
        if fmt == "pdf":
            pg.evaluate("history.replaceState(null, '', '?figurepdf=1')")
        dialog = open_preview(pg, touch)
        options = dialog.locator("[name=format]")
        if fmt == "svg":
            assert not options.locator('option[value=pdf]').count()
        options.select_option(fmt)
        copied = None
        if fmt == "pdf":
            assert dialog.get_by_role("button", name="Copy SVG").is_hidden()
        else:
            copied = check_clipboard(pg, dialog, options)
        with pg.expect_download() as download:
            dialog.get_by_role("button", name="Save " + fmt.upper()).click()
        assert download.value.suggested_filename == "figure." + fmt
        data = download.value.path().read_bytes()
        if fmt == "svg":
            assert copied.encode() == data
            root = ET.fromstring(data)
            assert not root.findall(".//{*}image")
            labels = [t.text for t in root.findall("{*}text")]
        else:
            assert data.startswith(b"%PDF-1.4")
            labels = [bytes.fromhex(t.decode()).decode("ascii") for t in re.findall(rb"<([0-9A-F]+)> Tj", data)]
        assert sorted(labels) == sorted(expected)
        assert all(token.encode() not in data for token in identifiers)
        assert pg.evaluate(STATE) == before
    pg.evaluate("""async () => {
        const p = E.panels.find(q => q.type === 'chrom');
        p.log = true;
        await draw(p);
    }""")
    dialog = open_preview(pg, touch)
    assert not dialog.locator("[name=format]").count()
    pg.keyboard.press("Escape")
    pg.evaluate("""async () => {
        const p = E.panels.find(q => q.type === 'chrom');
        p.log = false;
        await draw(p);
    }""")


def check_exclusions(pg):
    pg.evaluate("""async () => {
        const p = E.panels.find(q => q.type === 'chrom');
        const {openChromFigure} = await import('/static/figure-chrom.js');
        const {snapshotPanel, renderFigure} = await import('/static/figure-preview.js');
        function blocked(a) {
            try { openChromFigure(p, a, () => {}); }
            catch (e) { if (e.message === I18N.t('panel.dl.nodata')) return; throw e; }
            throw new Error('Unsafe frame accepted');
        }
        const previous = p._a;
        if (!previous.chromFigure()) throw new Error('No source frame');
        const labels = previous.lbls;
        previous.lbls = [{text:'private'}];
        blocked(previous);
        previous.lbls = labels;
        for (const [key, value] of Object.entries({title:'private', overlay:true, ints:[{}], anns:[{}]})) {
            const saved = p[key];
            p[key] = value;
            blocked(p._a);
            p[key] = saved;
        }
        for (const mode of ['stk', 'cas']) {
            p.mode = mode;
            await draw(p);
            p.mode = 'ovl';
            blocked(p._a);
        }
        p.anns = [{x:(p.zoom[0] + p.zoom[1]) / 2, text:'private-note'}];
        await draw(p);
        p.anns = [];
        if (!p._a.lbls.some(l => l.ann)) throw new Error('Expected an annotation on the canvas');
        blocked(p._a);
        await draw(p);
        blocked(previous);
        p.kind = 'bpc';
        await draw(p);
        if (!p._a.chromFigure?.()) throw new Error('No BPC frame');
        const {captureChromatogram} = await import('/static/figure-scene.js');
        if (!captureChromatogram(p)) throw Error('Expected a plain BPC scene');
        const snap = snapshotPanel(p);
        try {
            for (const scale of [0, 2, 3]) {
                try { await renderFigure({...snap, width:4096, height:1025}, {scale}); }
                catch (e) { if (e instanceof RangeError) continue; throw e; }
                throw new Error('Bad scale or oversized PNG accepted');
            }
        } finally { snap.release(); }
        p.anns = [{text:'private'}];
    }""")
    pg.locator('.pnl.chrom:visible [data-a="dl"]:visible').first.click()
    menu = pg.locator("#ctx")
    assert menu.get_by_role("menuitem", name="Image (PNG)", exact=True).is_visible()
    assert not menu.get_by_role("menuitem", name="Export figure", exact=True).count()
    pg.keyboard.press("Escape")


def run_case(pw, width, touch):
    r = Run(port=free_port(), wd="/tmp/wd_figure_chrom")
    try:
        pg = r.page(pw, flow_hidden=True, touch=touch, viewport={"width": width, "height": 920})
        load(pg, [ROOT / "mzlab/web/esempi/FullScan-0min.mzML"], wait=0, n=1)
        ready(pg)
        wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p._a?.sr?.[0]?.x.length)")
        check_export(pg, touch)
        check_exclusions(pg)
        errors = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
        assert not errors, errors
        print("OK", width, "zoomed TIC, BPC scene, PNG/SVG/PDF parity, fallback and privacy")
    finally:
        r.close()


with sync_playwright() as pw:
    run_case(pw, 1440, False)
    run_case(pw, 1024, True)
