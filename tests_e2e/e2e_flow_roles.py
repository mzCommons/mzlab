"""The roles and the times of the files in the Files step of Flow (#7755), with the real engine: a series C0, C2, C5 is read from the names; without a file to compare with
the page says so before Start and gives the role with one menu; what is changed there is in the sample table of Data, and a time written in the table reaches the plan.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_roles.py"""
# covers: flow/lazy/flow-button.js, flow/lazy/flow-button-files.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-roles.js, flow/lazy/flow-web-batch.js, mzlab/web/ruoli-carica.js, mzlab/web/ruoli-celle.js
import os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(HERE)); import lib
lib.AUTO_TIMES = False      # the raw proposals
expect.set_options(timeout=20000)      # a plan asked on a loaded computer takes more than the 5 s of Playwright

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_roles_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

def files(*names):
    """The example runs under other names; a byte more in each, or the page takes them for copies."""
    out = []
    for k, n in enumerate(names):
        p = tmp / (n + ".mzML"); src = ROOT / "mzlab" / "web" / "esempi" / ("HRMS-10min.mzML" if k else "HRMS-0min.mzML")
        p.write_bytes(src.read_bytes() + b"\n" * k); out.append(p)
    return out
SERIES, PLAIN = files("C0_Lamp", "C2_Lamp", "C5_Lamp"), files("Lamp_a", "Lamp_b", "Lamp_c")

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)

# a slow computer: the answer with the times of the names comes while the engine still opens the files
SLOW = """(() => { const f = window.fetch, late = (r, ms) => r.then(async x => { await new Promise(z => setTimeout(z, ms)); return x; });
  window.fetch = (u, o) => { const s = String(u && u.url || u), r = f(u, o); return /samples\\/propose/.test(s) ? late(r, 700) : /api\\/explore/.test(s) ? late(r, 1500) : r; }; })()"""

try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def page(names, slow=False):
            """A browser with a storage of its own, on the Flow page, with the files open and their list open."""
            pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page(); pg.set_default_timeout(60000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached")
            if slow:
                pg.wait_for_function("window.qqReady === true"); pg.evaluate(SLOW)
            pg.set_input_files("#pick", [str(f) for f in names])
            lib.loaded(pg)
            pg.locator("#flow-start").click()
            return pg
        role = lambda pg, n: pg.get_by_label(f"Role of {n}.mzML")
        time = lambda pg, n: pg.get_by_label(f"Time of {n}.mzML, in minutes")
        row = lambda pg, n: pg.evaluate("n => { const f = ST.files.find(x => x.name === n + '.mzML'); return [f.role, f.time ?? null]; }", n)
        def molecule(pg):
            pg.get_by_label("One molecule").check()
            box = pg.locator(".flow-molecule input:visible").first; box.fill("timolol")
            expect(box).to_have_attribute("aria-expanded", "true")
            box.press("ArrowDown"); box.press("Enter")
            expect(pg.locator(".flow-tp-said")).to_contain_text("[M+H]+")

        def series():
            pg = page(SERIES)
            expect(role(pg, "C0_Lamp")).to_have_value("t0"); expect(time(pg, "C0_Lamp")).to_have_value("0")
            expect(role(pg, "C5_Lamp")).to_have_value("sample"); expect(time(pg, "C5_Lamp")).to_have_value("5")
            molecule(pg); expect(pg.locator(".flow-need")).to_be_hidden()
            assert pg.evaluate("QTOOLS.guided.setting('x').parts[0].value") == "", "before the plan a file has no role"
            # two files left show no series: the times of the table hold
            pg.locator("#flow-review").get_by_label("C2_Lamp.mzML", exact=True).uncheck()
            expect(pg.locator("#flow-step-files")).to_contain_text("2 files"); expect(role(pg, "C0_Lamp")).to_have_value("t0"); expect(time(pg, "C5_Lamp")).to_have_value("5")
            expect(pg.locator(".flow-need")).to_be_hidden()
            pg.context.close()
        step("a series C0, C2, C5 gives the time zero and the times", series)

        def slow_open():
            pg = page(SERIES, slow=True); got = [row(pg, n) for n in ("C0_Lamp", "C2_Lamp", "C5_Lamp")]
            assert got == [["sample", 0], ["sample", 2], ["sample", 5]], ("the table of Data", got)
            expect(role(pg, "C0_Lamp")).to_have_value("t0"); expect(time(pg, "C5_Lamp")).to_have_value("5")
            pg.context.close()
        step("on a slow computer the times read from the names while the files open are kept", slow_open)

        def missing():
            pg = page(PLAIN); need = pg.locator(".flow-need")
            expect(role(pg, "Lamp_a")).to_have_value("sample"); expect(need).to_be_hidden()
            molecule(pg)
            expect(need).to_contain_text("No untreated file to compare with"); expect(pg.locator("#flow-review")).not_to_contain_text("the search for products needs a file")
            if os.environ.get("MZLAB_SHOT"): pg.screenshot(path=os.environ["MZLAB_SHOT"], full_page=True)
            pg.get_by_role("button", name="Start", exact=True).click()          # it goes to what is missing, nothing runs
            expect(pg.get_by_label("Untreated file")).to_be_focused(); expect(pg.locator("#flow-running")).to_have_count(0)
            pg.get_by_label("Untreated file").select_option("Lamp_a.mzML")
            expect(need).to_be_hidden(); expect(role(pg, "Lamp_a")).to_have_value("t0"); expect(pg.locator("#flow-step-files")).to_contain_text("1 time zero, 2 sample")
            assert row(pg, "Lamp_a") == ["sample", 0], row(pg, "Lamp_a")
            time(pg, "Lamp_b").fill("7.5"); time(pg, "Lamp_b").press("Tab")
            pg.wait_for_function("ST.files.find(x => x.name === 'Lamp_b.mzML').time === 7.5"); expect(time(pg, "Lamp_b")).to_have_value("7.5")
            # a plan that comes back for another file leaves a time being typed, and a refused one, as they are
            other = lambda m: (pg.evaluate("m => samplesEdit([{ file: 'Lamp_b.mzML', time: m }])", m), expect(time(pg, "Lamp_b")).to_have_value(str(m)))
            time(pg, "Lamp_c").press_sequentially("3"); other(8.5); expect(time(pg, "Lamp_c")).to_have_value("3")
            time(pg, "Lamp_c").fill("-2"); time(pg, "Lamp_c").press("Tab"); expect(time(pg, "Lamp_c")).to_have_attribute("aria-invalid", "true")
            other(7.5); expect(time(pg, "Lamp_c")).to_have_value("-2"); expect(time(pg, "Lamp_c")).to_have_attribute("aria-invalid", "true")
            role(pg, "Lamp_c").select_option("blank"); expect(time(pg, "Lamp_c")).to_be_hidden()
            role(pg, "Lamp_a").select_option("sample"); expect(role(pg, "Lamp_a")).to_have_value("sample"); assert row(pg, "Lamp_a") == ["sample", None], row(pg, "Lamp_a")
            role(pg, "Lamp_a").select_option("t0"); expect(role(pg, "Lamp_a")).to_have_value("t0")
            # the run ends whole and its sample list has the times
            pg.get_by_role("button", name="Start", exact=True).click()
            expect(pg.locator("#flow-review-title")).to_have_text("Flow results", timeout=90000); expect(pg.locator("#flow-review")).to_contain_text("Product")
            got = pg.evaluate("""async () => { let d = await navigator.storage.getDirectory(); for (const s of ['mzlab', 'flow', 'batch', 'g1']) d = await d.getDirectoryHandle(s);
              const h = await d.getFileHandle('samples.json'); return JSON.parse(await (await h.getFile()).text()).samples.map(s => [s.file, s.kind, s.time_min ?? null]); }""")
            assert ["Lamp_b.mzML", "sample", 7.5] in got, got
            # a role changed after the run: the results say that they are not up to date, until the table is as it was
            stale = pg.locator("#flow-review [role=status]", has_text="sample table changed")
            expect(stale).to_have_count(0)
            pg.evaluate("samplesEdit([{ file: 'Lamp_c.mzML', role: 'qc' }])"); expect(stale).to_be_visible()
            pg.evaluate("samplesEdit([{ file: 'Lamp_c.mzML', role: 'blank' }])"); expect(stale).to_have_count(0)
            pg.context.close()
        step("without a file to compare with the page says so before Start, and one choice puts it right", missing)

        def several():
            pg = page(SERIES); ticks = pg.locator(".flow-file input[type=checkbox]")
            bar = pg.get_by_role("group", name="Role and time of selected files"); name = lambda n: pg.get_by_role("button", name=f"{n}.mzML", exact=True)
            many, minutes, go = bar.get_by_label("Role of selected files"), bar.get_by_label("Time of selected files, in minutes"), bar.get_by_role("button", name="Apply")
            expect(time(pg, "C5_Lamp")).to_have_value("5"); expect(bar).to_have_count(0)      # nothing selected, nothing to set
            shown = list(dict.fromkeys(pg.evaluate("E.files.map(f => f.color)")))
            assert len(shown) == ticks.count() == len(SERIES), shown       # a tick has the colour of its file in Data, which lists a file once per polarity
            assert ticks.evaluate_all("l => l.map(x => getComputedStyle(x).accentColor)") == pg.evaluate("l => l.map(c => { const d = document.createElement('i'); d.style.color = c; return d.style.color; })", shown)
            tick = pg.locator("#flow-review").get_by_label("C2_Lamp.mzML", exact=True)
            top = pg.locator(".flow-files-list").bounding_box()["y"]; name("C2_Lamp").click(); name("C5_Lamp").click(modifiers=["Shift"])
            assert pg.locator(".flow-files-list").bounding_box()["y"] == top, "the list moved"
            expect(bar).to_contain_text("2 selected"); expect(tick).to_be_checked(); expect(go).to_be_disabled()      # the names select, the ticks choose the run
            minutes.fill("x"); go.click(); expect(minutes).to_have_attribute("aria-invalid", "true"); expect(minutes).to_be_focused()
            minutes.fill("20"); minutes.press("Enter")
            for n in ("C2_Lamp", "C5_Lamp"): expect(time(pg, n)).to_have_value("20"); assert row(pg, n) == ["sample", 20], row(pg, n)
            expect(bar).to_have_count(0); expect(name("C2_Lamp")).to_be_focused(); assert row(pg, "C0_Lamp") == ["sample", 0], row(pg, "C0_Lamp")
            name("C2_Lamp").press("Control+z")          # one step for both
            expect(time(pg, "C2_Lamp")).to_have_value("2"); expect(time(pg, "C5_Lamp")).to_have_value("5")
            name("C0_Lamp").press("Enter"); name("C2_Lamp").press(" ")
            minutes.fill("bad"); minutes.press("Enter"); expect(minutes).to_have_attribute("aria-invalid", "true")
            many.select_option("blank"); expect(minutes).to_be_disabled(); go.click()
            for n in ("C0_Lamp", "C2_Lamp"): expect(role(pg, n)).to_have_value("blank")
            name("C5_Lamp").click()
            expect(minutes).to_be_enabled(); expect(minutes).to_have_value(""); expect(minutes).to_have_attribute("aria-invalid", "false")
            name("C5_Lamp").press("Escape"); expect(bar).to_have_count(0)
            pg.context.close()
        step("the names of the files select them for one role or time, written as one step", several)

        def table():
            pg = page(PLAIN); pg.locator('#nav [data-v="data"]').first.evaluate("e => e.click()")
            pg.locator("#samptab").click()
            cell = lambda n, k: pg.locator("#flist tr", has_text=n).locator(f"[data-k={k}]")
            cell("Lamp_a", "type").select_option("t0")
            expect(cell("Lamp_a", "type")).to_have_value("t0"); expect(cell("Lamp_a", "time")).to_have_value("0")      # the column of the times shows by itself
            cell("Lamp_c", "time").fill("12"); cell("Lamp_c", "time").press("Tab"); expect(cell("Lamp_c", "time")).to_have_value("12")
            pg.locator("#flow-start").click()
            expect(role(pg, "Lamp_a")).to_have_value("t0"); expect(time(pg, "Lamp_c")).to_have_value("12")
            pg.context.close()
        step("the table of Data has the time zero, and its times reach Flow", table)
        b.close()
finally:
    srv.kill(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
