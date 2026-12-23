"""Disegno, «Bond cuts»: a cut line drawn across the aryl-N bond of 4'-fluoroacetanilide breaks it homolytically (default), moves the two pieces apart,
puts a radical mark on each cut atom and labels each piece with formula (radical dot) and exact mass, like the fragmentation tool of a drawing program;
a charge put on a piece afterwards changes its label and gives an m/z; heterolytic asks which piece takes the +; one line across two bonds of a ring gives two pieces; undo brings the molecule back.
Needs site/static/wasm-feat/molkit (tools/build_feat_wasm.sh); SKIP without it."""
# covers: mzlab/web/disegno-taglio.js, mzlab/web/disegno-barra.js, mzlab/web/draw.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
if not os.path.exists(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site", "static", "wasm-feat", "manifest.json")):
    print("SKIP site/static/wasm-feat is missing (tools/build_feat_wasm.sh site/static)"); sys.exit(0)
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
LABELS = "[...document.querySelector('#kframe').contentDocument.querySelectorAll('svg g[id$=labels] text')].map(t=>t.textContent).join(' | ')"
r = Run(port=9131, wd="/tmp/wd_taglio")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        open_labels(pg); pg.select_option("#lb-dec", "4")
        def load(smi, n):
            pg.evaluate(f"{KJ}.setMolecule({smi!r})"); wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === {n}")
        def bond_pt(a_lbl, b_lbl):                                         # page point of the middle of the first bond between two element labels (for C-N: the aryl one, its C has no O), and its direction
            return pg.evaluate(f"""(()=>{{const K={KJ},st=K.editor.struct(),R=K.editor.render,o1=R.page2obj({{clientX:0,clientY:0}}),o2=R.page2obj({{clientX:100,clientY:100}});
              const f=document.querySelector('#kframe').getBoundingClientRect(),px=p=>[f.left+(p.x-o1.x)*100/(o2.x-o1.x),f.top+(p.y-o1.y)*100/(o2.y-o1.y)];
              for(const b of st.bonds.values()){{const a=st.atoms.get(b.begin),c=st.atoms.get(b.end);const l=[a.label,c.label];
                const nb=n=>[...st.bonds.values()].filter(x=>x.begin===n||x.end===n).map(x=>st.atoms.get(x.begin===n?x.end:x.begin).label);
                if((l[0]==={a_lbl!r}&&l[1]==={b_lbl!r}||l[1]==={a_lbl!r}&&l[0]==={b_lbl!r})&&(({a_lbl!r}!=='C'||{b_lbl!r}!=='N')||!nb(a.label==='C'?b.begin:b.end).includes('O'))){{
                  const p=px(a.pp),q=px(c.pp);return [(p[0]+q[0])/2,(p[1]+q[1])/2,q[0]-p[0],q[1]-p[1]]}}}}return null}})()""")
        def slash(pt):                                                    # a cut line across the bond: perpendicular, 60 px long
            x, y, dx, dy = pt; n = (dx * dx + dy * dy) ** 0.5; ux, uy = -dy / n * 30, dx / n * 30
            pg.mouse.move(x - ux, y - uy); pg.mouse.down(); pg.mouse.move(x, y, steps=4); pg.mouse.move(x + ux, y + uy, steps=4); pg.mouse.up()
        def toolbar():
            load("CCO", 3)
            tool = pg.frame_locator("#kframe").locator('[data-palette="draw.cut.heading"]')
            def active(on):
                state = "true" if on else "false"
                assert tool.get_attribute("aria-pressed") == pg.get_attribute("#cut-line", "aria-pressed") == state
                assert pg.is_visible("#cut-layer") == on
            tool.press("Enter"); active(True)
            pg.keyboard.press("Escape"); active(False)
            tool.click(); active(True); tool.click(); active(False)
            tool.click()
            pg.frame_locator("#kframe").locator('[class*="App-module_top"] [data-testid="hand"]:visible').first.click()
            active(False)
            assert pg.evaluate(f"{KJ}.editor.struct().bonds.size") == 2
            tool.press("Space"); active(True)
            slash(bond_pt("C", "O"))
            wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 1")
            tool.press("Space"); active(False)
            pg.evaluate("TPDraw.undo()")
            wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 2")
            assert not pg.is_visible("#cut-line"), "the options are in the menu of the tool, not in the panel"
            pg.evaluate("document.dispatchEvent(new CustomEvent('mzlab-card-open', {detail: document.querySelector('#cut-card')}))")   # the whole card, for the steps below
        step("the Bond cuts toolbar button and Cut line share one tool, including keyboard, Escape and undo", toolbar)
        def homolytic():
            load("CC(=O)Nc1ccc(F)cc1", 11)
            pg.click("#cut-line"); assert pg.get_attribute("#cut-line", "aria-pressed") == "true"
            slash(bond_pt("C", "N"))
            wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 10")
            wait_for_js(pg, f"/C6H4F•.*95\\.0297/.test({LABELS}) && /C2H4NO•.*58\\.0293/.test({LABELS})", timeout=10000)
            rad = pg.evaluate(f"[...{KJ}.editor.struct().atoms.values()].filter(a=>a.radical===2).map(a=>a.label+a.implicitH).sort().join(',')")
            assert rad == "C0,N1", rad                                     # the aryl carbon and the amide N carry the mark, H unchanged
            gap = pg.evaluate(f"""(()=>{{const st={KJ}.editor.struct(),r=[...st.atoms.values()].filter(a=>a.radical===2);return Math.hypot(r[0].pp.x-r[1].pp.x,r[0].pp.y-r[1].pp.y)}})()""")
            assert gap > 1.6, gap                                          # moved apart along the cut (a bond is about 1)
        step("a cut line across the aryl-N bond gives two radical pieces with formula and exact mass", homolytic)
        def oxidised():
            pg.evaluate(f"""(async()=>{{const K={KJ},j=JSON.parse(await K.getKet());for(const k in j)if(j[k].type==='molecule')for(const a of j[k].atoms)if(a.label==='N'){{a.charge=1;delete a.radical;a.implicitHCount=1}}await K.setMolecule(JSON.stringify(j))}})()""")
            wait_for_js(pg, f"/C2H4NO\\+ \\|.*m\\/z.*58\\.0287/.test({LABELS}) && /C6H4F•.*95\\.0297/.test({LABELS})", timeout=10000)
        step("the radical mark swapped for a + on the N afterwards: the label follows (even-electron cation, m/z)", oxidised)
        def undo():
            pg.keyboard.press("Escape"); assert pg.get_attribute("#cut-line", "aria-pressed") == "false"
            pg.evaluate("TPDraw.undo()"); pg.evaluate("TPDraw.undo()")
            wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 11 && ![...{KJ}.editor.struct().atoms.values()].some(a=>a.radical)")
        step("undo brings the bond back without radical marks", undo)
        def hetero():
            load("CC(=O)Nc1ccc(F)cc1", 11)
            pg.check("input[name=cut-mode][value=heterolytic]")
            pg.click("#cut-line"); slash(bond_pt("C", "N"))
            pg.wait_for_selector("#ctx:not([hidden]) div:has-text('Cation')", timeout=10000)
            rows = pg.locator("#ctx div", has_text="Cation").all_inner_texts(); assert len(rows) == 2, rows
            assert all(" · " not in row and ", " in row for row in rows), rows
            pg.locator("#ctx div", has_text="Cation C6H4F+").first.click()
            wait_for_js(pg, f"/C6H4F\\+.*m\\/z.*95\\.0292/.test({LABELS}) && /C2H4NO−.*m\\/z.*58\\.0298/.test({LABELS})", timeout=10000)
            assert "•" not in pg.evaluate(LABELS)
            pg.keyboard.press("Escape")
        step("heterolytic asks which piece takes the + and labels a cation and an anion", hetero)
        def ring():
            load("C1CCCCC1", 6); pg.check("input[name=cut-mode][value=homolytic]")
            a, b = pg.evaluate(f"""(()=>{{const K={KJ},st=K.editor.struct(),R=K.editor.render,o1=R.page2obj({{clientX:0,clientY:0}}),o2=R.page2obj({{clientX:100,clientY:100}});
              const f=document.querySelector('#kframe').getBoundingClientRect(),bs=[...st.bonds.values()],mid=b=>{{const p=st.atoms.get(b.begin).pp,q=st.atoms.get(b.end).pp;return [f.left+((p.x+q.x)/2-o1.x)*100/(o2.x-o1.x),f.top+((p.y+q.y)/2-o1.y)*100/(o2.y-o1.y)]}};
              return [mid(bs[0]),mid(bs[3])]}})()""")                    # two opposite bonds: one straight line through the ring crosses only them
            dx, dy = b[0] - a[0], b[1] - a[1]; n = (dx * dx + dy * dy) ** 0.5; ex, ey = dx / n * 25, dy / n * 25
            pg.click("#cut-line"); pg.mouse.move(a[0] - ex, a[1] - ey); pg.mouse.down(); pg.mouse.move(b[0], b[1], steps=6); pg.mouse.move(b[0] + ex, b[1] + ey, steps=4); pg.mouse.up()
            wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 4")
            wait_for_js(pg, f"({LABELS}).split('C3H6').length === 3", timeout=10000)
        step("one cut line across two bonds of a ring gives two pieces", ring)
        def preview():
            load("CC(=O)Nc1ccc(F)cc1", 11)
            if pg.get_attribute("#cut-line", "aria-pressed") != "true": pg.click("#cut-line")
            x, y, dx, dy = bond_pt("C", "N"); n = (dx * dx + dy * dy) ** 0.5; ux, uy = -dy / n * 30, dx / n * 30
            pg.mouse.move(x - ux, y - uy); pg.mouse.down(); pg.mouse.move(x + ux, y + uy, steps=6)
            wait_for_js(pg, "document.querySelectorAll('#cut-layer .cut-hit line').length === 1")      # the crossed bond is marked while dragging, nothing is cut yet
            assert "1" in pg.inner_text("#cut-note") and pg.evaluate(f"{KJ}.editor.struct().bonds.size") == 11
            pg.screenshot(path="shots/taglio-preview.png")
            pg.mouse.up(); wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 10")
            wait_for_js(pg, "document.querySelectorAll('#cut-layer .cut-hit line').length === 0")
            pg.evaluate("TPDraw.undo()"); pg.keyboard.press("Escape")
        step("while the cut line is dragged the crossed bonds are marked and counted, and nothing changes until release", preview)
        def ring_preview():
            load("C1CCCCC1", 6)
            if pg.get_attribute("#cut-line", "aria-pressed") != "true": pg.click("#cut-line")
            a = pg.evaluate(f"""(()=>{{const K={KJ},st=K.editor.struct(),R=K.editor.render,o1=R.page2obj({{clientX:0,clientY:0}}),o2=R.page2obj({{clientX:100,clientY:100}});
              const f=document.querySelector('#kframe').getBoundingClientRect(),b=[...st.bonds.values()][0],p=st.atoms.get(b.begin).pp,q=st.atoms.get(b.end).pp,m=[(p.x+q.x)/2,(p.y+q.y)/2];
              return [f.left+(m[0]-o1.x)*100/(o2.x-o1.x),f.top+(m[1]-o1.y)*100/(o2.y-o1.y),q.x-p.x,q.y-p.y]}})()""")
            x, y, dx, dy = a; n = (dx * dx + dy * dy) ** 0.5; ux, uy = -dy / n * 30, dx / n * 30
            pg.mouse.move(x - ux, y - uy); pg.mouse.down(); pg.mouse.move(x + ux, y + uy, steps=6)
            wait_for_js(pg, "/open a ring/.test(document.querySelector(\"#cut-note\").textContent)")        # one ring bond: it only opens the ring, said before anything is cut
            assert pg.evaluate(f"{KJ}.editor.struct().bonds.size") == 6
            pg.mouse.up(); pg.keyboard.press("Escape")
            load("CC(=O)Nc1ccc(F)cc1", 11)
        step("a cut line across one ring bond says in the preview that it only opens the ring", ring_preview)
        def hcap():
            load("CC(=O)Nc1ccc(F)cc1", 11); pg.check("input[name=cut-mode][value=hydrogen]")
            if pg.get_attribute("#cut-line", "aria-pressed") != "true": pg.click("#cut-line")
            slash(bond_pt("C", "N"))
            wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 10")
            wait_for_js(pg, "/Candidates closed with H, not observed products/.test(document.querySelector('#cut-note').textContent)", timeout=10000)
            note = pg.inner_text("#cut-note"); assert "C6H5F" in note and "C2H5NO" in note and "•" not in note, note      # both pieces closed with H, no radical mark
            pg.check("input[name=cut-mode][value=homolytic]"); pg.keyboard.press("Escape")
        step("the +H shorthand lists its pieces as candidates closed with H, not as observed products", hcap)
        def button_place():
            load("CCO", 3)
            info = pg.frame_locator("#kframe").locator("body").evaluate("""d => { const bar = document.querySelector('#tp-bar') || d.ownerDocument.querySelector('#tp-bar');
              const b = bar.querySelector('[data-tp=bond-cuts]'), br = bar.querySelector('[data-tp=brackets]'), v = bar.querySelector('[data-tp=variable]');
              const r = b.getBoundingClientRect(), rb = br.getBoundingClientRect();
              return { text: b.textContent.trim(), below: r.top >= rb.bottom - 1, sameCol: Math.abs(r.left - rb.left) < 8, bg: getComputedStyle(b).backgroundColor, bgOff: getComputedStyle(v).backgroundColor, pressed: b.getAttribute('aria-pressed') } }""")
            assert info["text"] == "" and info["below"] and info["sameCol"], info          # icon only, under the brackets button
            assert info["pressed"] == "false" and info["bg"] == info["bgOff"], info        # resting look = an unselected button
        step("the Bond cuts button is icon-only, sits under the brackets button and looks unselected until the tool is on", button_place)
        def second_cut():
            load("CC(=O)Nc1ccc(F)cc1", 11)
            if pg.get_attribute("#cut-line", "aria-pressed") != "true": pg.click("#cut-line")
            pg.keyboard.down("Shift"); slash(bond_pt("C", "N")); pg.keyboard.up("Shift")
            wait_for_js(pg, "document.querySelectorAll('#cut-layer .cut-hit line').length === 1")       # marked, kept after release
            assert pg.evaluate(f"{KJ}.editor.struct().bonds.size") == 11 and "1" in pg.inner_text("#cut-note")
            pg.keyboard.press("Escape")                                                                  # Esc clears the marks first, the tool stays on
            wait_for_js(pg, "document.querySelectorAll('#cut-layer .cut-hit line').length === 0")
            assert pg.get_attribute("#cut-line", "aria-pressed") == "true"
            pg.keyboard.down("Shift"); slash(bond_pt("C", "N")); pg.keyboard.up("Shift")
            slash(bond_pt("C", "C"))                                                                     # a plain line cuts the marked bond and its own together
            wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 9")
            wait_for_js(pg, f"/CH3•/.test({LABELS}) && /C6H4F•/.test({LABELS})", timeout=10000)
            pg.evaluate("TPDraw.undo()"); wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 11")      # one undo step for both bonds
        step("a line drawn with Shift only marks its bonds; the next plain line cuts them together with its own (one undo)", second_cut)
        def add_toggle():
            load("CC(=O)Nc1ccc(F)cc1", 11)
            pg.click("#cut-add"); assert pg.get_attribute("#cut-add", "aria-pressed") == "true"          # the touch alternative to Shift
            slash(bond_pt("C", "N")); slash(bond_pt("C", "C"))
            assert pg.evaluate(f"{KJ}.editor.struct().bonds.size") == 11
            pg.click("#cut-add"); wait_for_js(pg, f"{KJ}.editor.struct().bonds.size === 9")
            assert pg.get_attribute("#cut-add", "aria-pressed") == "false"
            pg.evaluate("TPDraw.undo()"); pg.keyboard.press("Escape")
        step("the Add lines toggle (touch) marks every line and cuts them all when turned off", add_toggle)
        def formula_wrap():
            pg.click("#draw-structure")
            # The new panel has more room. Exercise the narrow case explicitly.
            pg.locator("#ds-formula").evaluate("f => f.style.maxWidth = '165px'")
            load("O=C(Nc1ccc(Cl)cc1)C(F)(F)C(F)(F)C(F)(F)C(F)(F)C(=O)Nc1ccc(Br)cc1S(=O)(=O)N", 36)   # C18H11BrClF8N3O4S: longer than the card at 24 px
            wait_for_js(pg, "document.querySelectorAll('#ds-formula sub').length > 3")
            line = pg.evaluate("""() => { const f = document.querySelector('#ds-formula'); return { wide: f.clientWidth > 0 && f.scrollWidth <= f.clientWidth + 1, fs: parseFloat(getComputedStyle(f).fontSize) } }""")
            assert line["wide"] and line["fs"] < 24, line                                                # one line: it shrank to fit, nothing is cut
        step("the formula of the Structure panel stays on one line and shrinks to fit", formula_wrap)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
