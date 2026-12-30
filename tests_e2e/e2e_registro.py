"""Instrument log of a Thermo .raw: the «Instrument log» kind in the chromatogram selector (grouped channels, search box, drawn like an analog trace with its TDATI table)
and the error log in the Method window (times, a click moves the cursor). The answers of api/metodo and api/registro are faked on a synthetic mzML: the engine side is tested in Rust."""
# covers: mzlab/web/registro-serie.js, mzlab/web/metodo-registro.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
step = steps = Steps()
D = HERE / "shots" / "registro_tmp"; D.mkdir(parents=True, exist_ok=True)
F = D / "REG_t0.mzML"; ds.full_scan(F, 0, np.random.default_rng(5))
FAKE = """(() => {
  const orig = window.fetch.bind(window), ids = [
    {id: 'status:Ion Source/Spray Voltage (kV)', group: 'Ion Source', name: 'Spray Voltage', unit: 'kV', n: 40, min: 3.4, max: 3.6},
    {id: 'status:Ion Source/Sheath Gas (arb)', group: 'Ion Source', name: 'Sheath Gas', unit: 'arb', n: 40, min: 10, max: 12},
    {id: 'status:Vacuum/Fore Pressure (mbar)', group: 'Vacuum', name: 'Fore Pressure', unit: 'mbar', n: 40, min: 1.2, max: 1.4},
    {id: 'status:Temperatures/Ambient Temperature (°C)', group: 'Temperatures', name: 'Ambient Temperature', unit: '°C', n: 40, min: 20, max: 24},
    {id: 'trailer:Ion Injection Time (ms)', group: '', name: 'Ion Injection Time', unit: 'ms', n: 100, min: 1, max: 50}];
  const json = o => new Response(JSON.stringify(o), {status: 200, headers: {'Content-Type': 'application/json'}});
  window.fetch = async (u, o) => {
    const s = String(u);
    if (s.startsWith('api/registro')) {
      const id = new URL(s, location.href).searchParams.get('id'), v = ids.find(x => x.id === id);
      if (!v) return json({error: 'no', error_key: 'x', params: {}});
      const t = [...Array(40).keys()].map(i => i * 0.5);
      return json({time: t, intensity: t.map(x => v.min + (v.max - v.min) * x / 20), unit: v.unit});
    }
    const r = await orig(u, o);
    if (s.startsWith('api/metodo')) {
      const j = await r.clone().json();
      if (j) {
        j.method = Object.assign({schema: 'method/1'}, j.method || {});
        j.method.log_series = ids;
        j.method.log = [{t_min: 1.5, text: 'Warning: spray unstable', level: 'Warning'}, {t_min: 4, text: 'Info: lock mass found', level: 'Info'}, {t_min: 7.25, text: 'Error: pump'}];
        return json(j);
      }
    }
    return r;
  };
})()"""
r = Run(port=8872, wd="/tmp/wd_registro")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.evaluate(FAKE)
        pg.set_input_files("#pick", [str(F)]); wait_for_js(pg, "!!document.querySelector('#pick') && E.files !== undefined")
        pg.click("text=Load data"); ready(pg)
        TIC = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')"       # the first chromatogram of the tab, whatever its kind becomes
        def option():
            pg.wait_for_function(f"!!{TIC}.el.querySelector('.can-row[data-kind=reg]')")
            t = pg.evaluate(f"{TIC}.el.querySelector('.can-row[data-kind=reg]').getAttribute('aria-label')"); assert t == "Instrument parameters", t
        step("the selector offers «Instrument parameters» when a file has series", option)
        def events_row():
            # the error log is a list of events, not a trace: its own row under «Status and events» that opens the list, never a kind of the panel
            pg.evaluate(f"(()=>{{const p={TIC};p.kind='tic';ctl(p)}})()"); pg.click(".pnl.chrom [data-o=kind]")
            wait_for_js(pg, "document.querySelector('.can-pop:not([hidden]) .can-row[data-kind=events]')")
            row = pg.evaluate("(r => [r.getAttribute('aria-label'), r.getAttribute('aria-description'), r.closest('[role=group]').getAttribute('aria-label'), r.getAttribute('aria-selected')])(document.querySelector('.can-pop:not([hidden]) .can-row[data-kind=events]'))")
            assert row == ["Instrument events", "3 entries", "Status and events", "false"], row
            pg.click(".can-pop:not([hidden]) .can-row[data-kind=events]")
            pg.wait_for_selector("#bigdlg[open] button[data-mreg-rt]", state="attached")
            assert pg.evaluate("Q('#bigtt').textContent") == "Instrument events"
            rows = pg.evaluate("[...document.querySelectorAll('#bigdlg button[data-mreg-rt]')].map(b=>b.dataset.mregRt)")
            assert rows == ["1.5", "4", "7.25"], rows
            assert pg.evaluate(f"{TIC}.kind") == "tic", "the list is not a kind of the panel"
            pg.click("#bigdlg button[data-mreg-rt='7.25']"); wait_for_js(pg, "!Q('#bigdlg').open")
            assert abs(pg.evaluate(f"{TIC}.cur") - 7.25) < 1e-9
        step("«Instrument events» opens the list of the error log and a time moves the cursor", events_row)
        def temperature_rows():
            # a temperature of the status log is a row of its own under Instrument, chosen by its unit; the detail says where it comes from
            pg.evaluate(f"(()=>{{const p={TIC};p.kind='tic';ctl(p)}})()"); pg.click(".pnl.chrom [data-o=kind]")
            wait_for_js(pg, "document.querySelector('.can-pop:not([hidden]) .can-row[data-kind^=\"reg:\"]')")
            row = pg.evaluate("(r => [r.getAttribute('aria-label'), r.getAttribute('aria-description'), r.closest('[role=group]').getAttribute('aria-label')])(document.querySelector('.can-pop:not([hidden]) .can-row[data-kind^=\"reg:\"]'))")
            assert row == ["Ambient Temperature", "Parameter · Temperatures · °C", "Instrument"], row
            n = pg.evaluate("document.querySelectorAll('.can-pop:not([hidden]) .can-row[data-kind^=\"reg:\"]').length"); assert n == 1, n
            pg.click(".can-pop:not([hidden]) .can-row[data-kind^='reg:']"); ready(pg); frames(pg, 6)
            assert pg.evaluate(f"[{TIC}.kind, {TIC}.reg]") == ["reg", "status:Temperatures/Ambient Temperature (°C)"]
            assert pg.evaluate(f"{TIC}.el.querySelector('[data-o=kind] .can-bt').textContent") == "Ambient Temperature"
            pg.click(".pnl.chrom [data-o=kind]"); wait_for_js(pg, "document.querySelector('.can-pop:not([hidden])')")
            sel = pg.evaluate("[...document.querySelectorAll('.can-pop:not([hidden]) .can-row[aria-selected=true]')].map(r => r.dataset.kind)")
            assert sel == ["reg:status:Temperatures/Ambient Temperature (°C)"], sel
            pg.keyboard.press("Escape")
            # the log dropdown moves to another series: the button follows, and one undo brings the temperature back
            other = pg.evaluate(f"[...{TIC}.el.querySelectorAll('select[data-o=reg] option')].map(o => o.value).find(v => v && v !== {TIC}.reg)")
            pg.select_option("select[data-o=reg]", other); ready(pg)
            assert pg.evaluate(f"{TIC}.reg") == other
            assert pg.evaluate(f"{TIC}.el.querySelector('[data-o=kind] .can-bt').textContent") != "Ambient Temperature", "the button follows the log dropdown"
            pg.evaluate("HISTORY.undo()"); ready(pg)
            assert pg.evaluate(f"{TIC}.reg") == "status:Temperatures/Ambient Temperature (°C)", "one undo step for the series"
            pg.evaluate(f"(()=>{{const p={TIC};p.kind='tic';p.reg=undefined;ctl(p)}})()")      # the next steps start from the first series, as a file just opened
        step("a status-log temperature is a row under Instrument and plots when chosen", temperature_rows)
        def folded_temperatures():
            # two or more temperatures sit behind one closed row; a click or the arrow keys open it, and the plotted one keeps it open
            pg.evaluate("window._temps = REGISTRO.temps; REGISTRO.temps = f => { const l = _temps(f); return [...l, { ...l[0], id: 'status:Temperatures/Second', name: 'Second Temperature' }]; }; 0")
            pg.evaluate(f"(()=>{{const p={TIC};p.kind='tic';ctl(p)}})()"); pg.click(".pnl.chrom [data-o=kind]")
            fold, inner = ".can-pop:not([hidden]) .can-row[data-kind=temps]", "document.querySelectorAll('.can-pop:not([hidden]) .can-row[data-kind^=\"reg:\"]').length"
            assert pg.get_attribute(fold, "aria-expanded") == "false" and pg.evaluate(inner) == 0
            pg.click(fold); assert pg.get_attribute(fold, "aria-expanded") == "true" and pg.evaluate(inner) == 2
            pg.keyboard.press("ArrowLeft"); assert pg.get_attribute(fold, "aria-expanded") == "false" and pg.evaluate(inner) == 0
            pg.keyboard.press("ArrowRight"); assert pg.get_attribute(fold, "aria-expanded") == "true"
            pg.keyboard.press("ArrowDown"); pg.keyboard.press("Enter"); ready(pg)
            assert pg.evaluate(f"[{TIC}.kind, {TIC}.reg]") == ["reg", "status:Temperatures/Ambient Temperature (°C)"]
            pg.evaluate(f"(()=>{{const p={TIC};p._canTemps=undefined;ctl(p)}})()"); pg.click(".pnl.chrom [data-o=kind]")
            assert pg.get_attribute(fold, "aria-expanded") == "true", "a plotted temperature is never hidden"
            pg.keyboard.press("Escape"); pg.evaluate(f"(()=>{{REGISTRO.temps=_temps;const p={TIC};p.kind='tic';p.reg=undefined;ctl(p)}})()")
        step("several temperatures sit behind one closed row", folded_temperatures)
        def pick():
            pick_kind(pg, "reg", TIC)
            pg.wait_for_function(f"!!{TIC}.el.querySelector('select[data-o=reg]')")
            g = pg.evaluate(f"[...{TIC}.el.querySelectorAll('select[data-o=reg] optgroup')].map(o=>[o.label,o.children.length])")
            assert g == [["Ion Source", 2], ["Vacuum", 1], ["Temperatures", 1], ["Per scan", 1]], g
            assert pg.evaluate(f"{TIC}.el.querySelector('select[data-o=reg]').getAttribute('aria-label')") == "Instrument parameter"
        step("channels are grouped by section, «Per scan» for the trailer", pick)
        def search():
            pg.evaluate(f"(() => {{const i={TIC}.el.querySelector('input[data-regq]'); i.value='fore'; i.dispatchEvent(new Event('input',{{bubbles:true}}))}})()")
            wait_for_js(pg, f"{TIC}.el.querySelectorAll('select[data-o=reg] option').length === 1")
            assert pg.evaluate(f"{TIC}.el.querySelector('select[data-o=reg]').selectedIndex") == -1
            assert pg.evaluate(f"{TIC}.reg") == "status:Ion Source/Spray Voltage (kV)"
            pg.evaluate(f"(() => {{const i={TIC}.el.querySelector('input[data-regq]'); i.value='';i.dispatchEvent(new Event('input',{{bubbles:true}}))}})()")
            wait_for_js(pg, f"{TIC}.el.querySelectorAll('select[data-o=reg] option').length === 5")
        step("the search box filters the channels", search)
        def drawn():
            pg.evaluate(f"(() => {{const s={TIC}.el.querySelector('select[data-o=reg]'); s.value='status:Vacuum/Fore Pressure (mbar)'; s.dispatchEvent(new Event('change',{{bubbles:true}}))}})()")
            pg.wait_for_function(f"{TIC}._a && {TIC}._a.sr.length === 1 && {TIC}._a.sr[0].unit === 'mbar'"); ready(pg)
            v = pg.evaluate(f"(()=>{{const s={TIC}._a.sr[0];return [s.x.length,s.y[0],s.y[s.y.length-1]]}})()")
            assert v[0] == 40 and abs(v[1] - 1.2) < 1e-9 and v[2] > 1.39, v
        step("a channel is drawn as an analog trace with its unit", drawn)
        def table():
            pg.evaluate(f"TDATI.open({TIC}.cv)"); pg.wait_for_selector("#tdati[open]")
            t = pg.evaluate("(()=>{const d=document.querySelector('#tdati');return {h:[...d.querySelectorAll('thead th')].map(x=>x.textContent),n:d.querySelectorAll('tbody tr').length}})()")
            assert t["n"] == 40 and any("mbar" in h for h in t["h"]), t
            pg.evaluate("document.querySelector('#tdati').close()")
        step("the chart comes with its table of data (TDATI), the unit in the header", table)
        def independent():
            # A second acquisition can share the filename but have different sensors.
            assert pg.evaluate("""() => REGISTRO.union([{file:E.files[0].file, k:9842}]).length""") == 0
            assert pg.evaluate("""async () => {
                const p = {reg:'missing-pressure'};
                const series = await REGISTRO.series(p, [E.files[0]]);
                return series.length === 0 && p.reg === 'missing-pressure';
            }""")
        step("a hidden or namesake file cannot substitute a different sensor", independent)
        def method():
            pg.click("#np-method"); pg.wait_for_selector("#bigdlg[open] button[data-mreg-rt]", state="attached"); pg.evaluate("document.querySelectorAll('#bigdlg details').forEach(d => d.open = true)")
            rows = pg.evaluate("[...document.querySelectorAll('#bigdlg button[data-mreg-rt]')].map(b=>[b.dataset.mregRt,b.getAttribute('aria-label')])")
            assert rows == [["1.5", "Go to RT 1.5 min"], ["4", "Go to RT 4 min"], ["7.25", "Go to RT 7.25 min"]], rows
        step("the Method window lists the error log with its times", method)
        def go():
            pg.click("#bigdlg button[data-mreg-rt='4']"); wait_for_js(pg, "!Q('#bigdlg').open")
            assert not pg.evaluate("Q('#bigdlg').open")
            c = pg.evaluate("E.panels.find(p=>p.type==='chrom').cur"); assert abs(c - 4) < 1e-9, c
        step("a click on a time moves the chromatogram cursor", go)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
