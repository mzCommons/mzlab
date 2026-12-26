"""First visit and repeat visit of built sites side by side over a local HTTP/2 mirror (tests_e2e/h2_mirror.mjs), for docs/agenti/site-speed-roadmap.md.
Measures, never asserts. HTTP/2 as on GitHub Pages: the HTTP/1.1 mirror of misura_ricarica.py queues the ~250 files of a first visit on 6 connections.

    python3 tests_e2e/misura_h2.py A=DIR_A,B=DIR_B [--rtt 0,40] [--kbps 0] [--runs 5] [--scenarios cold,warm] [--cpu 1]

cold = first visit, timed on the page after the isolation reload (`wall`: from the first navigation, the wait of the visitor); warm = reload once the service worker has filled its cache and the page has been idle 6 s.
Every variant gets its own mirror and a new Chromium per run, rounds interleaved; --rtt waits before every answer, --kbps is one shared link (0 = none).
Needs node and openssl (a self-signed certificate for localhost is made in a temporary folder). Times are ms from the navigation start, median [min-max].
"""
import argparse, base64, hashlib, statistics, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests_e2e"))
from misura_avvio_sw import pump, wait_fill  # noqa: E402
from misura_primo_paint import poll  # noqa: E402

PROBE = r"""(() => { const m = window.__m = { err: 0 }; const now = () => Math.round(performance.now());
  let val; Object.defineProperty(window, "qqReady", { configurable: true, get: () => val, set: x => { val = x; if (x === true && !m.ready) m.ready = now(); } });
  try { new PerformanceObserver(l => l.getEntries().forEach(e => { if (e.name === "first-contentful-paint") m.fcp = Math.round(e.startTime); })).observe({ type: "paint", buffered: true }); } catch (_) {}
  window.addEventListener("error", () => { m.err++; });
  try { localStorage.setItem("mzlab.tour.lr", JSON.stringify({ state: "skipped" })); localStorage.setItem("mzlab.bar.hint", "1");
    m.before = Math.round(performance.timeOrigin - (sessionStorage.t0 = sessionStorage.t0 || performance.timeOrigin)); } catch (_) {} })();"""
COUNT = "(() => { const r = performance.getEntriesByType('resource').filter(e => e.startTime <= __m.ready); return [r.length, Math.round(r.reduce((a, e) => a + e.encodedBodySize, 0) / 1024)]; })()"


def pin(cert):
    """The browser option that trusts this certificate alone. With --ignore-certificate-errors Chromium keeps nothing in its HTTP cache, so the page after
    the isolation reload downloaded the engine and the scripts a second time, which no visitor does."""
    pub = subprocess.run(["openssl", "x509", "-in", cert, "-pubkey", "-noout"], check=True, capture_output=True).stdout
    der = subprocess.run(["openssl", "pkey", "-pubin", "-outform", "der"], input=pub, check=True, capture_output=True).stdout
    return "--ignore-certificate-errors-spki-list=" + base64.b64encode(hashlib.sha256(der).digest()).decode("ascii")


def one(p, url, scen, cpu, trust):
    exe = "/opt/pw-browsers/chromium"
    b = p.chromium.launch(args=[trust], **({"executable_path": exe} if Path(exe).is_file() else {}))
    try:
        c = b.new_context(viewport={"width": 1400, "height": 900})
        c.add_init_script(PROBE)
        pg = c.new_page()
        thrown = []
        pg.on("pageerror", lambda e: thrown.append(str(e)))
        if cpu > 1:
            c.new_cdp_session(pg).send("Emulation.setCPUThrottlingRate", {"rate": cpu})
        pg.goto(url + "#/data")
        poll(pg, "window.__m && __m.ready && crossOriginIsolated")
        if scen == "warm":
            wait_fill(pg)
            pg.evaluate("sessionStorage.removeItem('t0')")
            pump(pg, 6000)      # the idle work after qqReady ends before the measured load (misura_avvio_sw.py SETTLE_MS)
            pg.reload()
            poll(pg, "window.__m && __m.ready")
        m = pg.evaluate("__m")
        n, kb = pg.evaluate(COUNT)
        return {"ready": m["ready"], "wall": m["ready"] + m.get("before", 0), "fcp": m.get("fcp", 0), "req": n, "kb": kb, "err": m["err"] + len(thrown)}
    finally:
        b.close()


def mirror(folder, port, key, cert, rtt, kbps):
    s = subprocess.Popen(["node", str(ROOT / "tests_e2e" / "h2_mirror.mjs"), folder, str(port), key, cert, str(rtt), str(kbps)], stdout=subprocess.PIPE, text=True)
    if "ready" not in (s.stdout.readline() if s.stdout else ""):
        s.kill()
        raise RuntimeError(f"the mirror of {folder} did not start")
    return s


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("variants", help="NAME=DIR,... (built sites)")
    ap.add_argument("--rtt", default="0")
    ap.add_argument("--kbps", type=int, default=0)
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--scenarios", default="cold,warm")
    ap.add_argument("--cpu", type=int, default=1)
    ap.add_argument("--port", type=int, default=9440)
    a = ap.parse_args()
    from playwright.sync_api import sync_playwright
    variants = [v.split("=", 1) for v in a.variants.split(",")]
    rows = {}
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as p:
        key, cert = f"{tmp}/key.pem", f"{tmp}/cert.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "2", "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost"],
                       check=True, capture_output=True)
        for rtt in a.rtt.split(","):
            servers = [mirror(d, a.port + i, key, cert, rtt, a.kbps) for i, (_, d) in enumerate(variants)]
            try:
                for _ in range(a.runs):
                    for scen in a.scenarios.split(","):
                        for i, (name, _) in enumerate(variants):
                            try:
                                rows.setdefault((scen, rtt, name), []).append(one(p, f"https://localhost:{a.port + i}/mzlab/", scen, a.cpu, pin(cert)))
                            except Exception as e:
                                print(f"{name} {scen} rtt {rtt}: {str(e)[:200]}", flush=True)
            finally:
                for s in servers:
                    s.kill()
    print("| scenario | RTT ms | variant | runs | ready | wall | FCP | requests before ready | KB before ready (encoded) | page errors |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for (scen, rtt, name), rs in rows.items():
        med = lambda k: statistics.median(r[k] for r in rs)      # noqa: E731
        ready = sorted(r["ready"] for r in rs)
        print(f"| {scen} | {rtt} | {name} | {len(rs)} | {med('ready'):.0f} [{ready[0]}-{ready[-1]}] | {med('wall'):.0f} | {med('fcp'):.0f} | {med('req'):.0f} | {med('kb'):.0f} | {sum(r['err'] for r in rs)} |")


if __name__ == "__main__":
    main()
