"""Full molecule information follows the active structure without an external request."""
# covers: mzlab/web/disegno-scheda.js, mzlab/web/disegno-proprieta.js
from pathlib import Path
from tempfile import TemporaryDirectory
from lib import ROOT, Run, free_port, sync_playwright, wait_for_js

if not (ROOT / "site/static/wasm-feat/molkit").is_dir():
    print("SKIP build molkit first")
    raise SystemExit(0)

with sync_playwright() as pw, TemporaryDirectory() as tmp:
    run = Run(port=free_port(), wd=str(Path(tmp) / "wd"))
    try:
        page = run.page(pw, touch=False, viewport={"width": 1440, "height": 900})
        external = []
        page.on("request", lambda req: external.append(req.url)
                if req.url.startswith("https://") else None)
        page.click("#nav [data-v=draw]")
        wait_for_js(page, "window.TPDraw?.ready()", 60000)
        page.evaluate("document.querySelector('#kframe').contentWindow.ketcher.setMolecule('CCO')")
        panel = page.locator("#ds-properties")
        panel.get_by_text("PubChem", exact=True).wait_for(timeout=20000)
        assert panel.get_by_text("BioTransformer", exact=True).is_visible()
        assert panel.get_by_role("link", name="MassBank").get_attribute("rel") == "noopener noreferrer"
        assert "Even" in panel.inner_text() and "Unpaired electrons" not in panel.inner_text()
        assert all(s in panel.inner_text() for s in ("DBE", "Nitrogen rule", "logP", "logS"))
        assert not page.is_visible("#ds-ions") and not page.is_visible("#prop-card")
        assert page.is_visible("#ds-formula") and not page.is_visible("#anal-title")
        assert "-0.00" not in panel.inner_text()
        page.evaluate("document.querySelector('#kframe').contentWindow.ketcher.setMolecule('C[NH3+]')")
        panel.get_by_text("Neutral form (−1 H)", exact=True).wait_for()
        assert page.locator("#ds-status[data-state=ok]").is_visible()
        assert page.locator("#ds-mass").evaluate("m => m.previousElementSibling.innerText") == "m/z"
        assert not page.locator("#ds-mass").inner_text().endswith("Da")
        assert "Nitrogen rule (neutral)" in panel.inner_text()
        assert not external, "unexpected external request"
        page.evaluate("document.querySelector('#kframe').contentWindow.ketcher.setMolecule('')")
        panel.wait_for(state="hidden")
        assert not panel.inner_text()
        assert not [e for e in run.errs if e[0] == "pageerror"]
        print("OK Draw molecule panel and clear")
    finally:
        run.close()
