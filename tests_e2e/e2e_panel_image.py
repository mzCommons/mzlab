"""The saved and the copied image of a panel say what the panel says: every trace is visible and named, a difference map names both files and
its scale, a spectrum names its scan, and no text crosses the edge. Example files of the site; the texts are read as they are drawn."""
# covers: mzlab/web/panel-image.js, mzlab/web/pannelli.js, mzlab/web/panel-names.js, mzlab/web/banco.js, mzlab/web/sim-ui.js
import base64
import io

from PIL import Image

from lib import ROOT, Run, frames, loaded, open_first, ready, sync_playwright, wait_for_js

EX = ROOT / "mzlab" / "web" / "esempi"
LONG = "A long sample name with injection, replicate and dilution " * 4 + "x" * 260
PANEL = "E.panels.find(q => q.tab === E.tab && q.type === '%s')"
# The image as bytes, and each text with its right end, from the canvas that becomes the file.
GRAB = """async ([type, copy]) => {
    const p = E.panels.find(q => q.tab === E.tab && q.type === type), C = CanvasRenderingContext2D.prototype;
    const old = {white: whiteCanvas, menu, saveBlob, clipboardCopy}, seen = [];
    let item, done;
    const blob = new Promise(resolve => { done = resolve; });
    window.whiteCanvas = (cv, strip) => {
        const text = C.fillText;
        C.fillText = function (s, x, y) { seen.push([s, x + this.measureText(s).width]); return text.call(this, s, x, y); };
        try { return old.white(cv, strip); } finally { C.fillText = text; }
    };
    window.menu = (_, items) => { item = items.find(x => x.label === I18N.t('panel.dl.png')); };
    window.saveBlob = b => done(b);
    window.clipboardCopy = async data => done(await data['image/png']);
    try {
        if (copy) await BANCO.copyPng(p); else { dlMenu(p, new MouseEvent('click')); await item.fn(); }
        const bytes = new Uint8Array(await (await blob).arrayBuffer());
        let s = ''; for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768));
        return {png: btoa(s), seen, width: p.cv.clientWidth, plot: [p.cv.width, p.cv.height]};
    } finally { Object.assign(window, {whiteCanvas: old.white, menu: old.menu, saveBlob: old.saveBlob, clipboardCopy: old.clipboardCopy}); }
}"""


def grab(pg, kind, copy=False):
    got = pg.evaluate(GRAB, [kind, copy])
    ready(pg)
    got["image"] = Image.open(io.BytesIO(base64.b64decode(got["png"]))).convert("RGB")
    over = [t for t in got["seen"] if t[1] > got["width"]]
    assert not over, f"{kind}: text past the edge of the image: {over}"
    assert got["image"].width == got["plot"][0] and got["image"].height > got["plot"][1], "The strip must add height, not cover the plot"
    got["text"] = " ".join(t[0] for t in got["seen"])
    return got


def start(p, port, names, **page):
    r = Run(port=port, wd=f"/tmp/wd_panel_image_{port}")
    pg = r.page(p, **page)
    pg.set_input_files("#pick", [str(EX / n) for n in names])
    loaded(pg); open_first(pg); ready(pg)
    pg.evaluate("E.files.forEach(f => f.vis = true); paintFiles(); redrawAll()")
    ready(pg)
    return r, pg


def near(image, color, box):
    want = tuple(int(color[i:i + 2], 16) for i in (1, 3, 5))
    raw = image.crop(box).tobytes()
    return sum(all(abs(raw[i + k] - want[k]) < 40 for k in range(3)) for i in range(0, len(raw), 3))


def transitions(p):
    r, pg = start(p, 8874, ["MRM-Sample-0min.mzML"])
    try:
        panel = PANEL % "mrm"
        assert pg.evaluate(f"{panel}._a.sr.length") == 2
        # Zoom on the peak: there the taller area lies over the other trace.
        pg.evaluate(f"""async () => {{ const p = {panel}, s = p._a.sr[0]; let i = 0; s.y.forEach((v, k) => {{ if (v > s.y[i]) i = k; }});
            p.zoom = [s.x[i] - 0.3, s.x[i] + 0.3]; await draw(p); }}""")
        ready(pg)
        got = grab(pg, "mrm")
        plot = (0, got["image"].height - got["plot"][1], *got["image"].size)
        for s in pg.evaluate(f"{panel}._a.sr.map(s => [s.color, s.ion])"):
            assert near(got["image"], s[0], plot) > 100, f"The trace {s[1]} is hidden in the image"
            assert s[1] in got["text"], f"The key does not name {s[1]}"
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
    finally:
        r.close()


def overlays(p, port, **page):
    r, pg = start(p, port, ["FullScan-0min.mzML", "FullScan-5min.mzML", "FullScan-10min.mzML"], **page)
    try:
        pg.evaluate("n => { E.files[1].label = n; addPanel('map', {k: 0}); redrawAll(); }", LONG)
        ready(pg); wait_for_js(pg, f"!!({PANEL % 'map'})?._a?.map")
        got = grab(pg, "chrom")
        words = got["text"].replace(" ", "")
        for name in ("FullScan-0min", LONG, "FullScan-10min"):
            assert words.count(name.replace(" ", "")) == 2, f"Expected {name[:30]} in the caption and in the key"
        assert "TIC" in got["text"]
        assert [t[0] for t in grab(pg, "chrom", copy=True)["seen"]] == [t[0] for t in got["seen"]], "The copied image differs from the saved one"
        spec = grab(pg, "spec")["text"]
        assert spec.count("FullScan-0min") == 1 and "MS1" in spec and "RT " in spec and "scan " in spec, spec
        plain = grab(pg, "map")
        assert "RT-m/z map" in plain["text"] and "difference" not in plain["text"] and "Mappa" not in plain["text"], plain["text"]
        pg.evaluate(f"async () => {{ const p = {PANEL % 'map'}; p.ref = 2; await draw(p); }}")
        wait_for_js(pg, f"!!({PANEL % 'map'})?._a?.ref"); frames(pg, 3)
        diff = grab(pg, "map")
        for part in ("FullScan-0min − FullScan-10min", "difference", "More in FullScan-0min", "More in FullScan-10min", "+", "−"):
            assert part in diff["text"], (part, diff["text"])
        strip = (0, 0, diff["image"].width, diff["image"].height - diff["plot"][1])
        assert near(diff["image"], "#D55E00", strip) > 20 and near(diff["image"], "#0072B2", strip) > 20, "No colour scale over the difference map"
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
    finally:
        r.close()


def product(p):
    r, pg = start(p, 8877, ["MS2-15min.mzML"])
    try:
        prec = pg.evaluate(f"String({PANEL % 'spec'}.prec)")
        for kind in ("chrom", "spec"):
            text = grab(pg, kind)["text"]
            assert "MS" in text and f"precursor {prec}" in text, text
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
    finally:
        r.close()


with sync_playwright() as pw:
    transitions(pw)
    product(pw)
    overlays(pw, 8875, viewport={"width": 1440, "height": 950})
    overlays(pw, 8876, viewport={"width": 834, "height": 1112}, touch=True, color_scheme="dark")
print("OK panel images")
