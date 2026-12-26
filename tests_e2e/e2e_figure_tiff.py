"""Save the figure of a live spectrum as TIFF (opt-in ?figuretiff=1). The saved file must hold
the pixels of the PNG preview, carry the screen resolution, and leave the live analysis untouched."""
# covers: mzlab/web/figure-preview.js, mzlab/web/figure-scene.js, mzlab/web/lang/en/figure-preview.js
import base64
import struct

from lib import ROOT, Run, frames, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load

STATE = """() => {
    const p = E.panels.find(q => q.type === 'spec' && q._a?.data?.[0]?.d?.mz?.length);
    const d = p._a.data[0].d;
    return JSON.stringify([E.cur, E.tab, EXPORTING, UIP, p.id, p.k, p.level, p.prec, p._a.dec,
        p._tp?.thr, p._tp?.max, p._tp?.sort, p._tp?.lab, p._exp, p.cv.width, p.cv.height,
        E.panels.map(q => [q.id, q.type, q.link, q.src, q.zoom, q.cur, q.r0, q.r1]),
        Array.from(d.mz), Array.from(d.y0 || d.y)]);
}"""

# RGBA of the PNG preview exactly as the browser decodes it.
PREVIEW = """async img => {
    const c = document.createElement('canvas');
    c.width = img.naturalWidth; c.height = img.naturalHeight;
    const g = c.getContext('2d');
    g.drawImage(img, 0, 0);
    const data = g.getImageData(0, 0, c.width, c.height).data;
    let s = '';
    for (let i = 0; i < data.length; i += 8192) s += String.fromCharCode(...data.subarray(i, i + 8192));
    return [c.width, c.height, btoa(s), window.devicePixelRatio];
}"""


def unlzw(data):
    """TIFF 6.0 LZW, written apart from the Rust encoder: MSB first, the width grows one code early."""
    out, table, width, bits, held, last = [], [], 9, 0, 0, None
    for byte in data:
        bits, held = (bits << 8 | byte) & 0xffffff, held + 8
        if held < width:
            continue
        held -= width
        code = bits >> held & (1 << width) - 1
        if code == 257:
            return b"".join(out)
        if code == 256:
            table, width, last = [bytes([i]) for i in range(256)] + [b"", b""], 9, None
            continue
        entry = table[code] if code < len(table) else last + last[:1]
        if last is not None:
            table.append(last + entry[:1])
        out.append(entry)
        last = entry
        width = 9 + sum(len(table) >= n for n in (511, 1023, 2047))
    raise AssertionError("LZW strip without an end code")


def read_tiff(data):
    """Parse the classic TIFF written by Rust. Return width, height, dpi, the channels and the RGBA bytes."""
    assert struct.unpack_from("<2sHI", data) == (b"II", 42, 8)
    count, = struct.unpack_from("<H", data, 8)
    entries = {}
    for i in range(count):
        tag, kind, n, value = struct.unpack_from("<HHII", data, 10 + i * 12)
        entries[tag] = kind, n, value
    width, height = entries[256][2], entries[257][2]
    channels = entries[277][2]
    assert (338 in entries) == (channels == 4)
    assert struct.unpack_from(f"<{channels}H", data, entries[258][2]) == (8,) * channels
    assert entries[259] == (3, 1, 5), "A figure must be LZW"
    for tag, value in [(262, 2), (277, channels), (284, 1), (296, 2)] + [(338, 2)] * (channels == 4):
        assert entries[tag] == (3, 1, value), tag
    dpis = {struct.unpack_from("<II", data, entries[tag][2]) for tag in (282, 283)}
    assert len(dpis) == 1 and next(iter(dpis))[1] == 1
    def longs(tag):
        _, n, value = entries[tag]
        return (value,) if n == 1 else struct.unpack_from(f"<{n}I", data, value)
    offsets, lengths = longs(273), longs(279)
    assert offsets[-1] + lengths[-1] == len(data)
    pixels = b"".join(unlzw(data[a:a + n]) for a, n in zip(offsets, lengths))
    assert len(pixels) == width * height * channels
    if channels == 3:
        pixels = b"".join(pixels[i:i + 3] + b"\xff" for i in range(0, len(pixels), 3))
    return width, height, next(iter(dpis))[0], channels, pixels


def save_tiff(pg, dialog, scale, transparent):
    """Select TIFF with the given scale and background. Return the PNG preview, the download and its name."""
    dialog.locator("[name=format]").select_option("tiff")
    assert dialog.locator("[name=scale]").input_value() == "300", "TIFF does not start at 300 dpi"
    dialog.locator("[name=scale]").select_option(str(scale))
    dialog.locator("[name=background]").select_option("transparent" if transparent else "solid")
    save = dialog.get_by_role("button", name="Save TIFF")
    pg.wait_for_function("""() => {
        const b = [...document.querySelectorAll('dialog.figure-preview button')].find(x => x.textContent === 'Save TIFF');
        return b && !b.disabled;
    }""")
    out = dialog.locator("output").inner_text()
    preview = dialog.locator("img").evaluate(PREVIEW)
    with pg.expect_download() as download:
        save.click()
    return out, preview, download.value


def check_pixels(preview, tiff, transparent):
    width, height, b64, _ = preview
    png = base64.b64decode(b64)
    w, h, dpi, channels, rgba = tiff
    assert channels == (4 if transparent else 3), "Only a transparent figure has an alpha channel"
    assert (w, h) == (width, height), "TIFF and PNG preview differ in size"
    for i in range(0, len(png), 4):
        a, b = png[i:i + 4], rgba[i:i + 4]
        assert a[3] == b[3], "alpha differs"
        if a[3] == 0:
            continue
        # The browser decodes the PNG into premultiplied storage: only opaque pixels must match exactly.
        tolerance = 0 if a[3] == 255 else 3
        assert max(abs(a[k] - b[k]) for k in range(3)) <= tolerance, (i, a, b)
    if transparent:
        assert any(rgba[i + 3] == 0 for i in range(0, len(rgba), 4)), "Transparent background is not transparent"


def open_dialog(pg):
    trigger = pg.locator('.pnl.spec:visible [data-a="dl"]:visible').first
    trigger.press("Enter")
    pg.locator("#ctx").get_by_role("menuitem", name="Export figure", exact=True).press("Enter")
    dialog = pg.locator("dialog.figure-preview")
    dialog.locator("img").wait_for()
    return dialog


def check_desktop_refusals(pg):
    """The desktop call posts the raw pixels and takes only a TIFF back."""
    assert pg.evaluate("""async () => {
        const {desktopTiff} = await import('/static/figure-scene.js');
        const calls = [], real = window.fetch, old = window.MZLAB_DESKTOP;
        const good = new Blob([new Uint8Array([73, 73, 42, 0, 8, 0, 0, 0])]);
        let reply = () => new Response(good, {headers: {'content-type': 'application/octet-stream'}});
        window.MZLAB_DESKTOP = true;
        window.fetch = async (url, init) => { calls.push([String(url), init.method, init.body.length, init.redirect]); return reply(); };
        try {
            const ok = await desktopTiff(new Uint8Array(8), 2, 1, 96, new AbortController().signal);
            if (ok.type !== 'image/tiff') return 'type ' + ok.type;
            if (calls[0][0] !== (/Windows/.test(navigator.userAgent) ? 'http://mzlab.localhost/' : 'mzlab://localhost/') + 'figure/tiff?width=2&height=1&dpi=96'
                || calls[0][1] !== 'POST' || calls[0][2] !== 8 || calls[0][3] !== 'error') return 'request ' + calls[0];
            for (const make of [
                () => new Response(new Blob([new Uint8Array([37, 80, 68, 70])]), {headers: {'content-type': 'application/octet-stream'}}),
                () => new Response(good, {headers: {'content-type': 'text/html'}}),
                () => new Response('{}', {status: 400, headers: {'content-type': 'application/json'}})]) {
                reply = make;
                try { await desktopTiff(new Uint8Array(8), 2, 1, 96, new AbortController().signal); return 'accepted a bad reply'; } catch (e) {}
            }
            return true;
        } finally { window.fetch = real; window.MZLAB_DESKTOP = old; }
    }""") is True, "desktopTiff accepted a reply that is not a TIFF"


def check_print(pg):
    """At 300 dpi a plot with a vector source is drawn again: a thin line stays full colour with sharp edges.
    Without the source the same pixels are enlarged and the result says so."""
    result = pg.evaluate("""async () => {
        const {snapshotPanel, renderFigure} = await import('/static/figure-preview.js');
        const cv = document.createElement('canvas'); cv.width = 96; cv.height = 48;
        Object.defineProperty(cv, 'clientWidth', {value: 96});
        const g = cv.getContext('2d'); g.fillStyle = '#ffffff'; g.fillRect(0, 0, 96, 48);
        g.fillStyle = '#000000'; g.fillRect(48, 0, 1, 48);
        const snap = {...snapshotPanel({cv}), paper: '#ffffff', ink: '#000000'};
        const color = [0, 0, 0];
        const source = {width: 96, height: 48, extra: 24, title: {at: [2, 16], text: 'I', size: 12, color},
            primitives: [{Polyline: {points: [[48.5, 0], [48.5, 48]], width: 1, color}}]};
        const out = [];
        for (const s of [source, null]) {
            let raw;
            const encoder = {tiff: async (rgba, width, height, dpi) => { raw = [new Uint8Array(rgba), width, height, dpi]; return new Blob(); }};
            const r = await renderFigure(snap, {scale: 300}, undefined, {encoder, source: s});
            const [px, w, h, dpi] = raw, y = h - 20;
            const row = Array.from({length: w}, (_, x) => px[(y * w + x) * 4]);
            out.push({w, h, dpi, enlarged: r.enlarged, soft: row.filter(v => v > 0 && v < 255).length, black: row.filter(v => v === 0).length});
        }
        try { await renderFigure(snap, {scale: 300}); out.push('accepted'); } catch { out.push('refused'); }
        return out;
    }""")
    drawn, enlarged, png = result
    assert (drawn["w"], drawn["h"], drawn["dpi"]) == (300, 225, 300) and (enlarged["w"], enlarged["h"]) == (300, 150), result
    assert not drawn["enlarged"] and enlarged["enlarged"] and png == "refused", result
    assert drawn["soft"] <= 2 and drawn["black"] >= 2, result


def run_case(pw, width, kind):
    r = Run(port=free_port(), wd="/tmp/wd_figure_tiff")
    try:
        pg = r.page(pw, flow_hidden=True, viewport={"width": width, "height": 920})
        load(pg, [ROOT / "mzlab/web/esempi" / f"{kind}-0min.mzML"], wait=1600, n=1)
        ready(pg)
        wait_for_js(pg, "E.panels.some(p => p.type === 'spec' && p._a?.data?.[0]?.d?.mz?.length)")
        frames(pg, 5)
        before = pg.evaluate(STATE)
        # Without the flag the format menu offers no TIFF.
        dialog = open_dialog(pg)
        assert dialog.locator("option[value=tiff]").count() == 0
        pg.keyboard.press("Escape")
        dialog.wait_for(state="detached")
        pg.evaluate("history.replaceState(null, '', '?figuretiff=1')")
        for scale, transparent in ((1, False), (2, True), (300, False), (300, True)):
            dialog = open_dialog(pg)
            names = dialog.locator("[name=format] option").all_inner_texts()
            vector = "SVG" in names
            assert names[0] == "PNG" and names[-1] == "TIFF" and set(names) <= {"PNG", "SVG", "PowerPoint", "TIFF"}, names
            out, preview, download = save_tiff(pg, dialog, scale, transparent)
            assert download.suggested_filename == "figure.tiff"
            tiff = read_tiff(download.path().read_bytes())
            check_pixels(preview, tiff, transparent)
            w, h, dpi, _, _ = tiff
            ratio = pg.evaluate("() => { const cv = E.panels.find(q => q.type === 'spec').cv; return Math.max(1, cv.width / (cv.clientWidth || cv.width)); }")
            assert dpi == (300 if scale == 300 else round(96 * ratio * scale)), (dpi, ratio, scale)
            enlarged = scale == 300 and not vector
            assert out == f"{w} × {h} px · {dpi} dpi" + " · Enlarged from screen pixels" * enlarged, out
            if scale == 300:
                css = pg.evaluate("E.panels.find(q => q.type === 'spec').cv.clientWidth")
                assert abs(w / 300 - css / 96) < 0.01, "The printed width is not the width of the panel"
            dialog.wait_for(state="detached")
            frames(pg, 2)
            assert pg.evaluate(STATE) == before, "Saving a TIFF changed the live analysis"
        # 300 dpi belongs to TIFF: leaving it goes back to a scale the other formats have.
        dialog = open_dialog(pg)
        dialog.locator("[name=format]").select_option("tiff")
        dialog.locator("[name=format]").select_option("png")
        assert dialog.locator("[name=scale]").input_value() == "1"
        assert dialog.locator("[name=scale] option").all_inner_texts() == ["1×", "2×"]
        dialog.get_by_role("button", name="Save PNG").and_(pg.locator(":enabled")).wait_for()
        pg.keyboard.press("Escape")
        dialog.wait_for(state="detached")
        check_print(pg)
        # Cancel after the TIFF is ready: no download, no change.
        dialog = open_dialog(pg)
        dialog.locator("[name=format]").select_option("tiff")
        pg.wait_for_function("document.querySelector('dialog.figure-preview output')?.textContent.includes('dpi')")
        pg.keyboard.press("Escape")
        dialog.wait_for(state="detached")
        assert pg.evaluate(STATE) == before
        check_desktop_refusals(pg)
        errors = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
        assert not errors, errors
        print("OK", kind, width, "figure TIFF: pixels of the PNG preview, resolution, live state")
    finally:
        r.close()


with sync_playwright() as pw:
    run_case(pw, 1440, "FullScan")
    run_case(pw, 1024, "HRMS")
