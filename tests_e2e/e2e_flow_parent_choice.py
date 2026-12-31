"""Comparable parents: user selection goes to the next plan only."""
# covers: flow/lazy/flow-button-result.js, flow/lazy/flow-button-canvas.js
import hashlib
import json
from pathlib import Path

from e2e_flow_button_reports import WEB, expect, serve_reports, sync_playwright

LAZY = Path(__file__).resolve().parents[1] / "flow/lazy"


def outdated(page):
    """The picked time is taken back when its data changes, and a result of other samples cannot give one."""
    # the picked time holds while the data is the same; another role, time, file or molecule takes it back and says so
    page.evaluate("""() => {
      document.documentElement.classList.remove("flow-canvas");
      window.checks = 0;
      window.notes = document.createElement("div");
      window.kept = QTOOLS.guided.canvas.link;
      const text = link.plans()[0], base = {inputs:[{name:"a",type:"mzml"},{name:"parent.json",type:"structure"}],steps:[{id:"link",step:"tp.link@2"}]};
      window.again = (choice, change) => {
        checks = 0;
        const made = kept(FLOW,[],new Map(),[{...text, choice:{...text.choice,...choice}}],()=>checks++,notes);
        const doc = {groups:[{group:"g",files:[{file:"a"}]}],left_out:change.out||[]};
        const ask = {files:[{name:"a",role:"sample",time_min:5,...change.a},{name:"b",role:"blank"}],tp:{query:"C2H6O",adduct:"auto",...change.tp}};
        const plans = () => [{id:"g",parent:original,plan:made.plans()?.[0].plan || base}];
        const old = made.update(plans(),doc,[],ask);
        if (old) made.update(plans(),doc,[],ask);
        const own = made.plans()?.[0];
        made.end();
        return {old, checks, own:!!own, rt:own ? JSON.parse(own.texts["parent.json"]).rt : null, sha:own?.plan.inputs[1].sha256, said:notes.textContent, live:!!notes.querySelector("[role=status]")};
      };
    }""")
    choice = page.evaluate("link.plans()[0].choice")
    assert choice["rt"] == 4 and choice["alone"] and json.loads(choice["before"]["text"])["rt"] == 2, choice
    basis = json.dumps([[["a", None, "sample", 5, None]], "C2H6O", "auto"], separators=(",", ":"))
    again = lambda change, **more: page.evaluate("([c, d]) => again(c, d)", [{"basis": basis, **more}, change])
    same = again({})
    assert (same["old"], same["own"], same["rt"], same["live"]) == (False, True, 4, False), same
    for change in ({"a": {"role": "t0"}}, {"a": {"time_min": 7}}, {"tp": {"query": "C3H8O"}}, {"out": [{"file": "b", "reason": "not_in_plan", "detail": "g"}]}):
        gone = again(change)
        assert gone["old"] and gone["checks"] == 1 and not gone["own"] and gone["live"] and "4 min" in gone["said"], (change, gone)
    # a plan with other changes stays, with the time the parent had before
    more = again({"a": {"role": "t0"}}, alone=False)
    assert more["own"] and more["rt"] == 2 and "4 min" in more["said"], more
    # a result of other samples: its time is not put on the canvas
    page.evaluate("""() => {
      document.documentElement.classList.add("flow-canvas");
      const s = {plan:{},history:[],snap:"{}",refresh(){}}, list = role => JSON.stringify({samples:[{file:"a",kind:role,sha256:role}]});
      link.end();
      Object.assign(FLOW,{current:s});
      QTOOLS.guided.goal = {group:"g",parent:original,samples:list("sample"),rt:4};
      kept(FLOW,[],new Map(),[],()=>{},document.createElement("div")).update([{id:"g",parent:original,samples:list("blank"),plan:{inputs:[{name:"a",type:"mzml"},
        {name:"samples.json",type:"samples"},{name:"parent.json",type:"structure"}],steps:[{id:"link",step:"tp.link@2"}]}}],{groups:[{group:"g",files:[{file:"a"}]}]},[]);
    }""")
    page.wait_for_function("FLOW.current.note?.includes('Run Flow again')")
    assert page.evaluate("JSON.parse(FLOW.current.parents['parent.json']).rt") == 2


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
    # a time read before the alignment, with no other candidate: one line, no list
    line = page.evaluate("""() => {
      const box = document.createElement("div"), text = JSON.stringify({schema:"tp-pairing/1", parent_choice:{rt:5,by:"raw",raw_rt:5.6,products:2,differs:false,alternatives:[]}});
      QTOOLS.guided.canvas.parentChoices(box, {files:[{name:"link.pairing.json",text}]}, {}, null);
      return [box.childElementCount, box.textContent];
    }""")
    assert line[0] == 1 and "5.6 min" in line[1] and "5 min after the alignment" in line[1], line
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
    outdated(page)
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser, 1280, 800, False)
        check(browser, 768, 1024, True)
