"""Isolated Draw properties before the shared sidebar is mounted."""
# covers: mzlab/web/disegno-proprieta.js, mzlab/web/lang/en/draw-properties.js
from pathlib import Path
from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab/web"


def main():
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path="/usr/bin/chromium" if Path("/usr/bin/chromium").exists() else None)
        page = browser.new_page(viewport={"width": 330, "height": 800})
        # the module and what it imports are served, so that its own imports resolve
        files = {"/" + name: WEB / name for name in ("disegno-proprieta.js", "solubility-check.js")}

        def serve(route):
            path = route.request.url.removeprefix("http://localhost")
            if path == "/":
                route.fulfill(content_type="text/html", body="<!doctype html><title>t</title>")
            elif path in files:
                route.fulfill(content_type="text/javascript", path=files[path])
            else:
                route.abort()

        page.route("**/*", serve)
        page.goto("http://localhost/")
        for name in ("i18n", "lang/en/draw", "lang/en/draw-properties"):
            page.add_script_tag(path=WEB / (name + ".js"))
        page.evaluate("""async () => {
          const {renderProperties} = await import('/disegno-proprieta.js');
          const host = document.body.appendChild(document.createElement('aside'));
          const structure = {text:'Ion', charge:1, unpaired:0, odd:false};
          const neutral = {molfile:'parent', hydrogenDelta:-1, logp:2, tpsa:27, hbd:1, hba:2};
          const sidebar = {neutral, dbe:0, nitrogenRule:true};
          const result = {analysis:{structure}, sidebar, mw:10, tpsa:4, hba:1, hbd:0};
          window.radical = () => Object.assign(structure, {odd:true, unpaired:1});
          window.show = (n, check, blocked) => {
            window.used = [];
            sidebar.neutral = blocked ? null : neutral;
            sidebar.nitrogenRule = blocked ? null : true;
            sidebar.reason = blocked ? 'ambiguousIon' : undefined;
            const pieces = Array.from({length:n}, (_, i) => ({
              name:'unit'+i, molfile:'ion', result, check, select:()=>window.picked=i
            }));
            renderProperties(host, pieces, graph => { window.used.push(graph); return -1; });
          };
        }""")
        page.evaluate("show(0)")
        assert page.get_by_text("Select a molecule").count() == 1
        page.evaluate("show(1)")
        assert not page.get_by_role("img").count()
        assert page.evaluate("used") == ["parent"]
        page.evaluate("show(1, true)")
        assert page.get_by_role("img", name="Structure checked").count() == 1
        assert page.get_by_text("Neutral form (−1 H)").count() == 1
        content = page.locator("aside").inner_text()
        assert content.index("Neutral form") < content.index("TPSA") < content.index("27.0")
        assert "1 / 2" in content and "1 / 0" not in content
        assert page.evaluate("document.body.scrollWidth <= innerWidth")
        page.evaluate("show(1, '<em>Warning</em>')")
        assert not page.locator("em, svg").count() and not page.evaluate("used")
        page.evaluate("show(1, true, true)")
        assert page.get_by_text("No clear neutral form").count() == 1
        assert not page.evaluate("used") and not page.get_by_text("logP").count()
        assert "TPSA" not in page.locator("aside").inner_text()
        page.evaluate("show(1)")
        assert "Even" in page.inner_text("aside") and "Unpaired electrons" not in page.inner_text("aside")
        page.evaluate("radical(); show(1)")
        assert "Odd" in page.inner_text("aside") and "Unpaired electrons" in page.inner_text("aside")
        page.evaluate("show(2)")
        page.get_by_role("button", name="Select unit1").press("Enter")
        assert page.evaluate("picked") == 1
        browser.close()


if __name__ == "__main__":
    main()
