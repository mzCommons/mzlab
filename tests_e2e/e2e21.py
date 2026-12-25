"""Block 3-4: hover box on m/z labels, panel numbers (+ keys 1-9), right click on files (rename, colour, remove), area label with 3 decimals and the area with 5 decimals in the tooltip."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import re
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e21.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8821, wd="/tmp/wd21")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz(f) for f in ["B_FullMass-t0", "B_FullMass-t15", "B_MS2-t15"]]); pg.wait_for_selector("text=Load data")
        pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg)      # opened file by file: the view starts on the first file of the list
        def label_hover():
            wait_for_js(pg, "E.panels.some(q=>q.tab===E.tab&&q.type==='spec'&&q._a&&q._a.lbls&&q._a.lbls.length>0)")
            sp = pg.evaluate("(()=>{const p=E.panels.find(q=>q.tab===E.tab&&q.type==='spec');p.el.scrollIntoView({block:'center'});return p.id})()"); frames(pg, 2)
            pos = pg.evaluate("""id=>{const p=E.panels.find(q=>q.id===id),l=p._a.lbls[0],r=p.cv.getBoundingClientRect();return {n:p._a.lbls.length,px:r.left+l.x+l.w/2,py:r.top+l.y+l.h/2}}""", sp)
            assert pos["n"] > 0, pos
            pg.mouse.move(pos["px"], pos["py"]); wait_for_js(pg, f"!E.panels.find(q=>q.id==={sp}).el.querySelector('.lbbox').hidden")
            assert pg.evaluate("id=>!E.panels.find(q=>q.id===id).el.querySelector('.lbbox').hidden", sp)
            tt = pg.evaluate("id=>E.panels.find(q=>q.id===id).tip.textContent", sp); assert "m/z" in tt and "%" in tt and "Right-click" not in tt, tt      # the label tooltip is the peak's values; no mouse-hint wording in tooltips
            assert pg.evaluate("id=>E.panels.find(q=>q.id===id).cv.style.cursor", sp) == "pointer"
            pg.mouse.move(pos["px"], pos["py"] + 120); wait_for_js(pg, f"E.panels.find(q=>q.id==={sp}).el.querySelector('.lbbox').hidden")
            assert pg.evaluate("id=>E.panels.find(q=>q.id===id).el.querySelector('.lbbox').hidden", sp)
        step("hover on an m/z label: box, pointer cursor, tooltip", label_hover)
        def numbering():
            nums = pg.evaluate("E.panels.filter(p=>p.tab===E.tab).sort((a,b)=>a.y-b.y).map(p=>p.el.querySelector('.pnum').textContent)"); print(nums)
            assert nums == ["1", "2"], nums
            pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("2"); wait_for_js(pg, "!!E.active && E.active.num===2")
            assert pg.evaluate("E.active&&E.active.num") == 2
            assert pg.evaluate("E.panels.filter(p=>p.tab===E.tab).every(p=>!p.el.querySelector('.pnum').hidden)"), "numbers are always shown"
        step("panels are numbered from the top; key 2 activates the second", numbering)
        def files():
            drawer(pg); nm = pg.locator("#flst .fl .nm").first
            nm.click(button="right"); wait_for_js(pg, "document.querySelectorAll('#ctx div').length>0")
            assert pg.locator("#ctx div", has_text="Rename").count() == 1 and pg.locator("#ctx div", has_text="Change color").count() == 1 and pg.locator("#ctx div", has_text="Remove from session").count() == 0 and pg.locator("#ctx div", has_text="Remove all files").count() <= 1
            pg.locator("#ctx div", has_text="Rename").click(); pg.wait_for_selector("#askin")
            pg.fill("#askin", "Test sample"); pg.click("#askok"); wait_for_js(pg, "document.querySelector('#flst').innerText.includes('Test sample')")
            assert "Test sample" in pg.inner_text("#flst") and pg.evaluate("E.files[0].file").endswith(".mzML") is True
            pg.locator("#flst .fl .nm").first.click(button="right"); pg.locator("#ctx div", has_text="Change color").click(); pg.wait_for_selector("#colpop [data-c]")
            pg.locator("#colpop [data-c]").nth(3).click(); wait_for_js(pg, "E.files[0].color==='#D55E00'")
            assert pg.evaluate("E.files[0].color") == "#D55E00" and pg.evaluate("E.files[0].colorSet")
            n0 = pg.locator("#flst .fl").count()
            pg.locator("#flst .fl .nm").first.hover(); pg.locator("#flst .fl .fl-x").first.click(); wait_for_js(pg, "!!E.files[0].gone")
            # no confirmation and no notice: the removal is done at once and Undo / Ctrl+Z take it back
            assert not pg.is_visible("#askok") and pg.evaluate("document.getElementById('removed-box')") is None
            assert pg.locator("#flst .fl").count() == n0 - 1 and pg.evaluate("E.files[0].gone")
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+z"); wait_for_js(pg, "!E.files[0].gone")      # Undo brings the file back for the next steps
        step("right click on a file: rename, colour, remove (no confirmation, no notice)", files)
        def areas():
            pg.evaluate("setTab('full',true)"); wait_for_js(pg, "E.panels.some(q=>q.tab==='full'&&q.type==='chrom'&&q._a&&q._a.sr&&q._a.sr.length>0)")
            info = pg.evaluate("""()=>{const p=E.panels.find(q=>q.tab==='full'&&q.type==='chrom');p.el.scrollIntoView({block:'center'});const s=p._a.sr[0];let m=0;s.ys.forEach((v,i)=>{if(v>s.ys[m])m=i});
              p.ints.push({key:s.key,a:s.x[m]-0.3,b:s.x[m]+0.3});draw(p);return {id:p.id}}""")
            wait_for_js(pg, "E.panels.some(q=>q.tab==='full'&&q.type==='chrom'&&q._a&&q._a.lbls.some(l=>l.int&&l.copy))")
            lab = pg.evaluate("id=>{const p=E.panels.find(q=>q.id===id);return p._a.lbls.filter(l=>l.int&&l.copy).map(l=>[l.tip||'',l.copy])}", info["id"]); print(lab)
            assert lab and lab[0][0] == "", lab[0]                                   # no hover text
            assert re.search(r"\d\.\d{5}E[+-]\d{2}", lab[0][1]), lab[0]               # the copied area has 5 decimals (I18N.sciE(area, 5))
            assert pg.evaluate("fmtA(2243051)") == "2.243e+6" and pg.evaluate("I18N.sciE(2243051, 5)") == "2.24305E+06"
        step("area label with 3 decimals, the area with 5 decimals on the clipboard, no hover text", areas)
        pg.screenshot(path=SH + "210_labels.png", full_page=True)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
