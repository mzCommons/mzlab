# covers: mzlab/web/ims-map.js, mzlab/web/ims-band.js, mzlab/web/rust-mobility.js
"""The ion mobility of a spectrum (api/mobility, docs/agenti/mobility-map.md) on the built site, with an invented run where two ions of one m/z have two
mobilities: the module `mobility` (crates/mzlab-raw-wasm) is fetched on the first request, never at start-up; the map and the mobilogram are the bytes
of `mzlab-cli trace mobility`. The box of the spectrum panel (ims-map.js) shows the map of its window, follows it, gives the mobilogram of a typed or clicked
m/z and closes with Esc; a drag on the map gives the chromatogram or the spectrum of a band of mobility (ims-band.js); a file without mobility keeps the button, grey with the reason. Needs the built site (tools/prepara_sito.py) and cargo."""
import base64, gzip, json, math, os, struct, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from urllib.parse import quote
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import waters_sintetico
from dia_fixture import make_dia

D = Path(tempfile.mkdtemp(prefix="mobility_"))
CV = '<cvParam cvRef="MS" accession="{}" name="{}" value="{}"/>'


# m/z, mobility, scan of the apex
IONS = ((300.1, 0.9, 20), (300.1, 1.1, 40), (450.2, 1.25, 30))


def run_file(path, mobility, scans=60, ions=IONS):
    """One MS1 scan a second. m/z 300.1 has an early ion at 0.90 and a late one at 1.10, m/z 450.2 one at 1.25; 100 steps of the ramp from 0.70 to 1.40."""
    grid, out = [0.7 + 0.7 * i / 99 for i in range(100)], []
    arr = lambda acc, name, v: f'<binaryDataArray encodedLength="{len(v) * 32 // 3}">' + CV.format("MS:1000523", "64-bit float", "") + CV.format("MS:1000576", "no compression", "") + CV.format(acc, name, "") + f'<binary>{base64.b64encode(struct.pack(f"<{len(v)}d", *v)).decode()}</binary></binaryDataArray>'
    for s in range(scans):
        pts = []
        for mz, k0, top in ions:
            h = 1e4 * math.exp(-((s - top) / 5) ** 2 / 2)
            pts += [(mz, g, round(h * math.exp(-((g - k0) / 0.02) ** 2 / 2), 1)) for g in grid]
        pts = sorted(p for p in pts if p[2] >= 1) or [(300.1, 0.9, 1.0)]
        body = arr("MS:1000514", "m/z array", [p[0] for p in pts]) + arr("MS:1000515", "intensity array", [p[2] for p in pts]) + (arr("MS:1003008", "raw inverse reduced ion mobility array", [p[1] for p in pts]) if mobility else "")
        out.append(f'<spectrum index="{s}" id="scan={s + 1}" defaultArrayLength="{len(pts)}">' + CV.format("MS:1000511", "ms level", 1) + CV.format("MS:1000130", "positive scan", "") + CV.format("MS:1000127", "centroid spectrum", "")
                   + f'<scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{s / 60:.5f}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList><binaryDataArrayList count="{3 if mobility else 2}">{body}</binaryDataArrayList></spectrum>')
    path.write_text('<?xml version="1.0" encoding="utf-8"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><cvList count="1"><cv id="MS" fullName="PSI-MS" version="4.1.0" URI="x"/></cvList>'
                    f'<run id="r"><spectrumList count="{scans}" defaultDataProcessingRef="d">{"".join(out)}</spectrumList></run></mzML>')


RUN, PLAIN, PAIR = D / "ims_run.mzML", D / "no_ims.mzML", D / "pair.mzML"
run_file(RUN, True); run_file(PLAIN, False)
# the formats of the readers modules: a gz mzML, an mzPeak with a drift time for each centroid; a timsTOF folder and a Waters one with its CCS calibration (synthetic)
GZ, PEAK = D / "ims_gz.mzML.gz", ROOT / "crates/mzlab-lettori/tests/data/mzpeak/synth_mobility.mzpeak"
FOLDER = ROOT / "tests_e2e/fixtures/bruker_pasef"
WATERS = waters_sintetico.write_drift(D / "waters", mob_cal=waters_sintetico.MOB_CAL)
GZ.write_bytes(gzip.compress(RUN.read_bytes()))
subprocess.run(["cargo", "build", "-q", "--locked", "--release", "-p", "mzlab-cli"], cwd=ROOT, check=True)
CLI = ROOT / "target" / "release" / "mzlab-cli"
cli = lambda *a, f=RUN: subprocess.run([str(CLI), "trace", "mobility", str(f), *a], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()
SHOT = os.environ.get("MZLAB_SHOTS")

def dia_folder():
    """Use two fixed isolation windows on the ramps of the synthetic PASEF file."""
    import shutil, sqlite3
    folder = D / "windows" / "dia.d"
    shutil.copytree(FOLDER / "x.d", folder)
    db = sqlite3.connect(folder / "analysis.tdf")
    try:
        db.executescript("""
            DROP TABLE PasefFrameMsMsInfo;
            DROP TABLE Precursors;
            UPDATE Frames SET MsMsType=9 WHERE MsMsType=8;
            CREATE TABLE DiaFrameMsMsInfo (Frame INTEGER, WindowGroup INTEGER);
            INSERT INTO DiaFrameMsMsInfo SELECT Id, 1 FROM Frames WHERE MsMsType=9;
            CREATE TABLE DiaFrameMsMsWindows (WindowGroup INTEGER, ScanNumBegin INTEGER, ScanNumEnd INTEGER, IsolationMz REAL, IsolationWidth REAL, CollisionEnergy REAL);
            INSERT INTO DiaFrameMsMsWindows VALUES (1,0,100,450,24,20),(1,100,200,550,24,25);
        """)
    finally:
        db.close()
    return folder


def calibrated(page, key, get):
    """The CCS of a drift time comes from the calibration of the run, in the answers of the CLI and in words in the box."""
    st, txt = page.evaluate(get, f"api/mobility?k={key}&level=1&mz=300.25&ppm=50&z=1")
    assert st == 200 and txt == cli("--mz", "300.25", "--ppm", "50", "--set", "z=1", f=WATERS), (st, txt[:300])
    one = json.loads(txt)
    assert one["calibration"] == {"coefficient": 300, "exponent": 0.5, "t0": 1} and "gas" not in one, txt[:300]
    mass = 300.25 * 28.0134 / (300.25 + 28.0134)
    assert abs(one["apex"]["ccs"] - 300 * math.sqrt((one["apex"]["mob"] + 1) / mass)) < 0.01, one["apex"]
    ions = quote("[[7,300.25,0,9,1],[8,300.25,0,9,0]]")
    st, txt = page.evaluate(get, f"api/mobility?k={key}&level=1&ppm=50&ions={ions}")
    rows = json.loads(txt)
    assert st == 200 and rows["calibration"] == one["calibration"] and [r[3] for r in rows["rows"]] == [one["apex"]["ccs"], None], txt[:300]
    sp = "E.panels.find(q => q.type === 'spec')"
    page.evaluate(f"""async k => {{
        const s = {sp} || addPanel('spec', {{ k, level: 1, tab: 'full' }});
        STATO.file(k, 'test'); E.files.forEach(f => {{ f.vis = f.k === k; }});
        Object.assign(s, {{ k, level: 1, prec: null, r0: 0, r1: 9, link: null, zoom: null }});
        setActive(s); await draw(s); AZIONI.refresh({{ view: 'spec', p: s }});
    }}""", key)
    page.click("#pbar [data-a=imob]:not([aria-disabled=true])"); page.wait_for_selector(".im-pop [data-f=mz]")
    page.fill(".im-pop [data-f=mz]", "300.25"); page.fill(".im-pop [data-f=z]", "1"); page.press(".im-pop [data-f=z]", "Enter")
    page.wait_for_function(f"{sp}._ims?.ion?.z === 1", timeout=60000)
    text = page.inner_text(".im-st"); assert f"CCS {one['apex']['ccs']:.1f}" in text and "calibration of the run" in text and " K)" not in text, text
    if SHOT: page.screenshot(path=os.path.join(SHOT, "ims-waters-ccs.png"))
    page.click(".im-pop [data-f=no]")


def ms2_band(page, key, file, get):
    """Open the MS2 map from the toolbar, then select a band on the fragment ramp."""
    sp = "E.panels.find(q => q.type === 'spec')"
    page.evaluate(f"""async k => {{
        const s = {sp} || addPanel('spec', {{ k, level: 2, tab: 'full' }});
        STATO.file(k, 'test'); E.files.forEach(f => {{ f.vis = f.k === k; }});
        Object.assign(s, {{ k, level: 2, prec: null, r0: 0, r1: 0.02, link: null, zoom: null }});
        setActive(s); await draw(s); AZIONI.refresh({{ view: 'spec', p: s }});
    }}""", key)
    page.click("#pbar [data-a=imob]:not([aria-disabled=true])")
    page.wait_for_function(f"{sp}._ims?.map?.level === 2")
    args = ["--ms-level", "2", "--polarity", "+", "--rt", "0,0.02"]
    query = f"api/mobility?k={key}&level=2&rt0=0&rt1=0.02"
    status, text = page.evaluate(get, query)
    assert status == 200 and text == cli(*args, f=file), (file.name, status)
    expected = json.loads(text)
    assert page.evaluate(f"{sp}._ims.map.data") == expected["data"]
    lo, hi = expected["mob"][0], expected["mob"][len(expected["mob"]) // 2]
    page.fill(".im-pop [data-f=lo]", str(lo))
    page.fill(".im-pop [data-f=hi]", str(hi))
    page.press(".im-pop [data-f=hi]", "Tab")
    page.wait_for_function(f"v => {sp}._ims.low?.data?.mob1 === v", arg=hi)
    got = page.evaluate(f"{sp}._ims.low.data")
    left, right = expected["mz0"], expected["mz1"]
    status, text = page.evaluate(get, f"{query}&of=spectrum&mob0={lo}&mob1={hi}&mz0={left}&mz1={right}")
    assert status == 200 and text == cli(*args, "--band", f"{lo},{hi}", "--mz-range", f"{left},{right}", f=file), (file.name, status)
    assert got["mz"] and got == json.loads(text)
    page.click(".im-pop [data-f=no]")


def band(pg, SP, BTN):
    """A drag across the late ion of m/z 300.1 (1.10): its chromatogram has one top, at 40 s, where the scans summed over the ramp have two; without an ion the spectrum."""
    pg.click(BTN); pg.wait_for_function(f"{SP}._ims && {SP}._ims.map", timeout=60000)
    pg.fill(".im-pop [data-f=mz]", "300.1"); pg.press(".im-pop [data-f=mz]", "Enter")
    pg.wait_for_function(f"{SP}._ims.ion && {SP}._ims.ion.mz === 300.1", timeout=60000)
    assert not pg.query_selector(".im-low"), "no second plot without a band"
    b = pg.locator(".im-pop canvas").first.bounding_box()
    y = lambda v: b["y"] + pg.evaluate(f"v => {{ const s = {SP}._ims, m = s.map.mob, h = s.cv.clientHeight - 6 - Math.round(34 * fz()); return 6 + h * (1 - (m.findIndex(x => x >= v) + .5) / m.length); }}", v)
    x, top, low = b["x"] + b["width"] * 0.4, y(1.16), y(1.04)
    pg.mouse.move(x, low); pg.mouse.down(); pg.mouse.move(x, (low + top) / 2, steps=4); pg.mouse.move(x, top, steps=4); pg.mouse.up()
    pg.wait_for_function(f"{SP}._ims.low?.data?.schema === 'mobility-trace/1'", timeout=60000)
    j = pg.evaluate(f"{SP}._ims.low.data"); at = j["rt"][j["y"].index(max(j["y"]))]
    assert abs(j["mob0"] - 1.04) < 0.02 and abs(j["mob1"] - 1.16) < 0.02 and j["mz"] == 300.1, j
    assert abs(at * 60 - 40) <= 1 and max(v for t, v in zip(j["rt"], j["y"]) if t * 60 < 22) < max(j["y"]) / 100, (at, "the early ion is out of the band")
    frames(pg, 3); ink = pg.evaluate("(() => { const c = document.querySelector('.im-low'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i]) n++; return n; })()")
    assert ink > 500, f"the second plot is empty ({ink} pixels)"
    if SHOT:
        for w, h in ((1440, 900), (1280, 800), (1180, 820), (820, 1180)):
            pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"innerWidth === {w}"); frames(pg, 6); pg.screenshot(path=os.path.join(SHOT, f"ims-band-{w}.png"))
        pg.set_viewport_size({"width": 1440, "height": 900}); frames(pg, 4)
    pg.fill(".im-pop [data-f=mz]", ""); pg.press(".im-pop [data-f=mz]", "Enter")
    pg.wait_for_function(f"{SP}._ims.low?.data?.schema === 'mobility-spectrum/1'", timeout=60000)
    assert [round(m, 1) for m in pg.evaluate(f"{SP}._ims.low.data.mz")] == [300.1], "only the ion of the band"
    place = "(() => { const [m, l] = [...document.querySelectorAll('.im-plots canvas')].map(c => c.getBoundingClientRect()); return l.left >= m.right ? 'beside' : l.top >= m.bottom ? 'under' : 'over'; })()"
    pg.evaluate("document.querySelector('.im-pop').style.height = '300px'"); frames(pg, 4)      # the panels fill the window: a low one is a choice of the user
    assert pg.evaluate(place) == "beside" and pg.evaluate("document.querySelector('.im-pop canvas').clientHeight") > 100, "a low panel keeps the height of the map"
    if SHOT: pg.screenshot(path=os.path.join(SHOT, "ims-band-spectrum.png"))
    pg.evaluate("document.querySelector('.im-pop').style.height = '560px'"); frames(pg, 4)
    assert pg.evaluate(place) == "under", "a high box has the second plot under the map"
    if SHOT: pg.screenshot(path=os.path.join(SHOT, "ims-band-high.png"))
    pg.click(".im-pop [data-f=all]"); pg.wait_for_selector(".im-low", state="detached")
    assert pg.input_value(".im-pop [data-f=lo]") == "" and pg.evaluate("document.activeElement?.dataset.f") == "lo"
    pg.fill(".im-pop [data-f=lo]", "1.2"); pg.press(".im-pop [data-f=lo]", "Enter")          # by keyboard, one end only
    pg.wait_for_function(f"{SP}._ims.low?.data?.mob0 === 1.2", timeout=60000)
    pg.keyboard.press("Escape"); assert not pg.query_selector(".im-pop")
    print("OK  a drag, or the two fields, choose a band: the chromatogram of one of two isomers, the spectrum, and All")


OPEN = """async bytes => { const label = "pair.mzfeat", item = { type: "table", label, file: new File([Uint8Array.from(atob(bytes), c => c.charCodeAt(0))], label) };
  const h = document.createElement("div"); h.id = "pipe"; h.className = "iso-h"; h.style.cssText = "position:fixed;z-index:900;inset:0;overflow:auto;background:var(--panel)"; document.body.append(h);
  const down = []; window.__down = down; ATTRIBUTIO_CORE.download = (n, b) => down.push([n, btoa(String.fromCharCode(...b))]); await FLOW.viewFor("table", item).open(h, item); }"""


def isomers(pg):
    """«Split isomers» of the Feature table with the engine: two ions of m/z 300.1 that elute together at two mobilities are one row, then two; the table saved is that of `mzlab-cli table mobility --isomers`."""
    run_file(PAIR, True, 120, ((300.1, 0.9, 60), (300.1, 1.1, 60), (450.2, 1.25, 80)))
    subprocess.run([str(CLI), "flow", "batch", str(PAIR), "--out", str(D / "batch")], cwd=ROOT, check=True, capture_output=True)
    table, new = next((D / "batch").rglob("gap*.mzfeat")), D / "new.mzfeat"
    doc = json.loads(subprocess.run([str(CLI), "table", "mobility", str(table), str(PAIR), "--isomers", str(new), "--set", "z=1"], cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    assert [len(v) for v in doc["split"].values()] == [2] and sorted(round(x["mob"], 1) for x in doc["rows"].values())[:2] == [0.9, 1.1], doc
    pg.set_input_files("#pick", str(PAIR)); pg.wait_for_function("E.files.some(f => String(f.file).startsWith('pair')) && E.pending.length === 0", timeout=120000)
    pg.click('#nav button[data-v="flow"]')
    wait_for_js(pg, "window.ATTRIBUTIO_CORE && window.PIPEQC && window.PIPET && window.PIPEV && window.FLOW && FLOW.viewFor && (FLOW.viewFor('table', { file: {}, label: 'a.mzfeat' }) || {}).id === 'feattable'")
    pg.evaluate(OPEN, base64.b64encode(table.read_bytes()).decode())
    rows, said = "document.querySelectorAll('.iso-h #ft-t tbody tr.clk').length", "document.querySelector('.iso-h #ft-mobs').textContent"
    before = len(doc["rows"]) + doc["empty"] - 1
    wait_for_js(pg, f"{rows} === {before}"); pg.fill(".iso-h #ft-mobz", "1"); pg.click(".iso-h #ft-mobi")
    wait_for_js(pg, f"{rows} === {before + 1} && {said}.includes('1 split into 2')")
    assert pg.evaluate("document.activeElement.id") == "ft-mobu", "the focus follows the new table"
    if SHOT:
        for w, h in ((1440, 900), (1280, 800), (1180, 820), (820, 1180)):
            pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"innerWidth === {w}"); frames(pg, 6); pg.screenshot(path=os.path.join(SHOT, f"isomers-{w}.png"))
    pg.click(".iso-h #ft-mobd"); wait_for_js(pg, "window.__down.length === 1")
    name, got = pg.evaluate("window.__down[0]"); assert name == "pair_isomers.mzfeat" and base64.b64decode(got) == new.read_bytes(), "the table of the site is not that of the CLI"
    pg.click(".iso-h #ft-mobu"); wait_for_js(pg, f"{rows} === {before}"); assert pg.evaluate("document.activeElement.id") == "ft-mobi"
    print("OK  the isomers of a feature table: one row for each, the bytes of mzlab-cli, and back")


r = Run(port=8988, wd="/tmp/wd_mobility")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url))
        pg.wait_for_selector("#drop", timeout=120000)
        mod = lambda: [u for u in asked if "/wasm-feat/raw/" in u and u.endswith("_bg.wasm")]
        pg.set_input_files("#pick", [str(RUN), str(PLAIN)])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 2", timeout=120000)
        pg.click("#opbtn")
        pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
        assert not mod(), mod()
        print("OK  the module is not fetched at start-up")

        get = """async u => { const x = await fetch(u); return [x.status, await x.text()]; }"""
        k, no = pg.evaluate("['ims_run', 'no_ims'].map(n => E.files.find(f => String(f.file).startsWith(n)).k)")
        for q, args in (("", []), ("&rt0=0.3&rt1=0.4&mz0=299&mz1=302&nmz=50&nmob=40", ["--rt", "0.3,0.4", "--mz-range", "299,302", "--set", "nmz=50,nmob=40"]), ("&mz=300.1&ppm=50&z=2&gas=He&temp=300", ["--mz", "300.1", "--ppm", "50", "--set", "z=2,gas=He,temp=300"]), ("&of=trace&mz=300.1&ppm=50&mob0=1.05&mob1=1.15", ["--mz", "300.1", "--ppm", "50", "--band", "1.05,1.15"]),
                        ("&of=spectrum&mob0=0.85&mob1=0.95&rt0=0.3&rt1=0.4", ["--rt", "0.3,0.4", "--band", "0.85,0.95"]), ("&mz=300.1&ppm=50", ["--mz", "300.1", "--ppm", "50"])):
            st, txt = pg.evaluate(get, f"api/mobility?k={k}&level=1{q}")
            assert st == 200, (st, txt[:300])
            assert txt == cli(*args), f"the site and mzlab-cli differ: {q}"
        ion = json.loads(txt)
        assert abs(ion["apex"]["mob"] - 1.1) < 0.01 or abs(ion["apex"]["mob"] - 0.9) < 0.01, ion["apex"]
        assert len(mod()) == 1, mod()
        print("OK  the map, a region and a mobilogram are the bytes of mzlab-cli; the module fetched once")
        def as_the_cli(w, f, levels):
            """`f`, opened in the page `w`, has a mobility and the map of the CLI for each of `levels`; the first entry of a file is its positive scans."""
            have = w.evaluate("E.files.length")
            w.set_input_files("#pickdir" if f.is_dir() else "#pick", str(f.parent if f.is_dir() else f))
            w.wait_for_function("n => E.files.length > n && E.pending.length === 0", arg=have, timeout=120000)
            one, ims = w.evaluate("n => { const f = E.files.find(f => String(f.file).startsWith(n)); return [f.k, f.ims]; }", f.name.split(".")[0])
            assert ims, (f.name, ims)
            for level in levels:
                st, txt = w.evaluate(get, f"api/mobility?k={one}&level={level}")
                assert st == 200 and txt == cli("--ms-level", str(level), "--polarity", "+", f=f), (f.name, level, st, txt[:300])

            return one

        as_the_cli(pg, GZ, (1,))
        # a high resolution file is set aside in a session of low resolution: its own session
        hr = r.b.new_page()
        hr.goto(pg.url)
        hr.wait_for_selector("#drop", timeout=120000)
        as_the_cli(hr, PEAK, (1, 2))
        as_the_cli(hr, FOLDER / "x.d", (1, 2))
        calibrated(hr, as_the_cli(hr, WATERS, (1,)), get)
        print("OK  a Waters folder with its calibration has the CCS of a drift time, as mzlab-cli")
        written = hr.evaluate("""async () => { const d = await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab'), out = [];
            for await (const [n, c] of d.entries()) if (n === 'conv') for await (const k of c.keys()) out.push(k); return out; }""")
        assert not written, f"an mzML was written to read the mobility: {written}"
        # Keep the fixed windows and also exercise the desktop parity fixture.
        shared = D / "desktop" / "ramp.d"
        make_dia(shared)
        subprocess.run([str(CLI), "file", "convert", str(shared), "--out", str(D)], check=True)
        ramp = (D / "ramp.mzML").rename(D / "rampconverted.mzML")
        dia = dia_folder()
        subprocess.run([str(CLI), "file", "convert", str(dia), "--out", str(D)], check=True)
        converted = (D / "dia.mzML").rename(D / "converted.mzML")
        for source in (dia, converted, shared, ramp):
            ms2_band(hr, as_the_cli(hr, source, (2,)), source, get)
        print("OK  MS2 maps and band spectra from diaPASEF and its mzML agree with the CLI")
        hr.close()
        print("OK  a gz mzML, an mzPeak and a timsTOF folder have the map of mzlab-cli, and no mzML is written for it")
        st, txt = pg.evaluate(get, f"api/mobility?k={no}&level=1")
        assert st == 400 and json.loads(txt)["error_key"] == "err.mobility.none", (st, txt[:300])
        print("OK  a file without mobility is a keyed error")

        SP = "E.panels.find(q => q.type === 'spec')"
        pg.evaluate(f"async k => {{ let s = {SP}; if (!s) s = addPanel('spec', {{ k, level: 1, tab: 'full' }}); STATO.file(k, 'test'); E.files.forEach(f => {{ f.vis = f.k === k; }}); Object.assign(s, {{ k, level: 1, r0: 0.3, r1: 0.36, link: null }}); setActive(s); await draw(s); AZIONI.refresh({{ view: 'spec', p: s }}); }}", k)
        BTN = "#pbar [data-a=imob]"
        pg.wait_for_selector(BTN + ":not([aria-disabled=true]):not([disabled])", timeout=60000)
        pg.click(BTN)
        pg.wait_for_function(f"{SP}._ims && {SP}._ims.map", timeout=60000)
        assert pg.get_attribute(BTN, "aria-expanded") == "true"
        seen = pg.evaluate(f"(() => {{ const j = {SP}._ims.map; return [j.rt0, j.rt1, j.scans, [...j.sums].reduce((a, b) => a + b, 0), j.sum]; }})()")
        assert seen[2] == 4 and abs(seen[3] / seen[4] - 1) < 1e-4, seen
        pg.fill(".im-pop [data-f=mz]", "300.1"); pg.press(".im-pop [data-f=mz]", "Enter")
        pg.wait_for_function(f"{SP}._ims.ion && {SP}._ims.ion.mz === 300.1", timeout=60000)
        top = pg.evaluate(f"{SP}._ims.ion.apex.mob"); assert abs(top - 0.9) < 0.01 and f"{top:.4f}" in pg.inner_text(".im-st"), (top, pg.inner_text(".im-st"))          # at 0.3-0.36 min the early ion is the tall one
        pg.fill(".im-pop [data-f=z]", "1"); pg.press(".im-pop [data-f=z]", "Enter")
        pg.wait_for_function(f"{SP}._ims.ion.z === 1", timeout=60000)
        ccs = pg.evaluate(f"{SP}._ims.ion.apex.ccs"); assert 150 < ccs < 250 and f"CCS {ccs:.1f}" in pg.inner_text(".im-st"), (ccs, pg.inner_text(".im-st"))
        if SHOT:
            for w, h in ((1440, 900), (1280, 800), (1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"innerWidth === {w}"); frames(pg, 6); pg.screenshot(path=os.path.join(SHOT, f"ims-map-{w}.png"))
            pg.set_viewport_size({"width": 1440, "height": 900}); frames(pg, 4)
        pg.evaluate(f"async () => {{ const s = {SP}; s.r0 = 0.63; s.r1 = 0.7; await draw(s); }}")
        pg.wait_for_function(f"{SP}._ims.ion && {SP}._ims.ion.apex && Math.abs({SP}._ims.ion.apex.mob - 1.1) < 0.01", timeout=60000)
        print("OK  the box shows the window of the spectrum, the mobilogram of the m/z typed, and follows another window")
        b = pg.locator(".im-pop canvas").bounding_box()
        pg.mouse.click(b["x"] + b["width"] * 0.6, b["y"] + b["height"] * 0.5)
        pg.wait_for_function(f"{SP}._ims.ion && {SP}._ims.ion.mz !== 300.1", timeout=60000)
        pg.click(".im-pop [data-f=table]"); pg.wait_for_selector("#tdati table"); pg.click("#tdati [data-td=x]")
        pg.focus(".im-pop [data-f=mz]"); pg.keyboard.press("Escape")
        assert not pg.query_selector(".im-pop") and pg.evaluate("document.activeElement?.dataset.a") == "imob", "Esc closes the box and the button has the focus"
        print("OK  a click on the map, the table, Esc")
        band(pg, SP, BTN)
        pg.evaluate(f"async k => {{ const s = {SP}; E.files.forEach(f => {{ f.vis = f.k === k; }}); STATO.file(k, 'test'); s.k = k; await draw(s); AZIONI.refresh({{ view: 'spec', p: s }}); }}", no)
        pg.wait_for_selector(BTN + "[aria-disabled=true]", timeout=60000)
        assert pg.get_attribute(BTN, "title") == pg.evaluate("I18N.t('why.ims')")
        print("OK  a file without mobility: the button is grey, with the reason")
        isomers(pg)
finally:
    r.close()
