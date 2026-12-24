"""Offline library review. Display changes must leave the proposed match intact."""
# covers: mzlab/web/libreria-revisione.js, mzlab/web/libreria-finestra-css.js
from pathlib import Path
from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def setup_review(page):
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    allowed = {"/" + name: WEB / name for name in (
        "libreria-revisione.js", "libreria-finestra-css.js", "libreria-struttura.js", "libreria-registro.js", "solubility-check.js",
        "mol-svg.js", "vendor/openchemlib.js", "libreria-contesto.js", "ident-controlli.js", "ident-flags.js", "lang/en/library-candidate.js")}

    def serve(route):
        path = route.request.url.removeprefix("http://localhost")
        if path == "/":
            route.fulfill(content_type="text/html", body="<dialog id=libwhat></dialog>")
        elif path in allowed:
            route.fulfill(content_type="text/javascript", path=allowed[path])
        else:
            errors.append(path)
            route.abort()

    page.route("**/*", serve)
    page.goto("http://localhost/")
    page.evaluate("""async () => {
      const dict = {};
      window.I18N = {add:(_,values)=>Object.assign(dict,values),
        t:(key,args={})=>Object.entries(args).reduce((s,[k,v])=>s.replace('{'+k+'}',v),dict[key])};
      await import('/lang/en/library-candidate.js');
      const m = await import('/libreria-revisione.js');
      const {flagsRequest} = await import('/ident-flags.js');
      const original = window.fetch;
      let reads = 0;
      window.fetch = async url => ({json:async()=>url.includes('nearest_scan') ? {sid:1} : {mz:[10], y:[++reads]}});
      const f = {k:0};
      await flagsRequest({f,rt:1},true);
      await flagsRequest({f,rt:1},true);
      const next = await flagsRequest({f:{k:0},rt:1},true);
      if (next.ms1.it[0] !== 2) throw Error('survey leaked across file slot reuse');
      window.fetch = original;
      const style = document.createElement('style');
      style.textContent = (await import('/libreria-finestra-css.js')).CSS;
      document.head.append(style);
      const d = document.querySelector('dialog'), $ = sel => d.querySelector(sel);
      d.innerHTML = '<div class="lw-main"><div class="lw-left"><div class="lw-tbl" id="lw-list"><table><colgroup><col><col></colgroup><thead><tr><th>Name</th><th>Score</th></tr></thead><tbody><tr class="row sel" data-i="0"><td>Alpha</td><td>0.9</td></tr><tr class="row mem" hidden data-i="1"><td>Beta</td><td>0.8</td></tr></tbody></table></div></div><div class="lw-right"><div id="lw-strip"></div></div></div>';
      d.showModal();
      const a = {name:'Alpha',mz:[10,20],pairs:[[0,0],[1,1]]};
      const b = {name:'Beta',mz:[20,30],pairs:[[1,0],[2,1]]};
      const st = {tab:'id',sel:{k:'id',i:0},res:{results:[a,b],query:{mz:[10,20,30],it:[80,100,2]}}};
      const view = {d,$,st};
      m.mountView(view);
      const {createLedger} = await import('/libreria-registro.js');
      const ledger = createLedger();
      m.historyButton(view,ledger);
      const scope = {file:{},query:"q",library:"l",reference:"a"};
      const review = {status:"reviewed",mode:"identity",name:"Alpha",note:"first"};
      st.record(scope,review); st.record(scope,{...review,note:"second"});
      const {structureController} = await import('/libreria-struttura.js');
      const {ocl} = await import('/mol-svg.js');
      const engine = await ocl();
      const prop = new engine.MoleculeProperties(engine.Molecule.fromSmiles("CCO"));
      window.values = [prop.logP.toFixed(2),prop.logS.toFixed(2),prop.polarSurfaceArea.toFixed(0)];
      const meta = document.createElement('div');
      meta.className = 'lw-meta'; meta.innerHTML = '<div id="lw-mol"></div>';
      $('.lw-right').append(meta);
      m.molecule(view,{smiles:'CCO',formula:'C2H6O'},structureController,0.12);
      m.compare(view,a);
      window.change = () => { $('.lw-compare').remove(); m.compare(view,b); };
      window.intact = () => st.res.results[0] === a && st.sel.i === 0;
      const lv = {why:'none',best:a,gates:[{ok:false,txt:'2 vs 6'}]};
      if(m.reason(lv,[],{}).indexOf('2 vs 6') < 0) throw Error('missing threshold');
      if(!m.reason({why:'empty'},[{mcos:0.21},{mcos:0.45}],{analog_mcos_min:0.6}).includes('0.450')) throw Error('wrong analog');
      m.acquisition(view,{clear(){},load(q,draw){draw({rt:1.9,precursor:50,center:50.1,aggregate:{share:0.73,scans:3,assumed:true},bounds:{lo:49.5,hi:51},
        xic:{mz:50,toleranceDa:0.002,rt:[0,1,1.5,2,2.5,3,4],y:[0,100,0,50,0,30,0]},
        ms1:{source:'nearest',rt:1.8,offsetMin:-0.1,mz:[49.4,49.5,49.50001,50,50.2,50.5,51,51.1],y:[70,50,4,100,NaN,0,20,80]}})}});
    }""")
    return errors


def exercise(page):
    errors = setup_review(page)
    page.wait_for_selector("#lw-mol svg")
    text = page.locator(".lw-properties").inner_text()
    assert "C2H6O" in text and "ΔRT +0.120" in text and all(v in text for v in page.evaluate("values")), text
    page.get_by_text("Review history", exact=True).click()
    assert page.locator(".lw-ledger tbody tr").count() == 1
    page.locator(".lw-ledger select").select_option("all")
    assert page.locator(".lw-ledger tbody tr").count() == 2
    page.locator(".lw-ledger input").fill("unrelated")
    assert page.locator(".lw-ledger tbody tr").count() == 0
    assert page.locator(".lw-ledger button").first.is_disabled()
    page.locator(".lw-ledger button").last.click()
    page.wait_for_selector(".lw-ledger", state="detached")
    page.locator("input[type=search]").fill("beta")
    assert page.locator("tr.row:visible").all_text_contents() == ["Beta0.8"]
    assert "outside" in page.locator("output").inner_text() and page.evaluate("intact()")
    page.locator(".lw-tools summary").click()
    page.locator("input[type=checkbox]").uncheck()
    assert page.locator("th:visible").count() == 1
    page.get_by_text("Reset view").click()
    assert page.locator("th:visible").count() == 2 and page.locator("tr.mem").is_hidden()
    page.get_by_text("Compare", exact=True).click()
    page.evaluate("change()")
    assert page.locator(".lw-compare div").all_text_contents() == [
        "Shared m/z (1)  20.0000", "Pinned only (1)  10.0000", "Selected only (1)  30.0000"]
    assert "Nearest" in page.locator(".lw-quality").inner_text()
    assert page.locator(".lw-quality canvas").count() == 2
    quality = page.locator(".lw-quality").inner_text()
    assert "1.900 min" in quality and "73%" in quality and "3 MS²" in quality and "Assumed" in quality
    page.get_by_text("Expand", exact=True).first.click()
    assert page.locator(".lw-wide").count() == 1
    page.get_by_text("Collapse", exact=True).click()
    # The window is asymmetric. Padded chart margins, non-finite and zero samples are not neighbors.
    survey = page.locator(".lw-quality figure").last
    summary = survey.locator("summary")
    assert summary.count() == 1 and not survey.locator("table").count()
    summary.press("Enter")
    table = survey.get_by_role("table", name="Selected ion m/z 50.0000")
    table.wait_for(timeout=3000)
    assert table.get_by_role("columnheader").all_text_contents() == ["m/z", "Intensity"]
    # Two distinct measurements share one display pixel. The list must preserve both.
    assert table.locator("tbody td").all_text_contents() == ["49.5000", "50", "49.50001", "4", "50.0000", "100", "51.0000", "20"]
    assert page.evaluate("intact()")
    for width, height in [(1280, 720), (1440, 900), (1024, 768), (768, 1024), (640, 400), (390, 844)]:
        page.set_viewport_size({"width": width, "height": height})
        assert page.evaluate("libwhat.scrollWidth <= libwhat.clientWidth + 1"), width
        assert page.locator(".lw-quality").evaluate("e => e.scrollWidth <= e.clientWidth + 1"), width
    assert not errors, errors


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        try:
            exercise(browser.new_page())
        finally:
            browser.close()
    print("OK library filters, reference comparison and acquisition context")
