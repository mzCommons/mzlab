"""«Identify all the MS2»: search, filters and row decisions (LIB-ALL-TRIAGE, #6332). The library is made of the synthetic file itself, with invented names in two files.
A, X and S mark the focused row, again clears; the counters cover every row, the ledger gets each step, Excel can carry the accepted rows only, and order and levels never move."""
# covers: mzlab/web/libreria-triage.js, mzlab/web/libreria-finestra.js, mzlab/web/libreria-tutti.js

import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ident_triage.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " | ")[:400]))
D = synth("identtriage")
r = Run(port=8968, wd="/tmp/wd_identtriage")
SHOTS = get_env("TRIAGE_SHOTS")
def shot(pg, name):
    if SHOTS: pg.screenshot(path=f"{SHOTS}/{name}.png")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        rows = lambda: pg.locator("#li-list tr.row").count()
        names = lambda: pg.locator("#li-list tr.row td.nm").evaluate_all("r => r.map(x => x.firstChild.textContent.trim())")
        levels = lambda: pg.locator("#li-list tr.row .lvb").all_inner_texts()
        only = lambda s: pg.locator(f'#li-tri [data-only="{s}"]')
        counts = lambda: [only(s).locator("b").inner_text() for s in ("assigned", "rejected", "provisional")]
        ledger = lambda: pg.evaluate("import(new URL('static/libreria-registro.js', location.href).href).then(m => JSON.parse(m.sessionLedger.exportRows().json).rows)")
        def table():
            texts = pg.evaluate("""(async()=>{const k=E.files.find(f=>f.kind==='ms2').k, d=await J('api/dda?k='+k), seen=new Set(), out=['','']; let n=0;
              for (let i=0;i<d.sid.length&&n<12;i++){const t=d.tgt[i]; if(!t||seen.has(t))continue; seen.add(t); const s=await J('api/scan?k='+k+'&sid='+d.sid[i]); if(s.mz.length<4)continue;
                const key=String.fromCharCode(65+n).repeat(14)+'-UHFFFAOYSA-N';
                out[n%2]+='Name: Test compound '+(n+1)+'\\nPrecursorMZ: '+t+'\\nPrecursor_type: [M+H]+\\nIon_mode: Positive\\nFormula: C'+(10+n)+'H10\\nInChIKey: '+key+'\\nNum Peaks: '+s.mz.length+'\\n'+s.mz.map((m,j)=>m.toFixed(5)+' '+s.y[j].toFixed(1)).join('\\n')+'\\n\\n'; n++;}
              return out})()""")
            for i, x in enumerate(texts): pg.evaluate("(async ([t, n])=>{await LIB.call('add',{file:new File([t],n)})})(%s)" % json.dumps([x, f"part{i + 1}.msp"]))
            pg.evaluate("LIB.identifyAll(E.files.find(f=>f.kind==='ms2').k)"); pg.wait_for_selector("#li-list tr.row", timeout=60000)
            assert rows() >= 4 and pg.is_visible("#li-tri"), rows()
            assert pg.evaluate("(() => { const L = document.querySelector('#li-list'); return L.scrollWidth - L.clientWidth; })()") <= 1, "no horizontal overflow"
            shot(pg, "desktop-1440")
        step("the table opens with the bar over it", table)
        def filters():
            n0, first, whole = rows(), names()[0], pg.inner_text("#li-n"); full = whole.split(" of ")[1]
            pg.fill("#li-q", first.upper()); assert 1 <= rows() < n0 and all(first in x for x in names()), names()
            assert pg.evaluate("document.activeElement.id") == "li-q" and pg.inner_text("#li-n").split(" of ")[1] == full and pg.inner_text("#li-n") != whole, "typing keeps the focus; the count says how many spectra there are"
            mz = pg.locator("#li-list tr.row td.num:nth-child(2)").first.inner_text()
            pg.fill("#li-q", mz); assert rows() >= 1 and first in names()
            ik = pg.locator("#li-list tr.row td.nm").first.get_attribute("title"); pg.fill("#li-q", ik); assert rows() >= 1 and set(names()) == {first}, names()
            pg.fill("#li-q", "no such compound"); assert rows() == 0 and "No row passes the filters" in pg.inner_text("#li-list")
            pg.click("#li-reset"); assert rows() == n0 and pg.input_value("#li-q") == ""
            opts = pg.locator('#li-tri [data-tri="lib"] option').all_inner_texts(); assert len(opts) == 3, opts
            pg.select_option('#li-tri [data-tri="lib"]', index=1); a = rows(); pg.select_option('#li-tri [data-tri="lib"]', index=2); assert 0 < a < n0 and a + rows() == n0, (a, rows(), n0)
            pg.click("#li-reset"); pg.fill('#li-tri [data-tri="peaks"]', "9999"); assert rows() == 0
            pg.fill('#li-tri [data-tri="peaks"]', ""); pg.fill('#li-tri [data-tri="ent"]', "0,1"); assert rows() == n0, "a decimal comma is read"
            pg.fill('#li-tri [data-tri="ent"]', "1.5"); assert rows() == 0; pg.click("#li-reset"); assert rows() == n0
        step("search by name, m/z and InChIKey; entropy, peaks and library; Reset", filters)
        def keys():
            nm, lv = names(), levels(); assert counts() == ["0", "0", "0"] and not ledger(), "nothing is decided by the program"
            row = pg.locator("#li-list tr.row"); row.nth(0).focus(); pg.keyboard.press("a"); pg.keyboard.press("ArrowDown"); pg.keyboard.press("X"); pg.keyboard.press("ArrowDown"); pg.keyboard.press("s")
            assert counts() == ["1", "1", "1"] and pg.locator("#lw-back").count() == 0, "the arrows move without opening a row"
            assert [row.nth(i).locator("td.lw-dec").get_attribute("data-dec") for i in range(4)] == ["assigned", "rejected", "provisional", ""]
            pg.keyboard.press("s"); assert counts() == ["1", "1", "0"], "the same key clears"
            row.nth(2).locator('[data-mark="provisional"]').click(); assert counts() == ["1", "1", "1"] and pg.locator("#lw-back").count() == 0, "a button marks without opening the row"
            assert names() == nm and levels() == lv, "order and levels stay"
            L = ledger(); assert [x["status"] for x in L] == ["assigned", "rejected", "provisional", "cleared", "provisional"], L
            assert L[4]["revision"] == 3 and L[0]["name"] == nm[0] and L[0]["mode"] == "identity" and L[0]["proposedLevel"] and L[0]["decidedLevel"] is None, L[0]
            pg.focus("#li-q"); pg.keyboard.type("axs"); assert counts() == ["1", "1", "1"] and pg.input_value("#li-q") == "axs", "letters typed in a field are text"
            assert rows() == 0 and counts() == ["1", "1", "1"], "a filter does not hide that decisions exist"
            pg.click("#li-reset"); shot(pg, "desktop-decided")
        step("A, X and S mark the focused row, the ledger gets every step", keys)
        def state():
            n0 = rows(); only("rejected").click(); assert rows() == 1 and only("rejected").get_attribute("aria-pressed") == "true"
            pg.locator("#li-list tr.row").first.focus(); pg.keyboard.press("x"); assert rows() == 0 and counts()[1] == "0" and pg.evaluate("document.activeElement.id") == "li-q", "the row left the list, the focus is not lost"
            only("rejected").click(); assert rows() == n0
            pg.locator("#li-list tr.row").first.focus(); pg.keyboard.press("Enter"); pg.wait_for_selector("#lw-back", timeout=60000); pg.click("#lw-back"); pg.wait_for_selector("#li-list tr.row", timeout=10000)
            assert counts() == ["1", "0", "1"], "back from a row the decisions are there"
        step("a counter lists only its rows; opening a row and coming back keeps the decisions", state)
        def excel():
            total = rows()
            def sheet(sel):
                pg.click("#lw-dl summary")
                with pg.expect_download() as dl: pg.click(sel)
                wb = xlsx_openpyxl(dl.value.path()); ws = wb.worksheets[0]; t = [[c.value for c in x] for x in ws.iter_rows()]
                at = next(i for i, x in enumerate(t) if "Decision" in x); return [dict(zip(t[at], x)) for x in t[at + 1:] if any(x)]
            full = sheet("#li-xlsx"); assert len(full) >= total and sorted({x["Decision"] or "" for x in full}) == ["", "accepted", "to review"], full[:2]
            ok = sheet("#li-xlsx-ok"); assert [x["Decision"] for x in ok] == ["accepted"], ok
        step("Excel carries the decisions; «accepted only» carries the accepted rows", excel)
        def views():
            for w, hh, n in ((1280, 800, "desktop-1280"), (1180, 820, "tablet-landscape"), (820, 1180, "tablet-portrait")):
                pg.set_viewport_size({"width": w, "height": hh}); frames(pg, 3); shot(pg, n)
                over = pg.evaluate("(() => { const b = document.querySelector('#li-tri'), d = document.querySelector('#libwhat'); return [b.scrollWidth - b.clientWidth, d.scrollWidth - d.clientWidth] })()"); assert max(over) <= 1, (n, over)
                small = pg.evaluate("[...document.querySelectorAll('#li-tri button,#li-tri select,td.lw-dec button')].filter(b => b.offsetParent && (b.offsetWidth < 24 || b.offsetHeight < 24)).length"); assert small == 0, (n, small)
            pg.set_viewport_size({"width": 1440, "height": 900})
            pg.click("#li-dock"); pg.wait_for_selector("#libwhat.lw-dock #li-list tr.row", timeout=10000); frames(pg, 3)
            before = counts(); pg.locator("#li-list tr.row").nth(3).click(); wait_for_js(pg, "!!document.querySelector('#li-list tr.row.sel')")
            pg.click('#li-tri [data-act="rejected"]'); assert counts()[1] == str(int(before[1]) + 1), "docked, the bar decides on the selected row"
            assert pg.evaluate("(() => { const b = document.querySelector('#li-list tr.row.sel td.lw-dec button[aria-pressed=true]'), r = b.getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) === b })()"), "the decision can be seen in the row"
            wide = pg.locator("#li-list tr.row td.nm").first.evaluate("e => e.offsetWidth"); assert wide >= 70, ("the names keep their room", wide)
            gap = pg.evaluate("(() => { const r = document.querySelector('#li-list tr.row.sel'), a = r.querySelector('.lvb').getBoundingClientRect(), b = r.querySelector('td.lw-dec button[aria-pressed=true]').getBoundingClientRect(); return [b.top - a.bottom, r.getBoundingClientRect().bottom - b.bottom] })()"); assert min(gap) >= 0, ("the decision stands under the level", gap)
            shot(pg, "docked"); pg.click("#li-dock")
        step("no overflow and targets of 24 px at desktop and tablet sizes; docked, the bar has the three buttons", views)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
