// @ts-strict
// Which atoms of the chosen candidate explain each matched peak (LIB-FRAG-ATOMS): one button per matched peak under the structure of the Libraries tab, the atoms of
// the piece ringed on the drawing, every other explanation one click away. For an analog, the atoms that both kinds of matched peaks leave for the change of mass.
// The pieces are the engine's (`frag-atoms/1`, `mzlab-cli mol frag-atoms`): hypotheses from one cut bond. No level, score or order depends on them. High resolution only.
import { fragAtoms } from "./rust-msngrafo.js";

/** Most peaks shown, the most intense of the library spectrum first; the rest is said, not dropped in silence. */
const MOST = 24;
/** @typedef {{ atoms: number[], bond: number[] | null, formula: string, variant: string, theoretical_mz: number, ppm: number }} Why */
/** @typedef {{ atoms: number, peaks: { mz: number, kind: string, explanations: Why[] }[], regions: { kept: number[], changed: number[], undecided: number[] } | null, warnings: string[] }} Doc */
/** @type {Map<string, Promise<Doc | null>>} */
const memo = new Map();
/** The peak chosen, kept when the tab is drawn again for the same candidate: `mz` of the library peak or "regions", and which explanation. */
const SEL = { key: "", at: /** @type {string} */ (""), i: 0 };

/** The request for a candidate: the library m/z of its matched peaks. An m/z matched both ways is asked once per kind. */
export function requestOf(/** @type {any} */ r, /** @type {number} */ pol) {
  const seen = new Set(), list = /** @type {{ mz: number, kind: string, it: number, q: number }[]} */ ([]);
  for (const [qi, li, shifted] of r.pairs || []) {
    const kind = shifted ? "shifted" : "direct", key = `${li}|${kind}`; if (seen.has(key)) continue;
    seen.add(key); list.push({ mz: r.mz[li], kind, it: r.it[li], q: qi });
  }
  const top = list.sort((a, b) => b.it - a.it || a.mz - b.mz).slice(0, MOST).sort((a, b) => a.mz - b.mz);
  return { peaks: top, more: list.length - top.length, text: JSON.stringify({ smiles: String(r.smiles || ""), polarity: pol < 0 ? -1 : 1, ppm: 10, peaks: top.map(p => ({ mz: p.mz, kind: p.kind })) }) };
}

function ask(/** @type {string} */ text) {
  const old = memo.get(text); if (old) return old;
  const p = fragAtoms(text).then((/** @type {string} */ s) => /** @type {Doc} */ (JSON.parse(s)), () => { memo.delete(text); return null; });
  memo.set(text, p); if (memo.size > 60) memo.delete(String(memo.keys().next().value));
  return p;
}

/** Rings on the atoms `atoms` of the drawing (`idn:Atom:i`, the order of the SMILES), under its bonds; dashed as well as coloured. */
function ring(/** @type {HTMLElement} */ mol, /** @type {number[]} */ atoms) {
  const svg = mol.querySelector("svg"); if (!svg) return;
  svg.querySelectorAll(".idn-hl").forEach(e => e.remove());
  const first = svg.querySelector("line, polygon, path, text");
  for (const i of atoms) {
    const at = svg.querySelector(`[id="idn:Atom:${i}"]`); if (!at) continue;
    const c = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    for (const [k, v] of [["cx", at.getAttribute("cx")], ["cy", at.getAttribute("cy")], ["r", "9"], ["class", "idn-hl"], ["data-atom", String(i)]]) c.setAttribute(String(k), String(v));
    svg.insertBefore(c, first && first.parentNode === svg ? first : svg.firstChild);
  }
}

const css = `.idn-hl{fill:var(--accent);fill-opacity:.22;stroke:var(--accent);stroke-width:1.3;stroke-dasharray:3 2}#idn-atoms{display:flex;flex-direction:column;gap:4px;margin-top:6px}#idn-atoms .pk{display:flex;flex-wrap:wrap;gap:4px}#idn-atoms .pk button[aria-pressed=true]{background:var(--soft);border-color:var(--accent);font-weight:600}#idn-atoms .pk button[aria-disabled=true]{color:var(--muted)}#idn-atoms .say{min-height:1.4em}`;
const t = (/** @type {string} */ k, /** @type {any} */ a = undefined) => I18N.t(k, a);
const sign = (/** @type {number} */ v) => (v >= 0 ? "+" : "−") + Math.abs(v).toFixed(1);

/** Why there is no highlight for this candidate, or "" when it can be asked. */
export function reason(/** @type {any} */ res, /** @type {any} */ r) {
  if (!res.hr) return t("bn.idn.at.lr");
  if (/^M[+-]\.?$|^\[M\]/.test(String(r.type || "")) || r.ei) return t("bn.idn.at.radical");
  return (r.pairs || []).length ? "" : t("bn.idn.at.noPeaks");
}

/** Draws the block under the card `root`, once the structure is in `mol`. */
export async function wireAtoms(/** @type {HTMLElement} */ root, /** @type {HTMLElement} */ mol, /** @type {any} */ res, /** @type {any} */ r) {
  if (!document.getElementById("idn-atoms-css")) { const st = document.createElement("style"); st.id = "idn-atoms-css"; st.textContent = css; document.head.appendChild(st); }
  root.querySelector("#idn-atoms")?.remove();
  root.insertAdjacentHTML("beforeend", h`<div id="idn-atoms" class="sm" role="group" aria-label="${t("bn.idn.at.head")}"></div>`);
  const box = /** @type {HTMLElement} */ (root.querySelector("#idn-atoms")), why = reason(res, r);
  const note = (/** @type {string} */ s) => { box.innerHTML = h`<span class="muted" id="idn-atoms-no">${s}</span>`; };
  if (why) return note(why);
  const q = requestOf(r, res.pol), doc = await ask(q.text); if (!box.isConnected) return;
  if (!doc) return note(t("bn.idn.at.failed"));
  if (doc.warnings.includes("mixture")) return note(t("bn.idn.at.mixture"));
  if (doc.warnings.includes("charged")) return note(t("bn.idn.at.charged"));
  if (mol.querySelectorAll('[id^="idn:Atom:"]').length !== doc.atoms) return note(t("bn.idn.at.order"));       // explicit hydrogens or another atom list: a ring could land on the wrong atom
  const key = `${res.key}|${r.lib}|${r.accession}|${r.name}`; if (SEL.key !== key) Object.assign(SEL, { key, at: "", i: 0 });
  draw(box, mol, res, q, doc);
}

function draw(/** @type {HTMLElement} */ box, /** @type {HTMLElement} */ mol, /** @type {any} */ res, /** @type {ReturnType<typeof requestOf>} */ q, /** @type {Doc} */ doc) {
  const none = doc.peaks.filter(p => !p.explanations.length).length, reg = doc.regions;
  const btn = (/** @type {number} */ i) => { const p = doc.peaks[i], n = p.explanations.length, mz = Number(res.query.mz[q.peaks[i].q]).toFixed(4), sh = p.kind === "shifted";
    return h`<button type="button" data-pk="${i}" aria-pressed="false" aria-disabled="${String(!n)}" title="${n ? t(sh ? "bn.idn.at.pkShTip" : "bn.idn.at.pkTip", { n, lib: p.mz.toFixed(4) }) : t("bn.idn.at.pkNo")}">${mz}${sh ? " ⇄" : ""}${n > 1 ? ` ×${n}` : ""}</button>`; };
  box.innerHTML = h`<span class="muted" title="${t("bn.idn.at.tip")}">${t("bn.idn.at.head")} · ${t("bn.idn.at.count", { n: doc.peaks.length - none, of: doc.peaks.length })}${q.more ? " · " + t("bn.idn.at.more", { n: q.more }) : ""}</span>
    <div class="pk">${raw(doc.peaks.map((_, i) => btn(i)).join(""))}${raw(reg ? h`<button type="button" data-pk="regions" aria-pressed="false" aria-disabled="${String(!reg.changed.length)}" title="${reg.changed.length ? t("bn.idn.at.regTip") : t("bn.idn.at.regNo")}">${t("bn.idn.at.reg")}</button>` : "")}</div>
    <div class="say" role="status" id="idn-atoms-say"></div>`;
  const say = /** @type {HTMLElement} */ (box.querySelector("#idn-atoms-say"));
  const show = (/** @type {string} */ at, /** @type {number} */ n, pin = true) => {
    if (pin) { SEL.at = at; SEL.i = n; }
    box.querySelectorAll("[data-pk]").forEach(b => b.setAttribute("aria-pressed", String(/** @type {HTMLElement} */ (b).dataset.pk === at)));
    if (!at) { ring(mol, []); say.textContent = ""; return; }
    if (at === "regions" && reg) { ring(mol, reg.changed); say.textContent = t("bn.idn.at.regSay", { n: reg.changed.length, m: reg.undecided.length }) + (doc.warnings.includes("conflict") ? " " + t("bn.idn.at.conflict") : ""); return; }
    const p = doc.peaks[Number(at)], e = p && p.explanations[n]; if (!e) { ring(mol, []); say.textContent = t("bn.idn.at.pkNo"); return; }
    ring(mol, e.atoms); const all = p.explanations.length;
    say.innerHTML = h`<span>${t(e.bond ? "bn.idn.at.piece" : "bn.idn.at.whole", { f: e.formula, ppm: sign(e.ppm), n: e.atoms.length })}</span>${raw(all > 1 && pin ? h` <button type="button" id="idn-atoms-next" title="${t("bn.idn.at.nextTip")}">${t("bn.idn.at.next", { i: n + 1, n: all })}</button>` : "")}`;
    const nx = /** @type {HTMLElement | null} */ (say.querySelector("#idn-atoms-next")); if (nx) nx.onclick = () => { show(at, (n + 1) % all); /** @type {HTMLElement | null} */ (say.querySelector("#idn-atoms-next"))?.focus(); };
  };
  box.querySelectorAll("[data-pk]").forEach(x => { const b = /** @type {HTMLElement} */ (x); b.onclick = () => { if (b.getAttribute("aria-disabled") === "true") { show("", 0); say.textContent = b.title; return; } show(SEL.at === b.dataset.pk ? "" : String(b.dataset.pk), 0); }; });
  const cv = /** @type {any} */ (document.getElementById("idn-mir"));
  if (cv) { // the pointer on a matched bar of the mirror shows its atoms; leaving goes back to the chosen peak. The buttons do the same by keyboard and touch.
    let over = "";
    const at = (/** @type {PointerEvent} */ e) => { const g = cv._mg; if (!g || e.pointerType === "touch") return ""; const b = cv.getBoundingClientRect(), x = (e.clientX - b.left) * g.W / b.width, up = (e.clientY - b.top) * g.H / b.height < g.mid;
      let best = "", d = 7; q.peaks.forEach((p, i) => { const v = Math.abs(g.X(up ? res.query.mz[p.q] : p.mz) - x); if (v < d) { d = v; best = String(i); } }); return best; };
    cv.onpointermove = (/** @type {PointerEvent} */ e) => { const k = at(e); if (k === over) return; over = k; if (k) show(k, k === SEL.at ? SEL.i : 0, false); else show(SEL.at, SEL.i); };
    cv.onpointerleave = () => { if (over) { over = ""; show(SEL.at, SEL.i); } };
  }
  show(SEL.at, SEL.i);
}
