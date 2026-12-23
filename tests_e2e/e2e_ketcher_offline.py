"""Ketcher offline after first visit (KETCHER-OFFLINE-CHUNK, #7651) and library quota error message.
1. Online visit -> wait for SW .fill-done and all Ketcher files cached in mzlab-big-* -> go offline -> reload -> open Drawing -> Ketcher starts with no pageerror.
2. Offline before Ketcher is cached -> Drawing shows the offline message (not generic failure), and «Try again» succeeds once back online.
3. Library import under tight CDP storage quota reports storage space (error.quota, MB) instead of lib.err.io.
Needs the built site: python3 tools/prepara_sito.py"""
from pathlib import Path
import json, socket, subprocess, sys, tempfile, time
from playwright.sync_api import sync_playwright
from lib import ROOT, free_port

SKIP_TOUR = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}"
SITE = ROOT / "site"

def start_server(port):
    srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(port), str(SITE)],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(100):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.5).close()
            return srv
        except OSError:
            time.sleep(0.1)
    srv.kill()
    raise RuntimeError("server did not start")

def wait_ready(pg):
    pg.wait_for_function("() => typeof E !== 'undefined' && !!window.MZLAB_RUST", timeout=60000)

def main():
    port = free_port()
    url = f"http://127.0.0.1:{port}/"
    origin = url.rstrip("/")
    srv = start_server(port)
    kfiles = json.loads((SITE / "static" / "ketcher-files.json").read_text(encoding="utf-8"))
    assert len(kfiles) >= 6, f"expected ketcher files list, got {kfiles}"
    big_msp = Path(tempfile.gettempdir()) / "mzlab_ketcher_offline_big.msp"
    peaks = "".join(f"{50.0 + j * 1.5:.2f} {100 + j}\n" for j in range(60))
    big_msp.write_text("".join(
        f"Name: E{i}\nPrecursorMZ: {100.0 + (i % 500):.4f}\nIon_mode: P\nNum Peaks: 60\n{peaks}\n"
        for i in range(2500)
    ))
    try:
        with sync_playwright() as p:
            b = p.chromium.launch()

            # 1. Warmed online -> offline -> Drawing works with no pageerror
            ctx = b.new_context()
            pg = ctx.new_page()
            pg.add_init_script(SKIP_TOUR)
            page_errs = []
            pg.on("pageerror", lambda e: page_errs.append(str(e)))
            pg.goto(url, wait_until="domcontentloaded", timeout=60000)
            pg.wait_for_function("() => crossOriginIsolated === true && typeof E !== 'undefined' && !!window.MZLAB_RUST", timeout=60000)
            need = len(kfiles) + 1  # assets + index.html
            for _ in range(45):
                st = pg.evaluate("""async () => {
                    const ks = await caches.keys();
                    let fill = false, kc = 0;
                    for (const k of ks) {
                        const c = await caches.open(k);
                        const rs = (await c.keys()).map(r => r.url);
                        if (rs.some(u => u.endsWith('.fill-done'))) fill = true;
                        if (k.includes('big-')) kc += rs.filter(u => u.includes('/ketcher/')).length;
                    }
                    return { fill, kc };
                }""")
                if st["fill"] and st["kc"] >= need:
                    break
                time.sleep(1.0)
            assert st["fill"], "SW background fill did not complete"
            assert st["kc"] >= need, f"expected >= {need} cached ketcher files, got {st['kc']}"
            ctx.set_offline(True)
            pg.reload(wait_until="domcontentloaded", timeout=30000)
            wait_ready(pg)
            pg.click("#nav [data-v=draw]")
            pg.wait_for_function("() => { const f = document.querySelector('#kframe'); return f && f.contentWindow && !!f.contentWindow.ketcher; }", timeout=30000)
            assert page_errs == [], f"unexpected pageerror offline: {page_errs}"
            assert pg.evaluate("() => document.querySelector('#kfail').hidden"), "kfail should stay hidden offline"
            print("  PASS 1: Drawing starts offline after first visit with all Ketcher chunks cached")
            ctx.close()

            # 2. Uncached Ketcher offline -> offline message (fast-fail), then online -> Try again succeeds
            ctx2 = b.new_context(service_workers="block")
            pg2 = ctx2.new_page()
            pg2.add_init_script(SKIP_TOUR)
            pg2.route("**/static/vendor/ketcher/**", lambda route: route.abort())
            pg2.goto(url, wait_until="domcontentloaded", timeout=60000)
            pg2.wait_for_function("() => typeof E !== 'undefined' && !!window.MZLAB_RUST && !!window.TPDraw", timeout=60000)
            pg2.evaluate("() => Object.defineProperty(navigator, 'onLine', { configurable: true, get: () => false })")
            pg2.click("#nav [data-v=draw]")
            pg2.wait_for_function("() => !document.querySelector('#v-draw')?.hidden", timeout=10000)
            pg2.wait_for_selector("#kfail:not([hidden])", timeout=10000)
            msg = pg2.locator("#kfail span").inner_text()
            assert "internet connection" in msg.lower(), f"expected offline message, got: {msg!r}"
            pg2.unroute("**/static/vendor/ketcher/**")
            pg2.evaluate("() => Object.defineProperty(navigator, 'onLine', { configurable: true, get: () => true })")
            pg2.click("#kfail-retry")
            pg2.wait_for_function("() => { const f = document.querySelector('#kframe'); return f && f.contentWindow && !!f.contentWindow.ketcher; }", timeout=30000)
            print("  PASS 2: uncached offline shows network message and Try again recovers online")
            ctx2.close()

            # 3. Library import under tight CDP storage quota reports error.quota/error.quotaWrite (not lib.err.io)
            ctx3 = b.new_context()
            pg3 = ctx3.new_page()
            pg3.add_init_script(SKIP_TOUR)
            cdp = ctx3.new_cdp_session(pg3)
            pg3.goto(url, wait_until="domcontentloaded", timeout=60000)
            pg3.wait_for_function("() => crossOriginIsolated === true && typeof E !== 'undefined' && !!window.MZLAB_RUST && !!window.LIB", timeout=60000)
            small_msp = Path(tempfile.gettempdir()) / "mzlab_ketcher_offline_small.msp"
            small_msp.write_text("Name: SavedSmall\nPrecursorMZ: 150.1\nIon_mode: P\nNum Peaks: 1\n100.1 500\n")
            pg3.evaluate("() => window.LIB.open()")
            pg3.wait_for_selector("#lib-file", state="attached", timeout=20000)
            pg3.set_input_files("#lib-file", str(small_msp))
            pg3.wait_for_function("() => (document.querySelector('#lib-st')?.innerText || '').includes('mzlab_ketcher_offline_small')", timeout=20000)
            used = pg3.evaluate("() => navigator.storage.estimate().then(e => e.usage || 0)")
            cdp.send("Storage.overrideQuotaForOrigin", {"origin": origin, "quotaSize": used + 512 * 1024})
            pg3.set_input_files("#lib-file", str(big_msp))
            pg3.wait_for_function("() => { const s = document.querySelector('#lib-st'); return s && s.innerText.includes('mzlab_ketcher_offline_big') && !s.querySelector('progress'); }", timeout=45000)
            err_txt = pg3.locator("#lib-st").inner_text()
            assert ("not enough space" in err_txt.lower() or "stopped after" in err_txt.lower()), f"expected quota error, got: {err_txt!r}"
            assert "reading or writing the library file failed" not in err_txt.lower(), err_txt
            cdp.send("Storage.overrideQuotaForOrigin", {"origin": origin})
            small_msp.unlink(missing_ok=True)
            print("  PASS 3: library import quota failure reports space message:", err_txt.strip())
            ctx3.close()
            b.close()
    finally:
        srv.terminate()
        srv.wait(timeout=5)
        big_msp.unlink(missing_ok=True)

if __name__ == "__main__":
    main()
