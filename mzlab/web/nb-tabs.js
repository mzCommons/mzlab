// @ts-strict
// Two tabs of mzLab hold the same saved work (NB.ui and NB.session, one record each): the last tab to save would erase the integrations and notes made in the other one, without a word.
// When the stored work holds other work than the one this tab read or wrote last, this tab stops writing those two fields (explore.js nbHeld) and a notice lets the user choose:
// the work of the other tab, or the one on this screen. A different layout alone is no conflict. Page only. Loaded by explore.js when another tab has saved.
/** @typedef {Record<string, any>} Bag */
const W = /** @type {any} */ (window);
let box = /** @type {HTMLElement | null} */ (null);

/** What the user made, without the layout and the measures the program computes. @param {Bag} nb @returns {string} */
export function work(nb) {
  const u = nb?.ui || {}, panels = [...(u.panels || []), ...(u.away?.panels || []), ...(u.hidden || [])];
  const files = [...(u.files || []), ...(u.away?.files || [])].map((/** @type {Bag} */ f) => [f.file, f.label, f.color || "", !!f.gone, f.ugrp || ""]).sort();
  const made = panels.map((/** @type {Bag} */ p) => [p.type, (p.ints || []).concat((p.away || []).flatMap((/** @type {Bag} */ a) => a.int || [])).map((/** @type {Bag} */ i) => [i.file, i.ion, i.a, i.b, i.name || ""].join("|")).sort(), p.note || "", p.anns || [], p.intExclusions || []])
    .filter((/** @type {any[]} */ p) => p[1].length || p[2] || p[3].length || p[4].length).map((/** @type {any} */ p) => JSON.stringify(p)).sort();
  return JSON.stringify([files, made, nb?.session || []]);
}
/** @param {{ keep: () => void }} to keep = this tab writes its work over the other one */
export function ask({ keep }) {
  if (box) return;
  const t = (/** @type {string} */ k) => W.I18N.t(k), d = box = document.createElement("div"); d.id = "nb-tabs"; d.setAttribute("role", "alert");
  d.style.cssText = "position:fixed;right:12px;bottom:12px;z-index:7000;max-width:340px;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;padding:8px 10px;box-shadow:0 2px 8px rgba(0,0,0,.2)";
  const msg = document.createElement("div"), bar = document.createElement("div"); msg.textContent = t("nb.tabs.text"); bar.style.cssText = "display:flex;flex-wrap:wrap;gap:10px;margin-top:6px;justify-content:flex-end";
  const button = (/** @type {string} */ id, /** @type {string} */ key, /** @type {() => void} */ run) => { const b = document.createElement("button"); b.type = "button"; b.id = id; b.textContent = t(key); b.onclick = run; bar.append(b); };
  button("nb-tabs-load", "nb.tabs.load", () => location.reload());
  button("nb-tabs-keep", "nb.tabs.keep", () => { d.remove(); box = null; keep(); });
  d.append(msg, bar); document.body.appendChild(d);
}
