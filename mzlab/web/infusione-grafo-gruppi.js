// @ts-strict
// The functional groups behind a loss in the panel of a node of the «Fragmentation graph»: for each loss that reaches the ion, the competing rules of the table
// with the groups each one needs and its sources, kept closed until the user opens them. Every rule, group and reference comes from the key `loss_groups` of
// msn-graph/1; a loss never fixes a group or a site, and a missing loss says nothing about a group. Used by infusione-grafo-nodo.js.
import { G } from "./infusione-grafo-stato.js";
import { prettyFormula } from "./msngrafo-vista.js";

const SUPPORT = { compatible: "msngrafo.lg.compatible", incompatible: "msngrafo.lg.incompatible", unchecked: "msngrafo.lg.unchecked", no_predicate: "msngrafo.lg.nopred" };
const SKIPPED = { no_source: "msngrafo.lg.skip.source", no_root_formula: "msngrafo.lg.skip.root", no_adduct: "msngrafo.lg.skip.adduct" };

/** The groups a rule needs: «a + b» for all of them, «a or b» for one of them; the ones it excludes after «not». */
function needs(/** @type {any} */ r) {
  const all = r.all_groups.map((/** @type {string} */ g) => g.replace(/_/g, " ")).join(" + ");
  const any = r.any_groups.map((/** @type {string} */ g) => g.replace(/_/g, " ")).join(` ${I18N.t("msngrafo.lg.or")} `);
  const not = r.excludes.length ? ` ${I18N.t("msngrafo.lg.not")} ${r.excludes.map((/** @type {string} */ g) => g.replace(/_/g, " ")).join(", ")}` : "";
  return [all, any].filter(Boolean).join(` ${I18N.t("msngrafo.lg.and")} `) + not;
}

/** One rule: loss formula, groups, the support the entered structure gives it, and its sources. */
function ruleLine(/** @type {any} */ x) {
  const r = x.rule, src = r.refs.map((/** @type {any} */ s) => s.key).join(", ");
  return h`<li>${prettyFormula(r.loss, "")}: ${needs(r)} <span class="ig-weak">${I18N.t(/** @type {any} */ (SUPPORT[/** @type {keyof typeof SUPPORT} */ (x.support)] || SUPPORT.unchecked))}</span> <span class="muted">${src}</span></li>`;
}

/** One group the loss may come from: what the entered structure says and which other ions of the same scan a rule with that group also explains. Water, ammonia and CO2 alone never name a group. */
function supportLine(/** @type {any} */ g) {
  const name = g.group.replace(/_/g, " ");
  const own = g.in_structure === null ? "" : ` <span class="ig-weak">${I18N.t(g.in_structure ? "msngrafo.lg.sup.has" : "msngrafo.lg.sup.lacks")}</span>`;
  const weak = g.weak_only ? ` <span class="ig-weak">${I18N.t("msngrafo.lg.sup.weak")}</span>` : "";
  const ions = g.ions.map((/** @type {any} */ x) => h`${prettyFormula(x.loss, "")}`).join(", ");
  const n = g.ions.length;
  return h`<li>${name}:${raw(own)}${raw(weak)} ${n ? I18N.t("msngrafo.lg.sup.ions", { n }) : I18N.t("msngrafo.lg.sup.alone")}${n ? raw(` ${ions}`) : ""}</li>`;
}

/** The block of the panel; empty when the graph has no `loss_groups` or the node has no arc measured in an MS2 scan of the root. */
export function lossGroupsPanel(/** @type {any} */ n) {
  const set = G.j && G.j.loss_groups; if (!set || n.level < 2) return "";
  if (set.skipped) return h`<p class="sm muted">${I18N.t(/** @type {any} */ (SKIPPED[/** @type {keyof typeof SKIPPED} */ (set.skipped)]))}</p>`;
  const items = set.items.filter((/** @type {any} */ i) => i.to === n.id || (i.via && i.via.to === n.id));
  if (!items.length) return "";
  const blocks = items.map((/** @type {any} */ i) => {
    const rules = i.report.direct.length ? h`<ul class="sm">${i.report.direct.map((/** @type {any} */ x) => raw(ruleLine(x)))}</ul>` : h`<p class="sm muted">${I18N.t("msngrafo.lg.none")}</p>`;
    const path = i.via ? I18N.t("msngrafo.lg.ms3", { act: i.activation.toUpperCase() }) : I18N.t("msngrafo.lg.ms2", { act: i.activation.toUpperCase() });
    const sup = i.support && i.support.length ? h`<p class="sm muted">${I18N.t("msngrafo.lg.sup.title")}</p><ul class="sm">${i.support.map((/** @type {any} */ g) => raw(supportLine(g)))}</ul>` : "";
    return h`<p class="sm"><b>${path}</b></p>${raw(rules)}${raw(sup)}`;
  });
  return h`<details class="ig-lg"><summary class="sm">${I18N.t("msngrafo.lg.title", { n: items.length })}</summary>${blocks.map((/** @type {string} */ b) => raw(b))}<p class="muted sm">${I18N.t("msngrafo.lg.caveat")}</p></details>`;
}
