"""The image of an ion over the pixels of an imaging run (api/ionimage, docs/agenti/ion-image.md) on the built site, with invented rasters. The answers are
the bytes of `mzlab-cli trace image`. An `.imzML` without times opens its image by itself, in place of the empty chart; a typed m/z draws that ion; a click
and an arrow key show the spectrum of a pixel; Esc closes and the button opens again. In a file with times the pixel moves the cursor of the chromatogram. A
file without places keeps the button, grey with the reason. An MRM run with the places of the stage shows a transition of its list or their sum. Needs the site and the modules (tools/prepara_sito.py) and cargo."""
# covers: mzlab/web/ion-image.js, mzlab/web/rust-raw.js, crates/mzlab-core/src/ion_image.rs
import base64, json, os, shutil, struct, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()
D = Path(tempfile.mkdtemp(prefix="ion_image_"))
NX, NY = 6, 4
HOLE = (5, 0)      # a pixel that was not acquired
PIXELS = [(x, y) for y in range(NY) for x in range(NX) if (x, y) != HOLE]
cv = lambda acc, name, value="": f'<cvParam cvRef="{acc.split(":")[0]}" accession="{acc}" name="{name}" value="{value}"/>'


def points(x, y):
    """m/z 300.1 grows to the right, 450.2 downwards."""
    return [300.1, 450.2], [100.0 * (x + 1), 10.0 * (y + 1)]


def raster(name, imzml, places=True, sections=1, size=None):
    """The raster as an .imzML with its .ibd (no times), or as an .mzML with a time for each scan. `sections`: as many times, section n with n times the signal; `size`: of a pixel, in µm."""
    uid = bytes([len(name), *range(1, 16)]); ibd, spectra = bytearray(uid), ""
    cells = [(x, y, z) for z in range(1, sections + 1) for x, y in PIXELS]
    for k, (x, y, z) in enumerate(cells):
        arrays = ""; mz, ints = points(x, y)
        for kind, num, fmt, v in zip((cv("MS:1000514", "m/z array"), cv("MS:1000515", "intensity array")), (cv("MS:1000523", "64-bit float"), cv("MS:1000521", "32-bit float")), "df", (mz, [z * v for v in ints])):
            at, raw = len(ibd), struct.pack(f"<{len(v)}{fmt}", *v); ibd += raw; code = base64.b64encode(raw).decode()
            out = cv("IMS:1000101", "external data", "true") + cv("IMS:1000102", "external offset", at) + cv("IMS:1000103", "external array length", len(v)) + cv("IMS:1000104", "external encoded length", len(raw)) + "<binary/>" if imzml else f"<binary>{code}</binary>"
            arrays += f'<binaryDataArray encodedLength="{0 if imzml else len(code)}">{kind}{num}{cv("MS:1000576", "no compression")}{out}</binaryDataArray>'
        place = cv("IMS:1000050", "position x", x + 11) + cv("IMS:1000051", "position y", y + 1) + (cv("IMS:1000052", "position z", z) if sections > 1 else "") if places else ""
        time = "" if imzml else f'<cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{0.05 * (k + 1):.3f}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/>'
        spectra += f'<spectrum id="scan={k + 1}" index="{k}" defaultArrayLength="{0 if imzml else 2}">{cv("MS:1000511", "ms level", 1)}{cv("MS:1000130", "positive scan")}{cv("MS:1000127", "centroid spectrum")}<scanList count="1"><scan>{time}{place}</scan></scanList><binaryDataArrayList count="2">{arrays}</binaryDataArrayList></spectrum>'
    head = cv("IMS:1000080", "universally unique identifier", "{" + uid.hex() + "}") + cv("IMS:1000031", "processed") if imzml else ""
    grid = f'<scanSettingsList count="1"><scanSettings id="s">{cv("IMS:1000046", "pixel size (x)", size[0])}{cv("IMS:1000047", "pixel size y", size[1])}</scanSettings></scanSettingsList>' if size else ""
    f = D / f"{name}.{'imzML' if imzml else 'mzML'}"
    f.write_text(f'<?xml version="1.0" encoding="utf-8"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><cvList count="1"><cv id="MS" fullName="PSI-MS" version="4.1.0" URI="x"/></cvList><fileDescription><fileContent>{head}</fileContent></fileDescription>{grid}<run id="r"><spectrumList count="{len(cells)}">\n{spectra}\n</spectrumList></run></mzML>')
    if imzml: f.with_suffix(".ibd").write_bytes(ibd)
    return f


def desi():
    """Two transitions over the raster of a stage, 0.05 mm by 0.1 mm, one point for each pixel."""
    n = range(len(PIXELS)); t = [0.05 * (k + 1) for k in n]; body = ""
    traces = [("SRM SIC Q1=300.1 Q3=100.2 function=1 offset=0 name=AA", [10.0 * (x + 1) for x, _ in PIXELS]), ("SRM SIC Q1=310.1 Q3=110.2 function=1 offset=1 name=BB", [float(y + 1) for _, y in PIXELS]),
              ("Aim X Position function=1", [3 + 0.05 * x for x, _ in PIXELS]), ("Aim Y Position function=1", [-1 + 0.1 * y for _, y in PIXELS])]
    for i, (name, v) in enumerate(traces):
        kind = cv("MS:1001473", "selected reaction monitoring chromatogram") if i < 2 else cv("MS:1000626", "chromatogram type")
        arrays = "".join(f'<binaryDataArray encodedLength="{len(c)}">{cv("MS:1000523", "64-bit float")}{cv("MS:1000576", "no compression")}{what}<binary>{c}</binary></binaryDataArray>'
                         for a, what in ((t, '<cvParam cvRef="MS" accession="MS:1000595" name="time array" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/>'), (v, cv("MS:1000515", "intensity array"))) for c in [base64.b64encode(struct.pack(f"<{len(a)}d", *a)).decode()])
        body += f'<chromatogram index="{i}" id="{name}" defaultArrayLength="{len(v)}">{kind}<binaryDataArrayList count="2">{arrays}</binaryDataArrayList></chromatogram>'
    f = D / "desi.mzML"
    f.write_text(f'<?xml version="1.0" encoding="utf-8"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><cvList count="1"><cv id="MS" fullName="PSI-MS" version="4.1.0" URI="x"/></cvList><fileDescription><fileContent/></fileDescription><run id="r"><chromatogramList count="{len(traces)}">{body}</chromatogramList></run></mzML>')
    return f


SLIDE, TIMED, PLAIN = raster("slide", True), raster("timed", False), raster("plain", False, places=False)
STACK = raster("stack", True, sections=2, size=(50, 100))
DESI = desi()
subprocess.run(["cargo", "build", "-q", "--locked", "--release", "-p", "mzlab-cli"], cwd=ROOT, check=True)
CLI = ROOT / "target" / "release" / "mzlab-cli"
cli = lambda f, *a: subprocess.run([str(CLI), "trace", "image", str(f), *a], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()
SHOT = os.environ.get("MZLAB_SHOTS")
CH, SP, BTN = "E.panels.find(q => q.type === 'chrom')", "E.panels.find(q => q.type === 'spec')", "#pbar [data-a=ionimg]"
GET = "async u => { const x = await fetch(u); return [x.status, await x.text()]; }"

r = Run(port=free_port(), wd="/tmp/wd_ion_image")
try:
    with sync_playwright() as p:
        pg = r.page(p)

        def load(page, *files):
            page.wait_for_selector("#drop", timeout=120000)
            page.set_input_files("#pick", [str(f) for f in files])
            page.wait_for_function("UPBUSY === 0 && ST.files.length > 0", timeout=120000)
            page.click("#opbtn"); page.wait_for_function("E.files.length > 0 && E.pending.length === 0", timeout=120000)

        def press(page, x, y):
            """A click in the middle of the cell (x, y) of the raster."""
            at = page.evaluate(f"async ([x, y]) => {{ const s = {CH}._ionImg, m = (await import('./static/ion-image.js')).cellBox({CH}, y * {NX} + x), b = s.cv.getBoundingClientRect(); return [b.left + m.x + m.w / 2, b.top + m.y + m.h / 2]; }}", [x, y])
            page.mouse.click(*at)

        def opens():
            load(pg, SLIDE, SLIDE.with_suffix(".ibd"))
            pg.wait_for_function(f"{CH}._ionImg && {CH}._ionImg.map", timeout=60000)
            j = pg.evaluate(f"(() => {{ const m = {CH}._ionImg.map; return [m.mz, m.x, m.y, m.pixels, m.max, m.data.length]; }})()")
            assert j == [None, {"n": NX, "from": 11, "step": 1}, {"n": NY, "from": 1, "step": 1}, len(PIXELS), 640, NX * NY], j
        step("an image without times shows its total ion current by itself", opens)

        def bytes_of_the_cli():
            k = pg.evaluate("E.files[0].k")
            for q, a in (("", []), ("&mz=300.1&ppm=30", ["--mz", "300.1", "--ppm", "30"]), ("&mz=450.2&tol=0.1&norm=tic", ["--mz", "450.2", "--da", "0.1", "--norm", "tic"])):
                st, txt = pg.evaluate(GET, f"api/ionimage?k={k}{q}")
                assert st == 200 and txt == cli(SLIDE, *a), (q, st, txt[:300])
        step("the total, an ion and its share are the bytes of mzlab-cli", bytes_of_the_cli)

        def typed():
            pg.fill(".im-pop [data-f=mz]", "300.1"); pg.press(".im-pop [data-f=mz]", "Enter")
            pg.wait_for_function(f"{CH}._ionImg.map.mz === 300.1", timeout=60000)
            v = pg.evaluate(f"[...{CH}._ionImg.map.data].map(v => Number.isNaN(v) ? null : v)")
            assert v == [None if (x, y) == HOLE else 100.0 * (x + 1) for y in range(NY) for x in range(NX)], v
            assert f"{len(PIXELS)} pixels" in pg.inner_text(".im-st"), pg.inner_text(".im-st")
            hole = pg.evaluate(f"""async () => {{ const s = {CH}._ionImg, m = (await import('./static/ion-image.js')).cellBox, d = devicePixelRatio, g = s.cv.getContext('2d'), all = g.getImageData(0, 0, s.cv.width, s.cv.height);      // one reading: Chromium warns at the second one
              return [5, 4].map(i => {{ const b = m({CH}, i); return all.data[(Math.floor((b.y + b.h / 2) * d) * all.width + Math.floor((b.x + b.w / 2) * d)) * 4 + 3]; }}); }}""")
            assert hole == [0, 255], ("the pixel not acquired has no colour, its neighbour has one", hole)
        step("a typed m/z draws that ion; a pixel not acquired has no colour", typed)

        def pixel():
            shown = f"BENCH_SCANS.shown({CH})"
            press(pg, 2, 1); want = PIXELS.index((2, 1))
            pg.wait_for_function(f"window.BENCH_SCANS && {shown} === {want}", timeout=60000)
            assert "x 13, y 2 px" in pg.inner_text(".im-st"), pg.inner_text(".im-st")
            pg.focus(".im-pop canvas"); pg.keyboard.press("ArrowDown")
            pg.wait_for_function(f"{shown} === {PIXELS.index((2, 2))}", timeout=60000)
            pg.wait_for_function(f"{SP}._a && {SP}._a.data[0].d.y.includes(300)", timeout=60000)
        step("a click and an arrow key show the spectrum of the pixel", pixel)

        def shots():
            for w, h in ((1440, 900), (1280, 800), (1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"innerWidth === {w}"); frames(pg, 6)
                over = pg.evaluate("(() => { const p = document.querySelector('.im-pop').getBoundingClientRect(), q = document.querySelector('.im-pop').closest('.pnl').getBoundingClientRect(), c = document.querySelector('.im-pop canvas').getBoundingClientRect(); return [p.right <= q.right + 1, p.bottom <= q.bottom + 1, c.height >= 60]; })()")
                if SHOT: pg.screenshot(path=os.path.join(SHOT, f"ion-image-{w}.png"))
                assert over == [True] * 3, (w, over)
            pg.set_viewport_size({"width": 1440, "height": 900}); frames(pg, 4)
        step("the box stays inside its panel on a desktop and on a tablet", shots)

        def tools():
            pg.click(".im-pop [data-f=table]"); pg.wait_for_selector("#tdati table")
            row = pg.evaluate("[...document.querySelectorAll('#tdati tbody tr')].slice(0, 1).map(t => [...t.cells].map(c => c.textContent))[0]"); assert row == ["11", "1", "100", "1"], row
            pg.click("#tdati [data-td=x]")
            pg.focus(".im-pop [data-f=mz]"); pg.keyboard.press("Escape")
            assert not pg.query_selector(".im-pop") and pg.evaluate("document.activeElement?.dataset.a") == "ionimg", "Esc closes the box and the button has the focus"
            pg.evaluate(f"draw({CH})"); frames(pg, 6); assert not pg.query_selector(".im-pop"), "closed, it does not open again by itself"
            pg.click(BTN); pg.wait_for_selector(".im-pop canvas"); assert pg.get_attribute(BTN, "aria-expanded") == "true"
        step("the table, Esc, and the button opens it again", tools)

        def stack():
            w = r.b.new_page(viewport={"width": 1440, "height": 900}); w.goto(pg.url); load(w, STACK, STACK.with_suffix(".ibd"))
            w.wait_for_function(f"{CH}?._ionImg?.map", timeout=60000); cut = ".im-pop [data-f=z]"
            assert w.is_visible(cut) and w.eval_on_selector_all(cut + " option", "l => l.map(o => o.value)") == ["1", "2"] and w.input_value(cut) == "1"
            assert "50 × 100 µm" in w.inner_text(".im-st"), w.inner_text(".im-st")
            b = w.evaluate(f"(async () => (await import('./static/ion-image.js')).cellBox({CH}, 0))()"); assert abs(b["h"] / b["w"] - 2) < 0.05, ("a pixel is twice as tall as it is wide", b)
            w.fill(".im-pop [data-f=mz]", "300.1"); w.press(".im-pop [data-f=mz]", "Enter"); w.wait_for_function(f"{CH}._ionImg.map.mz === 300.1", timeout=60000)
            w.select_option(cut, "2"); w.wait_for_function(f"{CH}._ionImg.map.z === 2", timeout=60000); w.check(".im-pop [data-f=norm]"); w.wait_for_function(f"{CH}._ionImg.map.norm === 'tic'", timeout=60000)
            v = w.evaluate(f"[...{CH}._ionImg.map.raw].map(v => Number.isNaN(v) ? null : v)"); assert v == [None if (x, y) == HOLE else 200.0 * (x + 1) for y in range(NY) for x in range(NX)], v
            st, txt = w.evaluate(GET, f"api/ionimage?k={w.evaluate('E.files[0].k')}&mz=300.1&tol=0.3&norm=tic&z=2"); assert st == 200 and txt == cli(STACK, "--mz", "300.1", "--da", "0.3", "--norm", "tic", "--z", "2"), (st, txt[:300])
            with w.expect_download() as d: w.click(".im-pop [data-f=png]")
            png = Path(d.value.path()).read_bytes(); at = png.index(b"Description\0") + 12; what = json.loads(png[at:at + int.from_bytes(png[at - 20:at - 16], "big") - 12])
            assert (what["mz"], what["z"], what["norm"], what["pixel"]) == (300.1, 2, "tic", {"x": 50, "y": 100}) and "data" not in what and b"stack" not in png, what
            for wd, ht in ((1440, 900), (1180, 820), (820, 1180)):
                w.set_viewport_size({"width": wd, "height": ht}); frames(w, 6)
                if SHOT: w.screenshot(path=os.path.join(SHOT, f"ion-image-stack-{wd}.png"))
                assert w.evaluate("(() => { const p = document.querySelector('.im-pop'), c = p.querySelector('canvas').getBoundingClientRect(); return p.scrollWidth <= p.clientWidth + 1 && c.height >= 60; })()"), (wd, ht)
            w.click(".im-pop [data-f=table]"); w.wait_for_selector("#tdati table"); row = w.evaluate("[...document.querySelector('#tdati tbody tr').cells].map(c => c.textContent)"); assert row[4] == "200", row
            w.close()
        step("a file with sections and the size of a pixel: one section at a time, its proportions, the intensity before ÷ TIC, and a PNG that says what it shows", stack)

        def timed():
            w = r.b.new_page(viewport={"width": 1440, "height": 900}); w.goto(pg.url); load(w, TIMED)
            w.wait_for_function(f"{CH}?._a", timeout=60000); assert not w.query_selector(".im-pop"), "a file with times keeps its chromatogram"
            w.evaluate(f"setActive({CH})"); w.wait_for_selector(BTN + ":not([aria-disabled=true])", timeout=60000); w.click(BTN)
            w.wait_for_function(f"{CH}._ionImg && {CH}._ionImg.map", timeout=60000)
            press(w, 3, 2); want = 0.05 * (PIXELS.index((3, 2)) + 1)
            w.wait_for_function(f"Math.abs({CH}.cur - {want}) < 1e-3 && Math.abs(({SP}.r0 + {SP}.r1) / 2 - {want}) < 0.03", timeout=60000)
            w.close()
        step("in a file with times a pixel moves the cursor and the spectrum", timed)

        def transitions():
            w = r.b.new_page(viewport={"width": 1440, "height": 900}); w.goto(pg.url); load(w, DESI); M = "E.panels.find(q => q.type === 'mrm')"
            w.wait_for_function(f"{M}?._a", timeout=60000); w.evaluate(f"setActive({M})"); w.wait_for_selector(BTN + ":not([aria-disabled=true])", timeout=60000); w.click(BTN)
            w.wait_for_function(f"{M}._ionImg?.map?.transition?.q1 === 300.1", timeout=60000)       # the one the panel shows
            w.select_option(".im-pop [data-f=tr]", index=0); w.wait_for_function(f"{M}._ionImg.map.transition === 'all'", timeout=60000)
            assert w.is_hidden(".im-pop [data-f=mz]") and w.evaluate("document.activeElement.dataset.f") == "tr"
            assert w.evaluate("[...document.querySelectorAll('.im-pop [data-f=tr] option')].length") == 3
            w.select_option(".im-pop [data-f=tr]", index=2); w.wait_for_function(f"{M}._ionImg.map.transition.q3 === 110.2", timeout=60000)
            v = w.evaluate(f"[...{M}._ionImg.map.data].map(v => Number.isNaN(v) ? null : v)"); assert v == [None if (x, y) == HOLE else y + 1 for y in range(NY) for x in range(NX)], v
            k = w.evaluate("E.files[0].k")
            for q, a in (("&tr=all", []), ("&tr=1", ["--id", "srm:310.1>110.2"]), ("&tr=0&norm=tic", ["--id", "srm:300.1>100.2", "--norm", "tic"])):
                st, txt = w.evaluate(GET, f"api/ionimage?k={k}{q}"); assert st == 200 and txt == cli(DESI, *a), (q, st, txt[:300])
            at = w.evaluate(f"async () => {{ const s = {M}._ionImg, m = (await import('./static/ion-image.js')).cellBox({M}, 2 * {NX} + 3), b = s.cv.getBoundingClientRect(); return [b.left + m.x + m.w / 2, b.top + m.y + m.h / 2]; }}"); w.mouse.click(*at)
            want = 0.05 * (PIXELS.index((3, 2)) + 1); w.wait_for_function(f"Math.abs({M}.cur - {want}) < 1e-3", timeout=60000)
            if SHOT: w.screenshot(path=os.path.join(SHOT, "ion-image-mrm.png"))
            w.close()
        step("an MRM run: the list of its transitions, the bytes of mzlab-cli, and a pixel moves the cursor", transitions)

        def plain():
            w = r.b.new_page(viewport={"width": 1440, "height": 900}); w.goto(pg.url); load(w, PLAIN)
            w.wait_for_function(f"{CH}?._a", timeout=60000); w.evaluate(f"setActive({CH})")
            w.wait_for_selector(BTN + "[aria-disabled=true]", timeout=60000)
            assert w.get_attribute(BTN, "title") == w.evaluate("I18N.t('why.pixels')")
            st, txt = w.evaluate(GET, f"api/ionimage?k={w.evaluate('E.files[0].k')}")
            assert st == 400 and json.loads(txt)["error_key"] == "err.image.none", (st, txt[:300])
            w.close()
        step("a file without places: the button is grey, with the reason, and the route has a keyed error", plain)
finally:
    r.close(); r.report(); shutil.rmtree(D, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
