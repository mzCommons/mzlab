// @ts-strict
// KET text is editable and moves independently after insertion. The optional
// neutral mass change still belongs to the existing Rust-backed label layer.
import { KEEP_VIEW } from "./disegno-parziali.js";
import { pickedArrow, wholeArrows } from "./disegno-steps-arrow.js";

const T = (/** @type {string} */ key) => I18N.t(key);
const plain = "0123456789+-", lower = "₀₁₂₃₄₅₆₇₈₉₊₋", upper = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻";

/** @param {string} char */
function index(char) {
  return Math.max(plain.indexOf(char), lower.indexOf(char), upper.indexOf(char));
}

/** @param {HTMLInputElement} field @param {string} alphabet */
function format(field, alphabet) {
  const start = field.selectionStart ?? 0, end = field.selectionEnd ?? 0;
  field.focus();
  if (start === end) return;
  const selected = [...field.value.slice(start, end)];
  const to = selected.every(c => index(c) < 0 || alphabet.includes(c)) ? plain : alphabet;
  const text = selected.map(c => to[index(c)] ?? c).join("");
  field.setRangeText(text, start, end, "select");
}

/** Translate formatted input into Ketcher's own runs. @param {string} text */
function runs(text) {
  /** @type {{text:string,subscript?:boolean,superscript?:boolean}[]} */
  const parts = [];
  for (const c of text) {
    const sub = lower.includes(c), sup = upper.includes(c), last = parts.at(-1);
    if (!last || !!last.subscript !== sub || !!last.superscript !== sup) {
      parts.push(sub ? { text:"", subscript:true } : sup ? { text:"", superscript:true } : { text:"" });
    }
    parts[parts.length - 1].text += sub || sup ? plain[index(c)] : c;
  }
  return parts;
}

/** @param {any[]} nodes @param {any} arrow @param {string} above @param {string} below @param {{bold?:boolean,italic?:boolean}[]} [faces] */
function addLabels(nodes, arrow, above, below, faces = []) {
  const [a, b] = arrow.data.pos;
  if (![a.x,a.y,b.x,b.y].every(Number.isFinite) || (a.x === b.x && a.y === b.y)) throw new Error();
  const g = document.createElement("canvas").getContext("2d");
  if (!g) throw new Error();
  for (const [i, line] of [above, below].entries()) {
    if (!line.trim()) continue;
    const parts = runs(line).map(p => ({ ...p, ...faces[i] }));
    const width = parts.reduce((sum, part) => {
      g.font = (part.bold ? "bold " : "") + (part.italic ? "italic " : "") + (part.subscript || part.superscript ? "12px Arial" : "16px Arial");
      return sum + g.measureText(part.text).width / 40;
    }, 0);
    if (!(width > 0)) throw new Error();
    // KET y points up. Leave the lane adjacent to the arrow clear for Δm.
    const x = (a.x + b.x - width) / 2, y = i ? Math.min(a.y,b.y) - 0.35 : Math.max(a.y,b.y) + 1.5;
    nodes.push({ type:"text", boundingBox:{ x, y, z:0, width, height:0.5 }, paragraphs:[{ parts }] });
  }
}

/** Ketcher selection IDs do not index KET nodes. Match both endpoints, including direction.
 * @param {any[]} nodes @param {any} selected the two ends */
function target(nodes, selected) {
  const arrows = wholeArrows(nodes.filter(n => n.type === "arrow" && n.data?.pos?.length === 2).map(n => n.data)).map(({ pos }) => ({ data: { pos } }));
  if (arrows.length === 1) return arrows[0];
  if (!selected) return null;
  const matches = arrows.filter(n => selected.every((/** @type {any} */ p, /** @type {number} */ i) =>
    Math.abs(n.data.pos[i].x - p.x) < 1e-3 && Math.abs(n.data.pos[i].y + p.y) < 1e-3));
  return matches.length === 1 ? matches[0] : null;
}

/** @param {any} K @param {any} sel */
export async function openScheme(K, sel) {
  if (document.querySelector("#draw-scheme-dialog")) return;
  const selected = pickedArrow(K.editor.struct(), sel.rxnArrows);
  const snapshot = await K.getKet(), ket = JSON.parse(snapshot), arrow = target(ket.root.nodes, selected);
  const toggle = /** @type {HTMLInputElement} */ (document.querySelector("#lb-a"));
  const dlg = document.createElement("dialog");
  dlg.id = "draw-scheme-dialog";
  dlg.setAttribute("aria-labelledby", "scheme-title");
  dlg.style.overscrollBehavior = "contain";
  dlg.innerHTML = h`<form method="dialog" style="display:grid;gap:12px;width:min(340px,74vw)">
    <h1 id="scheme-title" style="font-size:1.15em;margin:0">${T("draw.scheme.title")}</h1>
    <div data-fields>
      <label style="display:grid;gap:4px">${T("draw.scheme.above")}<input name="above" maxlength="120" autocomplete="off" spellcheck="false" autofocus></label>
      <div class="row" style="margin-block:8px">
        <button type="button" data-sub title="${T("draw.scheme.sub")}" aria-label="${T("draw.scheme.sub")}">x₂</button>
        <button type="button" data-super title="${T("draw.scheme.super")}" aria-label="${T("draw.scheme.super")}">x²</button>
      </div>
      <label style="display:grid;gap:4px">${T("draw.scheme.below")}<input name="below" maxlength="120" autocomplete="off" spellcheck="false"></label>
    </div>
    <span data-pick class="sm muted">${T("draw.scheme.pick")}</span>
    <label><input name="delta" type="checkbox"> ${T("draw.labels.arrows")}</label>
    <div class="row" style="justify-content:flex-end">
      <button type="button" data-cancel>${T("common.cancel")}</button>
      <button type="submit" class="go" value="apply">${T("draw.scheme.apply")}</button>
    </div>
  </form>`;
  const field = (/** @type {string} */ name) => /** @type {HTMLInputElement} */ (dlg.querySelector('[name="' + name + '"]'));
  const above = field("above"), below = field("below"), delta = field("delta");
  dlg.querySelector(arrow ? "[data-pick]" : "[data-fields]")?.setAttribute("hidden", "");
  delta.checked = toggle.checked;
  let active = above;
  for (const input of [above, below]) input.onfocus = () => { active = input; };
  dlg.querySelector("[data-sub]")?.addEventListener("click", () => format(active, lower));
  dlg.querySelector("[data-super]")?.addEventListener("click", () => format(active, upper));
  dlg.querySelector("[data-cancel]")?.addEventListener("click", () => dlg.close());
  dlg.onclose = async () => {
    dlg.remove();
    if (dlg.returnValue !== "apply") return;
    try {
      if (arrow && (above.value.trim() || below.value.trim())) {
        addLabels(ket.root.nodes, arrow, above.value, below.value);
        if (await K.getKet() !== snapshot) { toast(T("draw.scheme.changed")); return; }
        await K.setMolecule(JSON.stringify(ket), KEEP_VIEW);
      }
      if (toggle.checked !== delta.checked) toggle.click();
    } catch { toast(T("draw.scheme.failed")); }
  };
  document.body.append(dlg);
  dlg.showModal();
}

/** Sidebar drafts stay local until Apply. Resolve the arrow at submission time. */
export function mountCaptions() {
  const form = document.getElementById("ds-caption");
  if (!(form instanceof HTMLFormElement)) return;
  const inputs = [...form.querySelectorAll("input")];
  const styles = [...form.querySelectorAll("button[data-face]")];
  let active = inputs[0];
  const sync = () => styles.forEach(b => b.setAttribute("aria-pressed", String(active.classList.contains(b.getAttribute("data-face") || ""))));
  for (const input of inputs) input.onfocus = () => { active = input; sync(); };
  for (const button of styles) button.addEventListener("click", () => {
    active.classList.toggle(button.getAttribute("data-face") || "");
    active.focus(); sync();
  });
  form.querySelector("[data-sub]")?.addEventListener("click", () => format(active, lower));
  form.querySelector("[data-super]")?.addEventListener("click", () => format(active, upper));
  const apply = /** @type {HTMLButtonElement} */ (form.querySelector("[type=submit]"));
  form.onsubmit = async e => {
    e.preventDefault();
    if (apply.disabled || !inputs.some(f => f.value.trim())) return;
    apply.disabled = true;
    const values = inputs.map(f => f.value);
    try {
      const K = await (await import("./disegno-verifica.js")).ketcher();
      const picked = pickedArrow(K.editor.struct(), K.editor.selection()?.rxnArrows);
      const snapshot = await K.getKet(), ket = JSON.parse(snapshot);
      const arrow = target(ket.root.nodes, picked);
      if (!arrow) { toast(T("draw.scheme.pick")); return; }
      addLabels(ket.root.nodes, arrow, values[0], values[1], inputs.map(f => ({
        bold: f.classList.contains("bold"), italic: f.classList.contains("italic")
      })));
      if (await K.getKet() !== snapshot) { toast(T("draw.scheme.changed")); return; }
      await K.setMolecule(JSON.stringify(ket), KEEP_VIEW);
      inputs.forEach((f,i) => { if (f.value === values[i]) f.value = ""; });
    } catch { toast(T("draw.scheme.failed")); }
    finally { apply.disabled = false; }
  };
}
