"""Drawing: variable bond on a ring (button of the left bar, disegno-variabile.js). With the tool on, a click inside a ring adds a C bonded to a ring atom
that still has an H, plus the multicentre data S-group «MZLAB_ENDPTS» on the ring atoms with an H (an aromatic N without H is not a candidate); the bond
is drawn as a short bond that crosses the nearest ring bond, in the colour and width of the ring bonds (no circles: every free position; no Ketcher S-group box or hover panel) and Ketcher's real bond stays hidden. Formula and nominal mass count the
substituent in place of one H (toluene + variable OH = C7H8O, 108: +O, not +OH). Position-dependent things are grey with the reason: the predicted
properties, «Copy SMILES» of the menu and MOL/SDF in the export dialog. A drag on the substituent or ←/→ turn it around the ring (formula unchanged);
TPDraw.partial() gives positionUnknown and a V3000 with ENDPTS; two variable OH on the benzene ring of a fused system count +O2 and never sit on a
fusion carbon; a variable =O moves to a ring atom with two H (none on an aromatic ring: back to single, a note says why); Esc turns the tool off; a ring with no H left is
refused.
Needs site/static/wasm-feat/molkit (tools/build_feat_wasm.sh); SKIP without it."""
# covers: mzlab/web/disegno-variabile.js, mzlab/web/disegno-parziali.js, mzlab/web/parentesi.js, mzlab/web/disegno-barra.js, mzlab/web/disegno-menu.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import re
if not os.path.exists(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site", "static", "wasm-feat", "manifest.json")):
    print("SKIP site/static/wasm-feat is missing (tools/build_feat_wasm.sh site/static)"); sys.exit(0)
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:220]))
r = Run(port=8993, wd="/tmp/wd_variable_bond")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        wait_for_js(pg, "!!document.querySelector('#kframe').contentDocument.querySelector('#tp-bar [data-tp=variable]')", timeout=20000)
        KJ = "document.querySelector('#kframe').contentWindow.ketcher"
        FD = "document.querySelector('#kframe').contentDocument"
        LABELS = f"[...{FD}.querySelectorAll('svg g[id$=labels] text')].map(t=>t.textContent).join(' | ')"
        VARS = f"(()=>{{const o=[];{KJ}.editor.struct().sgroups.forEach(s=>{{if(s.type==='DAT'&&s.data.fieldName==='MZLAB_ENDPTS')o.push([...s.atoms])}});return o}})()"
        def page_pt(x, y):                                                # Ketcher coordinates -> page pixels
            return pg.evaluate(f"""(()=>{{const K={KJ},R=K.editor.render,o1=R.page2obj({{clientX:0,clientY:0}}),o2=R.page2obj({{clientX:100,clientY:100}}),f=document.querySelector('#kframe').getBoundingClientRect();
              return [f.left+({x}-o1.x)*100/(o2.x-o1.x),f.top+({y}-o1.y)*100/(o2.y-o1.y)]}})()""")
        def ring_centre(ids):
            return pg.evaluate(f"(()=>{{const st={KJ}.editor.struct(),a={ids}.map(i=>st.atoms.get(i).pp);return [a.reduce((s,p)=>s+p.x,0)/a.length,a.reduce((s,p)=>s+p.y,0)/a.length]}})()")
        def atom(i):
            return pg.evaluate(f"(()=>{{const a={KJ}.editor.struct().atoms.get({i}).pp;return [a.x,a.y]}})()")
        def load(smi):
            pg.evaluate(f"{KJ}.setMolecule('{smi}')"); wait_for_js(pg, f"{KJ}.editor.struct().atoms.size > 5 && {VARS}.length === 0", timeout=8000)
        def tool_on():
            if pg.evaluate(f"{FD}.querySelector('#tp-bar [data-tp=variable]').getAttribute('aria-pressed')") != "true":
                pg.frame_locator("#kframe").locator("#tp-bar [data-tp=variable]").click()
        def button():
            b = pg.frame_locator("#kframe").locator("#tp-bar [data-tp=variable]")
            assert b.count() == 1 and b.get_attribute("aria-haspopup") is None, "no plain button"
            assert "Variable bond" in (b.get_attribute("title") or ""), b.get_attribute("title")
            box = b.bounding_box(); assert box["width"] >= 24 and box["height"] >= 24, box
            b.click(); assert b.get_attribute("aria-pressed") == "true"
        step("the left bar has a «Variable bond» toggle button", button)
        load("Cc1ccccc1")                                                  # toluene: atom 0 = CH3, 1..6 the ring
        def add():
            tool_on(); cx, cy = ring_centre([1, 2, 3, 4, 5, 6]); ax, ay = atom(4)
            x, y = page_pt(cx + (ax - cx) * 0.5, cy + (ay - cy) * 0.5)    # inside the ring, toward atom 4 (para to CH3)
            pg.mouse.click(x, y)
            wait_for_js(pg, f"{VARS}.length === 1", timeout=8000)
            v = pg.evaluate(VARS)[0]; n = pg.evaluate(f"{KJ}.editor.struct().atoms.size")
            assert n == 8 and len(v) == 6 and 7 in v and 1 not in v, (n, v)   # 5 ring CH + the new C; the C-CH3 ring atom is no candidate
            wait_for_js(pg, f"!!{FD}.querySelector('#mz-parziali .mz-multicentro line')", timeout=5000)
            assert pg.evaluate(f"{FD}.querySelectorAll('#mz-parziali .mz-multicentro circle').length") == 0
            hidden = pg.evaluate(f"""(()=>{{const K={KJ},st=K.editor.struct();let id=-1;st.bonds.forEach((b,k)=>{{if(b.begin===7||b.end===7)id=k}});
              const ps=K.editor.render.ctab.bonds.get(id).visel.paths;return ps.length>0&&ps.every(p=>(p.node||p[0]).style.visibility==='hidden')}})()""")
            assert hidden, "the real bond is drawn"
        step("a click inside a ring adds the variable bond (candidates = ring atoms with an H, real bond hidden)", add)
        SHOWN = f"""(()=>{{const c={KJ}.editor.render.ctab,seen=new Set(),out=[];
          const walk=(o,d)=>{{if(!o||typeof o!=='object'||seen.has(o)||d>7)return;seen.add(o);if(o.nodeType)return;const n=o.node&&o.node.tagName?o.node:null;if(n){{if(getComputedStyle(n).visibility!=='hidden'&&n.getBBox().width>0)out.push(n.tagName);return}}
            for(const k of Object.keys(o))if(!/^(render|item|sgroup|struct|molecule)$/.test(k))walk(o[k],d+1)}};
          for(const m of [c.sgroups,c.sgroupData])m&&m.forEach(r=>walk(r.visel,0));return out}})()"""
        def look():                                                       # DRAW-VARIABLE-LOOK: as a ring bond, short, no Ketcher boxes or panel
            k = pg.evaluate(f"""(()=>{{const K={KJ},st=K.editor.struct(),c=K.editor.render.ctab,sc=K.editor.render.options.microModeScale||40;let id=-1;
              st.bonds.forEach((b,i)=>{{if(b.begin===2&&b.end===3||b.begin===3&&b.end===2)id=i}});const n=c.bonds.get(id).visel.paths[0];const p=(n.node||n[0].node||n[0]);
              const l=K.editor.render.paper.canvas.ownerDocument.querySelector('#mz-parziali .mz-multicentro line:not(.mz-halo)');
              const r=[1,2,3,4,5,6].map(i=>st.atoms.get(i).pp),x=r.reduce((s,q)=>s+q.x,0)/6,y=r.reduce((s,q)=>s+q.y,0)/6,e={{x:+l.getAttribute('x2')/sc,y:+l.getAttribute('y2')/sc}},s=st.atoms.get(7).pp;
              let near=9;r.forEach((q,i)=>{{const w=r[(i+1)%6];near=Math.min(near,Math.hypot((q.x+w.x)/2-e.x,(q.y+w.y)/2-e.y)/Math.hypot(w.x-q.x,w.y-q.y))}});
              const G=l.parentNode;return {{len:Math.hypot(s.x-e.x,s.y-e.y)/Math.hypot(r[0].x-r[1].x,r[0].y-r[1].y),bond:[p.getAttribute('stroke'),p.getAttribute('stroke-width')],line:[G.getAttribute('stroke'),G.getAttribute('stroke-width')],near,inR:Math.hypot(e.x-x,e.y-y),R:Math.hypot(r[0].x-x,r[0].y-y)}}}})()""")
            assert k["line"] == k["bond"], k                                                       # same colour and width as the ring's own bonds
            assert 0.25 < k["near"] < 0.5 and k["inR"] < k["R"] * 0.8, k                           # the end crosses a ring bond and stops well inside, toward the centre (not at the bond)
            h = pg.evaluate(f"(()=>{{const l={FD}.querySelector('#mz-parziali .mz-halo');return l&&[l.getAttribute('stroke'),+l.getAttribute('stroke-width'),getComputedStyle({FD}.body).backgroundColor]}})()")
            assert h and h[1] > float(k["line"][1]) + 2, h                                         # a margin in the background colour under the bond, wider than the bond
            assert k["len"] < 1.3, k                                                               # short: it sticks out little beyond the ring bond it crosses
            pg.evaluate(f"{KJ}.editor.selection({{atoms:[0,1,2,3,4,5,6,7]}})")
            wait_for_js(pg, f"{SHOWN}.length === 0", timeout=5000)                               # no S-group box or label after select-all
            pg.evaluate(f"{KJ}.editor.selection(null)")
            pg.keyboard.press("Escape"); cx, cy = ring_centre([1, 2, 3, 4, 5, 6]); pg.mouse.move(*page_pt(cx + 0.4, cy)); pg.mouse.move(*page_pt(cx, cy), steps=4)   # select tool, over the ring
            wait_for_js(pg, f"!!{FD}.querySelector('[class*=InfoPanel-module_infoPanel]')", timeout=5000)   # Ketcher made its hover panel of the S-group
            assert not pg.evaluate(f"[...{FD}.querySelectorAll('[class*=InfoPanel-module_infoPanel]')].some(d=>d.offsetParent&&/MZLAB/.test(d.textContent))"), "MZLAB_ENDPTS panel on hover"
        step("the variable bond looks like a ring bond: same stroke, short end inside the ring, no S-group boxes or hover panel", look)
        def no_dezoom():                                                  # Ketcher's setMolecule fits the zoom again and centres the drawing: our edits keep the view
            load("Cc1ccccc1"); pg.set_viewport_size({"width": 700, "height": 450}); wait_for_js(pg, f"{KJ}.editor.render.clientArea.getBoundingClientRect().width < 650", timeout=5000)
            tool_on()                                                    # (the bar button re-fits the zoom of a freshly resized page: zoom in after it)
            for _ in range(6):                                           # zoomed in until the drawing fills the canvas; a late fit of the resized page can undo it on a loaded runner: zoom again until it stays
                pg.evaluate(f"{KJ}.editor.zoom(4)"); wait_for_js(pg, f"{KJ}.editor.render.options.zoom === 4", timeout=5000); frames(pg, 20)
                if pg.evaluate(f"{KJ}.editor.render.options.zoom") == 4: break
            V = f"(()=>{{const K={KJ},R=K.editor.render,q=R.obj2view?R.obj2view(K.editor.struct().atoms.get(1).pp):{{x:0,y:0}};return [R.options.zoom,q.x,q.y]}})()"
            SUB = f"(()=>{{const a={KJ}.editor.struct().atoms.get(7);return a?a.pp.x.toFixed(2)+','+a.pp.y.toFixed(2):''}})()"
            v0 = pg.evaluate(V); cx, cy = ring_centre([1, 2, 3, 4, 5, 6]); ax, ay = atom(4)
            pg.mouse.click(*page_pt(cx + (ax - cx) * 0.5, cy + (ay - cy) * 0.5)); wait_for_js(pg, f"{VARS}.length === 1", timeout=8000)
            p0 = pg.evaluate(SUB); pg.keyboard.press("ArrowRight"); wait_for_js(pg, f"{SUB} !== '{p0}'", timeout=8000)   # two more edits of the .ket
            pg.keyboard.press("ArrowLeft"); wait_for_js(pg, f"{SUB} === '{p0}'", timeout=8000)
            v1 = pg.evaluate(V)
            pg.keyboard.press("Escape"); pg.set_viewport_size({"width": 1440, "height": 900})
            assert v0[0] == 4 and v1[0] == 4 and abs(v0[1] - v1[1]) < 1 and abs(v0[2] - v1[2]) < 1, (v0, v1)
        step("adding and turning a variable bond does not change the zoom or move the drawing", no_dezoom)
        def formula():
            wait_for_js(pg, f"/C8H10/.test({LABELS}) && /106/.test({LABELS})", timeout=8000)      # + CH2 in place of an H
            pg.evaluate(f"""(async()=>{{const K={KJ},j=JSON.parse(await K.getKet());const m=j[Object.keys(j).find(k=>j[k]&&j[k].type==='molecule')];m.atoms[7].label='O';await K.setMolecule(JSON.stringify(j))}})()""")
            wait_for_js(pg, f"/C7H8O/.test({LABELS}) && /108/.test({LABELS})", timeout=8000)      # cresol: toluene 92 + O
            assert pg.evaluate(f"{VARS}.length") == 1
        step("formula and mass: the substituent takes the place of one H (+O, not +OH)", formula)
        def select_group():
            selected = f"""(()=>{{const ed={KJ}.editor,s=ed.explicitSelected(),c=ed.render.ctab;
              return s.atoms.length===1 && s.atoms[0]===7 && !s.bonds.length && ![...c.bonds.values()].some(b=>b.selected)
              && !!{FD}.querySelector('#mz-parziali .mz-multicentro line[stroke="#0b57d0"]')}})()"""
            def check(device):
                wait_for_js(pg, selected, timeout=8000)
                assert pg.evaluate(f"[...{KJ}.editor.structSelected().atoms.values()].map(a=>a.label)") == ["O"]
                assert pg.evaluate(f"{VARS}[0].length") == 6
                pg.screenshot(path=SH + f"variable_OH_{device}.png")
            pg.mouse.click(*page_pt(*atom(7)))
            check("desktop")
            pg.evaluate(f"{KJ}.editor.selection(null)")
            cdp = pg.context.new_cdp_session(pg)
            cdp.send("Emulation.setTouchEmulationEnabled", {"enabled": True, "maxTouchPoints": 5})
            try:
                pg.set_viewport_size({"width": 1024, "height": 768})
                frames(pg, 3)
                x, y = page_pt(*atom(7))
                for _ in range(40):                                        # the resize moves the canvas for a few frames: tap only once the atom stays put
                    frames(pg, 3); nx, ny = page_pt(*atom(7))
                    if abs(nx - x) < 0.5 and abs(ny - y) < 0.5: break
                    x, y = nx, ny
                cdp.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y, "id": 0}]})
                cdp.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
                check("touch")
            finally:
                cdp.send("Emulation.setTouchEmulationEnabled", {"enabled": False})
                pg.set_viewport_size({"width": 1440, "height": 900})
            pg.evaluate(f"{KJ}.editor.tool('eraser')")
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 7 && {KJ}.editor.struct().bonds.size === 7")
            pg.evaluate("TPDraw.undo()")
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 8 && {VARS}[0]?.length === 6 && /C7H8O/.test({LABELS})")
        step("a click or tap on variable OH selects only the group for copy and delete, undo restores it", select_group)
        def props():
            pg.evaluate(f"{KJ}.editor.selection({{atoms:[0,1,2,3,4,5,6,7]}})")
            wait_for_js(pg, "/position of the variable bond is unknown/.test(document.querySelector('#prop-body').textContent)", timeout=15000)
            assert "C7H8O" in pg.inner_text("#prop-body") and pg.locator("#prop-body td.muted").count() == 4, pg.inner_text("#prop-body")
            pg.evaluate(f"{KJ}.editor.selection(null)")
        step("predicted properties: grey, with the reason", props)
        def menu():
            x, y = page_pt(*atom(7))
            pg.evaluate("""([x,y])=>{const f=document.querySelector('#kframe'),r=f.getBoundingClientRect(),d=f.contentDocument,cx=x-r.left,cy=y-r.top;
              (d.elementFromPoint(cx,cy)||d.body).dispatchEvent(new d.defaultView.MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:cx,clientY:cy}))}""", [x, y])
            row = pg.locator("#ctx [data-row=copy-smiles]"); row.wait_for(state="visible", timeout=8000)
            tip = row.get_attribute("title") or row.get_attribute("data-tip") or ""                 # tooltip.js moves a hovered title to data-tip
            assert row.get_attribute("aria-disabled") == "true" and "unknown" in tip and "(" not in row.inner_text(), (tip, row.inner_text())   # no SMILES of one isomer
            pg.keyboard.press("Escape")
        step("«Copy SMILES» of the menu is grey with the reason", menu)
        def export():
            pg.click("#ex-open"); pg.wait_for_selector("#ex-dlg[open]")
            assert pg.evaluate("[...document.querySelectorAll('#ex-fmt option')].filter(o=>o.disabled).length") == 0, "MOL and SDF stay available"
            pg.click("#ex-cancel")
            from lib_export import export_click
            for fmt in ("mol", "sdf"):
                with pg.expect_download(timeout=60000) as d: export_click(pg, fmt)
                t = open(d.value.path(), encoding="utf-8").read()
                assert re.search(r"ENDPTS=\(\d+( \d+)+\) ATTACH=ANY", t), (fmt, t[:400])   # the open position travels in the file
        step("MOL and SDF keep the variable bond as ENDPTS", export)
        def export_halo():                                                # the image keeps the margin (white on the white image); a transparent image drops it
            from lib_export import export_click
            for nobg, want in ((False, True), (True, False)):
                with pg.expect_download(timeout=60000) as d: export_click(pg, "svg", nobg=nobg)
                t = open(d.value.path(), encoding="utf-8").read()
                assert ('class="mz-halo"' in t) == want, (nobg, want)
                if want: assert re.search(r'class="mz-halo"[^>]*stroke="(rgb\(100%, ?100%, ?100%\)|#fff(fff)?)"', t), "the margin is the colour of the white image"
        step("the exported SVG has the margin under the variable bond; a transparent one has none", export_halo)
        def partial():
            o = pg.evaluate("TPDraw.partial()")
            assert o["positionUnknown"] is True and o["level"] == 3 and "ENDPTS=(5 " in o["molfile"] and "ATTACH=ANY" in o["molfile"], o
        step("TPDraw.partial(): positionUnknown and V3000 with ENDPTS", partial)
        def turn():
            tool_on(); before = atom(7); cx, cy = ring_centre([1, 2, 3, 4, 5, 6]); d0 = ((before[0] - cx) ** 2 + (before[1] - cy) ** 2) ** 0.5
            sx, sy = page_pt(*before); tx, ty = page_pt(cx + (cx - before[0]), cy + (cy - before[1]))   # to the other side of the ring
            pg.mouse.move(sx, sy); pg.mouse.down(); pg.mouse.move((sx + tx) / 2 + 30, (sy + ty) / 2, steps=5); pg.mouse.move(tx, ty, steps=5); pg.mouse.up()
            wait_for_js(pg, f"(()=>{{const st={KJ}.editor.struct(),a=st.atoms.get(7).pp,r=[1,2,3,4,5,6].map(i=>st.atoms.get(i).pp),x=r.reduce((s,p)=>s+p.x,0)/6,y=r.reduce((s,p)=>s+p.y,0)/6;return Math.hypot(a.x-x-({before[0]-cx}),a.y-y-({before[1]-cy}))>1}})()", timeout=8000)   # moved relative to the ring (setMolecule may shift the whole drawing)
            cx, cy = ring_centre([1, 2, 3, 4, 5, 6]); after = atom(7); d = ((after[0] - cx) ** 2 + (after[1] - cy) ** 2) ** 0.5
            assert abs(d - d0) < 0.05, (d, d0)                                                    # same distance from the centre: it turned
            wait_for_js(pg, f"/C7H8O/.test({LABELS}) && {VARS}.length === 1", timeout=8000)
            pos = atom(7); cx, cy = ring_centre([1, 2, 3, 4, 5, 6]); pg.keyboard.press("ArrowRight")
            wait_for_js(pg, f"(()=>{{const st={KJ}.editor.struct(),a=st.atoms.get(7).pp,r=[1,2,3,4,5,6].map(i=>st.atoms.get(i).pp),x=r.reduce((s,p)=>s+p.x,0)/6,y=r.reduce((s,p)=>s+p.y,0)/6;return Math.hypot(a.x-x-({pos[0]-cx}),a.y-y-({pos[1]-cy}))>0.5}})()", timeout=8000)
        step("a drag or ←/→ turn the substituent around the ring", turn)
        def pyridine():
            load("c1ccncc1"); tool_on(); cx, cy = ring_centre([0, 1, 2, 3, 4, 5])
            x, y = page_pt(cx + 0.3, cy); pg.mouse.click(x, y)
            wait_for_js(pg, f"{VARS}.length === 1", timeout=8000)
            v = pg.evaluate(VARS)[0]; assert len(v) == 6 and 3 not in v, v                  # the N has no H: 5 CH + the new C
        step("an aromatic N without H is not a candidate", pyridine)
        def two_on_fused():
            load("O=C1NS(=O)(=O)Nc2ccccc21"); tool_on(); ring = [7, 8, 9, 10, 11, 12]; cx, cy = ring_centre(ring)
            for t in (9, 11):                                              # two clicks inside the benzene ring, toward two of its CH
                ax, ay = atom(t); x, y = page_pt(cx + (ax - cx) * 0.5, cy + (ay - cy) * 0.5); pg.mouse.click(x, y)
                wait_for_js(pg, f"{VARS}.length === {1 if t == 9 else 2}", timeout=8000)
            v = pg.evaluate(VARS)
            for q in v: assert 7 not in q and 12 not in q and len(q) == 5, v   # 4 CH + the group: never a fusion carbon; the other group's atom stays a candidate
            pg.evaluate(f"""(async()=>{{const K={KJ},j=JSON.parse(await K.getKet());const m=j[Object.keys(j).find(k=>j[k]&&j[k].type==='molecule')];m.atoms[13].label='O';m.atoms[14].label='O';await K.setMolecule(JSON.stringify(j))}})()""")
            wait_for_js(pg, f"/C7H6N2O5S/.test({LABELS}) && /229\\.99/.test({LABELS})", timeout=8000)   # 198 + 2 O: each OH takes one ring H (exact mass 229.9997 on the label)
            ends = pg.evaluate(f"[...{FD}.querySelectorAll('#mz-parziali .mz-multicentro line:not(.mz-halo)')].map(l=>l.getAttribute('x2')+','+l.getAttribute('y2'))")
            assert len(ends) == 2 and ends[0] != ends[1], ends                                   # the two bonds stop inside the ring, apart
        step("two variable OH on one ring of a fused system: +O2, fusion carbons excluded", two_on_fused)
        KETONE = f"""(async()=>{{const K={KJ},j=JSON.parse(await K.getKet());const m=j[Object.keys(j).find(k=>j[k]&&j[k].type==='molecule')];m.atoms[NEW].label='O';
          m.bonds.find(b=>b.atoms.includes(NEW)).type=2;await K.setMolecule(JSON.stringify(j))}})()"""
        def ketone():
            load("C1=CCCCC1"); tool_on(); ring = [0, 1, 2, 3, 4, 5]; cx, cy = ring_centre(ring); ax, ay = atom(0)   # cyclohexene: 0, 1 = CH; 2..5 = CH2
            x, y = page_pt(cx + (ax - cx) * 0.5, cy + (ay - cy) * 0.5); pg.mouse.click(x, y)
            wait_for_js(pg, f"{VARS}.length === 1", timeout=8000)
            pg.evaluate(KETONE.replace("NEW", "6"))                       # the group made =O: a CH cannot carry it, the bond moves to a CH2
            wait_for_js(pg, f"/C6H8O/.test({LABELS}) && /96/.test({LABELS})", timeout=8000)      # cyclohexenone: 82 + O - 2 H
            a = pg.evaluate(f"(()=>{{const st={KJ}.editor.struct();let o=-1;st.bonds.forEach(b=>{{if(b.begin===6)o=b.end;if(b.end===6)o=b.begin}});return o}})()")
            assert a in (2, 3, 4, 5), a
            wait_for_js(pg, f"{FD}.querySelectorAll('#mz-parziali .mz-multicentro circle').length === 4", timeout=5000)   # only the CH2 are candidates
            assert pg.evaluate(f"{FD}.querySelectorAll('#mz-parziali .mz-multicentro line:not(.mz-halo)').length") == 2   # =O drawn as a double bond
            load("Cc1ccccc1"); tool_on(); cx, cy = ring_centre([1, 2, 3, 4, 5, 6]); pg.mouse.click(*page_pt(cx + 0.3, cy))
            wait_for_js(pg, f"{VARS}.length === 1", timeout=8000)
            pg.evaluate(KETONE.replace("NEW", "7"))
            wait_for_js(pg, "/needs a ring atom with two H/.test(document.body.textContent)", timeout=8000)   # an aromatic ring takes no =O: the note says why
            wait_for_js(pg, f"(()=>{{let t=0;{KJ}.editor.struct().bonds.forEach(b=>{{if(b.begin===7||b.end===7)t=b.type}});return t===1}})()", timeout=8000)   # and the bond is single again
        step("a variable =O (ketone) sits only on a ring atom with two H", ketone)
        def one_left():                                                   # one CH left: the position is known, the real bond is drawn
            load("Cc1cc(C)c(C)c(C)c1C"); tool_on(); cx, cy = ring_centre([1, 2, 3, 5, 7, 9]); pg.mouse.click(*page_pt(cx + 0.2, cy))
            wait_for_js(pg, f"{VARS}.length === 1", timeout=8000)
            n = pg.evaluate(f"{KJ}.editor.struct().atoms.size") - 1
            wait_for_js(pg, f"""(()=>{{const K={KJ},st=K.editor.struct();let id=-1;st.bonds.forEach((b,k)=>{{if(b.begin==={n}||b.end==={n})id=k}});
              const ps=K.editor.render.ctab.bonds.get(id).visel.paths;return ps.length>0&&ps.every(p=>(p.node||p[0]).style.visibility!=='hidden')}})()""", timeout=8000)
            assert pg.evaluate(f"{FD}.querySelectorAll('#mz-parziali .mz-multicentro').length") == 0
        step("a variable bond with one candidate left shows the real bond", one_left)
        def full():
            load("Cc1c(C)c(C)c(C)c(C)c1C"); tool_on(); cx, cy = ring_centre([1, 2, 4, 6, 8, 10])
            x, y = page_pt(cx, cy); pg.mouse.click(x, y)
            wait_for_js(pg, "/no free position/.test(document.body.textContent)", timeout=8000)   # the note says why
            assert pg.evaluate(f"{VARS}.length") == 0
        step("a ring with no H left is refused", full)
        def esc():
            pg.keyboard.press("Escape")
            assert pg.evaluate(f"{FD}.querySelector('#tp-bar [data-tp=variable]').getAttribute('aria-pressed')") == "false"
        step("Esc turns the tool off", esc)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
