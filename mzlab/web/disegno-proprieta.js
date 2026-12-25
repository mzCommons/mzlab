// @ts-check
// Content for the molecule panel. Request descriptors/1 with sidebar: true.
// The caller owns the selection, spectrum, and copy and link controls.
import { logSImpossible } from "./solubility-check.js";

const t = (/** @type {string} */ key) => I18N.t(key);
const reasons = new Map([
  ["isotope", "draw.side.isotope"], ["radical", "draw.side.radical"],
  ["disconnected", "draw.side.disconnected"], ["multipleCharges", "draw.side.multiple"],
  ["ambiguousIon", "draw.side.ambiguous"], ["valence", "draw.side.valence"],
  ["element", "draw.side.element"]
]);

/** @param {string} tag @param {string} text */
function element(tag, text) {
  const el = document.createElement(tag);
  el.textContent = text;
  return el;
}

/** @param {string} key @param {string} value @param {string} [why] tooltip of the row */
function row(key, value, why) {
  const line = element("div", "");
  line.className = "ds-row";
  if (why) line.title = why;
  line.append(element("span", t(key)), element("strong", value));
  return line;
}

/** @param {number|null} n @param {number} decimals */
const number = (n, decimals) => Number.isFinite(n) ? I18N.num(n != null && Number(n.toFixed(decimals)) === 0 ? 0 : n, decimals) : "–";

/** @param {HTMLElement} header @param {string|true|undefined} check */
function badge(header, check) {
  if (check === true) {
    const mark = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    mark.setAttribute("role", "img");
    mark.setAttribute("aria-label", t("draw.side.checked"));
    mark.setAttribute("width", "18");
    mark.setAttribute("height", "18");
    const path = document.createElementNS(mark.namespaceURI, "path");
    path.setAttribute("d", "M2 9l5 5L16 4");
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "currentColor");
    path.setAttribute("stroke-width", "2");
    mark.append(path);
    header.append(mark);
  } else if (check) header.append(element("strong", check));
}

/**
 * @typedef {{molfile:string, result:any, name:string, check?:true|string, select:()=>void}} Piece
 * @param {HTMLElement} host
 * @param {Piece[]} pieces
 * @param {(molfile:string)=>number|null} logS OpenChemLib estimate on the supplied graph only
 * @param {number} [digits]
 * @param {boolean} [summary] Identity and mass are already above the tabs.
 */
export function renderProperties(host, pieces, logS, digits = 4, summary = false) {
  host.replaceChildren();
  if (!pieces.length) {
    host.append(element("strong", t("draw.side.empty")));
    return;
  }
  if (pieces.length > 1) host.append(element("strong", I18N.t("draw.side.count", { n: pieces.length })));
  for (const piece of pieces) {
    const d = piece.result, s = d.analysis.structure;
    const header = element("div", "");
    header.className = "ds-identity";
    if (pieces.length > 1) {
      const pick = document.createElement("button");
      pick.type = "button";
      pick.textContent = piece.name || s.text;
      pick.setAttribute("aria-label", I18N.t("draw.side.select", { name: pick.textContent }));
      pick.addEventListener("click", piece.select);
      header.append(pick);
    }
    if (!summary) header.append(element("strong", s.text));
    if (!summary) {
      badge(header, piece.check);
      host.append(header);
    }
    if (typeof piece.check === "string" && piece.check) continue;
    if (!summary) host.append(row(s.charge ? "draw.info.mz" : "draw.info.exactMass", number(s.charge ? s.mz : s.mass, digits)));
    if (pieces.length === 1) details(host, piece, logS);
  }
}

/** @param {HTMLElement} host @param {Piece} piece @param {(molfile:string)=>number|null} logS */
function details(host, piece, logS) {
  const d = piece.result, s = d.analysis.structure, b = d.sidebar;
  host.append(row("draw.info.charge", number(s.charge, 0)), row("draw.side.electrons", t(s.odd ? "draw.side.odd" : "draw.side.even")));
  if (s.unpaired > 0) host.append(row("draw.info.unpaired", number(s.unpaired, 0)));
  host.append(row("draw.side.average", number(d.analysis.average, 3)));
  if (!b) return;
  const why = t(reasons.get(b.reason) || "draw.info.notAvailable");
  const rule = b.nitrogenRule == null ? why : t(b.nitrogenRule ? "draw.side.pass" : "draw.side.fail");
  host.append(row("draw.side.dbe", number(b.dbe, 0)), row(s.charge && b.neutral ? "draw.side.parentRule" : "draw.side.nitrogen", rule));
  const parent = b.neutral;
  if (!parent) return;
  const graph = s.charge ? parent.molfile : piece.molfile;
  if (!graph || parent.hydrogenDelta !== -s.charge) return;
  const label = s.charge ? (s.charge > 0 ? "draw.side.minus" : "draw.side.plus") : "draw.side.estimates";
  let estimate = null;
  try { estimate = logS(graph); } catch { /* Unsupported graph: no estimate. */ }
  host.append(element("strong", t(label)), row("draw.side.tpsa", number(parent.tpsa, 1)),
    row("draw.props.da.title", [number(parent.hbd, 0), number(parent.hba, 0)].join(" / ")),
    row("draw.side.logp", number(parent.logp, 2)),
    logSImpossible(estimate, parent.logp)
      ? row("draw.side.logs", "–", t("common.logs.impossible"))
      : row("draw.side.logs", number(estimate, 2)));
}
