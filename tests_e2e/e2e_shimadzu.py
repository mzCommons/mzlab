"""Shimadzu files in the page (crates/mzlab-lettori/src/shimadzu, module `shimadzu`, rule R of shell.js upload0): a synthetic .qgd, a quadrupole .lcd, a Q-TOF .lcd and an LCMS-IT-TOF .lcd (tools/shimadzu_sintetico.py, invented numbers, no laboratory data)
dropped in the start page are native samples read by the engine through the module `shimadzu` (shell.js moduliToNat, no mzML in OPFS), are listed as mzML, and give the TIC the container states (the sum of each scan's counts); «Download .mzML»
writes an indexed mzML on request; an .lcd with only UV data is refused with a notice and is not listed; a .lcdx is still «cannot be opened»; MZLAB_LR_MISS stays empty; only the shimadzu module is downloaded. Needs the site and the modules: python tools/build_site.py, tools/build_lettori_wasm.sh (MZLAB_PIPE_SITE=<built site> reuses a site).
Run from the repo root: python3 tests_e2e/e2e_shimadzu.py"""
# covers: mzlab/web/lettori, mzlab/web/shell.js, crates/mzlab-lettori, tools/build_lettori_wasm.sh, tools/shimadzu_sintetico.py
import os, shutil, socket, subprocess, sys, tempfile, threading
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
import shimadzu_sintetico as sz

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

tmp = Path(tempfile.mkdtemp(prefix="shimadzu_"))
reuse = os.environ.get("MZLAB_PIPE_SITE")
site = Path(reuse) if reuse else tmp / "site"
if not reuse:
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
    from lib_sito import add_wasm; add_wasm(site)
    src = ROOT / "site" / "static" / "wasm-lettori"
    assert (src / "manifest.json").exists(), "build it: tools/build_lettori_wasm.sh site/static"
    shutil.copytree(src, site / "static" / "wasm-lettori", dirs_exist_ok=True)
N = 12; CYCLES = 600
qgd, qtic = sz.qgd(N); lcd, ltic = sz.lcd(N); tof, ttic = sz.qtof(N); trap, itic = sz.ittof(N)
files = {"gc.qgd": qgd, "lc.lcd": lcd, "tof.lcd": tof}
for nm, b in files.items(): (tmp / nm).write_bytes(b)
(tmp / "uv.lcd").write_bytes(sz.pda()); (tmp / "trap.lcd").write_bytes(trap); (tmp / "x.lcdx").write_bytes(b"not a container")

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: socket.create_connection(("127.0.0.1", PORT), 1).close(); break
    except OSError: threading.Event().wait(0.1)
errs = []; asked = []
def page(b):
    pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.on("request", lambda r: asked.append(r.url) if "wasm-lettori/" in r.url else None)
    pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
    pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
    pg.wait_for_function("window.MZLAB_RUST_READY !== undefined", timeout=60000)
    return pg
WALK = """async () => { const out = {}; const walk = async (h, p) => { for await (const [n, c] of h.entries()) { if (c.kind === 'file') out[p + n] = (await c.getFile()).size; else await walk(c, p + n + '/'); } };
  await walk(await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab'), ''); return out; }"""
MZML = """async (n) => { const rb = await window.MZLAB_RUST_READY, f = await rb.nativeToMzml(n, 1 << 20, undefined, undefined); return { size: f.size, head: await f.slice(0, 300).text() }; }"""
TIC = """async (k) => { await window.MZLAB_RUST_READY; const t = await (await fetch("api/chrom?k=" + k + "&level=1")).json(); return { y: t.y, keys: Object.keys(t), er: t.error_key || "", pr: JSON.stringify(t.params || {}), n: ST.files.length, files: ST.files.map(x => x.name), miss: (window.MZLAB_LR_MISS || []).length }; }"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        pg = page(b)
        def drop():
            pg.set_input_files("#pick", [str(tmp / n) for n in (*files, "uv.lcd")])
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 3", timeout=120000)
            names = pg.evaluate("ST.files.map(x => x.name)")
            assert sorted(names) == ["gc.mzML", "lc.mzML", "tof.mzML"], names
        step("a .qgd, an .lcd and a Q-TOF .lcd are opened by the module and listed as mzML; the UV-only .lcd is not listed", drop)
        def notice():
            t = pg.inner_text("body")
            assert "Shimadzu" in t or "uv.lcd" in t, t[:400]
        step("the refused UV-only file is named in a notice", notice)
        def tics():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            for nm, want in (("gc.mzML", qtic), ("lc.mzML", ltic)):
                i = pg.evaluate("n => E.files.findIndex(x => x.file === n)", nm)       # k of api/* is the position in the open session (E.files), which follows the order the conversions finish, not ST.files
                r = pg.evaluate(TIC, i); y = r.get("y") or r.get("tic", {}).get("y")
                assert y and len(y) == N, (nm, r.get('er'), r.get('pr'), r.get('n'), i); assert all(abs(a - c) <= 1e-3 * max(c, 1) for a, c in zip(y, want)), (nm, y and y[:3], want[:3])
                assert r["miss"] == 0, r["miss"]
        step("the TIC of each low-resolution file is the sum of the counts the container states, and nothing misses the engine", tics)
        def no_mzml():
            o = pg.evaluate(WALK); total = sum(o.values())
            print(f"   OPFS: {total} B in {len(o)} files (sources {sum(map(len, files.values()))} B)")
            assert not [k for k in o if k.startswith("conv/")], o
            assert not [k for k, v in o.items() if k.startswith("files/") and not k.startswith("files/nat~") and v > 4096], f"an mzML was written into OPFS: {o}"
            assert len([k for k in o if k.startswith("files/nat~")]) == 3, f"the members are not in OPFS: {o}"
        step("no mzML in OPFS: only the members and the small placeholders", no_mzml)
        def download():
            for nm in ("gc.mzML", "lc.mzML", "tof.mzML"):
                m = pg.evaluate(MZML, nm)
                assert m["head"].startswith("<?xml") and "<indexedmzML" in m["head"] and m["size"] > 1000, (nm, m)
        step("«Download .mzML» writes an indexed mzML on request", download)
        def one_module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0] for u in asked}
            assert "shimadzu" in fams and fams <= {"shimadzu", "manifest.json"}, asked
        step("only the shimadzu module is downloaded", one_module)
        def high(name, tics):
            pg3 = page(b); pg3.set_input_files("#pick", [str(tmp / name)])
            pg3.wait_for_function("ST.files.length === 1 && ST.files[0].kind", timeout=120000)
            assert pg3.evaluate("ST.files[0].hr") is True, pg3.evaluate("ST.files[0]")
            pg3.click("#opbtn"); pg3.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg3.wait_for_function("E.files.length === 1 && E.pending.length === 0", timeout=120000)
            r = pg3.evaluate(TIC, 0); y = r.get("y")
            assert y and len(y) == N and all(abs(a - c) <= 1e-3 * c for a, c in zip(y, tics)), (r, tics[:3])
            assert r["miss"] == 0, r["miss"]
        step("a Q-TOF .lcd alone opens as high resolution with the sum of the profile points of each scan", lambda: high("tof.lcd", ttic))
        step("an LCMS-IT-TOF .lcd alone opens as high resolution with the total the file keeps for each scan", lambda: high("trap.lcd", itic))
        def no_room():
            """An .lcd whose profile scans do not fit in the browser opens without them and says so; with room it has them all."""
            (tmp / "p.lcd").write_bytes(sz.lcd_profiles(CYCLES)); pg4 = page(b)
            def load():
                pg4.set_input_files("#pick", [str(tmp / "p.lcd")])
                pg4.wait_for_function("ST.files.length === 1 && ST.files[0].kind && UPBUSY === 0", timeout=120000)
                return pg4.evaluate("[ST.files[0].scans, document.querySelector('#flst').innerHTML, Object.keys(window.qqFailed || {}).length]")
            whole = load(); idx = max(v for k, v in pg4.evaluate(WALK).items() if k.startswith("idx/"))
            assert idx > 10 << 20 and "profile scans" not in whole[1], (idx, whole)
            pg4.evaluate("removeAllFiles()"); pg4.wait_for_function("ST.files.length === 0 && UPBUSY === 0", timeout=30000)
            pg4.wait_for_function("window.__left === 0 || (" + WALK + ")().then(o => { window.__left = Object.keys(o).filter(k => /^(files|idx)\\//.test(k)).length; }) && false", timeout=30000)
            use = pg4.evaluate("navigator.storage.estimate().then(e => e.usage)")
            pg4.context.new_cdp_session(pg4).send("Storage.overrideQuotaForOrigin", {"origin": f"http://127.0.0.1:{PORT}", "quotaSize": use + (8 << 20)})
            less = load(); o = pg4.evaluate(WALK)
            assert f"the browser has no room for the {CYCLES} profile scans" in less[1] and f"{CYCLES} of {2 * CYCLES}" in less[1], less
            assert max(v for k, v in o.items() if k.startswith("idx/")) < 4 << 20 and not [k for k in o if k.endswith(".part")], o
            pg4.click("#opbtn"); pg4.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg4.wait_for_function("E.files.length === 1 && E.pending.length === 0", timeout=120000)
            r = pg4.evaluate(TIC, 0); assert len(r["y"]) == CYCLES and r["miss"] == 0, (len(r["y"]), r["miss"])
            assert pg4.evaluate(MZML, "p.mzML")["head"].startswith("<?xml")
        step("an .lcd whose profile scans do not fit in the browser opens without them, and its row says so", no_room)
        def lcdx():
            pg2 = page(b); pg2.set_input_files("#pick", [str(tmp / "x.lcdx")])
            pg2.wait_for_function("document.querySelector('#unopen') && !document.querySelector('#unopen').hidden", timeout=15000)
            assert ".lcdx" in pg2.inner_text("#unopen")
        step(".lcdx stays «cannot be opened in the browser»", lcdx)
        b.close()
finally:
    srv.terminate()
for s in steps: print("  ", s)
errs = [e for e in errs if "GL Driver" not in e]
print("   errors:", errs[:5] if errs else "none")
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
