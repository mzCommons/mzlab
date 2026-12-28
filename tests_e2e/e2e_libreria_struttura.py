"""Selected library structures, local OpenChemLib properties and the Draw handoff."""
# covers: mzlab/web/libreria-struttura.js, mzlab/web/mol-svg.js, mzlab/web/disegno-pulito.js
from pathlib import Path
from lib import Run, sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def exercise(page):
    files = {"/" + name: WEB / name for name in (
        "libreria-struttura.js", "solubility-check.js", "mol-svg.js", "vendor/openchemlib.js")}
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
      const {smilesSvg} = await import('/mol-svg.js');
      const draw = s => smilesSvg(s, 260, 145, 'same');
      for (const [left, right, plain] of [
        [stereo, 'C[C@@H](O)Cl', 'CC(O)Cl'],
        ['C/C=C/C', 'C/C=C' + String.fromCharCode(92) + 'C', 'CC=CC']
      ]) {
        const neutral = await draw(plain);
        if (!neutral || await draw(left) !== neutral || await draw(right) !== neutral)
          throw Error('Candidate drawing implies reference stereochemistry');
      }
      if (current.smiles !== stereo) throw Error('Reference changed');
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


def draw_handoff(page):
    page.click("#nav [data-v=draw]")
    page.wait_for_function("window.TPDraw && TPDraw.ready()", timeout=90000)
    page.evaluate("""async () => {
      const {structureController} = await import('/static/libreria-struttura.js');
      window.reference = structureController(() => {});
      await reference.select({lib:'test', accession:'A', smiles:'CCO'});
    }""")
    assert page.evaluate("reference.openDraw()") is True
    page.evaluate("document.querySelector('#kframe').contentWindow.ketcher.addFragment('N')")
    dirty = "!window.dispatchEvent(new Event('beforeunload', {cancelable:true}))"
    page.wait_for_function(dirty)
    before = page.evaluate("TPDraw.smiles()")
    assert before and "N" in before and "O" in before
    page.evaluate("reference.select({lib:'test', accession:'B', smiles:'C[C@H](O)Cl'})")

    def ask():
        page.evaluate("() => { window.handoff = reference.openDraw(); }")
        page.locator("#draw-unsaved #mm-no").wait_for()
        assert page.evaluate("document.activeElement.id") == "mm-no"

    ask()
    page.keyboard.press("Escape")
    assert page.evaluate("window.handoff") is False
    assert page.evaluate("TPDraw.smiles()") == before and page.evaluate(dirty)
    ask()
    page.click("#draw-unsaved #mm-drop")
    assert page.evaluate("window.handoff") is True
    assert not page.evaluate(dirty)
    assert page.evaluate("""async () => {
      const engine = await (await import('/static/mol-svg.js')).ocl();
      const id = s => engine.Molecule.fromSmiles(s).getIDCode();
      return id(await TPDraw.smiles()) === id('C[C@H](O)Cl');
    }"""), "Draw must receive the selected stereoisomer"


if __name__ == "__main__":
    with sync_playwright() as pw:
        run = Run(port=8934, wd="/tmp/wd_lib_structure")
        try:
            draw_handoff(run.page(pw))
            assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
            exercise(run.b.new_page())
        finally:
            run.close()
    print("OK local reference structure, properties and Draw handoff")
