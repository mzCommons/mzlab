"""Find a compound in the installed libraries: the form calls the worker's `find`, lists the hits, flags a duplicate and shows an engine error."""
# covers: mzlab/web/libreria-trova.js, mzlab/web/libreria-corpo.js
import json
from pathlib import Path

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"

# Invented compounds. The engine answer is shaped like docs/schemi/lib-find-1.json.
DOC = {
    "schema": "lib-find/1", "by": "name", "value": "fictacin",
    "libraries": [{"name": "A", "entries": 2, "matches": 1}, {"name": "B", "entries": 1, "matches": 1}],
    "hits": [
        {"library": "A", "index": 0, "accession": "A-1", "name": "Fictacin B", "formula": "C10H12N2O", "inchikey": "AAAAAAAAAAAAAA-BBBBBBBBBB-N", "adduct": "[M+H]+", "license": "", "precursor_mz": 200.1, "polarity": 1, "charge": 1},
        {"library": "B", "index": 0, "accession": "B-1", "name": "fictacin b", "formula": "C10H12N2O", "inchikey": "AAAAAAAAAAAAAA-ZZZZZZZZZZ-N", "adduct": "[M+H]+", "license": "", "precursor_mz": 200.1001, "polarity": 1},
    ],
    "duplicates": [{"inchikey": "AAAAAAAAAAAAAA", "adduct": "[M+H]+", "polarity": 1, "libraries": ["A", "B"]}],
}


MANIFEST = {
    "schema": "lib-manifest/1", "libraries": [],
    "diff": {"same": 1, "changed": [{"source": "Invented source", "here": "2", "there": "1"}],
             "only_here": [{"name": "b.mgf", "source": "", "version": ""}], "only_there": []},
}


def exercise(pg):
    pg.route("**/*", lambda route: route.fulfill(content_type="text/html", body="<main></main>"))
    pg.goto("http://localhost/")
    pg.evaluate("window.I18N = {labels:{}, add(_, m){Object.assign(this.labels,m)}, t(k, p = {}){return (this.labels[k] || k).replace(/\\{(\\w+)\\}/g, (_, n) => p[n])}}")
    pg.add_script_tag(content=(WEB / "lang/en/libraries.js").read_text())
    pg.add_script_tag(content=(WEB / "lang/en/library-candidate.js").read_text())
    pg.add_script_tag(type="module", content=(WEB / "libreria-trova.js").read_text() + "\nwindow.bindFind = mount;")
    pg.wait_for_function("!!window.bindFind")
    pg.evaluate("""([doc, man]) => {
      window.sent = []; window.manifests = [];
      bindFind(document.querySelector("main"), async (cmd, payload) => {
        if (payload.op === "manifest") { manifests.push(payload.against); return {text: JSON.stringify(man)}; }
        sent.push([cmd, JSON.parse(payload.request)]);
        if (JSON.parse(payload.request).value === "bad") throw new Error(JSON.stringify({error_key: "err.lib.find.value", params: {}}));
        return {text: JSON.stringify(doc)};
      });
    }""", [DOC, MANIFEST])
    box = pg.locator("#lib-find-q")
    box.fill("fictacin")
    box.press("Enter")                      # the keyboard alone submits
    pg.wait_for_selector("table tbody tr")
    assert pg.locator("table tbody tr").count() == 2
    assert pg.get_by_role("columnheader", name="Charge").count() == 1
    assert pg.locator("tbody tr td:nth-child(3)").all_text_contents() == ["1+", ""]
    assert "more than one library" in pg.locator("[role=status]").inner_text()
    sent = pg.evaluate("sent")
    assert sent == [["find", {"value": "fictacin", "by": "auto", "top_n": 100}]], sent
    pg.locator("#lib-find-by").select_option("formula")
    box.fill("bad")
    pg.get_by_role("button", name="Find").click()
    pg.wait_for_function("document.querySelector('[aria-live]').textContent.startsWith('Write what to look for')")
    assert pg.locator("table").count() == 0
    # the list of libraries: compare with a saved list from another computer
    pg.set_input_files("input[type=file]", files=[{"name": "other.json", "mimeType": "application/json", "buffer": b'{"schema":"lib-manifest/1"}'}])
    pg.wait_for_function("document.body.textContent.includes('have another version')")
    assert pg.evaluate("manifests") == ['{"schema":"lib-manifest/1"}']
    assert "this computer 2, the other list 1" in pg.locator("li").first.inner_text()
    assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth")


if __name__ == "__main__":
    with sync_playwright() as driver:
        browser = driver.chromium.launch()
        try:
            exercise(browser.new_page())
        finally:
            browser.close()
    print("OK find in installed libraries: form, hits, duplicate warning, error")
