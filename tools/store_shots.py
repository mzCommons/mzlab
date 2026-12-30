#!/usr/bin/env python3
"""Takes the screenshots of the Microsoft Store page: the page of the desktop app as a Windows window shows it, with the example files of the app only.

    python3 tools/build_site.py && tools/build_app_wasm.sh site/static                                          # the page of the app, once
    cargo build --locked --release --target wasm32-unknown-unknown -p mzlab-lib-wasm
    wasm-bindgen --target web --no-typescript --out-dir site/static/wasm-lib target/wasm32-unknown-unknown/release/mzlab_lib_wasm.wasm
    python3 crates/mzlab-desktop/prepare.py --folder-only
    python3 tools/store_shots.py OUTDIR            # every picture, then the 300 px tile icon
    python3 tools/store_shots.py OUTDIR map draw   # only these

The page (dist/), the shim and the native engine are the app's own, in Chromium with the stand-in of Tauri of the desktop tests. The three signs of the window
buttons come from a font of Windows, so they are drawn here with the same shapes. PNG, 2880 x 1620: the Store wants at least 1366 x 768, at most 3840 x 2160.
Take them again for every submission: the pictures must show the version that is sent. Texts and captions: docs/release/microsoft-store-listing.md.
A picture that fails is reported and the others still run (exit 1 at the end).
"""
from __future__ import annotations

import argparse
import base64
import os
import re
import subprocess
import sys
import tempfile
import threading
import urllib.error
import urllib.request
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests_e2e"))
from lib import ready, sync_playwright, wait_for_js  # noqa: E402

DESKTOP = ROOT / "crates" / "mzlab-desktop"
DIST = DESKTOP / "dist"
VIEW, SCALE = {"width": 1440, "height": 810}, 2
WINDOWS = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0"
STILL = "*, *::before, *::after { transition: none !important; animation: none !important; caret-color: transparent !important; }"
_SIGN = "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='10' fill='none' stroke='%23000'%3E%3Cpath d='{}'/%3E%3C/svg%3E\")"
SIGNS = "".join(
    f"#win-ctl #{b} i{{font-size:0!important;width:10px;height:10px;background:{_SIGN.format(d)}}}"
    for b, d in (("win-min", "M0 5.5h10"), ("win-max", "M.5 .5h9v9h-9z"), ("win-cls", "M0 0l10 10M10 0L0 10"))
)


def show(pg, group: str, first: bool = False) -> None:
    """One group of the example files on screen, or only its first file."""
    pg.evaluate("""async ([group, first]) => {
      const names = DEMO_SETS[group], nameOf = f => (f.file || "").split("#")[0];
      await upload([], "data", names);
      await OPENNOW.idle();
      const hr = group === "hrms";      // low and high resolution are never open together
      if (!names.every(n => OPENNOW.isOpen(n)) && OPENNOW.world() === !hr) { await OPENNOW.toWorld(hr); await OPENNOW.idle(); }
      const fs = E.files.filter(f => !f.gone && names.includes(nameOf(f)) && (!first || nameOf(f) === names[0]));
      E._grpOpen = { ...E._grpOpen, [fs[0].kind]: true };
      soloNow(fs[0]);
      if (!first) { fileViewNow(() => fs.forEach(f => { f.vis = true; })); renderFileList.now(); renderNav(); redrawAll(); }
    }""", [group, first])
    wait_for_js(pg, "E.panels.some(p => p._a)", 90000)
    ready(pg)
    pg.wait_for_timeout(800)


def click_apex(pg) -> None:
    """A click on the highest point of the first chromatogram: its spectrum appears below."""
    c = pg.evaluate("""() => { const p = E.panels.find(q => q.type === 'chrom'), s = p._a.sr[0], r = p.cv.getBoundingClientRect(); let m = 0;
      s.ys.forEach((v, i) => { if (v > s.ys[m]) m = i; }); return { x: r.left + p._a.X(s.x[m]), y: r.top + r.height / 2 }; }""")
    pg.mouse.click(c["x"], c["y"])
    ready(pg)


def shot_data(pg) -> None:
    show(pg, "full")
    click_apex(pg)


def shot_calibration(pg) -> None:
    show(pg, "mrm")
    pg.evaluate("async () => { const p = E.panels.find(q => q.type === 'mrm'); setActive(p); await intAll(p); }")
    ready(pg)
    pg.click("[data-qcal]")
    pg.wait_for_selector("#qcal-h", state="visible")


def shot_ms2(pg) -> None:
    show(pg, "ms2", True)


def shot_hr(pg) -> None:
    show(pg, "hrms", True)
    click_apex(pg)


def shot_map(pg) -> None:
    show(pg, "full", True)
    pg.click("#np-map")
    wait_for_js(pg, "E.panels.some(p => p.type === 'map' && p._a)", 60000)
    pg.evaluate("() => closePanelWithUndo(E.panels.find(p => p.type === 'spec'))")  # its place goes to the map
    ready(pg)
    pg.evaluate("scrollTo(0, 0)")


def shot_draw(pg) -> None:
    pg.click("#nav [data-v=draw]")
    pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=90000)
    k = "document.getElementById('kframe').contentWindow.ketcher"
    pg.evaluate(k + ".setMolecule('CC(C)N(C(=O)COc1nnc(s1)C(F)(F)F)c1ccc(F)cc1')")
    wait_for_js(pg, k + ".editor.render.paper.canvas.querySelectorAll('#mzlab-labels text').length >= 2", 60000)


def shot_flow(pg) -> None:
    show(pg, "hrms")
    pg.click("#nav [data-v=flow]")
    pg.wait_for_selector("#flow-back", timeout=60000)
    ready(pg)
    pg.click("#flow-back")
    start = pg.get_by_role("button", name="Start", exact=True)
    start.click()
    start.wait_for(state="hidden", timeout=30000)
    pg.wait_for_function("!document.querySelector('#flow [aria-busy=true], #flow progress')", timeout=180000)
    pg.wait_for_timeout(8000)


# in the order of the Store page: the first ones are the ones people see
SHOTS = {"data": shot_data, "calibration": shot_calibration, "ms2": shot_ms2, "map": shot_map, "hr": shot_hr, "flow": shot_flow, "draw": shot_draw}


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a) -> None:
        pass


def tile_icon(b, out: Path) -> None:
    """The 1:1 icon of the Store page, 300 x 300, from the icon of the app."""
    data = base64.b64encode((DESKTOP / "icons" / "icon.png").read_bytes()).decode()
    pg = b.new_page(viewport={"width": 300, "height": 300})
    pg.set_content(f'<body style="margin:0"><img style="display:block" width="300" height="300" src="data:image/png;base64,{data}">')
    pg.locator("img").evaluate("i => i.decode()")
    pg.screenshot(path=str(out), omit_background=True)
    pg.close()


def build_engine() -> None:
    subprocess.run(["cargo", "build", "-q", "--profile", "desktop", "-p", "mzlab-desktop", "--example", "serve"], cwd=ROOT, check=True)


def engine(tmp: Path) -> tuple[subprocess.Popen, int]:
    """The native engine of the app over HTTP (examples/serve.rs), with a folder of its own: no picture finds the session of the one before."""
    target = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target")
    port = 8862
    env = {**os.environ, "MZLAB_LIBDIR": str(tmp / "libraries"), "MZLAB_APP_DIR": str(tmp / "app")}
    p = subprocess.Popen([str(target / "desktop" / "examples" / "serve"), str(port)], stdout=subprocess.PIPE, text=True, env=env)
    for line in p.stdout:
        if line.startswith("READY"):
            return p, port
    raise RuntimeError("the engine did not start")


def native(port: int, route) -> None:
    """What the window does with the protocol of the app: the request goes to the native engine."""
    q = route.request
    url = q.url.replace("http://mzlab.localhost", f"http://127.0.0.1:{port}")
    try:
        with urllib.request.urlopen(urllib.request.Request(url, data=q.post_data_buffer if q.method == "POST" else None, method=q.method)) as r:
            status, body, kind = r.status, r.read(), r.headers["Content-Type"]
    except urllib.error.HTTPError as e:
        status, body, kind = e.code, e.read(), e.headers["Content-Type"]
    route.fulfill(status=status, body=body, headers={"Content-Type": kind, "Access-Control-Allow-Origin": "*"})


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("out", type=Path)
    ap.add_argument("names", nargs="*", metavar="NAME", help=", ".join(SHOTS))
    a = ap.parse_args(argv)
    if unknown := set(a.names) - set(SHOTS):
        ap.error(f"no picture named {', '.join(sorted(unknown))}: {', '.join(SHOTS)}")
    if any(not (DIST / f).is_file() for f in ("index.html", "static/wasm-feat/manifest.json", "static/wasm-lib/mzlab_lib_wasm.js")):
        print("no page of the app, or a page without the modules of Flow or of the libraries: run the first commands of this file's header", file=sys.stderr)
        return 2
    a.out.mkdir(parents=True, exist_ok=True)
    failed = []
    fake = (DESKTOP / "tests" / "fake_tauri.js").read_text(encoding="utf-8").replace("__LR_PICK__", "[]")
    build_engine()
    with tempfile.TemporaryDirectory(prefix="mzlab-store-shots-") as t:
        web = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(DIST)))
        threading.Thread(target=web.serve_forever, daemon=True).start()
        try:
            with sync_playwright() as p:
                b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
                for i, name in enumerate(SHOTS, 1):
                    if a.names and name not in a.names:
                        continue
                    eng, port = engine(Path(t) / name)
                    ctx = b.new_context(user_agent=WINDOWS, viewport=VIEW, device_scale_factor=SCALE, reduced_motion="reduce", locale="en-US")
                    ctx.add_init_script(fake)
                    ctx.route(re.compile(r"http://mzlab\.localhost/.*"), partial(native, port))
                    pg = ctx.new_page()
                    try:
                        pg.goto(f"http://127.0.0.1:{web.server_port}/index.html")
                        wait_for_js(pg, "window.MZLAB_RUST !== undefined && !!document.querySelector('#win-ctl')", 60000)
                        pg.add_style_tag(content=STILL + SIGNS)
                        pg.evaluate("() => { TOUR.offri = () => {}; }")  # no greeting of a first start
                        SHOTS[name](pg)
                        ready(pg)
                        pg.mouse.move(2, 400)  # no tooltip over the picture
                        pg.wait_for_timeout(1000)
                        if said := pg.locator("#toast-container .toast-msg").all_inner_texts():
                            raise RuntimeError(f"a notice covers the page: {said}")
                        pg.screenshot(path=str(a.out / f"{i}-{name}.png"))
                        print(f"{name}: ok", file=sys.stderr)
                    except Exception as e:  # one picture failing leaves the others
                        failed.append(name)
                        pg.screenshot(path=str(Path(tempfile.gettempdir()) / f"store-shot-{name}-failed.png"))
                        print(f"{name}: FAILED {str(e).splitlines()[0][:300]}", file=sys.stderr)
                    ctx.close()
                    eng.kill()
                    eng.wait()
                if not a.names:
                    tile_icon(b, a.out / "app-tile-300.png")
                b.close()
        finally:
            web.shutdown()
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
