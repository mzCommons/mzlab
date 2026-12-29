"""Guided Flow with a synthetic batch. The engine parity suite is e2e_flow_web_batch."""
from pathlib import Path
import re
import sys
from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from lib import BROWSER  # noqa: E402
from lib_flow_drawing import PARENT_DRAW, check_activity, check_drawing, check_parent_preview, check_progress_text  # noqa: E402
from lib_flow_files import check_cancelled_reading, check_ends, check_files, check_slow_download  # noqa: E402
from lib_flow_reactions import check_reactions  # noqa: E402
from lib_ring import check_rings  # noqa: E402

WEB = ROOT / "mzlab/web"
# WebKit on macOS moves Tab only between form fields; Alt+Tab visits every control, like Tab elsewhere
TAB_KEY = "Alt+Tab" if BROWSER == "webkit" else "Tab"
# The page texts with their values, as mzlab/web/i18n.js fills them in.
TEXT = '''t:(k,p)=>Object.entries(p||{}).reduce((s,[n,v])=>s.replace("{"+n+"}",v),labels[k])'''
LABELS = "".join((WEB / f"lang/en/{name}.js").read_text(encoding="utf-8") for name in ("flow-button", "flow-compound", "flow-conditions", "flow-files", "flow-follow", "flow-goal", "flow-import", "flow-programs", "flow-roles", "flow-traces", "flow-why", "load"))
BATCH = """
const g = {group:"one",run:"one/run",preset:"hrms",reason:"full scan",files:[{file:"a",role:"sample",state:"done"}]};
const annot = JSON.stringify({format:"annot/1",step:"annot.level@1",rows:[
 {id:"42",level:"0",state:"clue",name:"Nominal hit"},
 {id:"17",level:"L2a",name:"Alpha",rivals:[
  {name:"Beta <candidate>",entry:"entry-b",score:0.72,failed:["mass","entropy"],why:"gates"},
  {name:"Gamma",entry:"entry-c",score:0,failed:[],why:"lower_score"}]},
 ...["no_spectrum","no_library","no_candidate","search_failed","unrated"].map((state,i)=>({id:String(i+1),level:"0",state}))
]});
const F = {
 inData:name=>name,registry:()=>({steps:[{id:"features.detect",params:{properties:{floor:{default:5}}}}]}), goLate(){},
 nameOf:id=>[id], effective:()=>({}), declared:step=>Object.entries(step.params.properties), defaults:()=>({floor:5}), inDa:()=>false,
 form:(inst,step,done,own)=>{
  const box=document.createElement("div");
  box.className="fl-form";
  box.innerHTML='<label>Noise floor <input type="number"></label><button type="button">Next control</button>';
  const input=box.querySelector("input");
  input.value=inst.params?.floor ?? 5;
  input.onchange=()=>{inst.params={floor:Number(input.value)};done()};
  if(own.edited("floor")){const b=document.createElement("button");b.type="button";b.textContent="Back to default";b.onclick=()=>own.reset("floor");box.append(b)}
  return box;
 },
 batch:{
  fromData:async names=>((window.taken ??= []).push(names),{files:names.map(name=>({name,acquisition:"full",resolution:"hr",polarity:[1]}))}),
  preflight:async q=>{
    const n = q.tp?.candidates.length, {name, formula, id, smiles} = q.tp?.candidates[0] || {};
    const typed = q.tp?.query === "C[C@H](O)C(=O)O";
    const tp = typed ? {state:"found",id:"",name:"",formula:"C3H6O3",structure:true}
      : q.tp?.query === "C3H6O3" ? {state:"formula",formula:"C3H6O3",structure:false}
      : q.tp && (n === 1 ? {state:"found",name,formula,id,structure:!!smiles} : n ? {state:"ambiguous",candidates:q.tp.candidates} : {state:"unknown"});
    const group = typed || n === 1 ? {...g,tp:{status:"planned",adduct:q.tp.adduct || "[M+H]+",expected_mz:123.45678,kinetics:"no_times"}} : g;
    return {doc:{tp,groups:typed?[group,{...group,group:"two",tp:{...group.tp,adduct:"[M-H]-"}}]:q.files.length?[group]:[],left_out:[]},groups:window.most?[{group:"one",input_mb:900,budget_mb:1000,detect:window.most,high_mb:2000}]:[]};
  },
  start:async(q,o)=>{
    if (window.full) throw new DOMException(window.full, "QuotaExceededError");
    window.event = o.onEvent;
    o.onEvent({group:"one",passo:"det",stato:"running"});
    if (!window.cached) await new Promise(r=>window.finish=r);
    return {doc:{groups:[{...g,preset:window.preset || g.preset,state:"complete",table:{file:"demo"},...window.outcome}]},groups:window.cached?[]:[
      {group:"other",files:[{name:"other.json",text:'{"format":"annot/1","rows":[]}'}]},
      {group:"one",record:{prov:{schema:"prov/1"}},files:[{name:"levels.json",text:annot}]}]};
  },cancel(){window.finish()},
  // what the detection found in each file: nothing for the second one until the test says so
  signals:async (group,files)=>files.map(name=>name==="a.mzML"||window.both?{schema:"signals/1",file:name,count:1200,mz:[111.11111,222.22222],rt:[1,3],area:[5,9]}:null),
  // an output of the last batch, by its path in the folder of the batch
  read:async path=>{ if (path.endsWith('.hits.json')) throw new Error('none'); window.tableRead=path; return new Uint8Array(); },
  tables:async()=>({pool:{},files:[]})      // no index: an open row says which file to open
 },
 planWasm:{batch:async (files,asked)=>(window.asked=asked,{groups:()=>files.length,group:()=>JSON.stringify({id:"one",samples:JSON.stringify({schema:"samples/1"}),plan:{inputs:["a","b"].map(n=>({name:n+".mzML",type:"mzml"})),steps:[
   {id:"det",step:"features.detect@2",...(asked.sets.length?{params:{floor:Number(asked.sets[0].split("=")[1])}}:{})},
   ...(asked.tp?[{id:"tpl",step:"tp.link@2"}]:[])]}}),free(){}})},
 tpCtx:async()=>QTOOLS.ctx
};
window.FLOW=Object.assign(window.FLOW||{},{stageOf:id=>id.startsWith("features.detect")?"find":"identify",inData:name=>name});      // flow-names.js, flow-fix.js
QTOOLS.flowBoot=async()=>({F,lists:[]});
"""
# The search box and the archive of the molecules (molecules-field.js has its own tests).
FIELD = """
export function field(host, {texts, onPick}){
 const label=document.createElement("label"), input=document.createElement("input");
 label.append(texts.label, input);
 host.append(label);
 label.pick=onPick; window.pickMolecule=r=>[...document.querySelectorAll('.flow-molecule label')].find(l=>l.pick).pick(r);      // the box in the page: one of a settings window closed meanwhile may come later
 return {input};
}
"""
ARCHIVE = """
const all=[{id:"1",name:"Testamol",formula:"C5H9NO2",smiles:"C",score:0},{id:"2",name:"Twin",formula:"C6H6O",score:0},{id:"3",name:"Twin",formula:"C7H8O",score:0},{id:"4",name:"Testamolide",formula:"C9H9N",score:2}];
export const search=async q=>all.filter(m=>m.name.startsWith(q));
export const getMolecule=async id=>all.find(m=>m.id===id);
"""
TABLE = """
export default async function init(){}
export function table_attrib(read, size, samples, request){
 const rows=Array.from({length:101},(_,id)=>({id,row_uid:"uid"+id,name:id===49?"Unknown":"Signal "+id,mz:100.12345+id,rt:1.2345,area:null,adduct:"[M+H]+",...(id===2?{q3:50.06789}:{}),alternatives:[],tp:id===100?window.last || "tp":id===99 && window.last?"tp":"none"}));
 const {annot} = JSON.parse(request);
 if (window.cached === !!annot) throw Error("Wrong group annotations");
 if (annot) for (const a of JSON.parse(annot).rows) {
   Object.assign(rows[Number(a.id)], {name:a.name || "Unknown",level:a.level,alternatives:(a.rivals||[]).map(r=>r.name)});
 }
 return JSON.stringify({schema:"attrib/1",rows,files:[{file:"dark.mzML"},{file:"light.mzML"}],measures:rows.map(r=>({id:r.id,cells:[r.id?{state:"absent",area:null}:{state:"detected",area:0},{state:r.id===3?"absent":"detected",area:r.id===3?null:r.id*1234.56789}]})),review:[]});
}
"""
# the app has no table module: its engine takes the bytes of a table once, by their SHA-256, and answers the same JSON
POOL = """
import {table_attrib} from "/table.js";
const held = new Set();
export const createDesktopPool = () => ({table: async (kind, p) => {
 if (kind === "hold") { if (p.base64 !== undefined) held.add(p.sha256); return JSON.stringify({held: held.has(p.sha256)}); }
 if (!held.has(p.sha256)) throw Error("A table the app does not hold");
 if (kind === "attrib") return table_attrib(null, 0, p.samples, p.request);
 throw Error("No answer for " + kind);
}});
"""


def study(modal):
    modal.get_by_label("Transformation products of one molecule").check()
    modal.get_by_label("Molecule to study").fill("Testamol")
    modal.get_by_label("Molecule to study").press("Enter")
    expect(modal.locator(".flow-tp-said")).to_contain_text("Testamol")


def numbers(modal, row):
    """m/z, retention time and area of a row, as the table shows them."""
    return modal.locator(f'[data-uid="uid{row}"] td.num').all_inner_texts()[:3]


def check_whole(modal):
    """Headers and numbers stay on one line; where they do not fit, the table scrolls in its own box, which the keyboard reaches."""
    region = modal.get_by_role("region", name="Flow results")
    split = region.evaluate("""box => [...box.querySelectorAll("th, .num")].filter(cell => {
      const text = document.createRange();
      text.selectNodeContents(cell);
      return new Set([...text.getClientRects()].map(r => r.top)).size > 1;
    }).map(cell => cell.textContent)""")
    assert not split, split
    assert modal.evaluate("d => d.scrollWidth <= d.clientWidth")
    region.focus()
    expect(region).to_be_focused()
    if region.evaluate("box => box.scrollWidth > box.clientWidth"):
        region.press("ArrowRight")
        modal.page.wait_for_function("document.activeElement.scrollLeft > 0")


def check_results(modal):
    check_whole(modal)
    check_rings(modal)
    # A run on a molecule opens on its products.
    expect(modal.get_by_text("TP (1)", exact=True)).to_have_attribute("aria-pressed", "true")
    expect(modal.locator("tbody tr")).to_have_count(1)
    expect(modal.locator("tbody tr")).to_contain_text("Signal 100")
    named = modal.get_by_role("button", name=re.compile("^With a name"))
    named.click()
    expect(modal.locator('[data-uid="uid49"]')).to_have_count(0)
    expect(named).to_have_text("With a name (" + tab(modal, "Identify").locator("strong").inner_text().split()[0] + ")")
    modal.get_by_text("All (101)", exact=True).click()
    modal.get_by_text("Show more").click()
    expect(modal.locator("tbody tr")).to_have_count(101)
    assert numbers(modal, 1) == ["101.1235", "1.23", "1.235E+03"], numbers(modal, 1)
    expect(modal.locator('[data-uid="uid1"] td.num').first).to_have_attribute("title", "101.12345")
    # The first file has no peak of the signal: the area comes from the file with the largest one.
    expect(modal.locator('[data-uid="uid1"] td.num').nth(2)).to_have_attribute("title", "1234.56789, light.mzML")
    assert [numbers(modal, row)[2] for row in (0, 3)] == ["0", "—"]
    for name, found in [("Files", "1 file"), ("Find signals", "101 signals"), ("Export", "2 files to save")]:
        expect(tab(modal, name)).to_contain_text(found)
    modal.get_by_text("Signal 0", exact=True).click()
    # The page of a row takes the place of the table: its name has the focus, its ion is the first fact, and nothing names the key of the row.
    detail = modal.locator(".flow-one")
    expect(detail.get_by_role("heading", level=2)).to_be_focused()
    expect(detail).to_have_count(1)
    expect(modal.locator(".flow-table")).to_be_hidden()
    expect(detail.locator("dd").first).to_contain_text(re.compile(r"100\.1235\s\[M\+H\]\+"))
    expect(detail).not_to_contain_text("uid0")
    modal.page.keyboard.press("Escape")
    expect(modal.locator('[data-uid="uid0"] button')).to_be_focused()
    modal.get_by_role("button", name="Alpha", exact=True).press("Enter")
    expect(detail.locator("li")).to_have_count(2)
    expect(detail.locator("li").first).to_have_text("Beta <candidate>, entry-b, Score 0.72, Failed criteria: mass, entropy")
    expect(detail.locator("li").last).to_have_text("Gamma, entry-c, Score 0, Lower score")
    expect(detail.get_by_text("Alternatives", exact=False)).to_have_count(0)
    expect(modal.locator('[data-uid="uid17"] td').nth(1)).to_have_text("L2a")
    assert detail.evaluate("box => box.scrollWidth <= box.clientWidth + 1")
    # the arrows go through the rows as the table shows them
    detail.get_by_role("button", name="Next compound").click()
    expect(detail.get_by_role("heading", level=2)).to_have_text("m/z 118.1235, 1.23 min")
    detail.get_by_role("button", name="Results").click()
    modal.get_by_role("button", name="Nominal hit").click()
    expect(detail).to_contain_text("Unit-resolution match, no confidence level")
    expect(modal.locator('[data-uid="uid42"] td').nth(1)).to_have_text("—")
    detail.get_by_role("button", name="Results").click()
    for i, label in enumerate(["No spectrum", "No library available", "No candidate", "Library search failed", "Candidate not rated"], 1):
        modal.locator(f'[data-uid="uid{i}"] button').click()
        expect(detail).to_contain_text(label)
        expect(detail.locator("li")).to_have_count(0)
        detail.get_by_role("button", name="Results").click()
    modal.get_by_role("button", name="New run").click()


def check_molecule(pg, modal):
    """The molecule at the top of the settings: the text waits for its end, the page sends the records that have this name, and the engine says what it read."""
    field, said = modal.get_by_label("Molecule to study"), modal.locator(".flow-tp-said")
    card = tab(modal, "Identify")
    expect(field).to_be_hidden()
    modal.get_by_label("Transformation products of one molecule").check()
    expect(field).to_be_focused()
    expect(said).to_contain_text("Without a molecule")
    expect(modal.locator(".flow-goal select")).to_be_hidden()
    field.press_sequentially("Nothing")
    assert pg.evaluate("'tp' in window.asked") is False, "a letter is not a molecule yet"
    field.press("Enter")
    expect(said).to_contain_text("No molecule has this name")
    expect(card).to_contain_text("Molecule not found")
    preview = check_parent_preview(pg, modal, field, said)
    field.fill("Twin")
    field.press("Tab")
    said.get_by_role("button", name="Twin, C7H8O").click()
    expect(said).to_contain_text("TwinC7H8O[M+H]+")
    assert said.locator("sub").all_inner_texts()[:2] == ["7", "8"], "the numbers of a formula are subscripts"
    assert pg.evaluate("window.asked.tp.candidates.map(c => c.id)") == ["3"]
    field.fill("Testamol")
    field.press("Enter")
    expect(said).to_contain_text("TestamolC5H9NO2[M+H]+")
    expect(card).to_contain_text("Testamol")
    assert pg.evaluate("window.asked.tp") == {"query": "Testamol", "adduct": "", "confirmed": False, "candidates": [
        {"id": "1", "name": "Testamol", "formula": "C5H9NO2", "smiles": "C", "synonyms": ["Testamol"]}]}
    expect(preview).to_be_visible()
    assert pg.evaluate("window.drawn.at(-1)") == "C"
    modal.get_by_label("All signals", exact=True).check()
    expect(modal.locator(".flow-parent-preview img")).to_have_count(0)
    modal.get_by_label("Transformation products of one molecule").check()
    expect(preview).to_be_visible()
    modal.locator(".flow-goal select").select_option("[M+Na]+")
    expect(said).to_contain_text("[M+Na]+")
    modal.get_by_label("The roles and times of the files are right").check()
    expect(said).to_contain_text("no kinetics")
    assert pg.evaluate("window.asked.tp.confirmed")
    check_reactions(pg, modal)
    modal.get_by_text("Reset", exact=True).click()
    expect(field).to_have_value("")
    expect(modal.locator(".flow-parent-preview img")).to_have_count(0)
    expect(field).to_be_hidden()
    pg.wait_for_function("!('tp' in window.asked)")
    # An m/z has no formula: the page says so, and nothing is searched as a molecule.
    modal.get_by_label("Transformation products of one molecule").check()
    field.fill("116,07")
    field.press("Enter")          # not Tab: nothing shown follows the field here, and Firefox then leaves the focus where it is
    expect(said).to_contain_text("Products are predicted from a formula")
    assert pg.evaluate("'tp' in window.asked") is False
    pg.evaluate("window.pickMolecule({id: '2', name: 'Twin', formula: 'C6H6O', smiles: null})")
    expect(said).to_contain_text("TwinC6H6O")
    # A file more or less is no new answer: the molecule stays.
    for use in ("false", "true"):
        pg.evaluate("ST.files[1].use = " + use + "; window.asked = null; document.dispatchEvent(new Event('change'))")
        pg.wait_for_function("window.asked?.tp")
        expect(field).to_have_value("Twin")
        expect(said).to_contain_text("TwinC6H6O")
    modal.get_by_text("Reset", exact=True).click()
    expect(card).not_to_contain_text("Twin")


def tab(modal, name):
    return modal.get_by_role("tab", name=re.compile("^" + name))


def check_steps(pg, modal, width):
    """The row of steps: one panel at a time, arrow keys, and an edit of a form that reaches the engine as a --set line."""
    expect(modal.get_by_role("tab")).to_have_count(5)
    expect(tab(modal, "Files")).to_contain_text("1 file")
    tab(modal, "Files").focus()
    pg.keyboard.press("ArrowRight")
    expect(tab(modal, "Find signals")).to_be_focused()
    expect(modal.get_by_role("tabpanel")).to_have_count(1)
    expect(modal.get_by_role("tabpanel")).to_have_accessible_name(re.compile("Find signals"))
    pg.keyboard.press("End")
    expect(tab(modal, "Export")).to_have_attribute("aria-selected", "true")
    pg.keyboard.press("Home")
    expect(tab(modal, "Files")).to_be_focused()
    boxes = modal.get_by_role("tab").evaluate_all("all => all.map(b => b.getBoundingClientRect().top)")
    assert len(set(boxes)) == (1 if width > 700 else 5), boxes
    tab(modal, "Find signals").click()
    field = modal.get_by_label("Noise floor")
    field.fill("7")
    field.press("Tab")
    expect(modal.get_by_role("button", name="Back to default")).to_have_count(1)
    expect(tab(modal, "Find signals")).to_contain_text("1 setting changed")
    assert pg.evaluate("window.asked.sets") == ["det.floor=7"]
    expect(modal.get_by_label("Noise floor")).to_have_value("7")
    expect(modal.get_by_role("button", name="Next control")).to_be_focused()
    # The way back to the automatic value is there only after an edit of the user, and takes the edit away.
    back = modal.get_by_role("button", name="Back to default")
    back.click()
    expect(tab(modal, "Find signals")).to_contain_text("Automatic")
    expect(back).to_have_count(0)
    assert pg.evaluate("window.asked.sets") == []
    field.fill("7")
    field.press("Tab")
    expect(tab(modal, "Find signals")).to_contain_text("1 setting changed")
    modal.get_by_text("Reset", exact=True).click()
    expect(tab(modal, "Find signals")).to_contain_text("Automatic")
    assert pg.evaluate("window.asked.sets") == []
    # A new plan that comes between two keys leaves the field and its text alone, and a value counts when it is whole.
    field.fill("1")
    pg.evaluate("window.asked = null")
    modal.locator("textarea").dispatch_event("input")
    pg.wait_for_function("window.asked")
    expect(modal.get_by_role("button", name="Start")).to_be_enabled()
    assert pg.evaluate("window.asked.sets") == []
    pg.keyboard.type("2")             # the field still has the focus and its text
    field.press("Tab")
    expect(tab(modal, "Find signals")).to_contain_text("1 setting changed")
    assert pg.evaluate("window.asked.sets") == ["det.floor=12"]
    modal.get_by_text("Reset", exact=True).click()
    expect(tab(modal, "Find signals")).to_contain_text("Automatic")
    tab(modal, "Files").click()


def check_kept(pg, modal):
    """A new run on the same files starts from the choices of the last one; Reset clears them."""
    expect(tab(modal, "Find signals")).to_contain_text("1 setting changed")
    expect(tab(modal, "Identify")).to_contain_text("Testamol")
    asked = pg.evaluate("window.asked")
    assert asked["sets"] == ["det.floor=7"] and asked["tp"]["adduct"] == "[M+Na]+", asked
    assert [lib["name"] for lib in asked["libraries"]] == ["small.msp"], asked["libraries"]
    expect(modal.get_by_label("Molecule to study")).to_have_value("Testamol")
    modal.get_by_text("Reset", exact=True).click()
    expect(tab(modal, "Find signals")).to_contain_text("Automatic")
    pg.wait_for_function("!window.asked.sets.length && !window.asked.libraries.length && !('tp' in window.asked)")


def check_handoff(pg, modal, start):
    """A file over the most memory the browser can give is named before Start, with the way out; Start stays on."""
    pg.evaluate("Object.assign(window.labels, {'warn.flow.handoff.memory': '{file}: {need} of {high} MB.', 'warn.flow.handoff.app': 'Use the desktop app.'})")
    note = modal.locator(".flow-handoff")
    for most, count in [("{file:'large.mzML',mb:2000,via:'x'}", 0), ("{file:'large.mzML',mb:2000.5,via:'x'}", 1), ("null", 0)]:
        pg.evaluate(f"window.most = {most}; window.asked = null")
        modal.get_by_text("Reset", exact=True).click()
        pg.wait_for_function("window.asked")
        expect(start).to_be_enabled()
        expect(note).to_have_count(count)
        if count:
            expect(note).to_have_text("large.mzML: 2001 of 2000 MB. Use the desktop app.")


def check_full_disk(pg, modal, start, desktop):
    """The text of the browser for a full disk becomes a sentence that says what to do."""
    pg.evaluate("window.full = \"Failed to execute 'write' on 'FileSystemSyncAccessHandle': No space available for this operation\"")
    start.click()
    expect(modal).to_contain_text("The browser has no space left. Free space from the settings menu")
    expect(modal).not_to_contain_text("Failed to execute")
    expect(modal.get_by_text("Use the desktop app.")).to_have_count(0 if desktop else 1)
    pg.evaluate("window.full = ''")
    modal.get_by_role("button", name="New run").click()


def check_run(pg, page, modal, start, desktop):
    study(modal)
    modal.locator(".flow-goal select").select_option("[M+Na]+")
    modal.locator("#flow-panel-identify input[accept='.msp,.mgf']").set_input_files({"name": "small.msp", "mimeType": "text/plain", "buffer": b"Name: Alpha"})
    pg.wait_for_function("window.asked.libraries.length === 1 && window.asked.tp?.adduct === '[M+Na]+'")
    tab(modal, "Find signals").click()
    modal.get_by_label("Noise floor").fill("7")
    start.click()                     # the value just typed is in the run, and one press is enough
    running = pg.locator("#flow-running")
    expect(running).to_contain_text("features.detect")
    # One bar, in the page: Cancel has the focus and no code of the engine shows.
    expect(page.locator("#flow-running")).to_have_count(1)
    expect(running.get_by_role("button", name="Cancel")).to_be_focused()
    expect(running).not_to_contain_text("one")
    pg.evaluate("window.event({group:'one',passo:'det',stato:'running',parte:1,di:2})")
    expect(running).to_contain_text("1 of 2 files")
    expect(running.locator("output")).to_have_text("10 %")
    assert abs(running.get_by_role("progressbar").evaluate("p => p.value") - 0.1) < 1e-9
    assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth")
    check_progress_text(running)
    check_drawing(pg, page)
    # The same five steps say how far the run is.
    steps = page.get_by_role("list", name="Flow steps").get_by_role("listitem")
    expect(steps).to_have_count(5)
    expect(steps.nth(1)).to_have_text("Find signals2,400 signals")      # the count so far; what the bar says is not said twice
    expect(steps.nth(2)).to_contain_text("Not in this plan")
    expect(steps.first.locator("i")).to_be_visible()      # a strip on every card of the plan, full once the step is done
    expect(steps.nth(2).locator("i")).to_be_hidden()
    # The run goes on in Data; the bar says when it ends and leads back.
    pg.evaluate("setView('data')")
    expect(pg.locator("body > #flow-running")).to_be_in_viewport(ratio=0.99)
    check_progress_text(running)
    expect(running.locator("output")).to_have_text("20 %")
    pg.evaluate("setView('flow')")
    expect(page.locator("#flow-running")).to_have_count(1)
    pg.evaluate("setView('data'); window.finish()")
    expect(running).to_contain_text("Flow has finished")
    expect(page).to_be_hidden()
    running.get_by_role("button", name="Show the results").click()
    expect(running).to_have_count(0)
    expect(pg.locator("#flow-review-title")).to_be_focused()
    pg.evaluate("setView('data')")  # Going to Data and back keeps the results.
    pg.locator("#flow-start").click()
    check_results(modal)
    check_kept(pg, modal)
    pg.evaluate("window.cached = true; window.preset = 'mrm'")
    start.click()
    expect(modal.get_by_text("All (101)", exact=True)).to_be_visible()
    expect(running).to_have_count(0)
    expect(pg.locator("#flow-review-title")).to_be_focused()
    modal.get_by_text("All (101)", exact=True).click()
    expect(modal.locator("tbody tr")).to_have_count(100)
    # Reached with Tab: a focus given by script after a mouse click is not :focus-visible in Firefox, and the page moves it only for the keyboard.
    more = modal.get_by_role("button", name="Show more", exact=True)
    modal.locator("tbody tr").last.locator("button").last.focus()
    for _ in range(5):
        pg.keyboard.press(TAB_KEY)
        if more.evaluate("b => b === document.activeElement"):
            break
    expect(more).to_be_focused()
    pg.keyboard.press("Enter")
    expect(modal.locator("tbody tr")).to_have_count(101)
    expect(modal.locator('tr[data-uid="uid100"] button').first).to_be_focused()
    assert pg.evaluate("window.tableRead").endswith("demo")
    # At unit resolution m/z has one decimal; a transition shows Q1 and Q3.
    assert [numbers(modal, i)[0] for i in (1, 2)] == ["101.1", "102.1 → 50.1"]
    modal.get_by_role("button", name="New run").click()
    expect(start).to_be_visible()
    study(modal)  # With a molecule the table shows the tp.link rows with their role.
    start.click()
    expect(tab(modal, "Identify")).to_contain_text("1 product")
    assert pg.evaluate("window.tableRead") == "one/run/tpl.mzfeat"
    # A molecule that is not in the files: the reason, with its values, and the table stay. A value the record leaves out has no empty brackets.
    modal.get_by_role("button", name="New run").click()
    pg.evaluate("window.labels['err.demo'] = 'No feature at m/z {mz}, {other} ({path})'")
    pg.evaluate("window.outcome = {state: 'partial', problem: {instance: 'tpl', error_key: 'err.demo', params: {mz: '123.4568'}}}")
    study(modal)
    start.click()
    expect(modal.locator(".flow-problem")).to_have_text("tp.link: No feature at m/z 123.4568, …")
    expect(modal.get_by_text("All (101)", exact=True)).to_be_visible()
    check_ends(pg, modal, start, study)
    modal.get_by_role("button", name="New run").click()
    check_handoff(pg, modal, start)
    check_full_disk(pg, modal, start, desktop)

# The app answers on a scheme of its own, which no browser of a test has. The call fails here as it does in Chromium,
# before the browser sees it: WebKit reports a refused scheme as an error of the page, even when the page catches it.
NO_APP = """const real = window.fetch.bind(window);
window.fetch = (url, options) => String(url).startsWith("mzlab:") ? Promise.reject(new TypeError("no app")) : real(url, options);"""


def check(browser, desktop, flag, width, height):
    pg = browser.new_page(viewport={"width": width, "height": height}, has_touch=width <= 1024)
    errors = []
    pg.on("pageerror", lambda e: errors.append(str(e)))
    engine = "MZLAB_DESKTOP" if desktop else "MZLAB_BROWSER"
    nav = (WEB / "index.html").read_text().split('<nav id="nav">')[1].split("</nav>")[0]
    html = f"""<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
    <link rel="stylesheet" href="/app-phone.css"><link rel="stylesheet" href="/app-flow-results.css"><nav id="nav">{nav}</nav>
    <script>window.{engine}=true;window.E={{files:[]}};window.nice=(a,b)=>[a,b];</script>
    <script>window.I18N={{add:(_,d)=>window.labels={{...window.labels,...d}},{TEXT},fix:(x,d)=>Number(x).toFixed(d),sciE:x=>x.toExponential(3).replace('e+','E+0')}};
    window.fmtFormula=f=>f.replace(/(\\d+)/g,'<sub>$1</sub>');window.fmtAdduct=a=>fmtFormula(a).replace(/([+-])$/,'<sup>$1</sup>');</script>
    <script src="/flow-button.js?labels"></script><script src="/kmd-calc.js"></script><script src="/sito.js"></script><script src="/tpmine-loader.js"></script>"""

    def serve(route):
        name = route.request.url.split("?")[0].split("/")[-1]
        if not name:
            return route.fulfill(body=html, content_type="text/html")
        if route.request.url.endswith("?labels"):
            return route.fulfill(body=LABELS, content_type="text/javascript")
        if name == "indice.json":
            return route.fulfill(json={"js": ["engine.js"]})
        if name == "manifest.json":
            return route.fulfill(json={"table": {"js": "table.js", "wasm": "test"}})
        if name == "disegno-verifica.js":
            return route.fulfill(content_type="text/javascript", body=PARENT_DRAW)
        if name in ("molecules-field.js", "molecules-archive.js"):
            return route.fulfill(body=FIELD if name == "molecules-field.js" else ARCHIVE, content_type="text/javascript")
        if name == "table.js" and desktop and "wasm-feat" in route.request.url:
            errors.append("the app asked for the table module of the site")
        if name == "feat-desktop-pool.js":
            return route.fulfill(body=POOL, content_type="text/javascript")
        if name in ("engine.js", "table.js"):
            return route.fulfill(body=BATCH if name == "engine.js" else TABLE, content_type="text/javascript")
        path = ROOT / "flow/lazy" / name if name.startswith(("flow-button", "flow-evidence")) else WEB / name
        return route.fulfill(path=path) if path.is_file() else route.abort()

    pg.route("**/*", serve)
    pg.add_init_script(NO_APP)
    pg.goto(f"https://example.test/?flow={flag}")
    # The page shell is not loaded here: this is the part of it that Flow talks to.
    pg.evaluate("""() => { window.setView = v => {
      document.getElementById("v-flow").hidden = v !== "flow";
      document.dispatchEvent(new CustomEvent("tpview", {detail: {view: v}})); }; }""")
    trigger = pg.locator("#flow-start")
    expect(trigger).to_be_enabled()
    trigger.click()
    page = pg.locator("#flow-page")
    modal = pg.locator("#flow-review")
    none = page.get_by_text(re.compile("^Open data files to build a table of compounds"))
    expect(none).to_be_visible()
    expect(modal).to_have_count(0)
    advanced = page.get_by_role("button", name="Advanced", exact=True)
    expect(advanced).to_be_visible() if flag else expect(advanced).to_be_hidden()
    check_slow_download(pg, modal)
    boxes, files = check_files(pg, modal, none)
    check_cancelled_reading(pg, modal, boxes)
    check_steps(pg, modal, width)
    tab(modal, "Identify").click()
    check_molecule(pg, modal)
    check_rings(modal, 8)
    tab(modal, "Files").click()
    check_rings(modal, 8)
    assert modal.evaluate("d=>d.scrollWidth<=d.clientWidth")
    pg.evaluate("""() => {
      ST.files[1].use = false;
      document.dispatchEvent(new Event("change"));
    }""")
    expect(boxes).to_have_count(1)
    start = modal.get_by_role("button", name="Start")
    if not boxes.is_visible():
        files.click()
    boxes.uncheck()
    expect(start).to_be_disabled()
    modal.get_by_text("Reset", exact=True).click()
    if width == 1280:
        pg.evaluate("document.documentElement.style.zoom = '2'")
        start.scroll_into_view_if_needed()
        expect(start).to_be_in_viewport(ratio=0.99)
        assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth")
    check_run(pg, page, modal, start, desktop)
    check_activity(pg)
    assert not errors, errors
    pg.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        for args in [(False, 0, 1280, 800), (True, 1, 1440, 900), (False, 1, 768, 1024),
                     (True, 0, 1024, 768), (False, 0, 640, 400), (False, 1, 390, 844)]:
            check(browser, *args)
            print("OK", args)
        browser.close()
