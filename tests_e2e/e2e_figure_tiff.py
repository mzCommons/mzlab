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
    for tag, value in [(259, 1), (262, 2), (277, channels), (284, 1), (296, 2)] + [(338, 2)] * (channels == 4):
        assert entries[tag] == (3, 1, value), tag
    dpis = {struct.unpack_from("<II", data, entries[tag][2]) for tag in (282, 283)}
    assert len(dpis) == 1 and next(iter(dpis))[1] == 1
    def longs(tag):
        _, n, value = entries[tag]
        return (value,) if n == 1 else struct.unpack_from(f"<{n}I", data, value)
    offsets, lengths = longs(273), longs(279)
    assert offsets[-1] + lengths[-1] == len(data)
    pixels = b"".join(data[a:a + n] for a, n in zip(offsets, lengths))
    assert len(pixels) == width * height * channels
    if channels == 3:
        pixels = b"".join(pixels[i:i + 3] + b"\xff" for i in range(0, len(pixels), 3))
    return width, height, next(iter(dpis))[0], channels, pixels


def save_tiff(pg, dialog, scale, transparent):
    """Select TIFF with the given scale and background. Return the PNG preview, the download and its name."""
    dialog.locator("[name=format]").select_option("tiff")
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
        for scale, transparent in ((1, False), (2, True), (1, True)):
            dialog = open_dialog(pg)
            names = dialog.locator("[name=format] option").all_inner_texts()
            assert names[0] == "PNG" and names[-1] == "TIFF" and set(names) <= {"PNG", "SVG", "TIFF"}, names
            out, preview, download = save_tiff(pg, dialog, scale, transparent)
            assert download.suggested_filename == "figure.tiff"
            tiff = read_tiff(download.path().read_bytes())
            check_pixels(preview, tiff, transparent)
            w, h, dpi, _, _ = tiff
            ratio = pg.evaluate("() => { const cv = E.panels.find(q => q.type === 'spec').cv; return Math.max(1, cv.width / (cv.clientWidth || cv.width)); }")
            assert dpi == round(96 * ratio * scale), (dpi, ratio, scale)
            assert out == f"{w} × {h} px · {dpi} dpi · Uncompressed RGBA", out
            dialog.wait_for(state="detached")
            frames(pg, 2)
            assert pg.evaluate(STATE) == before, "Saving a TIFF changed the live analysis"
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
