"""Selected library structures, local OpenChemLib properties and the Draw handoff."""
# covers: mzlab/web/libreria-struttura.js, mzlab/web/mol-svg.js
from pathlib import Path
from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def exercise(page):
    files = {"/" + name: WEB / name for name in (
        "libreria-struttura.js", "mol-svg.js", "vendor/openchemlib.js")}
    unexpected = []

    def serve(route):
        path = route.request.url.removeprefix("http://localhost")
        if path == "/":
            route.fulfill(content_type="text/html", body="<main></main>")
        elif path in files:
            route.fulfill(content_type="text/javascript", path=files[path])
        else:
            unexpected.append(path)
            route.abort()

    page.route("**/*", serve)
    page.goto("http://localhost/")
    result = page.evaluate("""async () => {
      const {structureController} = await import('/libreria-struttura.js');
      const {ocl} = await import('/mol-svg.js');
      const host = document.querySelector('main'), seen = [];
      let current;
      const ctrl = structureController(state => {
        current = state;
        host.innerHTML = state.svg || '';
        if (state.svg) seen.push(state.accession);
      });
      const ref = {lib:'test', accession:'A', name:'same', smiles:'CCO'};
      const other = {...ref, accession:'B', smiles:'COC'};
      await Promise.all([ctrl.select(ref), ctrl.select(other)]);
      const race = seen.slice(), first = host.querySelector('svg').id, ether = current;
      await ctrl.select(ref);
      const alcohol = current, second = host.querySelector('svg').id;
      const o = await ocl(), p = new o.MoleculeProperties(o.Molecule.fromSmiles('CCO'));
      const parity = alcohol.estimates.logP === p.logP && alcohol.estimates.logSMolPerL === p.logS &&
                     alcohol.calculated.tpsaA2 === p.polarSurfaceArea;
      const loaded = [];
      window.TPDraw = {load: async s => {loaded.push(s); return false}};
      const cancel = await ctrl.openDraw();
      TPDraw.load = async () => {throw Error('load failed')};
      const failed = await ctrl.openDraw();
      TPDraw.load = async s => {loaded.push(s); return true};
      const stereo = 'C[C@H](O)Cl';
      await ctrl.select({...ref, smiles:stereo});
      const ok = await ctrl.openDraw();
      const values = [];
      for (const smiles of ['[13CH3]CO','[NH4+]','[Na+].[Cl-]','C1',null]) {
        await ctrl.select({...ref, smiles}, [{key:'x',value:1,source:'A'}, {key:'x',value:2,source:'B'}]);
        values.push([current.calculated, current.estimates, current.reported.length, !!host.querySelector('svg')]);
      }
      const missing = await ctrl.openDraw();
      await ctrl.select(null);
      return {race,first,second,parity,distinct:ether.svg!==alcohol.svg,values,loaded,cancel,failed,ok,missing,
              cleared:current.reported.length===0 && !host.children.length};
    }""")
    assert result["race"] == ["B"] and result["first"] != result["second"]
    assert result["parity"] and result["distinct"] and result["cleared"]
    assert result["loaded"] == ["CCO", "C[C@H](O)Cl"]
    assert result["ok"] and not any(result[k] for k in ("cancel", "failed", "missing"))
    isotope, ion, salt, invalid, missing = result["values"]
    assert isotope[0]["isotopes"] == [{"element": "C", "mass": 13}]
    assert ion[0]["charge"] == 1 and ion[0]["neutralExactMassDa"] is None
    assert salt[0]["disconnected"] and salt[1] is ion[1] is None
    assert missing == invalid == [None, None, 2, False]
    assert not unexpected, unexpected


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        try:
            exercise(browser.new_page())
        finally:
            browser.close()
    print("OK local reference structure, properties and Draw handoff")
