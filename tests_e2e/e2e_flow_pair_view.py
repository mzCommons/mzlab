"""Flow, the view of a pair/1 (features.pair; flow/lazy/flow-views-pair.js): the golden answer of the synthetic pair of tables (crates/mzlab-feat/tests/data/pair/pair.json) opens as a table with one line per
pair (neutral mass, mass error in Da and ppm, RT difference, rule, mutual) and the rows left without a partner of each side; the columns neutral mass and |RT difference| sort (aria-sort, reverse, the file order);
a file that is no pair/1 is named; the files a web run kept in OPFS are offered as buttons on a «Pair polarities» node and open the same view; no axe violation, targets of 24 px.
Builds the site (no .wasm: the view is JS only). Run from the repo root: python3 tests_e2e/e2e_flow_pair_view.py"""
# covers: flow/
import json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, Steps
PORT = free_port(); step = steps = Steps(); errs = []

DOC = (ROOT / "crates" / "mzlab-feat" / "tests" / "data" / "pair" / "pair.json").read_text(encoding="utf-8")
GOLD = json.loads(DOC)
tmp = Path(tempfile.mkdtemp(prefix="flow_pair_view_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
AXE = lib.axe_path()
OPEN = """async ([label, text]) => {
  await FLOW.openResult({ type: 'report', label, text: async () => text });
}"""
# the pair ids of the rows drawn, in order
ROWS = "() => [...document.querySelectorAll('.flx-res [data-pair=pairs] tbody tr')].map(r => r.dataset.pos + '/' + r.dataset.neg)"
# the files of a web run, as flow-web-pair.js keeps them
KEEP = """async ([id, doc, csv]) => {
  let d = await navigator.storage.getDirectory();
  for (const p of ['mzlab', 'flow']) d = await d.getDirectoryHandle(p, { create: true });
  for (const [n, t] of [[id + '.pair.json', doc], [id + '.csv', csv]]) { const w = await (await d.getFileHandle(n, { create: true })).createWritable(); await w.write(t); await w.close(); }
}"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}).new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=60000); pg.click('#nav button[data-v="flow"]'); pg.wait_for_selector("#flx-root", timeout=30000)
        wait_for_js(pg, "window.FLOW && FLOW.VIEWS && FLOW.VIEWS.some(v => v.id === 'pair')")

        def table():
            pg.evaluate(OPEN, ["pair.json", DOC]); pg.wait_for_selector(".flx-res [data-pair=pairs] table", timeout=20000)
            assert pg.locator(".flx-res h3").inner_text().startswith("Polarity pairs: pair.json"), pg.locator(".flx-res h3").inner_text()
            c = GOLD["counts"]
            assert pg.locator("[data-pair=counts]").inner_text() == f"{len(GOLD['pairs'])} pairs ({c['mutual']} mutual) from {c['pos_rows']} positive and {c['neg_rows']} negative rows.", pg.locator("[data-pair=counts]").inner_text()
            assert "RT within 0.1 min" in pg.locator("[data-pair=rule]").inner_text() and "[M-H]-" in pg.locator("[data-pair=rule]").inner_text()
            head = [h.strip() for h in pg.locator(".flx-res [data-pair=pairs] thead th").all_inner_texts()]
            assert head == ["Positive row", "Negative row", "Rule", "Neutral mass (Da)", "Mass error (Da)", "Mass error (ppm)", "RT positive (min)", "RT negative (min)", "RT difference (min)", "Mutual"], head
            first = [t.strip() for t in pg.locator(".flx-res [data-pair=pairs] tbody tr").first.locator("td").all_inner_texts()]
            assert first == ["1", "1", "[M+H]+ / [M-H]-", "180.06339", "-0.00001", "-0.04", "5.00", "5.03", "0.03", "yes"], first
            assert pg.locator(".flx-res [data-pair=pairs] caption").inner_text() == "Pairs: 2 of 2 rows"
        step("the golden pair/1 opens as a table: one line per pair with mass, errors in Da and ppm, RT difference, rule and mutual", table)

        def unmatched():
            pos = pg.locator("[data-pair=unmatched-pos]"); neg = pg.locator("[data-pair=unmatched-neg]")
            assert "Positive rows without a partner: 1" in pos.inner_text() and "311.2073" in pos.inner_text() and "3.10" in pos.inner_text(), pos.inner_text()
            assert "Negative rows without a partner: 2" in neg.inner_text() and "309.1927" in neg.inner_text() and "9.90" in neg.inner_text(), neg.inner_text()
        step("the rows left without a partner are listed on each side", unmatched)

        def sorts():
            assert pg.evaluate(ROWS) == ["1/1", "2/2"]
            mass = pg.locator('[data-sort=mass]'); drt = pg.locator('[data-sort=drt]')
            th = lambda k: pg.locator(f'[data-sort={k}]').locator("xpath=..").get_attribute("aria-sort")
            assert th("mass") == "none" and th("drt") == "none"
            drt.click(); assert pg.evaluate(ROWS) == ["2/2", "1/1"] and th("drt") == "ascending", (pg.evaluate(ROWS), th("drt"))   # |-0.02| < |0.03|
            drt.click(); assert pg.evaluate(ROWS) == ["1/1", "2/2"] and th("drt") == "descending"
            drt.click(); assert pg.evaluate(ROWS) == ["1/1", "2/2"] and th("drt") == "none", "a third click restores the file order"
            mass.click(); assert pg.evaluate(ROWS) == ["1/1", "2/2"] and th("mass") == "ascending" and th("drt") == "none"
            mass.click(); assert pg.evaluate(ROWS) == ["2/2", "1/1"] and th("mass") == "descending"
            mass.focus(); pg.keyboard.press("Enter"); assert pg.evaluate(ROWS) == ["1/1", "2/2"] and th("mass") == "none", "Enter works as a click"
        step("the columns neutral mass and |RT difference| sort, reverse and return to the file order, by mouse and keyboard", sorts)

        def many():
            doc = dict(GOLD, pairs=[dict(GOLD["pairs"][0], pos=str(i), neg=str(i), neutral_mass=100 + i / 1000) for i in range(620)])
            pg.evaluate(OPEN, ["big.pair.json", json.dumps(doc)]); pg.wait_for_selector(".flx-res [data-pair=pairs] table")
            assert len(pg.evaluate(ROWS)) == 500 and pg.locator(".flx-res [data-pair=pairs] caption").inner_text() == "Pairs: 500 of 620 rows"
            pg.get_by_role("button", name="Show all 620 rows").click(); assert len(pg.evaluate(ROWS)) == 620
        step("a long list draws the first rows and a button draws them all", many)

        def other():
            pg.evaluate(OPEN, ["x.pair.json", json.dumps({"schema": "pair/2"})])
            pg.wait_for_selector(".flx-res [role=alert]"); assert "x.pair.json is not a pair/1 document" in pg.locator(".flx-res [role=alert]").inner_text()
            pg.evaluate(OPEN, ["empty.pair.json", json.dumps(dict(GOLD, pairs=[], counts=dict(GOLD["counts"], pairs=0, mutual=0)))])
            pg.wait_for_selector("[data-pair=none]"); assert pg.locator("[data-pair=none]").inner_text() == "No pair within the tolerances." and pg.locator(".flx-res [data-pair=pairs]").count() == 0
            assert "Positive rows without a partner: 1" in pg.locator("[data-pair=unmatched-pos]").inner_text(), "the unmatched rows show with no pair"
        step("a file that is no pair/1 is named; a run with no pair says so and still lists the unmatched rows", other)

        def kept():
            pg.evaluate(KEEP, ["pr", DOC, GOLD["csv"]])
            got = pg.evaluate("""() => {
              const S = document.querySelector('.flx-list').__flow;
              S.plan.inputs = [{ name: 'p.mzfeat', sha256: '', type: 'table' }, { name: 'n.mzfeat', sha256: '', type: 'table' }];
              S.plan.steps = [{ id: 'pr', step: 'features.pair@1', in: { pos: 'file:p.mzfeat', neg: 'file:n.mzfeat' } }];
              const node = { ids: ['pr'] }, blocks = FLOW.extraResults.map(f => f(S, node)).filter(Boolean).filter(e => e.dataset.pair === 'kept');
              window.__blk = blocks[0]; return blocks.length;
            }""")
            assert got == 1, got
            wait_for_js(pg, "window.__blk.querySelectorAll('button').length === 2")
            names = pg.evaluate("[...window.__blk.querySelectorAll('button')].map(b => b.title)"); assert names == ["Open pr.pair.json", "Open pr.csv"], names
            pg.evaluate("window.__blk.querySelector('button').click()"); pg.wait_for_selector(".flx-res [data-pair=pairs] table")
            assert pg.evaluate(ROWS) == ["1/1", "2/2"] and pg.locator(".flx-res h3").inner_text() == "Polarity pairs: pr.pair.json"
            pg.evaluate("window.__blk.querySelectorAll('button')[1].click()")
            cap = pg.locator(".flx-res caption", has_text="pr.csv:"); cap.wait_for(timeout=20000)
            assert "pr.csv: 5 of 5 rows" in cap.inner_text(), cap.inner_text()
        step("the files a web run kept in OPFS are buttons on the node: the document opens as the view, the CSV as a table", kept)

        def access():
            pg.evaluate(OPEN, ["pair.json", DOC]); pg.wait_for_selector(".flx-res [data-pair=pairs] table")
            small = pg.evaluate("[...document.querySelectorAll('.flx-res button')].filter(b => { const r = b.getBoundingClientRect(); return r.width < 24 || r.height < 24; }).map(b => (b.dataset.sort || b.className) + ' ' + Math.round(b.getBoundingClientRect().width) + 'x' + Math.round(b.getBoundingClientRect().height))")
            assert not small, small
            if AXE:
                pg.add_script_tag(path=AXE)
                v = pg.evaluate("axe.run('.flx-res', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact]))")
                assert not v, v
        step("the buttons are at least 24 px; axe has no serious or critical violation", access)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
