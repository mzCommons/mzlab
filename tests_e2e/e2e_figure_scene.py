"""Centroid layer against the completed MS1 draw and the PNG of that exact frame."""
# covers: mzlab/web/figure-scene.js, mzlab/web/picchi.js
import io
import json
import re
import zipfile
import xml.etree.ElementTree as ET

from lib import ROOT, Run, frames, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load


CHECK = """async zoom => {
    const {captureCentroidLayer: capture, captureSpectrum, svgScene} = await import('/static/figure-scene.js');
    const {snapshotPanel, renderFigure} = await import('/static/figure-preview.js');
    const p = E.panels.find(q => q.type === 'spec'), cv = p.cv;
    if (zoom) p.zoom = [180, 230];
    // Observe the actual canvas commands, independent of the hit box conversion.
    const g = cv.getContext('2d'), paths = [], text = [], visible = [];
    let start;
    const methods = ['moveTo', 'lineTo', 'fillText'];
    for (const name of methods) {
        const original = g[name];
        g[name] = function(x, y, baseline) {
            const s = this.getTransform().a;
            if (name === 'moveTo') start = [x*s, y*s];
            if (name === 'lineTo' && start && Math.abs(this.lineWidth - 1.4) < 1e-5 &&
                start[0] === x*s && start[1] > y*s) paths.push([...start, x*s, y*s]);
            if (name === 'fillText') visible.push(String(x));
            if (name === 'fillText' && this.textAlign === 'center') {
                text.push([x, (y - this.measureText(x).width / 2)*s, baseline*s, parseFloat(this.font)*s, this.fillStyle]);
            }
            return original.apply(this, arguments);
        };
    }
    try { await draw(p); } finally { for (const name of methods) delete g[name]; }
    const a = p._a, trace = a.data[0], d = trace.d;
    const state = () => JSON.stringify([p.zoom, p.link, p.thr, p.dec, p._tok, d.mz, d.y, cv.toDataURL()]);
    const before = state(), scene = capture(p);
    if (!scene || !Object.isFrozen(scene.primitives)) throw Error('missing centroid scene');
    const lines = scene.primitives.filter(o => o.Polyline).map(o => o.Polyline);
    const labels = scene.primitives.filter(o => o.Label).map(o => o.Label);
    if (!lines.length || paths.length !== lines.length || !labels.length || labels.length !== a.lbls.length)
        throw Error('primitive count ' + [paths.length, lines.length, labels.length, a.lbls.length]);
    lines.forEach(({points},i) => {
        if (points.flat().some((v,j) => Math.abs(v-paths[i][j]) > 0.001)) throw Error('stick position');
    });
    for (const label of labels) {
        const color = '#' + label.color.map(v => v.toString(16).padStart(2, '0')).join('');
        if (!text.some(([v,x,y,size,ink]) => v === label.text && Math.abs(x-label.at[0]) < 0.001 &&
            Math.abs(y-label.at[1]) < 0.001 && size === label.size && ink === color))
            throw Error('m/z precision, baseline, font size or ink');
    }
    // Simulate the theme / export palette changing before this panel repaints.
    const style = document.documentElement.style, old = style.getPropertyValue('--ink');
    try {
        style.setProperty('--ink', '#ff00ff');
        if (JSON.stringify(capture(p)) !== JSON.stringify(scene)) throw Error('live palette used');
    } finally { style.setProperty('--ink', old); }
    // Even without label hit boxes, mutable margins cannot shift a stored stick.
    for (const k of ['l','r','t','b']) {
        const previous = M[k];
        try {
            M[k]++;
            if (capture({...p, _a:{...a, lbls:[]}}) !== null) throw Error('shared margins drifted');
        } finally { M[k] = previous; }
    }
    const snap = snapshotPanel(p);
    try {
        const {blob} = await renderFigure(snap, {transparent:true});
        const bmp = await createImageBitmap(blob);
        const c = document.createElement('canvas');
        c.width = bmp.width; c.height = bmp.height;
        if (scene.width !== c.width || scene.height !== c.height) throw Error('PNG dimensions');
        const ctx = c.getContext('2d');
        ctx.drawImage(bmp, 0, 0);
        bmp.close();
        const tallest = lines.reduce((u,v) => u.points[1][1] < v.points[1][1] ? u : v);
        const [x,y] = tallest.points[1];
        const rgba = ctx.getImageData(Math.floor(x)-1, Math.ceil(y)+1, 3, 4).data;
        if (!rgba.some((v,i) => i%4 === 3 && v > 100 &&
            tallest.color.every((ch,j) => Math.abs(rgba[i-3+j]-ch) <= 3))) throw Error('peak not in PNG');
    } finally { snap.release(); }
    const dirty = {...p, title:'secret-name', _a:{...a, data:[{...trace, f:{...trace.f,
        label:'secret-sample', file:'private.mzML', color:'#ff00ff'}}], lbls:a.lbls.map(l => ({...l, tip:'<script>unsafe</script>'}))}};
    if (JSON.stringify(capture(dirty)) !== JSON.stringify(scene)) throw Error('identifier leak');
    for (const bad of [{anns:[{}]}, {level:2}, {_tok:p._tok+1}, {dots:true}, {iso:{}}, {amp:[{}]},
        {k:p.k+1}, {zoom:[0,1]}, {_a:{...a,data:[trace,trace]}}, {_a:{...a,lbls:[{...a.lbls[0],ann:{}}]}},
        {_a:{...a,lbls:Array(4096).fill(a.lbls[0])}}, {_a:{...a,lbls:[{...a.lbls[0],m:NaN}]}}]) {
        if (capture({...p,...bad}) !== null) throw Error('unsupported panel accepted');
    }
    for (const fields of [{diff:true}, {pmz:[200]}, {y:[NaN],mz:[200]}, {y:[a.ymax*2],mz:[200]}]) {
        if (capture({...p,_a:{...a,data:[{...trace,d:{...d,...fields}}]}}) !== null)
            throw Error('unsupported signal accepted');
    }
    const vector = captureSpectrum(p);
    if (!vector || JSON.stringify(captureSpectrum(dirty)) !== JSON.stringify(vector)) throw Error('unsafe spectrum');
    // Capture is independent of the encoder installed on the user's machine.
    const desktop = Object.getOwnPropertyDescriptor(window, 'MZLAB_DESKTOP');
    try {
        window.MZLAB_DESKTOP = true;
        if (JSON.stringify(captureSpectrum(p)) !== JSON.stringify(vector)) throw Error('desktop geometry changed');
    } finally {
        if (desktop) Object.defineProperty(window, 'MZLAB_DESKTOP', desktop);
        else delete window.MZLAB_DESKTOP;
    }
    const plot = svgScene(vector, {scale:1, top:0, lines:[], paper:'#ffffff'});
    const labelsOut = plot.primitives.filter(o => o.Label).map(o => o.Label.text);
    if (JSON.stringify(labelsOut.sort()) !== JSON.stringify(visible.sort())) throw Error('different axis or scientific label');
    if (!labelsOut.includes('m/z') || !labelsOut.includes(I18N.t('axis.intensity'))) throw Error('units missing');
    const axes = plot.primitives.filter(o => o.Polyline)[0].Polyline.points;
    const s = g.getTransform().a;
    const anchored = plot.primitives.filter(o => o.Label).map(o => o.Label);
    const vertical = anchored.filter(l => l.anchor === "end");
    if (!vertical.length || vertical.some(l => Math.abs(l.at[0] - (M.l-6)*s) > .001)) throw Error('vertical tick anchor');
    if (!anchored.some(l => l.anchor === "middle" && l.text === "m/z")) throw Error('title anchor');
    if (axes.length !== 3 || Math.abs(axes[0][0] - (M.l + .5)*s) > .001 ||
        Math.abs(axes[2][1] - ((a.H-M.b+.5)*s + vector.extra)) > .001) throw Error('axes shifted');
    if (before !== state()) throw Error('live panel changed');
    return [lines.length, labels.length, labelsOut];
}"""


def reopen_svg(page, preview):
    # A fresh offline context cannot borrow the app's cache, styles or fonts.
    url = "https://figure.invalid/figure.svg"
    data = bytes(page.evaluate("async () => [...new Uint8Array(await savedSvg.blob.arrayBuffer())]"))
    context = page.context.browser.new_context(offline=True, service_workers="block", viewport=page.viewport_size)
    try:
        requests = []
        tab = context.new_page()
        tab.on("request", lambda req: requests.append(req.url))
        tab.route(url, lambda route: route.fulfill(body=data, content_type="image/svg+xml"))
        tab.goto(url)
        scene = tab.evaluate("""async () => {
            await document.fonts.ready;
            const svg = document.documentElement, box = svg.viewBox.baseVal;
            const paths = [...svg.querySelectorAll('polyline')];
            return {
                labels: [...svg.querySelectorAll('text')].map(t => t.textContent),
                points: paths.map(p => p.getAttribute('points')),
                inside: paths.every(p => [...p.points].every(({x,y}) =>
                    x >= 0 && y >= 0 && x <= box.width && y <= box.height)),
                drawn: paths.some(p => p.getTotalLength() > 0)
            };
        }""")
        assert scene["labels"] == [t.text or "" for t in preview.findall("{*}text")]
        assert scene["points"] == [p.get("points") for p in preview.findall("{*}polyline")]
        assert scene["inside"] and scene["drawn"]
        # Simulate a reader without DejaVu Sans. Keep the exported fallback,
        # then compare its text advances with generic sans-serif alone.
        fallback = tab.evaluate("""async () => {
            const nodes = [...document.querySelectorAll('text')];
            for (const t of nodes) {
                const family = t.getAttribute('font-family');
                if (family !== 'DejaVu Sans, sans-serif') throw Error('Unexpected SVG font stack');
                t.style.fontFamily = family.replace('DejaVu Sans', 'mzLabMissingFace8371');
            }
            const widths = async () => {
                await document.fonts.ready;
                return nodes.map(t => {
                    const box = t.getBBox(), advance = t.getComputedTextLength();
                    if (t.textContent.trim() && !(box.width > 0 && box.height > 0 && advance > 0))
                        throw Error('Empty text bounds');
                    return advance;
                });
            };
            const missing = await widths();
            const labels = nodes.map(t => [t.textContent, t.getAttribute('x'), t.getAttribute('y')]);
            const paths = [...document.querySelectorAll('polyline')].map(p => p.getAttribute('points'));
            for (const t of nodes) t.style.fontFamily = 'sans-serif';
            return {missing, generic: await widths(), labels, paths};
        }""")
        assert fallback["missing"] == fallback["generic"]
        assert fallback["labels"] == [[t.text or "", t.get("x"), t.get("y")] for t in preview.findall("{*}text")]
        assert fallback["paths"] == scene["points"]
        # Increase horizontal advance by 15% in the reader, without moving the ticks.
        tab.evaluate("""() => {
            const axis = document.querySelector('polyline').points[0].x;
            const ticks = [...document.querySelectorAll('text[text-anchor="end"]')];
            if (!ticks.length) throw Error('missing right-aligned axis numbers');
            for (const t of ticks) {
                t.setAttribute('lengthAdjust', 'spacingAndGlyphs');
                t.setAttribute('textLength', String(t.getComputedTextLength() * 1.15));
                const box = t.getBBox();
                if (box.x + box.width >= axis) throw Error('wider label touches axis');
            }
        }""")
        assert requests == [url]
    finally:
        context.close()


def check_plot_options(dialog, image, raw, peak_count, touch):
    def toggle(name):
        box = dialog.locator(f"[name={name}]")
        box.tap() if touch else box.press("Space")
        image.wait_for()
        return image.evaluate("async img => (await fetch(img.src)).text()")

    before = ET.fromstring(raw)
    lines = [n.attrib for n in before.findall("{*}polyline")]
    for name in ("axes", "axisTitles", "peakLabels"):
        assert dialog.locator(f"[name={name}]").is_checked()
    without_peaks = ET.fromstring(toggle("peakLabels"))
    assert len(before.findall("{*}text")) - len(without_peaks.findall("{*}text")) == peak_count > 0
    without_titles = ET.fromstring(toggle("axisTitles"))
    assert len(without_peaks.findall("{*}text")) - len(without_titles.findall("{*}text")) == 2
    assert [n.attrib for n in without_titles.findall("{*}polyline")] == lines
    traces = ET.fromstring(toggle("axes"))
    assert traces.attrib == before.attrib and 0 < len(traces.findall("{*}polyline")) < len(lines)
    assert [n.attrib for n in traces.findall("{*}polyline")] == lines[-len(traces.findall("{*}polyline")):]
    fmt = dialog.locator("[name=format]")
    fmt.select_option("png")
    image.wait_for()
    assert dialog.locator("[name=axes]").is_hidden()
    assert dialog.locator(".figure-fixed").is_visible()
    fmt.select_option("svg")
    image.wait_for()
    assert not dialog.locator("[name=axes]").is_checked()
    toggle("axes")
    toggle("axisTitles")
    assert toggle("peakLabels") == raw


def export_svg(page, labels, touch):
    snapshot = """async () => {
        const {captureSpectrum} = await import('/static/figure-scene.js');
        return JSON.stringify(captureSpectrum(E.panels.find(p => p.type === 'spec')));
    }"""
    before = page.evaluate(snapshot)
    assert before != "null"
    page.evaluate("""async () => {
        const {openSpectrumFigure} = await import('/static/figure-preview.js');
        const p = E.panels.find(q => q.type === 'spec');
        const data = p._a.data.map(r => ({...r, f:{...r.f, file:'private-file', label:'private-id'}}));
        openSpectrumFigure({...p, _a:{...p._a,data}}, (blob,name)=>{window.savedSvg={blob,name}}, .01);
    }""")
    dialog = page.locator("dialog.figure-preview")
    form = dialog.locator("[name=format]")
    assert form.input_value() == "png"
    assert not form.locator('option[value=pdf]').count()
    form.select_option("svg")
    image = dialog.locator("img")
    image.wait_for()
    raw = image.evaluate("async img => (await fetch(img.src)).text()")
    assert "private-file" not in raw and "private-id" not in raw
    root = ET.fromstring(raw)
    assert root.tag == "{http://www.w3.org/2000/svg}svg"
    assert all(t in [n.text for n in root.findall("{*}text")] for t in labels)
    assert len(root.findall("{*}polyline")) > 2
    assert {node.tag.split("}")[-1] for node in root} <= {"metadata", "rect", "polyline", "text"}
    dialog.locator("summary").click()
    check_plot_options(dialog, image, raw, json.loads(before)["peakCount"], touch)
    note = 'MS² Δ μ µ H₂O </text><script>alert(1)</script><image href="https://invalid/"/>&'
    dialog.locator("textarea").fill(note)
    dialog.locator("[name=sample]").check()
    dialog.locator("[name=background]").select_option("transparent")
    image.wait_for()
    final = image.evaluate("async img => (await fetch(img.src)).text()")
    root = ET.fromstring(final)
    assert "private-id" in final and "private-file" not in final
    assert not root.findall("{*}rect") and not root.findall(".//{*}image") and not root.findall(".//{*}script")
    assert note in "".join(n.text or "" for n in root.findall("{*}text"))
    button = dialog.get_by_role("button", name="Save SVG")
    button.tap() if touch else button.press("Enter")
    assert page.evaluate("savedSvg.name") == "figure.svg"
    assert page.evaluate("savedSvg.blob.text()") == final
    dialog.wait_for(state="detached")
    reopen_svg(page, root)
    assert page.evaluate(snapshot) == before


def export_pptx(page, labels, touch):
    page.evaluate("""async () => {
        const {openSpectrumFigure} = await import('/static/figure-preview.js');
        openSpectrumFigure(E.panels.find(q => q.type === 'spec'), (blob,name)=>{window.savedPptx={blob,name}}, .01);
    }""")
    dialog = page.locator("dialog.figure-preview")
    dialog.locator("[name=format]").select_option("pptx")
    dialog.locator("img").wait_for()
    assert "16:9" in dialog.locator("output").inner_text()
    assert dialog.locator("[name=scale]").is_hidden()
    assert dialog.get_by_role("button", name="Copy SVG").is_hidden()
    save = dialog.get_by_role("button", name="Save PowerPoint")
    save.tap() if touch else save.press("Enter")
    dialog.wait_for(state="detached")
    name, data = page.evaluate("async () => [savedPptx.name, [...new Uint8Array(await savedPptx.blob.arrayBuffer())]]")
    assert name == "figure.pptx"
    with zipfile.ZipFile(io.BytesIO(bytes(data))) as z:
        assert z.testzip() is None
        slide = ET.fromstring(z.read("ppt/slides/slide1.xml"))
    texts = [n.text for n in slide.iter("{http://schemas.openxmlformats.org/drawingml/2006/main}t")]
    assert "m/z" in texts and all(label in texts for label in labels)
    assert not [n for n in slide.iter() if n.tag.endswith("}pic")]


def export_pdf(page, labels, touch):
    page.evaluate("""async () => {
        const url = new URL(location.href);
        url.searchParams.set("figurepdf", "1");
        history.replaceState(history.state, "", url);
        const {openSpectrumFigure} = await import('/static/figure-preview.js');
        const p = E.panels.find(q => q.type === 'spec');
        openSpectrumFigure(p, (blob,name)=>{window.savedPdf={blob,name}}, .01);
    }""")
    dialog = page.locator("dialog.figure-preview")
    dialog.locator("[name=format]").select_option("pdf")
    dialog.locator("summary").click()
    note = dialog.locator("textarea")
    note.fill("Δ")
    dialog.locator("output").filter(has_text="ASCII").wait_for()
    save = dialog.get_by_role("button", name="Save PDF")
    assert save.is_disabled()
    note.fill("Note 123")
    image = dialog.locator("img")
    image.wait_for()
    raw = image.evaluate("async img => (await fetch(img.src)).text()")
    assert ET.fromstring(raw).tag == "{http://www.w3.org/2000/svg}svg"
    assert "Helvetica" in dialog.locator("output").inner_text()
    save.tap() if touch else save.press("Enter")
    assert page.evaluate("[savedPdf.name, savedPdf.blob.type]") == ["figure.pdf", "application/pdf"]
    body = page.evaluate("savedPdf.blob.text()")
    assert body.startswith("%PDF-1.4") and "/MediaBox" in body
    texts = [bytes.fromhex(s).decode("ascii") for s in re.findall(r"<([0-9A-F]+)> Tj", body)]
    assert all(label in texts for label in labels)
    assert "Note 123" in "".join(texts)
    dialog.wait_for(state="detached")


# Stand in for Tauri with the shared Rust encoder. Actual RPC byte parity is
# covered by the native parity_figure_vector.rs integration test.
DESKTOP = """async () => {
    const url = new URL(location.href);
    url.searchParams.delete('figurepdf');
    history.replaceState(history.state, '', url);
    const {featModule} = await import('/static/feat-manifesto.js');
    const encoder = await featModule(new URL('/static/wasm-feat/', location.href), 'figure');
    const fetchWeb = window.fetch;
    window.MZLAB_DESKTOP = true;
    window.nativeCalls = [];
    const WorkerBase = window.Worker;
    window.Worker = class extends WorkerBase {
        constructor(path, options) {
            if (String(path).includes('figure-scene.js')) throw Error('site figure worker started on desktop');
            super(path, options);
        }
    };
    window.fetch = async (path, init) => {
        if (path !== 'mzlab://localhost/rpc' && path !== 'http://mzlab.localhost/rpc') return fetchWeb(path, init);
        const {op, body} = JSON.parse(init.body);
        if (init.method !== 'POST' || !['lr_figure_svg','lr_figure_pdf','lr_figure_pptx'].includes(op)) throw Error('wrong route');
        const chunks = [];
        encoder[op.slice(3)](body, (_, bytes) => chunks.push(bytes.slice()));
        const blob = new Blob(chunks, {type:'application/octet-stream'});
        nativeCalls.push({op, body, blob});
        return new Response(blob);
    };
}"""


with sync_playwright() as pw:
    for width, touch in ((1440, False), (820, True)):
        run = Run(port=free_port(), wd="/tmp/wd_figure_scene")
        try:
            page = run.page(pw, flow_hidden=True, touch=touch, viewport={"width": width, "height": 1024})
            load(page, [ROOT / "mzlab/web/esempi/FullScan-0min.mzML"], wait=0, n=1)
            ready(page)
            wait_for_js(page, "E.panels.some(p => p.type === 'spec' && p._a?.figureSelection)")
            frames(page, 3)
            full = page.evaluate(CHECK, False)
            zoomed = page.evaluate(CHECK, True)
            export_svg(page, zoomed[2], touch)
            export_pdf(page, zoomed[2], touch)
            export_pptx(page, zoomed[2], touch)
            if not touch:
                page.evaluate(DESKTOP)
                export_svg(page, zoomed[2], touch)
                assert page.evaluate("nativeCalls.every(c => ['lr_figure_svg','lr_figure_pptx'].includes(c.op))")
                assert page.evaluate("async () => await nativeCalls.findLast(c => c.op === 'lr_figure_svg').blob.text() === await savedSvg.blob.text()")
                export_pptx(page, zoomed[2], touch)
                assert page.evaluate("async () => nativeCalls.at(-1).op === 'lr_figure_pptx' && await nativeCalls.at(-1).blob.text() === await savedPptx.blob.text()")
                export_pdf(page, zoomed[2], touch)
                assert page.evaluate("""async () => {
                    const pdf = nativeCalls.at(-1), svg = nativeCalls.at(-2);
                    return pdf.op === 'lr_figure_pdf' && svg.op === 'lr_figure_svg' &&
                        pdf.body === svg.body && await pdf.blob.text() === await savedPdf.blob.text();
                }""")
            assert full[0] > zoomed[0] > 0, (full, zoomed)
            assert not [e for e in run.errs if e[0] in ("pageerror", "console.error")], run.errs
            print("OK centroid scene", width, full[:2], zoomed[:2])
        finally:
            run.close()
