"""Comparable parents: user selection goes to the next plan only."""
# covers: flow/lazy/flow-button-result.js, flow/lazy/flow-button-canvas.js
import hashlib
import json
from pathlib import Path

from e2e_flow_button_reports import WEB, expect, serve_reports, sync_playwright

LAZY = Path(__file__).resolve().parents[1] / "flow/lazy"


def check(browser, width, height, given):
    page = browser.new_page(viewport={"width": width, "height": height}, has_touch=width < 1100)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], errors, "partial")
    page.goto("https://example.test/?flow=1")
    page.evaluate("""() => {
      document.body.innerHTML = '<button id="flow-advanced">Advanced</button><button id="flow-back">Back</button><main></main>';
      window.FLOW = {};
    }""")
    for script in [WEB / "lang/en/flow-detail.js", LAZY / "flow-parent.js", LAZY / "flow-button.js", LAZY / "flow-button-canvas.js"]:
        page.add_script_tag(path=str(script))
    page.evaluate("""given => {
      const host = document.querySelector("main"), U = QTOOLS.guided;
      const file = {name:"link.pairing.json", text:JSON.stringify({schema:"tp-pairing/1",
        parent_choice:{rt:2,by:given?"given":"area",products:3,differs:true,alternatives:[
          {rt:4,products:3,differs:true},{rt:6,products:3,differs:false},{rt:9,products:null,differs:null}]}})};
      window.original = JSON.stringify({name:"Synthetic", formula:"C2H6O", rt:2});
      U.canvas.parentChoices(host, {files:[{name:file.name,text:"{}"}]}, {}, null);
      U.canvas.parentChoices(host, {files:[file]}, {parent:original}, set => U.goal = {group:"g",...set});
    }""", given)
    expect(page.locator("summary")).to_contain_text("Selected by retention time" if given else "Largest initial area")
    expect(page.locator("li")).to_have_count(3)
    for i, text in enumerate(["Different products (3)", "Same products (3)", "Products not compared"]):
        expect(page.locator("li").nth(i)).to_contain_text(text)
    page.get_by_role("button", name="Use 4 min in a new plan").press("Enter")
    page.evaluate("""() => {
      document.documentElement.classList.add("flow-canvas");
      const s = {plan:{},history:[],snap:"{}",refresh(){}};
      Object.assign(FLOW,{current:s,exportPlan:p=>p,diskOf:x=>x,dataFiles:()=>["a"],planSafe(){},unsaved(){},
        batch:{sameSide:()=>true}});
      window.link = QTOOLS.guided.canvas.link(FLOW,[],new Map(),[],()=>{},document.createElement("div"));
      link.update([{id:"g",parent:original,plan:{inputs:[{name:"a",type:"mzml"},{name:"parent.json",type:"structure"}],
        steps:[{id:"link",step:"tp.link@2"}]}}],{groups:[{group:"g",files:[{file:"a"}]}]},[]);
    }""")
    page.wait_for_function("FLOW.current.note?.includes('4 min')")
    page.locator("#flow-back").click()
    plan = page.evaluate("link.plans()[0]")
    text = plan["texts"]["parent.json"]
    assert json.loads(text) == {"name": "Synthetic", "formula": "C2H6O", "rt": 4}
    assert plan["plan"]["inputs"][1]["sha256"] == hashlib.sha256(text.encode()).hexdigest()
    assert page.evaluate("JSON.parse(original).rt") == 2
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser, 1280, 800, False)
        check(browser, 768, 1024, True)
