"""Combine analyses: only the table read that was asked last fills the dialog, and a failed read leaves no earlier table to run."""
# covers: flow/lazy/flow-button-study.js
import json
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
JOIN = json.dumps({"tables": [], "conflicts": [], "near_ids": [], "tables_absent": [], "samples": 1, "samples_in_every_table": 1})


def setup(page):
    page.set_content("<main></main>")
    page.evaluate("""join => {
      window.I18N = {t: (key, p) => key + (p ? JSON.stringify(p) : "")};
      window.asked = []; window.hold = {}; window.release = {};
      // a read of a file named in `hold` ends only when `release[name]()` is called; «bad» fails
      const read = File.prototype.arrayBuffer;
      File.prototype.arrayBuffer = function () {
        if (this.name === "bad.csv") return Promise.reject(new Error("unreadable"));
        if (!hold[this.name]) return read.call(this);
        return new Promise(done => { release[this.name] = () => done(read.call(this)); });
      };
      const node = (tag, text) => { const e = document.createElement(tag); if (text != null) e.textContent = text; return e; };
      const button = (text, run) => { const b = node("button", text); b.type = "button"; b.onclick = run; return b; };
      window.QTOOLS = {guided: {node, button, reason: e => String(e.message || e), save: () => {},
        package: {pack: files => files.map(([name]) => name), ask: async request => { asked.push(request.body); return {info: request.what === "study.join" ? join : "x"}; }}}};
    }""", JOIN)
    page.add_script_tag(path=ROOT / "flow/lazy/flow-button-study.js")
    page.evaluate("QTOOLS.guided.study()")


def check(browser):
    page = browser.new_page(viewport={"width": 1024, "height": 768})
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    setup(page)
    dialog = page.locator("#flow-study")
    tables = dialog.get_by_label("flow.study.files")
    run = dialog.get_by_role("button", name="flow.study.run")
    with tempfile.TemporaryDirectory() as tmp:
        files = {name: Path(tmp) / name for name in ("old.csv", "latest.csv", "samples.csv", "bad.csv")}
        for name, path in files.items():
            path.write_text("id\n" + name)
        # out of order: the old read ends after the latest one
        page.evaluate("hold['old.csv'] = true")
        tables.set_input_files(str(files["old.csv"]))
        expect(run).to_be_disabled()
        tables.set_input_files(str(files["latest.csv"]))
        dialog.get_by_label("flow.study.sheet").set_input_files(str(files["samples.csv"]))
        expect(run).to_be_enabled()
        # the old read ends and its continuation has run (a macrotask later) before the request
        page.evaluate("async () => { await release['old.csv'](); await new Promise(done => setTimeout(done)); }")
        run.click()
        page.wait_for_function("() => asked.length === 1")
        sent = page.evaluate("asked[0]")
        assert sent == ["latest.csv", "study/samples.csv"], sent
        # a failed latest read leaves nothing to run, not the table read before
        tables.set_input_files(str(files["bad.csv"]))
        expect(run).to_be_disabled()
        expect(dialog.get_by_role("button", name="flow.study.template")).to_be_disabled()
        expect(dialog.get_by_role("status").first).to_contain_text("unreadable")
        # a good file after the failure works again
        tables.set_input_files(str(files["latest.csv"]))
        expect(run).to_be_enabled()
        expect(dialog.get_by_role("status").first).to_be_empty()
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        check(browser)
        browser.close()
