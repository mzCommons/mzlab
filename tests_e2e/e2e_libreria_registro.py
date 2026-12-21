"""Session revisions and spreadsheet-safe local exports with synthetic library records."""
# covers: mzlab/web/libreria-registro.js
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


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        try:
            exercise(browser.new_page(offline=True))
        finally:
            browser.close()
    print("OK library session revisions and exports")
