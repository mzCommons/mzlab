"""Advanced plan selection with delayed reads, migration and retry, without a running engine."""
# covers: flow/lazy/flow-page.js
import json
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]


def check(page):
    errors = []
    page.on("pageerror", lambda error: errors.append(error.stack))
    page.set_content("""<main></main><script>
      window.FLOW = {};
      window.I18N = {add: (_, dict) => window.words = dict, t: key => words[key]};
    </script>""")
    page.add_script_tag(path=ROOT / "mzlab/web/lang/en/flow-plan.js")
    for part in ("ui", "plan", "check", "inputs", "page"):
        page.add_script_tag(path=ROOT / f"flow/lazy/flow-{part}.js")
    page.evaluate("""() => {
      Object.assign(FLOW, {
        registry: () => ({byId: new Map([["example", {version: 2}]])}),
        palette: () => ({root: document.createElement("div"), update() {}}),
        INPUT_TYPES: [], chain: () => document.createElement("section"), goal: () => ({reached: true}),
        learnFacets() {}, unsaved() {},
        lineCall: s => new Promise(resolve => window.finishMigration = () => resolve(JSON.stringify(s.plan)))
      });
      // Await the actual asynchronous handler, including completion of a stale read.
      const el = FLOW.el;
      window.reads = {};
      FLOW.el = (tag, attrs, ...kids) => {
        if (attrs?.id === "fl-file") {
          const change = attrs.onchange;
          attrs.onchange = e => { reads[e.target.files[0].name] = change(e); };
        }
        return el(tag, attrs, ...kids);
      };
      FLOW.mount(document.querySelector("main"), []);
      const read = File.prototype.text;
      File.prototype.text = async function () {
        if (this.name === "slow.json") await new Promise(resolve => window.releaseRead = resolve);
        if (window.unreadable) throw new DOMException("Unavailable", "NotReadableError");
        return read.call(this);
      };
    }""")

    def select(name, version=2):
        doc = {"format": "mzflow/2", "steps": [{"id": name.split(".")[0], "step": f"example@{version}"}]}
        page.set_input_files("#fl-file", {"name": name, "mimeType": "application/json", "buffer": json.dumps(doc).encode()})

    for name, version, release in [("slow.json", 2, "releaseRead"), ("old.json", 1, "finishMigration")]:
        select(name, version)
        page.wait_for_function(f"!!window.{release}")
        select("chosen.json")
        page.evaluate("reads['chosen.json']")
        page.evaluate(f"() => {{ {release}(); return reads['{name}']; }}")
        expect(page.locator("main")).to_contain_text("Opened chosen.json.")
        assert page.evaluate("FLOW.current.plan.steps[0].id") == "chosen"

    page.evaluate("""() => {
      const s = FLOW.current;
      s.plan.steps[0].id = "edited";
      s.refresh();
      window.unreadable = true;
    }""")
    select("retry.json")
    page.evaluate("reads['retry.json']")
    expect(page.locator("main")).to_contain_text("retry.json: Could not read the plan.")
    assert page.evaluate("FLOW.current.plan.steps[0].id === 'edited' && FLOW.current.saved !== FLOW.current.snap")
    page.evaluate("window.unreadable = false")
    select("retry.json")
    page.evaluate("reads['retry.json']")
    expect(page.locator("main")).to_contain_text("Opened retry.json.")
    assert page.evaluate("FLOW.current.plan.steps[0].id === 'retry' && FLOW.current.saved === FLOW.current.snap")
    assert not errors, errors


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser.new_page())
        browser.close()
