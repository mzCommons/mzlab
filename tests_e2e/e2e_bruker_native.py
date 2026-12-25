"""A Bruker timsTOF `.d` folder (synthetic DDA-PASEF, written by the Rust test helper `common_sqlite::pasef`, committed in tests_e2e/fixtures/bruker_pasef; external_parity_bruker.rs keeps it from drifting) loaded with «Load a folder»: agilent-d.js makes
it a native sample, its members are copied into OPFS as they are and the engine reads them through the module `bruker` (lettore-esterno.js), with no mzML in OPFS; only the module `bruker` is downloaded and
nothing misses the engine. Needs the site and the modules: tools/prepara_sito.py."""
import os, shutil, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
TOP = "/tmp/wd_bruker_src"
shutil.rmtree(TOP, ignore_errors=True)
shutil.copytree(ROOT / "tests_e2e" / "fixtures" / "bruker_pasef", TOP)
# the LC program of the run (invented), in its method folder as HyStar leaves it
item = "<GradientItem><Time>{}</Time><Flow>0.3</Flow><Mix>{}</Mix></GradientItem>"
lc = "<Gradient>" + item.format(0, 0.05) + item.format(600, 0.4) + "</Gradient><OvenTemperature>45</OvenTemperature>"
os.makedirs(TOP + "/x.d/7.m")
with open(TOP + "/x.d/7.m/hystar.method", "w", encoding="utf-8") as f:
    f.write("<root><ModuleMethodData>" + lc.replace("<", "&lt;").replace(">", "&gt;") + "</ModuleMethodData></root>")
WALK = """async () => { const out = {}; const walk = async (h, p) => { for await (const [n, c] of h.entries()) { if (c.kind === 'file') out[p + n] = (await c.getFile()).size; else await walk(c, p + n + '/'); } };
  await walk(await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab'), ''); return out; }"""
r = Run(port=8849, wd="/tmp/wd_bruker")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        scripts = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        pg.on("request", lambda q: scripts.append(q.url.split("/")[-1]) if "new-file-watch.js" in q.url else None)
        def opens():
            pg.set_input_files("#pickdir", TOP)
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            assert pg.evaluate("ST.files.length") == 1 and pg.evaluate("ST.files[0].name") == "x.mzML", pg.evaluate("ST.files.map(f=>f.name)")
        step("the .d folder is listed as x.mzML", opens)
        def native():
            assert pg.evaluate("(async () => { const rb = await window.MZLAB_RUST_READY; return rb.isNative('x.mzML'); })()")
            tic = pg.evaluate("(async () => (await (await fetch('api/chrom?k=0&level=1')).json()))()")
            assert tic.get("y") and len(tic["y"]) == len(tic["rt"]) >= 1 and max(tic["y"]) > 0, list(tic)
        step("it is a native sample with a TIC", native)
        def program():
            got = pg.evaluate("(async () => (await (await fetch('api/filemethod?k=0')).json()).lc)()")
            assert got, "no LC program"
            assert [(g["t_min"], g["B_pct"], g["shown"]["flow"]) for g in got["gradient"]] == [(0, 5, "0.0003"), (10, 40, "0.0003")], got["gradient"]
            assert got["oven_C"] == 45 and got["sources"]["gradient"]["at"].startswith("7.m/hystar.method"), got
        step("the gradient of HyStar is in the method of the file", program)
        def no_mzml():
            o = pg.evaluate(WALK)
            print("   OPFS:", sum(o.values()), "B in", len(o), "files")
            assert not [k for k in o if k.startswith("conv/")], o
            assert not [k for k, v in o.items() if k.startswith("files/") and not k.startswith("files/nat~") and v > 4096], f"an mzML was written into OPFS: {o}"
            assert [k for k in o if k.startswith("files/nat~")], o
        step("no mzML in OPFS: only the members and the small placeholder", no_mzml)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked if "wasm-lettori/" in u}
            fams.discard("manifest"); assert "bruker" in fams and not fams - {"bruker", "zstd"}, fams
            assert pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0
        step("only the module bruker was downloaded and no route missed", module)
        def watcher():
            # a folder becomes one sample named x.mzML: the notice of a version never met must still watch it (#7871)
            assert scripts, "new-file-watch.js was not loaded for a folder of a maker"
            assert pg.evaluate("typeof window.NEWFILE") == "object", pg.evaluate("typeof window.NEWFILE")
        step("the watcher of new versions is loaded for the folder", watcher)
        def download():
            m = pg.evaluate("(async () => { const rb = await window.MZLAB_RUST_READY, f = await rb.nativeToMzml('x.mzML', 1 << 20, undefined, undefined); return { size: f.size, head: await f.slice(0, 300).text() }; })()")
            assert "<indexedmzML" in m["head"] and m["size"] > 1000, m
        step("«Download .mzML» writes an indexed mzML on request", download)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
