"""The module `rotte` (crates/mzlab-rotte-wasm: statistics, molecules, Data and Flow routes) is requested by the app on first use, independently of the offline cache.
the routes answer in it (a first and a second use), a failed fetch of the module is an error that the next request retries, MZLAB_LR_MISS stays empty (the cap of the .wasm is the gate of tools/wasm_opt.sh).
Needs the built site (tools/prepara_sito.py). Run from the repo root."""
# covers: mzlab/web/figure-preview.js
import json
from urllib.parse import urlsplit

from playwright.sync_api import Error as PlaywrightError

from lib import Run, sync_playwright

r = Run(port=8979, wd="/tmp/wd_rotte_lazy")
try:
    with sync_playwright() as p:
        # Run.page navigates before returning. Observe even the first document and its workers.
        r.b = p.chromium.launch()
        # Isolate app traffic from sw.js filling the offline cache in the background.
        context = r.b.new_context(reduced_motion="reduce", service_workers="block")
        pg = context.new_page()
        pg.add_init_script("""sessionStorage.setItem('mzlab.coiReload', '1');
            localStorage.setItem('mzlab.tour.lr', JSON.stringify({state:'skipped'}));""")
        asked = []
        context.on("request", lambda q: asked.append(urlsplit(q.url).path))
        pg.goto(f"http://127.0.0.1:{r.port}/")
        assert "/" in asked, asked
        pg.wait_for_selector("#drop", timeout=120000)
        module = lambda: [u for u in asked if "/wasm-feat/rotte/" in u]
        routes = lambda: [u for u in module() if u.endswith("_bg.wasm")]
        figures = lambda: [u for u in asked if "/wasm-feat/figure/" in u]
        post = """async ([path, body]) => { const x = await fetch(path, { method: 'POST', body }); return [x.status, await x.text()]; }"""
        call = lambda path, body: pg.evaluate(post, [path, body])
        assert not module(), module()
        print("OK  the module is not fetched at start-up")

        # The default PNG path must stay independent of the shared TIFF/vector encoder.
        pg.evaluate("""async () => {
            const {openFigure} = await import('/static/figure-preview.js');
            const cv = document.createElement('canvas');
            cv.width = 381; cv.height = 123;
            cv.getContext('2d').fillRect(20, 10, 2, 90);
            openFigure({cv}, {}, (blob, name) => { window.savedFigure = {blob, name}; });
        }""")
        dialog = pg.locator("dialog.figure-preview[open]")
        dialog.locator("img").wait_for()
        dialog.locator("button[type=button]").click()
        assert pg.evaluate("""async () => {
            const {blob, name} = window.savedFigure;
            const image = new Image();
            image.src = URL.createObjectURL(blob);
            try {
                await image.decode();
                return name === 'figure.png' && blob.type === 'image/png'
                    && image.naturalWidth === 381 && image.naturalHeight === 123;
            } finally { URL.revokeObjectURL(image.src); }
        }""")
        assert not module() and not figures(), (module(), figures())
        print("OK  PNG preview and save do not fetch the TIFF/vector module")

        # a failed fetch is an error, and the next request fetches it again
        pg.route("**/wasm-feat/rotte/*", lambda route: route.abort())
        try:
            st, txt = call("api/molecules/search", json.dumps({"q": "paracetamol"}))
        except PlaywrightError:
            pass                                             # the request itself may be rejected: also an error
        else:
            assert st >= 400, (st, txt[:200])
        assert module(), "No request was made for the blocked module"
        failed = len(routes())
        pg.unroute("**/wasm-feat/rotte/*")
        print("OK  a failed fetch of the module is an error")

        st, txt = call("api/molecules/load", json.dumps({"catalog": pg.evaluate("fetch('static/molecules/catalogue.csv').then(r => r.text())")}))
        assert st == 200 and json.loads(txt)["total"] == 1194, (st, txt[:200])
        assert len(routes()) == failed + 1, routes()
        n = len(routes())
        # a second use of every kind of route: no new fetch of the module
        st, txt = call("api/molecules/search", json.dumps({"q": "paracetamol"}))
        assert st == 200 and json.loads(txt)[0]["name"] == "acetaminophen", txt[:200]
        st, txt = call("api/samples/propose", json.dumps({"files": [{"name": "a_t01.mzML", "sha256": "", "kind": "sample"}]}))
        assert st == 200 and '"samples' in txt, (st, txt[:200])
        st, txt = call("api/stat/profile", "{}")
        assert st in (200, 400), st                          # the route exists in the module; an empty body is a keyed error
        st, txt = call("api/flow/line", json.dumps({"plan": {"format": "mzflow/2", "steps": []}}))
        assert st in (200, 400), (st, txt[:200])
        assert len(routes()) == n, (n, routes())
        print("OK  the routes answer in the module, which is fetched once")

        assert not pg.evaluate("window.MZLAB_LR_MISS && window.MZLAB_LR_MISS.length"), pg.evaluate("window.MZLAB_LR_MISS")
        print("OK  MZLAB_LR_MISS empty")
finally:
    r.close()
