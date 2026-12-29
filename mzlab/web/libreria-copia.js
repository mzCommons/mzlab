// @ts-check
// Copy identifiers from the inspected library record, independently of the proposed match and the table export.
// Values stay in the record. Only the displayed formula gets typographic subscripts.
import { measuredLine } from "./libreria-misurato.js";
export const copyCss = `
@media (max-width:560px){#libwhat #lw-list table{min-width:45em}}
#libwhat .lw-id{flex-wrap:wrap}#libwhat .lw-meta{flex:1 1 190px}
#libwhat .lw-fields{display:flex;align-items:center;gap:4px;flex-wrap:wrap;overflow-wrap:anywhere}
#libwhat [data-lw-copy]{min-width:24px;min-height:28px;max-width:100%;padding:2px 6px;color:var(--accent);border:1px solid transparent;background:transparent;white-space:normal;overflow-wrap:anywhere;font-size:calc(13px*var(--tz,1))}
#libwhat [data-lw-copy]:hover{background:var(--tint)}#libwhat [data-lw-copy]:focus-visible{outline:2px solid var(--accent)}
#libwhat [data-lw-copy=formula]{font-weight:600;padding-inline:2px}#libwhat [data-lw-copy] svg{vertical-align:middle}
#libwhat .lw-manual{box-sizing:border-box;width:100%;min-height:44px;resize:vertical;-webkit-user-select:text;user-select:text}
@media (pointer:coarse){#libwhat [data-lw-copy]{min-height:44px;min-width:44px}}`;

/** @param {HTMLElement} meta @param {{formula?:string, type?:string, smiles?:string, ik?:string, measured?:any}} record
 * @param {() => boolean} current */
export function candidateFields(meta, record, current) {
  const t = I18N.t.bind(I18N);
  const formula = record.formula || "", smiles = record.smiles || "", ik = record.ik || "";
  const row = document.createElement("div"), ids = document.createElement("div"), status = document.createElement("div");
  row.className = ids.className = "lw-fields";
  status.setAttribute("role", "status");
  const manual = document.createElement("textarea");
  manual.readOnly = true; manual.hidden = true; manual.className = "lw-manual";
  let request = 0, timer = 0;
  /** @param {string} key @param {string} label @param {string} value */
  function button(key, label, value) {
    const b = document.createElement("button"), isFormula = key === "formula";
    b.type = "button"; b.dataset.lwCopy = key;
    b.title = t("lw.copy.field", { field: label });
    b.setAttribute("aria-label", isFormula ? t("lw.copy.formulaValue", { formula: value }) : b.title);
    if (isFormula) {
      const icon = typeof AZIONI_ICONE === "undefined" ? "" : AZIONI_ICONE.svg("copy");
      b.innerHTML = h`${typeof fmtFormula === "function" ? raw(fmtFormula(value)) : value} ${raw(icon)}`;
    } else b.textContent = label;
    b.onclick = async () => {
      if (!b.isConnected || !current()) return;
      const token = ++request;
      clearTimeout(timer); status.textContent = ""; manual.hidden = true; manual.value = "";
      // Start the clipboard operation in the activation handler for Safari.
      let ok = true;
      try { await clipboardCopy({ "text/plain": value }); } catch (_) { ok = false; }
      if (!b.isConnected || token !== request || !current()) return;
      if (!ok) {
        status.textContent = t("lw.copy.manual");
        manual.setAttribute("aria-label", label);
        manual.value = value; manual.hidden = false;
        if (document.activeElement === b) { manual.focus(); manual.select(); }
        return;
      }
      status.textContent = t("lw.copy.done", { field: label });
      timer = window.setTimeout(() => { status.textContent = ""; }, 2200);
    };
    return b;
  }
  if (formula.trim()) row.append(button("formula", t("lw.copy.formula"), formula));
  if (record.type) row.append(document.createTextNode(record.type));
  if (smiles.trim()) ids.append(button("smiles", t("lw.copy.smiles"), smiles));
  if (ik.trim()) ids.append(button("ik", t("lw.copy.ik"), ik));
  if (ids.childElementCount) ids.prepend(document.createTextNode(t("lw.copy.label")));
  if (row.hasChildNodes()) meta.querySelector("h4")?.after(row);
  const before = measuredLine(record);
  if (before) meta.append(before);
  if (ids.childElementCount) meta.append(ids);
  if (formula.trim() || ids.childElementCount) meta.append(status, manual);
}
