"""One picker for what a chromatogram plots (canali.js): groups, column names, «TIC + 1», detectors and logs as rows, the pump pressure is drawn when picked,
the keyboard, the targets, and no separate «Channels» button."""
# covers: mzlab/web/canali.js, mzlab/web/tic-ion.js
import sys, os, re
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
step = steps = Steps()
D = HERE / "shots" / "canali_sel_tmp"; D.mkdir(parents=True, exist_ok=True)
F = D / "PUMP_t0.mzML"; ds.full_scan(F, 0, np.random.default_rng(3), pressure=True)
CH = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')"
r = Run(port=8977, wd="/tmp/wd_canali_sel")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(F)]); pg.wait_for_selector("#pick", state="attached")
        pg.click("text=Load data"); ready(pg)
        wait_for_js(pg, f"{CH}.el.querySelector('[data-o=kind]')")
        def one_button():
            n = pg.evaluate(f"{CH}.el.querySelectorAll('[data-o=canali]').length"); assert n == 0, n
            assert pg.evaluate(f"{CH}.el.querySelector('select[data-o=kind]')") is None
            assert pg.evaluate(f"{CH}.el.querySelector('[data-o=kind] .can-bt').textContent") == "TIC"
        step("a single picker, shown as «TIC»; no Channels button", one_button)
        def groups():
            pg.click(".pnl.chrom [data-o=kind]")
            wait_for_js(pg, "document.querySelector('.can-pop:not([hidden]) [role=treeitem]')")
            g = pg.evaluate("[...document.querySelectorAll('.can-pop:not([hidden]) [role=group]')].map(e => e.getAttribute('aria-label'))")
            assert g[0] == "Mass spectrometry" and "Instrument" in g, g
            h = pg.evaluate("[...document.querySelectorAll('.can-pop:not([hidden]) .can-hd span')].map(e => e.textContent)")
            assert h == ["Channel", "Acquisition mode", "Scans", "Time (min)"], h
            rows = pg.locator(".can-pop:not([hidden]) [data-group]")
            assert rows.evaluate_all("rs => rs.slice(0,2).map(r=>[r.dataset.group,r.getAttribute('aria-level'),r.querySelector('.can-et').textContent])") == [
                ["tic", "1", "TIC"], ["bpc", "1", "Base Peak"]]
            # this file has one level, the whole of TIC: its MS¹ row is not listed a second time
            assert pg.evaluate("document.querySelectorAll('.can-pop:not([hidden]) [data-group^=\"ms|1\"]').length") == 0
            assert "scans" in rows.first.get_attribute("aria-description")
            src = pg.evaluate("E.files[0].analog.find(a=>a.kind==='pressure')")
            detail = pg.locator(".can-pop:not([hidden]) [data-kind=press] .can-detail").text_content()
            assert src["id"] in detail and detail.endswith("bar"), (src, detail)      # a pressure is shown in bar whatever the unit of the file, as on its axis
            tic = pg.evaluate("document.querySelector('.can-pop:not([hidden]) [data-group=tic]').title")
            assert tic == "Total ion current: every scan added, all MS levels together", tic          # lang/en/channels.js canali.tip.tic
        step("groups, column names, one TIC row for a one-level file and its hover text", groups)
        def label():
            pg.click(".can-pop:not([hidden]) [data-group=bpc]"); ready(pg)
            t = pg.evaluate(f"{CH}.el.querySelector('[data-o=kind] .can-bt').textContent"); assert t.endswith("+ 1"), t
        step("two channels: the label reads «… + 1»", label)
        def pressure():
            wait_for_js(pg, "document.querySelector('.can-pop:not([hidden])')")
            pg.click(".can-pop:not([hidden]) [data-kind=press]"); ready(pg); frames(pg, 8)
            k = pg.evaluate(f"{CH}.kind"); assert k == "press", k
            v = pg.evaluate(f"(()=>{{const a={CH}._a;return [a.sr.length, a.sr[0].y.length]}})()"); assert v[0] == 1 and v[1] > 10, v
            assert pg.evaluate(f"{CH}.el.querySelector('[data-o=kind] .can-bt').textContent") == "Pump pressure"
        step("the pump pressure is drawn when picked", pressure)
        def back():
            pg.click(".pnl.chrom [data-o=kind]"); wait_for_js(pg, "document.querySelector('.can-pop:not([hidden])')")
            pg.click(".can-pop:not([hidden]) [data-group='tic']"); ready(pg); frames(pg, 6)
            k = pg.evaluate(f"{CH}.kind"); assert k == "tic", k
        step("going back to a channel of scans", back)
        def detector_once():
            # The tree stays open for multi-select. Its rows are separate choices, not header labels.
            tree = pg.locator(".can-pop:not([hidden])")
            for kind, previous, label in (("bpc", "tic", "Base Peak"), ("tic", "bpc", "TIC")):
                tree.locator(f"[data-group={kind}]").click()
                tree.locator(f"[data-group={previous}]").click()
                ready(pg); frames(pg, 6)
                assert pg.evaluate(f"{CH}.kind") == kind
                assert pg.locator(".pnl.chrom [data-o=kind] .can-bt").inner_text() == label
                header = pg.evaluate(f"""() => {{
                    const h = {CH}.el.querySelector('.hd');
                    return h.innerText.replace(h.querySelector('.can-pop')?.innerText || '', '');
                }}""")
                assert re.findall(r"TIC|BPC|Base Peak", header) == [label], header
        step("one detector name per panel header and picker for TIC and BPC", detector_once)
        def keys():
            pg.mouse.move(2, 2); wait_for_js(pg, "document.querySelector('#qtip').hidden")       # the pointer rested on the row it clicked: its tooltip would take this Esc (tooltip.js), not the list
            pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('.can-pop').hidden")
            pg.focus(".pnl.chrom [data-o=kind]"); pg.keyboard.press("ArrowDown")
            wait_for_js(pg, "document.querySelector('.can-pop:not([hidden]) .can-row:focus')")
            assert pg.evaluate("document.activeElement.dataset.group") == "tic"
            pg.keyboard.press("ArrowDown")
            assert pg.evaluate("document.activeElement.dataset.group") == "bpc"
            pg.keyboard.press("Space"); ready(pg)
            assert pg.evaluate(f"{CH}.channels") == ["tic", "bpc"]
            pg.focus(".can-pop:not([hidden]) [data-group=bpc]")
            pg.keyboard.press("Space"); ready(pg)
            assert pg.evaluate(f"CANALI.chosen({CH})") == ["tic"]
            # A focused row may already have its tooltip open on slower machines.
            if pg.is_visible("#qtip"):
                pg.keyboard.press("Escape")
                assert pg.is_visible(".can-pop")
            pg.keyboard.press("Escape"); assert pg.evaluate("document.querySelector('.can-pop').hidden")
            assert pg.evaluate("document.activeElement.dataset.o") == "kind"
        step("keyboard: ArrowDown opens, Escape closes and returns the focus", keys)
        def chip():
            pg.click(".pnl.chrom [data-o=kind]"); wait_for_js(pg, "document.querySelector('.can-pop:not([hidden]) [data-group=bpc]')")
            pg.click(".can-pop:not([hidden]) [data-group=bpc]"); ready(pg)
            pg.click(".can-pop:not([hidden]) [data-group=tic]"); ready(pg)
            assert pg.evaluate(f"CANALI.chosen({CH})") == ["bpc"]
            wait_for_js(pg, "/Base Peak/.test(document.querySelector('#pbar .pbchip').textContent)")
            pg.mouse.move(2, 2); wait_for_js(pg, "document.querySelector('#qtip').hidden")       # as in `keys`: an open tooltip would take this Esc and leave the list open
            pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('.can-pop').hidden")
        step("unticking TIC after adding Base Peak updates the chip of the panel bar", chip)
        def size():
            pg.click(".pnl.chrom [data-o=kind]"); wait_for_js(pg, "document.querySelector('.can-pop:not([hidden])')")
            h = pg.evaluate("Math.min(...[...document.querySelectorAll('.can-pop:not([hidden]) .can-row')].filter(e => e.offsetParent).map(e => e.getBoundingClientRect().height))"); assert h >= 24, h
            b = pg.evaluate(f"{CH}.el.querySelector('[data-o=kind]').getBoundingClientRect().height"); assert b >= 24, b
            pg.keyboard.press("Escape")
        step("targets of at least 24 px", size)
        def shift():
            w0 = pg.evaluate(f"{CH}.el.querySelector('[data-o=kind]').getBoundingClientRect().width")
            pg.evaluate(f"(()=>{{const p={CH}; p.kind='press'; ctl(p)}})()")
            w1 = pg.evaluate(f"{CH}.el.querySelector('[data-o=kind]').getBoundingClientRect().width"); assert w0 >= 100 and w1 >= 100, (w0, w1)
        step("the button keeps a stable minimum width", shift)
        def sparse_channels():
            # Exercise partial channel responses in detached controls. Restore the cache before yielding to the page.
            cases = pg.evaluate("""() => {
              const p = E.panels.find(q=>q.type==='chrom'&&q.tab==='full');
              const data = CANALI.cached(E.files[0].k), saved = data.channels;
              const render = (channels, cx = {}, saved_ch = undefined) => {
                data.channels = channels;
                const view = document.createElement('div');
                view.innerHTML = CANALI.html({...p, _canOpen:true, channels: saved_ch ?? p.channels, ...(saved_ch ? {kind:'tic'} : {})}, {hasScan:false, hasPda:false, an:[], reg:false, ...cx});
                const all = q => [...view.querySelectorAll(q)];
                return {heads:all('.can-hd span').map(x=>x.textContent), groups:all('.can-gh').map(x=>x.textContent),
                        titles:all('.can-row').map(r=>r.title),
                        rows:all('.can-row').map(r=>[r.getAttribute('aria-level'), r.querySelector('.can-et').textContent,
                          r.querySelector('.can-n')?.textContent, r.getAttribute('aria-description')])};
              };
              const tic = {id:'tic',group:'tic',label:'TIC',family:'tic'};
              const ms = {id:'ms:ms1',group:'ms|1',label:'MS¹',family:'ms',ms_level:1,polarity:1,generator:0,n_points:2};
              const ms2 = {...ms,id:'ms:ms2',group:'ms|2',label:'MS² 125',ms_level:2,generator:1,code:'EPI'};
              const tr = {id:'srm:123>55',group:'srm|2|123>55',label:'MRM 123→55',family:'srm',generator:0,n_points:0};
              try {
                return [render([tic,tr]), render([tic,ms,ms2,{...ms,id:'ms:ms1#-',group:'ms|1|-',polarity:-1}], {hasScan:true}),
                        render([], {hasPda:true}), render([], {an:[['an:CC_Temp',{id:'CC_Temp',unit:'°C'}]]}),
                        render([], {an:[['press',{id:'Pump A',unit:'bar'}]]}), render([]),
                        render([tic,{...ms,n_points:3}], {hasScan:true}),
                        render([{...tic,n_points:3},{...ms,n_points:3}], {hasScan:true}),
                        render([{...tic,n_points:3},{...ms,n_points:3}], {hasScan:true}, ['ms|1']),
                        render([], {an:[['press',{id:'Pump A',unit:'bar',kind:'pressure'}],['an:Pump B',{id:'Pump B',unit:'bar',kind:'pressure'}]]}),
                        render([tic,{...ms,label:'MS²',ms_level:2},{...ms,id:'ms:nl',group:'ms|nl',label:'MS² NL',ms_level:2,code:'NL'}], {hasScan:true}),
                        render([], {regTemps:[{id:'status:a/Oven',name:'Oven',group:'a',unit:'°C'},{id:'status:a/Tray',name:'Tray',group:'a',unit:'°C'}]}),
                        render([], {regTemps:[{id:'status:a/Oven',name:'Oven',group:'a',unit:'°C'}]})];
              } finally { data.channels = saved; }
            }""")
            mrm, mixed, uv, temp, pressure, empty, ms1only, same, sameSaved, pumps, kinds, closed, lone = cases
            assert mrm["heads"] == ["Channel", "Points"] and mrm["rows"][0][2] == "", mrm
            assert mrm["rows"][1][1:] == ["123>55", "0", "0 points"], mrm
            assert mixed["heads"] == ["Channel", "Acquisition mode", "Scans"], mixed
            assert [r[:2] for r in mixed["rows"][2:]] == [["2", "TIC, MS² 125 (+)"], ["1", "TIC, MS¹ full scans (−)"], ["1", "TIC, MS¹ + MS²"]], mixed
            assert [r[:2] for r in mixed["rows"][:2]] == [["1", "TIC, all MS¹ full scans"], ["1", "TIC, MS¹ full scans (+)"]], mixed      # two polarities: the plain TIC is the sum of their MS¹ scans
            assert mixed["titles"][1:3] == ["TIC of the MS¹ scans only", "TIC of the MS² 125 scans only"], mixed["titles"]
            assert uv["groups"] == ["UV/Vis"] and not uv["heads"], uv
            assert temp["groups"] == ["Instrument"] and temp["rows"][0][3] == "CC_Temp · °C", temp
            assert pressure["groups"] == ["Instrument"] and pressure["rows"][0][3] == "Pump A · bar", pressure
            assert not any(empty.values()), empty
            # MS¹ only: the aggregate row and the MS¹ row stay apart (nothing proves them equal here), each with its own count; no mode, so no empty «Acquisition mode» column
            assert ms1only["heads"] == ["Channel", "Scans"] and ms1only["groups"] == ["Mass spectrometry"], ms1only
            assert [r[1] for r in ms1only["rows"]] == ["TIC, MS¹ full scans (+)", "TIC, all scans"] and ms1only["rows"][0][2] == "3", ms1only
            # one level that is the whole of TIC (same points, same span): the TIC row stands alone, plain «TIC», and the row of that level is not listed twice; a saved choice of it keeps it listed
            assert [r[1] for r in same["rows"]] == ["TIC"] and same["rows"][0][2] == "3", same
            assert [r[1] for r in sameSaved["rows"]] == ["TIC, MS¹ full scans (+)", "TIC"], sameSaved
            # two pumps say which is which; one pump is plain «Pump pressure»
            assert [r[1] for r in pumps["rows"]] == ["Pump pressure, Pump A", "Pump pressure, Pump B"] and pressure["rows"][0][1] == "Pump pressure", pumps
            # a fragment level, a neutral loss level (no «fragment scans»)
            assert [r[1] for r in kinds["rows"]] == ["TIC, MS² fragment scans (+)", "TIC, MS² (+)", "TIC, all scans"], kinds
            # several temperatures of the status log: one closed row, open when one of them is plotted
            assert [r[1] for r in closed["rows"]] == ["Temperatures"] and closed["rows"][0][3] == "2 readings", closed
            assert [r[1] for r in lone["rows"]] == ["Oven"], lone
        def saved_choice():
            # a saved channel that the files shown do not have: the button never shows its engine id, and the saved list is kept
            v = pg.evaluate("""() => {
              const p = E.panels.find(q=>q.type==='chrom'&&q.tab==='full'), data = CANALI.cached(E.files[0].k), keep = p.channels, kind = p.kind;
              try {
                p.channels = ['ms|9|zz']; p.kind = 'tic';
                const view = document.createElement('div'); view.innerHTML = CANALI.html(p, {hasScan:true, hasPda:false, an:[], reg:false});
                const one = view.querySelector('.can-bt').textContent;
                p.channels = ['ms|9|zz', 'tic']; view.innerHTML = CANALI.html(p, {hasScan:true, hasPda:false, an:[], reg:false});
                return [one, view.querySelector('.can-bt').textContent, JSON.stringify(p.channels)];
              } finally { p.channels = keep; p.kind = kind; }
            }""")
            assert v[0] == "Channel not in these files" and v[1] == "Channel not in these files + 1" and v[2] == '["ms|9|zz","tic"]', v
            assert "ms|9" not in v[0] + v[1], v
        step("a saved channel the files do not have", saved_choice)
        step("zero and missing counts, precursor chains, polarity, UV and instrument-only files", sparse_channels)
        def fit_picker():
            pg.set_viewport_size({"width": 820, "height": 1180})
            frames(pg, 8)
            button = pg.locator(".pnl.chrom [data-o=kind]").first
            button.click()
            pg.evaluate(f"fitHd({CH})")
            frames(pg, 4)
            assert button.is_visible() and pg.locator(".can-pop .can-row:visible").count() > 0
            assert pg.evaluate(f"{CH}.el.querySelector('.can-pop').getBoundingClientRect().right <= innerWidth")
        step("an open picker does not push itself into hidden panel options on refit", fit_picker)
        def levels():
            # a DDA file: every row draws the scans it names (the plain TIC of the panel is the MS¹ one, never listed as the sum of the levels)
            H = D / "DDA.mzML"; ds.hr_dda(H, np.random.default_rng(5))
            q = r.page(p); q.set_input_files("#pick", [str(H)]); q.wait_for_selector("#pick", state="attached"); q.click("text=Load data"); ready(q)
            wait_for_js(q, f"{CH}._a?.sr?.length && CANALI.cached(0)")
            n = {g: c for g, c in q.evaluate("CANALI.cached(0).channels.map(c => [c.group, c.n_points])")}; ms1 = next(g for g in n if g.startswith("ms|1"))
            state = lambda: q.evaluate(f"[{CH}.kind, {CH}.channels ?? null, {CH}._a.sr.map(s => s.x.length)]")
            assert state() == ["tic", None, [n[ms1]]] and 0 < n[ms1] < n["tic"], (state(), n)
            q.click(".pnl.chrom [data-o=kind]"); wait_for_js(q, "document.querySelector('.can-pop:not([hidden]) .can-row')")
            listed = lambda: q.evaluate("[...document.querySelectorAll('.can-pop:not([hidden]) .can-row[data-group]')].map(e => [e.querySelector('.can-et').textContent, e.getAttribute('aria-selected')])")
            got = listed(); assert got[:3] == [["TIC, MS¹ + MS²", "false"], ["Base Peak, MS¹", "false"], ["TIC, MS¹ full scans (+)", "true"]] and all(on == "false" for _, on in got[3:]), got
            def click(g): q.click(f'.can-pop:not([hidden]) .can-row[data-group="{g}"]'); ready(q); frames(q, 6)
            click("tic"); assert sorted(state()[2]) == [n[ms1], n["tic"]] and sorted(state()[1]) == [ms1, "tic"], state()
            click(ms1); assert state() == ["tic", ["tic"], [n["tic"]]], state()
            assert q.evaluate(f"{CH}.el.querySelector('[data-o=kind] .can-bt').textContent") == "TIC, MS¹ + MS²"
            click("bpc"); assert state()[2] == [n["tic"], n[ms1]], state()
            click("tic"); assert state() == ["bpc", None, [n[ms1]]], state()
            click(ms1); click("bpc"); assert state() == ["tic", None, [n[ms1]]], state()
        step("in a DDA file every row draws the scans it names", levels)
        def miss():
            assert pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0, pg.evaluate("window.MZLAB_LR_MISS")
        step("no request left unanswered", miss)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
