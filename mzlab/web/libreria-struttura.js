// @ts-check
// One controller per review surface. The host owns the layout and navigation.
// Only pass reported properties already linked to this specific reference.
import { ocl, smilesSvg, hasStereo } from "./mol-svg.js";
import { logSImpossible } from "./solubility-check.js";

let serial = 0;
/** @typedef {{key: string, value: string|number, unit?: string, source?: string, conditions?: string}} Property */
/** @typedef {{smiles?: string|null, formula?: string|null, accession?: string|null, lib?: string|null, version?: string|null}} Reference */

/** @param {any} engine @param {string} smiles */
function descriptors(engine, smiles) {
  const mol = engine.Molecule.fromSmiles(smiles, { noCoordinates: true });
  if (!mol.getAllAtoms()) return null;
  let charge = 0, ionic = false;
  const isotopes = [];
  for (let i = 0; i < mol.getAllAtoms(); i++) {
    const q = mol.getAtomCharge(i);
    charge += q;
    if (q) ionic = true;
    const mass = mol.getAtomMass(i);
    if (mass) isotopes.push({ element: mol.getAtomLabel(i), mass });
  }
  const disconnected = smiles.includes(".");
  const formula = mol.getMolecularFormula();
  // OpenChemLib's elemental formula omits isotope labels. Keep isotope and charge
  // metadata separate. Do not silently neutralize an ion or discard counterions.
  const neutral = !ionic && !disconnected;
  const calculated = {
    formula: formula.formula, charge, isotopes, disconnected,
    neutralExactMassDa: neutral && Number.isFinite(formula.absoluteWeight) ? formula.absoluteWeight : null
  };
  if (!neutral) return { calculated, estimates: null };
  try {
    const p = new engine.MoleculeProperties(mol);
    const finite = (/** @type {number} */ value) => Number.isFinite(value) ? value : null;
    return {
      calculated: { ...calculated, tpsaA2: finite(p.polarSurfaceArea) },
      estimates: { logP: finite(p.logP), logSMolPerL: finite(p.logS), logSImpossible: logSImpossible(p.logS, p.logP) }
    };
  } catch {
    return { calculated, estimates: null };
  }
}

/** @param {(state: ReturnType<typeof profile>) => void} render */
export function structureController(render) {
  let generation = 0, loading = false;
  /** @type {string|null} */
  let ready = null;

  /** @param {Reference|null} ref @param {Property[]} [reported] */
  async function select(ref, reported = []) {
    const id = ++generation;
    ready = null;
    const base = profile(ref, reported);
    const smiles = base.smiles;
    render(base);
    if (!smiles || /\*|>>|\s/.test(smiles)) return;
    const engine = await ocl();
    if (generation !== id || !engine) return;
    let data;
    try { data = descriptors(engine, smiles); } catch { return; }
    if (!data) return;
    const svg = await smilesSvg(smiles, 260, 145, "libref" + (++serial));
    if (id !== generation || !svg) return;
    ready = smiles;
    render({ ...base, ...data, svg, engine: { name: "OpenChemLib", version: engine.version } });
  }

  // The host changes view only on true. TPDraw owns unsaved-work confirmation.
  async function openDraw() {
    const draw = /** @type {any} */ (window).TPDraw;
    if (loading || !ready || !draw?.load) return false;
    const id = generation;
    loading = true;
    try {
      return (await draw.load(ready)) === true && generation === id;
    } catch { return false; }
    finally { loading = false; }
  }
  return { select, openDraw };
}

/** @param {Reference|null} ref @param {Property[]} reported */
function profile(ref, reported) {
  return {
    accession: ref?.accession ?? null, library: ref?.lib ?? null, version: ref?.version ?? null,
    stereoUnconfirmed: hasStereo(ref?.smiles || ""), smiles: ref?.smiles?.trim() || null, reportedFormula: ref?.formula ?? null,
    reported: ref ? structuredClone(reported) : [],
    svg: /** @type {string|null} */ (null),
    calculated: /** @type {NonNullable<ReturnType<typeof descriptors>>["calculated"]|null} */ (null),
    estimates: /** @type {NonNullable<ReturnType<typeof descriptors>>["estimates"]} */ (null),
    engine: /** @type {{name:string,version:string}|null} */ (null)
  };
}
