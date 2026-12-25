"""«Variants» of the map's feature table panel (mappa-tabella-varianti.js): on two unit-resolution example files open in Data, the button runs every trial of
`mzlab-cli estimate --optimize` in the browser and ranks them; the answer is the CLI's `--json` bytes without its citation; «Use» puts a trial's values in the
panel as typed values; nothing changes before. Needs the built site with the .wasm of mzFinder and the CLI (cargo). LR example files."""
# covers: mzlab/web/mappa-tabella-varianti.js, mzlab/web/mappa-tabella-run.js, crates/mzlab-feat/src/estimate_opt/mod.rs, crates/mzlab-feat-wasm/src/estimate_opt_js.rs, TP_Mine/files/feat-worker.js
import sys, os, re, json, shutil, subprocess, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
FILES = [EX / "FullScan-0min.mzML", EX / "FullScan-30min.mzML"]
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
_man = ROOT / "site" / "static" / "wasm-feat" / "manifest.json"
if not (_man.is_file() and '"feat"' in _man.read_text(encoding="utf-8")): build_feat(ROOT / "site" / "static")
if not shutil.which("cargo"): raise SystemExit("cargo is required for the CLI parity of «Variants»")
r = Run(port=8899, wd="/tmp/wd_mappa_varianti")
M = "E.panels.find(q=>q.type==='map')"
FT = M + "._mz.ft"
try:
    with tempfile.TemporaryDirectory() as work, sync_playwright() as p:
        FILES = [Path(shutil.copy2(f, Path(work) / f.name)) for f in FILES]
        b = p.chromium.launch(); r.b = b
        ctx = b.new_context(locale="en-US", viewport={"width": 1440, "height": 950})
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.dev.flow','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        pg.set_input_files("#pick", [str(f) for f in FILES]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=2")
        pg.click("#opbtn"); ready(pg)
        pg.click("#np-map"); ready(pg)
        pg.evaluate("document.querySelectorAll('#tour-invito button').forEach(b => b.textContent.trim() === 'Not now' && b.click())")
        pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); frames(pg, 3)
        txt = lambda sel: pg.evaluate(f"(document.querySelector('.pnl.map {sel}')||{{}}).textContent||''")
        def opens():
            wait_for_js(pg, "!!window.QTOOLS && !!QTOOLS.flowBoot")
            pg.evaluate("document.querySelector('.pnl.map [data-mz=ftab]').click()")
            wait_for_js(pg, "!!document.querySelector('.pnl.map .mzft-t tbody tr')")
            btn = pg.evaluate("(b => b && [b.textContent, b.disabled, b.title])(document.querySelector('.pnl.map [data-ft=opt]'))")
            assert btn and btn[0] == "Variants" and btn[1] is False and len(btn[2]) <= 90, btn
            wait_for_js(pg, "(async () => { const d = await navigator.storage.getDirectory(); try { const i = await (await d.getDirectoryHandle('mzlab')).getDirectoryHandle('idx'); let n = 0; for await (const k of i.keys()) if (/\\.mzidx$/.test(k) && !/\\.cen\\.mzidx$/.test(k)) n++; return n >= 2; } catch (e) { return false; } })()")
        step("the panel has «Variants», short, with its tooltip", opens)
        def ranked():
            before = pg.evaluate("JSON.stringify(" + FT + ".F.findStep(" + FT + ".S.plan, 'features.detect').params || {})")
            pg.evaluate("document.querySelector('.pnl.map [data-ft=opt]').click()")
            wait_for_js(pg, "/ranked|Stopped|stopped/.test((document.querySelector('.pnl.map .mzft-s')||{}).textContent||'')", timeout=600000)
            assert txt(".mzft-s").startswith("Trials ranked"), txt(".mzft-s")
            rows = pg.evaluate("document.querySelectorAll('.pnl.map .mzft-v tbody tr').length")
            doc = json.loads(pg.evaluate(FT + ".opt"))
            assert rows == len(doc["trials"]) == doc["planned"] == doc["done"] and rows >= 10, (rows, doc["planned"])
            assert pg.evaluate("JSON.stringify(" + FT + ".F.findStep(" + FT + ".S.plan, 'features.detect').params || {})") == before, "nothing is applied before «Use»"
        step("«Variants» runs every trial and ranks them; nothing is applied", ranked)
        def cli():
            out = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "estimate", *[str(f) for f in FILES], "--optimize", "--json"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
            want = re.sub(r',"citation":"[^"]*"}$', "}", out.strip())       # the CLI adds its citation as the last member, nothing else
            web = pg.evaluate(FT + ".opt")
            at = next((i for i, (a, c) in enumerate(zip(web, want)) if a != c), min(len(web), len(want)))
            assert web == want, ("site", web[max(0, at - 120):at + 120], "cli", want[max(0, at - 120):at + 120])
        step("the ranked answer is the bytes of mzlab-cli estimate --optimize --json (without its citation)", cli)
        def use():
            doc = json.loads(pg.evaluate(FT + ".opt")); best = doc["trials"][0]["params"]
            pg.evaluate("document.querySelector('.pnl.map .mzft-v [data-use=\"0\"]').click()")
            wait_for_js(pg, "[...document.querySelectorAll('.pnl.map .mzft-t tbody tr')].find(t => t.cells[1].textContent === 'floor').cells[3].textContent === 'typed here'")
            got = pg.evaluate("(" + FT + ".F.findStep(" + FT + ".S.plan, 'features.detect').params || {})")
            assert got.get("floor") == best["floor"] and got.get("min_height") == best["min_height"], (got, best)
            assert pg.evaluate("document.querySelectorAll('.pnl.map .mzft-v tbody tr').length") == len(doc["trials"]), "the ranked trials stay under the panel"
            assert pg.evaluate("document.activeElement && document.activeElement.dataset.ft") == "opt", "focus goes back to the button"
        step("«Use» puts the best trial's values in the panel as typed values", use)
        b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
