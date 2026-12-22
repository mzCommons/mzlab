"""Session revisions and spreadsheet-safe local exports with synthetic library records."""
# covers: mzlab/web/libreria-registro.js, mzlab/web/ident-assign.js, mzlab/web/libreria-review.js
import json
from pathlib import Path
from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def exercise(page):
    page.add_script_tag(type="module", content=(WEB / "libreria-registro.js").read_text()
                        + "\nwindow.makeLedger = createLedger;")
    page.wait_for_function("!!window.makeLedger")
    result = page.evaluate(r"""() => {
      const ledger = makeLedger(), file = {}, reference = {};
      const scope = {file, query:"request-a", library:"source-a", reference, feature:"pos:0"};
      const r = {file:"/private/run.mzML", library:"C:\\private\\library.mzlib", scan:0, mode:"identity",
        status:"provisional", name:"=1+1", note:"\t+Δ\nnext", massError:-0.2, method:{name:"LC",path:"/private/lc",source:"/private/a.meth"}, thresholds:{entropy:0.75},
        proposedLevel:"3a", accession:null, path:"/private/data", version:"v1", isolationShare:0};
      const first = ledger.append(scope,r);
      r.thresholds.entropy = 0.9;
      ledger.append({...scope,file:{}},r);
      ledger.append({...scope,reference:{}},r);
      ledger.append(scope,{...r,status:"reviewed"});
      ledger.append(scope,{...r,mode:"analog",status:"analog",scan:[0,1]});
      ledger.append(scope,{...r,version:"v2"});
      let refused = false;
      try { ledger.append(scope,{...r,mode:"analog",status:"assigned"}); } catch { refused=true; }
      ledger.exportRows(x=>{x.thresholds.entropy=0; return true});
      return {first,refused,all:ledger.exportRows(),filtered:ledger.exportRows(x=>x.revision>1),
              empty:ledger.exportRows(()=>false)};
    }""")
    assert result["refused"] and result["first"] == 1
    full = result["all"]
    assert "private" not in json.dumps(full)
    data = json.loads(full["json"])
    assert data["format"] == "library-reviews/1" and data["count"] == full["count"] == 6
    rows = data["rows"]
    assert [r["previous"] for r in rows] == [None, None, None, 1, None, None]
    assert rows[0]["thresholds"]["entropy"] == 0.75 and rows[3]["thresholds"]["entropy"] == 0.9
    assert rows[0]["method"] == {"name": "LC", "source": "a.meth"}
    assert rows[0]["scan"] == 0 and rows[4]["scan"] == [0, 1]
    assert rows[0]["isolationShare"] == 0 and rows[0]["isolationScans"] is None
    assert json.loads(result["filtered"]["json"])["rows"] == [rows[3]]
    assert result["empty"]["count"] == 0 and len(result["empty"]["tsv"].splitlines()) == 1
    lines = full["tsv"].splitlines()
    assert len(lines) == 7 and len({line.count("\t") for line in lines}) == 1
    row = dict(zip(lines[0].split("\t"), lines[1].split("\t")))
    assert row["name"] == "'=1+1" and row["note"] == "' +Δ next" and row["massError"] == "-0.2"
    assert json.loads(row["thresholds"]) == rows[0]["thresholds"]



def decisions(page):
    def serve(route):
        path = route.request.url.removeprefix("http://localhost/")
        if not path:
            route.fulfill(content_type="text/html", body="<main><div id=idn-asg><button id=idn-assign></button><button id=idn-asg-clear></button></div></main>")
        elif path in {"ident-assign.js", "ident-atoms.js", "rust-msngrafo.js", "feat-manifesto.js", "ident-campagna.js", "mol-svg.js", "libreria-review.js", "libreria-registro.js"}:
            route.fulfill(content_type="text/javascript", path=WEB / path)
        else:
            route.abort()

    page.route("**/*", serve)
    page.goto("http://localhost/")
    page.evaluate("""async () => {
      window.I18N = {t:k=>k};
      const {wireAssign} = await import('/ident-assign.js');
      const {reviewButton} = await import('/libreria-review.js');
      const {sessionLedger} = await import('/libreria-registro.js');
      const a = {name:'A',lib:'Ref',accession:'one',ent:0.91,properties:[{key:'pKa',value:4,source:'reference'}]};
      const q = {f:{file:'/private/test.mzML'},sid:0,rt:4,prec:110,pol:1,peaks:[[100,2]]};
      const res = {key:'q',results:[a,{...a,accession:'two'}],mode:'identity',flags:['check']};
      const root = document.querySelector('main');
      const bind = i => wireAssign(root,res,i,()=>{},null,q,[99]);
      bind(0);
      window.rows = () => JSON.parse(sessionLedger.exportRows().json).rows;
      if(rows().length) throw Error('display must never assign');
      root.querySelector('#idn-assign').click();
      bind(1);
      root.querySelector('#idn-asg-clear').click();
      const st = {prec:110,sel:{k:'id'},res,lv:{gates:[{id:'score',ok:true}]},
        record:(scope,row)=>sessionLedger.append(scope,row)};
      reviewButton(root,{q,st,d:{open:true}},a);
    }""")
    page.locator("[data-review=open]").click()
    page.locator("dialog select").select_option("rejected")
    page.get_by_role("button", name="lw.review.save").click()
    rows = page.evaluate("rows()")
    assert [r["status"] for r in rows] == ["assigned", "cleared", "rejected"]
    assert rows[1]["previous"] == rows[0]["id"] and rows[1]["accession"] == "one"
    assert rows[0]["excludedPeaks"] == [99] and rows[0]["scan"] == 0
    assert rows[2]["propertySources"][0]["source"] == "reference" and rows[2]["checks"][0]["ok"]
    assert "/private/" not in json.dumps(rows)
    page.locator("[data-review=open]").click()
    assert page.locator("dialog select").input_value() == "rejected"


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        try:
            exercise(browser.new_page(offline=True))
            decisions(browser.new_page(offline=True))
        finally:
            browser.close()
    print("OK library session revisions and exports")
