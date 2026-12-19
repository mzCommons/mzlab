"""Semi-quantitative estimate in the feature-table panel (mappa-tabella-semi.js): after Run, a short field takes the standards (`row, concentration`), «Estimate» adds the step
quant.semi_estimate to the plan and shows the estimate with its 90 % interval under the panel (never a calibrated value); a wrong line is named; the CSV the button downloads
is the one `mzlab-cli flow run` makes from the plan and the same standards file. Needs the built site with the .wasm of mzFinder and cargo. LR example files."""
# covers: mzlab/web/mappa-tabella-semi.js, mzlab/web/mappa-tabella-run.js, flow/lazy/flow-web-semi.js
import sys, os, shutil, subprocess, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
FILES = [EX / "FullScan-0min.mzML", EX / "FullScan-30min.mzML"]
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
_man = ROOT / "site" / "static" / "wasm-feat" / "manifest.json"
if not (_man.is_file() and '"feat"' in _man.read_text(encoding="utf-8")): build_feat(ROOT / "site" / "static")
if not shutil.which("cargo"): raise SystemExit("cargo is required for the CLI parity step")
r = Run(port=8899, wd="/tmp/wd_mappa_semi")
M = "E.panels.find(q=>q.type==='map')"
FT = M + "._mz.ft"
SQ = ".pnl.map .mzft-q"
try:
    with tempfile.TemporaryDirectory() as work, sync_playwright() as p:
        FILES = [Path(shutil.copy2(f, Path(work) / ("batch," + f.name))) for f in FILES]
        b = p.chromium.launch(); r.b = b
        ctx = b.new_context(locale="en-US", viewport={"width": 1440, "height": 950}, accept_downloads=True)
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.dev.flow','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        pg.set_input_files("#pick", [str(f) for f in FILES]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=2")
        pg.click("#opbtn"); ready(pg)
        pg.click("#np-map"); ready(pg)
        pg.evaluate("document.querySelectorAll('#tour-invito button').forEach(b => b.textContent.trim() === 'Not now' && b.click())")
        pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); frames(pg, 3)
        wait_for_js(pg, "!!window.QTOOLS && !!QTOOLS.flowBoot")
        pg.evaluate("document.querySelector('.pnl.map [data-mz=ftab]').click()")
        wait_for_js(pg, "!!document.querySelector('.pnl.map .mzft-t tbody tr')")
        pg.evaluate("document.querySelector('.pnl.map [data-ft=run]').click()")
        wait_for_js(pg, "/^Done/.test((document.querySelector('.pnl.map .mzft-s')||{}).textContent||'')")
        wait_for_js(pg, f"!!document.querySelector('{SQ} details')")
        ids = pg.evaluate("FEATMAP.rows().map(r => r.id)")
        def wrong_line():
            pg.evaluate(f"document.querySelector('{SQ} details').open = true")
            pg.fill(f"{SQ} [data-sq=std]", "1, 5\nabc")
            pg.click(f"{SQ} [data-sq=run]")
            assert "Line 2" in pg.evaluate(f"document.querySelector('{SQ} [data-sq=say]').textContent")
            pg.fill(f"{SQ} [data-sq=std]", "1, 5")
            pg.click(f"{SQ} [data-sq=run]")
            assert "at least 2" in pg.evaluate(f"document.querySelector('{SQ} [data-sq=say]').textContent")
        step("a wrong or short standards list is named, nothing runs", wrong_line)
        def estimate():
            assert len(ids) >= 4, ids
            pg.fill(f"{SQ} [data-sq=std]", f"{ids[0]}, 5\n{ids[1]}; 20\n{ids[2]}=80")
            pg.fill(f"{SQ} [data-sq=unit]", "ug/L")
            pg.click(f"{SQ} [data-sq=run]")
            wait_for_js(pg, f"!!document.querySelector('{SQ} table tbody tr')")
            assert pg.evaluate(f"/^Done/.test(document.querySelector('.pnl.map .mzft-s').textContent)")
            head = pg.evaluate(f"[...document.querySelectorAll('{SQ} thead th')].map(t => t.textContent)")
            assert head[4:7] == ["Estimate", "Low", "High"], head
            note = pg.evaluate(f"document.querySelector('{SQ} .mzft-c').textContent")
            assert "90 %" in note and "Never a calibrated value" in note and "ug/L" in note, note
            std = pg.evaluate(f"[...document.querySelectorAll('{SQ} tbody tr')].filter(t => t.cells[8].textContent === 'standard').length"); assert std == 3, std
            fed = pg.evaluate(f"[...document.querySelectorAll('{SQ} tbody tr')].filter(t => t.cells[4].textContent !== '' && t.cells[8].textContent !== 'standard').length"); assert fed >= 1, (fed, pg.evaluate(f"{FT}.S.samplesJson['standards.csv']"), pg.evaluate(f"document.querySelector('{SQ} tbody').innerText")[:300].replace(chr(10), '|'))
        step("Estimate: the interval is shown, standards are marked, the note says it is not calibrated", estimate)
        def cli():
            tmp = Path(tempfile.mkdtemp()); data = tmp / "in"; data.mkdir()
            for f in FILES: shutil.copy2(f, data / f.name)
            (data / "standards.csv").write_text(pg.evaluate(f"{FT}.S.samplesJson['standards.csv']"), encoding="utf-8")
            with pg.expect_download() as d: pg.evaluate("document.querySelector('.pnl.map [data-ft=plan]').click()")
            plan = tmp / "plan.mzflow.json"; d.value.save_as(str(plan))
            with pg.expect_download() as d: pg.evaluate(f"document.querySelector('{SQ} [data-sq=csv]').click()")
            web = d.value
            webp = tmp / "web.csv"; web.save_as(str(webp))
            out = tmp / "run"
            pr = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(plan), "--in", str(data), "--out", str(out)], cwd=ROOT, capture_output=True, text=True)
            assert pr.returncode == 0, "cli exit %d: %s" % (pr.returncode, (pr.stderr or pr.stdout)[-300:].replace(chr(10), "|"))
            sid = pg.evaluate(f"{FT}.semiId"); cands = [f for f in out.rglob("*.csv") if f.name.startswith(sid)]; assert cands, (sid, sorted(str(f.relative_to(out)) for f in out.rglob("*")))[:1]; got = cands[0].read_text(encoding="utf-8")
            assert got == webp.read_text(encoding="utf-8"), (got[:300], webp.read_text()[:300])
        step("the CSV is the one mzlab-cli flow run makes from the same plan", cli)
        b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s_ in steps: print(" ", s_)
r.report()
