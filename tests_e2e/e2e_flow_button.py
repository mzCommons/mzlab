"""Guided Flow with a synthetic batch. The engine parity suite is e2e_flow_web_batch."""
from pathlib import Path
import sys
from playwright.sync_api import sync_playwright, expect

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import lib  # noqa: F401, E402

WEB = ROOT / "mzlab/web"
BATCH = """
const g = {group:"one",preset:"hrms",reason:"full scan",files:[{file:"a",role:"sample",state:"done"}]};
const annot = JSON.stringify({format:"annot/1",step:"annot.level@1",rows:[
 {id:"42",level:"0",state:"clue",name:"Nominal hit"},
 {id:"17",level:"L2a",name:"Alpha",rivals:[
  {name:"Beta <candidate>",entry:"entry-b",score:0.72,failed:["mass","entropy"],why:"gates"},
  {name:"Gamma",entry:"entry-c",score:0,failed:[],why:"lower_score"}]},
 ...["no_spectrum","no_library","no_candidate","search_failed","unrated"].map((state,i)=>({id:String(i+1),level:"0",state}))
]});
const F = {
 registry:()=>({steps:[]}), goLate(){},
 batch:{
  fromData:async names=>({files:names.map(name=>({name,acquisition:"full",resolution:"hr",polarity:[1]}))}),
  preflight:async q=>({doc:{groups:q.files.length?[g]:[],left_out:[]},groups:[]}),
  start:async(q,o)=>{
    o.onEvent({group:"one",passo:"det",stato:"running"});
    if (!window.cached) await new Promise(r=>window.finish=r);
    return {doc:{groups:[{...g,state:"complete",table:{file:"demo"}}]},groups:window.cached?[]:[
      {group:"other",files:[{name:"other.json",text:'{"format":"annot/1","rows":[]}'}]},
      {group:"one",record:{prov:{schema:"prov/1"}},files:[{name:"levels.json",text:annot}]}]};
  },cancel(){window.finish()}
 },
 planWasm:{batch:async files=>({groups:()=>files.length,group:()=>JSON.stringify({id:"one",samples:JSON.stringify({schema:"samples/1"}),plan:{steps:[]}}),free(){}})},
 tpCtx:async()=>QTOOLS.ctx,runners:{web:{kit:{getPool:async()=>({fs:{read:async()=>new Uint8Array()}})}}}
};
QTOOLS.flowBoot=async()=>({F,lists:[]});
"""
TABLE = """
export default async function init(){}
export function table_attrib(read, size, samples, request){
 const rows=Array.from({length:101},(_,id)=>({id,row_uid:"uid"+id,name:"Signal "+id,area:0,alternatives:[],tp:id===100?"tp":"none"}));
 const {annot} = JSON.parse(request);
 if (window.cached === !!annot) throw Error("Wrong group annotations");
 if (annot) for (const a of JSON.parse(annot).rows) {
   Object.assign(rows[Number(a.id)], {name:a.name || "Unknown",level:a.level,alternatives:(a.rivals||[]).map(r=>r.name)});
 }
 return JSON.stringify({schema:"attrib/1",rows,measures:[],review:[]});
}
"""


def check_results(modal):
    expect(modal.locator("tbody tr")).to_have_count(100)
    modal.get_by_text("TP (1)", exact=True).click()
    expect(modal.locator("tbody tr")).to_have_count(1)
    expect(modal.locator("tbody tr")).to_contain_text("Signal 100")
    modal.get_by_text("All (101)", exact=True).click()
    modal.get_by_text("Show more").click()
    expect(modal.locator("tbody tr")).to_have_count(101)
    modal.get_by_text("Signal 0", exact=True).click()
    expect(modal).to_contain_text("uid0")
    modal.get_by_role("button", name="Alpha", exact=True).press("Enter")
    detail = modal.locator("td[colspan]")
    expect(detail).to_contain_text("uid17")
    expect(detail.locator("li")).to_have_count(2)
    expect(detail.locator("li").first).to_have_text("Beta <candidate> · entry-b · Score 0.72 · Failed criteria: mass, entropy")
    expect(detail.locator("li").last).to_have_text("Gamma · entry-c · Score 0 · Lower score")
    expect(detail.get_by_text("Alternatives", exact=False)).to_have_count(0)
    expect(modal.locator('[data-uid="uid17"] td').nth(1)).to_have_text("L2a")
    assert detail.evaluate("cell => cell.scrollWidth <= cell.clientWidth + 1")
    modal.get_by_role("button", name="Nominal hit").click()
    expect(detail).to_contain_text("Unit-resolution clue · No confidence level")
    expect(modal.locator('[data-uid="uid42"] td').nth(1)).to_have_text("—")
    for i, label in enumerate(["No spectrum", "No library available", "No candidate", "Library search failed", "Candidate not rated"], 1):
        modal.locator(f'[data-uid="uid{i}"] button').click()
        expect(detail).to_contain_text(label)
        expect(detail.locator("li")).to_have_count(0)
    modal.get_by_text("Close", exact=True).click()


def check_tp_option(modal):
    tp = modal.get_by_role("checkbox", name="Search for transformation products (TP)", exact=True)
    expect(tp).to_be_disabled()
    expect(tp).not_to_be_checked()
    expect(tp).to_have_accessible_description("The batch engine cannot run a TP search yet.")
    assert tp.evaluate("""input => {
        const box = input.getBoundingClientRect();
        const text = input.nextElementSibling.getBoundingClientRect();
        return text.left >= box.right && text.top < box.bottom && text.bottom > box.top;
    }""")
    expect(modal.get_by_text("The batch engine cannot run a TP search yet.")).to_be_visible()
    return tp


def check(browser, desktop, flag, width, height):
    pg = browser.new_page(viewport={"width": width, "height": height}, has_touch=width <= 1024)
    errors = []
    pg.on("pageerror", lambda e: errors.append(str(e)))
    engine = "MZLAB_DESKTOP" if desktop else "MZLAB_BROWSER"
    nav = (WEB / "index.html").read_text().split('<nav id="nav">')[1].split("</nav>")[0]
    html = f"""<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
    <link rel="stylesheet" href="/app-phone.css"><nav id="nav">{nav}</nav>
    <script>window.{engine}=true;window.E={{files:[]}};</script>
    <script>window.I18N={{add:(_,d)=>window.labels=d,t:k=>labels[k]}};</script>
    <script src="/flow-button.js?labels"></script><script src="/sito.js"></script><script src="/tpmine-loader.js"></script>"""

    def serve(route):
        name = route.request.url.split("?")[0].split("/")[-1]
        if not name:
            return route.fulfill(body=html, content_type="text/html")
        if route.request.url.endswith("?labels"):
            return route.fulfill(path=WEB / "lang/en/flow-button.js")
        if name == "indice.json":
            return route.fulfill(json={"js": ["engine.js"]})
        if name == "manifest.json":
            return route.fulfill(json={"table": {"js": "table.js", "wasm": "test"}})
        if name in ("engine.js", "table.js"):
            return route.fulfill(body=BATCH if name == "engine.js" else TABLE, content_type="text/javascript")
        path = ROOT / "flow/lazy" / name if name.startswith("flow-button") else WEB / name
        return route.fulfill(path=path) if path.is_file() else route.abort()

    pg.route("**/*", serve)
    pg.goto(f"https://example.test/?flow={flag}")
    trigger = pg.locator("#flow-start")
    expect(trigger).to_be_disabled()
    pg.evaluate("""() => { E.files=[{file:"a"},{file:"a#2"},{file:"b",vis:false}];
      document.dispatchEvent(new Event("filelist")); }""")
    expect(trigger).to_contain_text("1")
    pg.evaluate("""() => {
      window.ST = {files:[{name:"a",use:true},{name:"b",use:true},{name:"c",use:false}]};
      E.files.push({file:"c",vis:true});
      document.dispatchEvent(new Event("filelist"));
    }""")
    expect(trigger).to_contain_text("2")
    trigger.click()
    modal = pg.locator("#flow-review")
    expect(modal).to_contain_text("full scan")
    expect(modal.locator("fieldset").get_by_role("checkbox")).to_have_count(2)
    tp = check_tp_option(modal)
    assert modal.evaluate("d=>d.scrollWidth<=d.clientWidth")
    pg.keyboard.press("Escape")
    expect(trigger).to_be_focused()
    pg.evaluate("""() => {
      ST.files[1].use = false;
      document.dispatchEvent(new Event("change"));
    }""")
    expect(trigger).to_contain_text("1")
    trigger.press("Enter")
    start = modal.get_by_role("button", name="Start")
    modal.locator("fieldset").get_by_role("checkbox").uncheck()
    expect(start).to_be_disabled()
    modal.get_by_text("Reset", exact=True).click()
    expect(tp).to_be_disabled()
    expect(tp).not_to_be_checked()
    if width == 1280:
        pg.evaluate("document.documentElement.style.zoom = '2'")
        start.scroll_into_view_if_needed()
        expect(start).to_be_in_viewport(ratio=0.99)
        assert modal.evaluate("d => d.getBoundingClientRect().bottom <= innerHeight")
    start.click()
    expect(pg.locator("#flow-running")).to_contain_text("det")
    pg.evaluate("window.finish()")
    check_results(modal)
    expect(trigger).to_be_focused()
    pg.evaluate("window.cached = true")
    trigger.click()
    start.click()
    expect(modal.locator("tbody tr")).to_have_count(100)
    expect(modal).to_be_visible()
    pg.keyboard.press("Escape")
    expect(trigger).to_be_focused()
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
