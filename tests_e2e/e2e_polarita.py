"""Polarity made visible: sign next to the file names (list and loading table), default adduct from the panel's own files, sign in the legend when + and - are overlaid, polarity first in the Adducts table."""
# covers: mzlab/web/tipo-file.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import pathlib
step = steps = Steps()
NEG = pathlib.Path(__file__).resolve().parent / "shots" / "neg_tmp"
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici, numpy as np
NEG.mkdir(parents=True, exist_ok=True); NEGF = NEG / "B_FullMass-neg-t0.mzML"
dati_sintetici.full_scan(NEGF, 0, np.random.default_rng(7), neg=True)       # synthetic negative Full Scan (the lab has none: all ESI+)
r = Run(port=8875, wd="/tmp/wd75")
try:
    with sync_playwright() as p:
        pg = r.page(p, touch=True)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), str(NEGF)]); pg.wait_for_timeout(1500)
        def load_signs():
            t = pg.evaluate("[...document.querySelectorAll('#flist .pol')].map(x=>x.textContent).sort().join('')"); assert t == "+−", t      # the bare sign beside the name; the words are the tooltip
            assert pg.evaluate("[...document.querySelectorAll('#flist .pol')].map(x=>x.title)") == ["Negative ions", "Positive ions"] or set(pg.evaluate("[...document.querySelectorAll('#flist .pol')].map(x=>x.title)")) == {"Positive ions", "Negative ions"}
        step("loading table: + / − signs (mixed polarities) next to the names, words in the tooltip; these files name no source, so no ESI", load_signs)
        pg.click("text=Load data"); ready(pg)
        def list_signs():
            drawer(pg); assert pg.evaluate("[...document.querySelectorAll('#flst .fl .pol')].map(x=>x.textContent).sort().join('')") == "+−"
        step("file list: signs", list_signs)
        def centred():
            mid = """() => [...document.querySelectorAll('#flst .fl[data-k]')].map(r => { const y = s => { const b = r.querySelector(s).getBoundingClientRect(); return b.top + b.height / 2; };
              const n = y('.nm'); return [y('.pol svg') - n, y('.fl-x svg') - n, y('.fi') - n]; })"""
            was = pg.viewport_size
            for size in ((1280, 800), (1440, 900), (820, 1180)):
                pg.set_viewport_size({"width": size[0], "height": size[1]}); frames(pg, 3); drawer(pg)
                for view in ("data", "flow"):
                    pg.evaluate("v => document.querySelector(`#nav button[data-v=${v}]`).click()", view); frames(pg, 5)
                    if not pg.locator("#flst .fl[data-k]").first.is_visible(): continue       # a narrow window closes the list in Flow
                    got = pg.evaluate(mid); assert len(got) == 2 and all(abs(d) <= 0.5 for row in got for d in row), (size, view, got)
            pg.evaluate("document.querySelector('#nav button[data-v=data]').click()"); pg.set_viewport_size(was); frames(pg, 3); drawer(pg)
        step("the sign and the remove cross are centred on the name, in Data and in Flow", centred)
        def descriptions():
            row = pg.locator("#flst .fl[data-k]").first
            sign = row.locator(".pol")
            label = {"+": "Positive ions", "−": "Negative ions"}[sign.text_content()]
            assert sign.get_attribute("aria-label") == label
            pg.mouse.move(1, 1)  # Test keyboard focus independently of hover on a row that can redraw.
            row.locator(".fl-x").focus()
            frames(pg, 2)  # Let focus scrolling finish before testing the keyboard tooltip.
            pg.keyboard.press("Shift+Tab")
            assert row.locator("input[data-k]").evaluate("e => e === document.activeElement")
            pg.wait_for_function("s => !document.querySelector('#qtip').hidden && document.querySelector('#qtip').textContent.includes(s)", arg=label, timeout=4000)
            pg.keyboard.press("Escape")
            sign.hover()
            pg.wait_for_function("s => !document.querySelector('#qtip').hidden && document.querySelector('#qtip').textContent === s", arg=label, timeout=4000)
            pg.keyboard.press("Escape")
        step("sidebar explains ion signs on hover and checkbox focus without assuming ESI", descriptions)
        def metadata():
            # Exercise the renderer alone with the two loaded file records, keeping the engine state intact.
            rows = pg.evaluate("""() => {
                const files = E.files, label = 'ESI-neg-' + 'long_label_'.repeat(8);
                const read = () => {
                    renderFileList.now();
                    return E.files.map(f => {
                        const r = document.querySelector('#flst .fl[data-k="' + f.k + '"]'), p = r.querySelector('.pol'), c = r.querySelector('input[data-k]');
                        return [p?.textContent || '', c.getAttribute('aria-description'), r.querySelector('.ftag')?.textContent,
                            r.querySelector('.nm').textContent === label && r.dataset.tip.includes(fileBase(f.file)),
                            c.getAttribute('aria-label'), !p || Math.abs(p.getBoundingClientRect().right - r.querySelector('.fi').getBoundingClientRect().right) < 1];
                    });
                };
                try {
                    E.files = files.map((f,i) => ({...f, label, role: 'qc', type: 'sample', manual: false, scan_names: ['Scan'.repeat(40) + i]}));
                    const signs = read();
                    const names = [...document.querySelectorAll('#flst .fl[data-k] .fmeta .mk')];
                    if (names.length !== 2 || names.some(n => n.scrollWidth <= n.clientWidth || n.dataset.tip !== n.textContent))
                        throw Error('Expected two clipped scan names with full text');
                    E.files[0].polarity = 'mixed';
                    Object.assign(E.files[1], {polarity: 'unknown', role: 'blank', type: 'blank'});
                    return [signs, read()];
                } finally { E.files = files; renderFileList.now(); }
            }""")
            signs, modes = rows
            assert sorted(r[:3] for r in signs) == [["+", "Positive ions", "QC"], ["−", "Negative ions", "QC"]], signs
            assert signs[0][4] != signs[1][4] and all(r[3] and r[5] for r in signs + modes), rows
            assert modes[0][:3] == ["±", "Polarity switching between positive and negative ions", "QC"], modes
            assert modes[1][:3] == ["", None, "blk"], modes
        step("right-aligned polarity follows metadata for duplicate names, switching, unknown polarity and sample roles", metadata)
        def scan_names():
            state = pg.evaluate_handle("""() => {
                const files = E.files;
                E.files = files.map((f,i) => ({...f, manual:false, scan_names:['Scan'.repeat(40) + i]}));
                renderFileList.now();
                return files;
            }""")
            try:
                current = pg.evaluate("[E.cur, E.files.map(f => f.vis)]")
                for i in range(2):
                    row = pg.locator(f'#flst .fl[data-k="{i}"]')
                    scan = row.get_by_role("button", name="Scan" * 40 + str(i), exact=True)
                    full = row.locator(".mk-full")
                    assert not full.is_visible()
                    if i:
                        scan.tap()
                    else:
                        row.locator("input[data-k]").focus()
                        pg.keyboard.press("Tab")
                        assert scan.evaluate("b => document.activeElement === b")
                        pg.keyboard.press("Enter")
                    assert scan.get_attribute("aria-expanded") == "true" and full.is_visible()
                    assert full.inner_text() == "Scan" * 40 + str(i)
                    assert full.evaluate("s => s.scrollWidth <= s.clientWidth && s.scrollHeight <= s.clientHeight")
                    if i: scan.tap()
                    else: pg.keyboard.press("Space")
                    assert scan.get_attribute("aria-expanded") == "false" and not full.is_visible()
                    assert pg.evaluate("[E.cur, E.files.map(f => f.vis)]") == current
                    modifier = ["Control", "Meta"][i]
                    scan.click(modifiers=[modifier])
                    assert pg.evaluate("[E.cur, E.files.map(f => f.vis)]") == current, modifier
                    assert scan.get_attribute("aria-expanded") == "true" and full.is_visible()
                    scan.click()
                # The shortcut still toggles visibility on the ordinary row name.
                other = 1 if current[0] == 0 else 0
                name = pg.locator(f'#flst .fl[data-k="{other}"] .nm')
                for modifier in ("Control", "Meta"):
                    name.click(modifiers=[modifier])
                    assert pg.evaluate(f"E.files[{other}].vis") != current[1][other]
                    name.click(modifiers=[modifier])
                    assert pg.evaluate("[E.cur, E.files.map(f => f.vis)]") == current
            finally:
                pg.evaluate("files => { E.files = files; renderFileList.now(); }", state)
                state.dispose()
        step("keyboard and touch reveal each clipped scan name without selecting files", scan_names)
        def legend():
            pg.evaluate("E.files.forEach(f=>f.vis=true); syncBrowse()"); pg.evaluate("redrawAll()"); pg.wait_for_timeout(1500)      # several ticked files: syncBrowse() leaves the single-file view
            leg = pg.evaluate("[...document.querySelectorAll('.pnl.chrom .leg .pol')].map(x=>x.textContent+'|'+x.title).sort().join(' ')"); assert "+|Positive ions" in leg and "−|Negative ions" in leg, leg                            # both polarities overlaid: the sign is in the legend
        step("legend: sign when positive and negative are overlaid", legend)
        def uniform():
            pg.evaluate("E.files.filter(f=>f.polarity==='negative').forEach(f=>{f.gone=true})"); pg.evaluate("renderFileList()"); pg.wait_for_timeout(300)
            assert pg.evaluate("[...document.querySelectorAll('#flst .fl .pol')].map(x=>x.textContent).join('')") == "+", "all files ESI+: the sign stays beside each file"
            # Federico: "Do not write ESI+ or ESI- after the experiment type in the files"
            ov = pg.evaluate("(()=>{const l=document.querySelector('#flst');return [...l.querySelectorAll('.fl')].every(e=>e.getBoundingClientRect().right<=l.getBoundingClientRect().right+1)})()"); assert ov, "nothing sticks out of the list"
            pg.evaluate("E.files.forEach(f=>{f.gone=false})"); pg.evaluate("renderFileList()")
        def simboli():
            t = pg.inner_text("body"); bad = [c for c in "\u00b2\u00b3\u207a\u207b\u2080\u2081\u2082\u2083\u2084\u00bd" if c in t]; assert not bad, bad
        step("7.2 No Unicode superscripts in the visible text of the Data tab", simboli)
        step("one polarity only: the + still beside the file, no ESI in group heading, nothing out of the row", uniform)
        def adduct():
            neg = pg.evaluate("E.files.findIndex(f=>f.polarity==='negative')")
            pg.evaluate(f"E.files.forEach((f,i)=>f.vis=i==={neg})")
            assert pg.evaluate("defAdduct()") == "[M-H]-"
            pg.evaluate(f"E.files.forEach((f,i)=>f.vis=i!=={neg})"); assert pg.evaluate("defAdduct()") == "[M+H]+"
            pg.evaluate("E.files.forEach(f=>f.vis=true)"); assert pg.evaluate("defAdduct()") == "[M+H]+", "mixed: positive"
            pg.evaluate(f"E.files.forEach((f,i)=>f.vis=i==={neg})"); pg.evaluate("openXic(null,{})"); pg.wait_for_timeout(300)
            assert pg.input_value("#xic-ad") == "[M-H]-"; pg.click("#xic-no")
        step("default adduct follows the panel's files ([M-H]- for a negative file)", adduct)
        def adducts():
            pg.evaluate("E.files.forEach(f=>f.vis=true)")
            pg.click("#stbar [data-cmd=addloss]"); pg.wait_for_selector("#calcin", state="visible"); pg.fill("#calcin", "C13H26N4"); pg.wait_for_selector(".cadd-wrap table")
            assert pg.locator(".cadd-wrap tbody tr").count() >= 4
            pg.evaluate("BARRA.close(false)")
        step("Adducts table opens in Adducts & losses", adducts)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
