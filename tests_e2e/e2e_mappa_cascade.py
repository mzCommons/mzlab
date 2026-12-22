"""Chromatogram cascade of the RT x m/z map (mappa-cascade.js, `api/mapcascade`): opened from the «Cascade» button of the 2D map panel on a low resolution
file: it lists the strong m/z lowest first, the number of channels follows the field, the canvas draws, Esc closes and the focus goes back to the button."""
# covers: mzlab/web/mappa-cascade.js, mzlab/web/mappa.js, mzlab/web/lr-map.js
import base64, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:240]))
r = Run(port=8840, wd="/tmp/wd_mappa_cascade")
BTN = ".pnl.map [data-o=cascade]"
INK = "(()=>{const c=document.querySelector('dialog.casc canvas');const g=c.getContext('2d');const d=g.getImageData(0,0,c.width,c.height).data;let n=0;for(let i=3;i<d.length;i+=4)if(d[i])n++;return n})()"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        pg = b.new_context(viewport={"width": 1440, "height": 950}).new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=1")
        pg.click("#opbtn"); ready(pg); pg.click("#np-map"); ready(pg)
        pg.locator(BTN).scroll_into_view_if_needed()
        def opens():
            pg.locator(BTN).click(); pg.wait_for_selector("dialog.casc[open]")
            wait_for_js(pg, "window.__casc && window.__casc.last && window.__casc.last.channels.length > 0")
            ch = pg.evaluate("window.__casc.last.channels.map(c => c.mz)")
            assert len(ch) <= 15 and ch == sorted(ch), ch
            assert pg.evaluate("atob(__casc.last.sampled).length === __casc.last.nrt")
            wait_for_js(pg, INK + " > 200"); pg.screenshot(path=SH + "cascade_lr.png")
        step("«Cascade» opens, the channels come lowest m/z first and the canvas draws", opens)
        def apex():
            y = pg.evaluate("""() => {
                const cv = document.createElement('canvas'), g = cv.getContext('2d'), ys = [];
                g.lineTo = (x,y) => ys.push(y);
                const data = btoa(String.fromCharCode(...new Uint8Array(new Float32Array([0,1,0]).buffer)));
                __casc.paint(cv, {nrt:3,rt0:0,rt1:1,channels:[{mz:100,height:1,data}]}, 800, 600);
                return Math.min(...ys);
            }""")
            assert 0 < y < 300, y
        step("the apex of a single channel fits inside the canvas", apex)
        def sampled():
            points = pg.evaluate("""() => {
                const cv = document.createElement('canvas'), g = cv.getContext('2d'), path = [];
                g.moveTo = g.lineTo = (x,y) => { if (g.lineWidth > 1) path.push([x,y]); };
                const data = btoa(String.fromCharCode(...new Uint8Array(new Float32Array([0,2,0,0,2]).buffer)));
                const sampled = btoa(String.fromCharCode(0,1,0,1,1));
                __casc.paint(cv, {nrt:5,rt0:0,rt1:5,sampled,channels:[{mz:100,height:2,data}]}, 656, 200);
                return path;
            }""")
            assert points == [[228,10], [428,156], [528,10]], points
        step("empty RT bins are skipped and a measured zero stays on its own bin centre", sampled)
        def saved():
            pg.evaluate("document.querySelector('dialog.casc').style.color = '#f4f4f4'")          # the ink of a dark theme
            with pg.expect_download() as dl:
                pg.click("dialog.casc [data-c=png]")
            uri = "data:image/png;base64," + base64.b64encode(dl.value.path().read_bytes()).decode()
            corner, dark, clear = pg.evaluate("""async uri => {
                const img = new Image(); img.src = uri; await img.decode();
                const c = document.createElement('canvas'), g = c.getContext('2d'); c.width = img.width; c.height = img.height; g.drawImage(img, 0, 0);
                const d = g.getImageData(0, 0, c.width, c.height).data; let dark = 0, clear = 0;
                for (let i = 0; i < d.length; i += 4) { if (d[i] < 80 && d[i+1] < 80 && d[i+2] < 80) dark++; if (d[i+3] < 255) clear++; }
                return [[...d.slice(0, 4)], dark, clear];
            }""", uri)
            assert corner == [255, 255, 255, 255] and clear == 0 and dark > 200, (corner, clear, dark)
            pg.evaluate("document.querySelector('dialog.casc').style.color = ''")
        step("the saved PNG is dark ink on opaque white whatever the theme", saved)
        def ticks():
            text = pg.evaluate("""() => {
                const cv = document.createElement('canvas'), g = cv.getContext('2d'), seen = [], write = g.fillText.bind(g);
                g.fillText = (s, x, y) => { if (g.textAlign === 'center') seen.push([s, y]); write(s, x, y); };
                const data = btoa(String.fromCharCode(...new Uint8Array(new Float32Array([0,1,0]).buffer)));
                __casc.paint(cv, {nrt:3,rt0:5,rt1:5.2,channels:[{mz:100,height:1,data}]}, 800, 600);
                return seen;
            }""")
            assert len(text) == 8 and len({t[0] for t in text}) == 8, text
            assert all(text[-1][1] - t[1] >= 14 for t in text[:-1]), text
        step("the RT ticks of a narrow window differ and stay clear of the axis title", ticks)
        def count():
            pg.fill("dialog.casc [data-c=n]", "4"); pg.keyboard.press("Tab")
            wait_for_js(pg, "window.__casc.last?.n === 4"); assert pg.evaluate("window.__casc.last.channels.length") <= 4
            pg.uncheck("dialog.casc [data-c=bg]"); wait_for_js(pg, "window.__casc.last?.bg === false")
        step("the number of channels and the background switch follow the controls", count)
        def failed_reload():
            pg.evaluate("""() => {
                const original = window.fetch;
                window.fetch = (url, ...args) => String(url).startsWith('api/mapcascade?')
                    ? Promise.reject(new Error('synthetic failure')) : original(url, ...args);
                try { document.querySelector('dialog.casc [data-c=bg]').click(); }
                finally { window.fetch = original; }
            }""")
            wait_for_js(pg, "document.querySelector('.casc-msg').textContent === 'synthetic failure'")
            assert pg.evaluate("!window.__casc.last")
            assert pg.locator("dialog.casc [data-c=png]").is_disabled()
            assert pg.locator("dialog.casc .tdbtn").is_disabled()
            assert pg.evaluate(INK) == 0
            pg.uncheck("dialog.casc [data-c=bg]")
            wait_for_js(pg, "!!window.__casc.last")
            assert pg.locator("dialog.casc [data-c=png]").is_enabled()
        step("failed reload clears the previous result and disables both exports until retry", failed_reload)
        def closes():
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('dialog.casc')")
            assert pg.evaluate("document.activeElement && document.activeElement.dataset.o") == "cascade"
        step("Esc closes and the focus goes back to the button", closes)
        assert not r.errs, r.errs
        b.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
finally:
    r.close()
for s in steps: print(" ", s)
r.report()
