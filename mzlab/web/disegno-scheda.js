// @ts-check
// Follow the same entire connected component as the formula and Reactivity.
// A partial atom selection must not turn into a hydrogen-capped compound.
import { shownPiece } from "./disegno-riepilogo.js";
import { ask, warningText } from "./disegno-verifica.js";
import { linkRows } from "./disegno-link.js";
import { renderProperties } from "./disegno-proprieta.js";

function prepareMoleculePanel() {
  const analysis = /** @type {HTMLDetailsElement} */ (document.getElementById("anal-card"));
  const host = document.createElement("div");
  host.id = "ds-properties";
  host.className = "sm";
  analysis.before(host);
  const formula = document.getElementById("ds-formula");
  const status = document.getElementById("ds-status");
  if (status) formula?.after(status);
  const mass = document.getElementById("ds-mass");
  if (mass) document.getElementById("ds-precision")?.parentElement?.prepend(mass);
  const unit = document.createElement("strong");
  unit.textContent = "m/z";
  unit.hidden = true;
  mass?.before(unit);
  const heading = analysis.querySelector("summary");
  if (heading) heading.hidden = true;
  // The summary still owns the legacy elements until its template is migrated.
  const ions = document.getElementById("ds-ions");
  if (ions) {
    const unused = document.createElement("div");
    unused.hidden = true;
    ions.before(unused);
    unused.append(ions);
  }
  const tab = document.getElementById("draw-structure");
  if (tab) {
    tab.dataset.i18n = "draw.side.molecule";
    tab.textContent = I18N.t("draw.side.molecule");
  }

  return {analysis, host, status, unit};
}

/** @param {(molfile:string, format:string)=>Promise<string>} convert
 * @param {()=>Promise<any>} loadOCL */
export function mountMolecule(convert, loadOCL) {
  const {analysis, host, status, unit} = prepareMoleculePanel();
  async function solubility(/** @type {string} */ molfile) {
    const OCL = await loadOCL();
    return new OCL.MoleculeProperties(OCL.Molecule.fromMolfile(molfile)).logS;
  }
  // A structure check can finish before the asynchronous summary has set its label.
  let warnings = /** @type {number|null} */ (null);
  function checkedStatus() {
    if (warnings !== null && status?.dataset.state === "check") {
      document.dispatchEvent(new CustomEvent("mzlab-check-done", {detail:{n:warnings}}));
    }
  }
  if (status) new MutationObserver(checkedStatus).observe(status, {attributes:true, attributeFilter:["data-state"]});
  async function refresh() {
    const piece = shownPiece();
    warnings = null;
    unit.hidden = true;
    host.replaceChildren();
    host.hidden = !piece;
    analysis.hidden = !piece;
    if (!piece) return;
    analysis.open = true;
    const {molfile} = piece;
    try {
      const checked = JSON.parse(await ask(JSON.stringify({molfile})));
      if (shownPiece() !== piece) return;
      warnings = checked.warnings.length;
      checkedStatus();
      if (checked.warnings.length) {
        for (const w of checked.warnings) {
          const problem = document.createElement("p");
          problem.textContent = warningText(w);
          host.append(problem);
        }
        return;
      }
      const result = JSON.parse(await ask(JSON.stringify({molfile, sidebar:true}), "descriptors"));
      const neutral = result.sidebar?.neutral;
      const graph = result.analysis.structure.charge ? neutral?.molfile : molfile;
      const estimate = graph && neutral ? await solubility(graph).catch(() => null) : null;
      if (shownPiece() !== piece) return;
      unit.hidden = !result.analysis.structure.charge;
      renderProperties(host, [{result, molfile, name:"", check:true, select:()=>{}}], () => estimate, 4, true);
    } catch (e) {
      if (shownPiece() === piece) host.textContent = I18N.t("draw.props.failed", {message:String(e)});
      return;
    }
    try {
      const smiles = (await convert(molfile, "chemical/x-daylight-smiles")).split(/\s+/)[0];
      if (!smiles || shownPiece() !== piece) return;
      const [group] = await linkRows(smiles, false, async () => "");
      if (!group || shownPiece() !== piece) return;
      const links = document.createElement("div");
      links.className = "bar";
      for (const item of group.sub) {
        if (!["link-pubchem-exact", "link-biotransformer"].includes(item.id)) continue;
        const b = document.createElement("button");
        b.type = "button";
        b.textContent = item.text;
        b.title = item.title;
        b.onclick = item.run;
        links.append(b);
      }
      const bank = document.createElement("a");
      bank.href = "https://massbank.eu/MassBank/";
      bank.target = "_blank";
      bank.rel = "noopener noreferrer";
      bank.textContent = "MassBank";
      links.append(bank);
      host.append(links);
    } catch { /* External links are optional. Keep the local analysis. */ }
  }
  document.addEventListener("mzlab-piece", refresh);
  void refresh();
}
