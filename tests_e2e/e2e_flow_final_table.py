"""Advanced must keep the chosen final table when a plan is edited and saved."""
# covers: flow/lazy/flow-inputs.js
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]


def check(page):
    page.set_content("<script>window.FLOW = {};</script>")
    for part in ("ui", "plan", "check", "inputs"):
        page.add_script_tag(path=ROOT / f"flow/lazy/flow-{part}.js")
    recipe = (ROOT / "docs/recipes/kinetic-lr.mzflow.json").read_text(encoding="utf-8")
    page.evaluate("""text => {
      const source = JSON.parse(text);
      window.save = plan => JSON.parse(FLOW.exportText(plan));
      window.openPlan = plan => FLOW.importText(JSON.stringify(plan));
      window.sample = source;
      window.current = openPlan({...source, final_table:"gap"}).plan;
    }""", recipe)
    assert page.evaluate("current.final_table") == "gap"
    page.evaluate("current.steps.find(s => s.id === 'gap').label = 'Selected output'")
    assert page.evaluate("openPlan(save(current)).plan.final_table") == "gap"
    assert page.evaluate("save({...current, final_table:'ali'}).final_table") == "ali"
    assert page.evaluate("!('final_table' in save(openPlan(sample).plan))")
    assert page.evaluate("!!openPlan({...sample, final_table:42}).error")
    page.evaluate("FLOW.removeStep(current, 'gap')")
    assert page.evaluate("!('final_table' in save(current))")


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch().new_page())
