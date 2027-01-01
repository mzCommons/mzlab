"""Settings probe (APP-SETTINGS-PROBE): opens a low- and a high-resolution file, changes every checkbox, select and number field of the panels, the bars and the Settings
dialog, reloads, opens the file again and lists the controls that went back to their default. A reset is fine only if it is named in WORK_STATE with the reason."""
# covers: mzlab/web/settings.js
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
# control key -> why it is not remembered (the user's work or the state of this run, not a setting; tests/settings_kept.json)
WORK_STATE = {
    "#pt-ion": "the adduct of the formula and mass calculator of the periodic table: an input of that tool, like its formula field, not a setting",
    "#blank-s": "field of the blank-subtraction form: kept when the calculation runs (bianco.js save), like the other fields of that form",
    "#ref-s": "field of the reference-subtraction form: kept when the calculation runs (riferimento-corpo.js), like the other fields of that form",
    "#kmd-unit": "field of the Kendrick form: kept when the calculation runs (kmd.js save)",
    "#kmd-z": "the charge in the Kendrick form: kept when the calculation runs, like #kmd-unit",
    "#pfas-ion": "field of the PFAS form: kept when the calculation runs (pfas.js save)",
    " · Type": "the role of one file (sample, blank, standard): the work of this session on that file, kept with the session list",
    "Type of file ": "the same role in the QA/QC panel (samples.js): it belongs to the sample table of this session, like \" · Type\"",
    "#qq-kind": "field of the QA/QC form that adds a control ion: read when the ion is added, then the form is reset, like its name and time fields",
    "Ions fragmented in nearby scans": "the MS2 spectrum shown now, chosen from the scans around it: it follows the open spectrum, like the row of buttons beside it",
    " · Concentration unit": "the unit of one file's concentration: the work of this session on that file",
}
CASES = [("LR", "FullScan-10min", "full"), ("HR", "HRMS-10min", "hr")]
def blob(src): return {"name": src + ".mzML", "mimeType": "application/octet-stream", "buffer": open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "mzlab", "web", "esempi", src + ".mzML"), "rb").read()}
# every visible control with a stable key (id, else name+value, else the text of its label); `go` also changes it
SCAN = """(go) => { const out = {}, seen = {};
  const keyOf = e => { const k = e.id ? '#' + e.id : e.name ? e.name + '=' + (e.type === 'radio' ? e.value : '') : (e.closest('label') ? e.closest('label').innerText.trim().slice(0, 40) : e.getAttribute('aria-label') || e.title || ''); if (!k) return null; seen[k] = (seen[k] || 0) + 1; return seen[k] > 1 ? k + '~' + seen[k] : k; };
  for (const e of document.querySelectorAll('input[type=checkbox], input[type=number], select, input[type=radio]')) {
    if (!e.offsetParent || e.disabled || e.closest('#flst, #askdlg')) continue; const k = keyOf(e); if (!k) continue;
    if (go && (window.__probed ||= new Set()).has(k)) continue; if (go) { (window.__probed ||= new Set()).add(k); if (e.type === 'checkbox') e.click(); else if (e.type === 'radio') { if (!e.checked) { e.click(); } else continue; } else if (e.tagName === 'SELECT') { const i = [...e.options].findIndex((o, j) => j !== e.selectedIndex && !o.disabled); if (i < 0) continue; e.selectedIndex = i; e.dispatchEvent(new Event('change', { bubbles: true })); } else { const v = Number(e.value) + (Number(e.step) || 1); e.value = Math.min(v, e.max === '' ? v : Number(e.max)); e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); } }
    out[k] = e.type === 'checkbox' || e.type === 'radio' ? e.checked : e.value; }
  return out; }"""
CLOSE = "document.querySelectorAll('dialog[open]').forEach(d => d.close())"
bad = []; report = {}
r = Run(port=8872, wd="/tmp/wd_settings_probe")
try:
    with sync_playwright() as p:
        for label, src, tab in CASES:
            pg = r.page(p)           # a new browser for each case: the session of the first one must not wait for a file of the second
            pg.set_viewport_size({"width": 1500, "height": 1000})
            def opened(again=False):
                if again:
                    wait_for_js(pg, "typeof UPBUSY !== 'undefined' && typeof ST !== 'undefined'")
                if again and pg.evaluate("ST.files.some(f => f.name === '%s.mzML')" % src):
                    loaded(pg); open_first(pg); pg.evaluate(f"setTab('{tab}',true)"); loaded(pg); return
                pg.set_input_files("#pick", [blob(src)]); wait_for_js(pg, "document.querySelector('#flst .fl')"); pg.click("text=Load data"); ready(pg); pg.evaluate(f"setTab('{tab}',true)"); loaded(pg)
            def settled(t):      # the drawer fills one frame after BARRA.show (banco.js renderInfo): scan it when the controls of the active cell are there, not the previous content
                pg.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
                if t == "disp": wait_for_js(pg, "!!document.querySelector('#hri-body .dsp')", timeout=30000); pg.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
            opened()
            tabs = pg.evaluate("[...new Set(BARRA.commands.filter(c => { try { return BARRA.visible(c); } catch (e) { return false; } }).map(c => c.item || c.id))]")
            surfaces = [("panel", None)] + [("tab " + t, "tab:" + t) for t in tabs] + [("settings", "#np-set")]
            changed = {}
            for sname, opener in surfaces:
                pg.evaluate(CLOSE)
                if opener and opener.startswith("tab:"): pg.evaluate("t => { try { BARRA.show(t); } catch (e) {} }", opener[4:]); loaded(pg); settled(opener[4:])
                elif opener:
                    pg.click(opener); pg.wait_for_selector("#uipset")
                if opener == "tab:lists": wait_for_js(pg, "document.querySelectorAll('#lst-src-checks input').length >= 2", timeout=30000)   # the list switches appear when the lists have loaded; they stay in the side panel on every tab, so the probe must change them here, not on the next tab
                pg.evaluate(SCAN, True); loaded(pg)
                after = pg.evaluate(SCAN, False)
                for k, v in after.items(): changed[f"{label}:{sname}:{k}"] = v
                if opener and not opener.startswith("tab:"): pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#uipset')")
            pg.reload(); pg.wait_for_selector("#np-set", timeout=120000); opened(True)
            now = {}
            for sname, opener in surfaces:
                pg.evaluate(CLOSE)
                if opener and opener.startswith("tab:"): pg.evaluate("t => { try { BARRA.show(t); } catch (e) {} }", opener[4:]); loaded(pg); settled(opener[4:])
                elif opener:
                    pg.click(opener); pg.wait_for_selector("#uipset")
                for k, v in pg.evaluate(SCAN, False).items(): now[f"{label}:{sname}:{k}"] = v
                if opener and not opener.startswith("tab:"): pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#uipset')")
            for k, v in changed.items():
                if k in now and now[k] != v and not any(w in k.split(":", 2)[2] for w in WORK_STATE): bad.append(f"{k}: set {v!r}, back to {now[k]!r}")
            r.b.close()
            report[label] = {"changed": len(changed), "reset": [b for b in bad if b.startswith(label)]}
finally:
    r.close()
print(json.dumps(report, indent=1))
for b in bad: print("RESET", b)
sys.exit(1 if bad else 0)
