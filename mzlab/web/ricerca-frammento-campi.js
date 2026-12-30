// @ts-strict
"use strict";
// The fields above the rows of the fragment search (ricerca-frammento.js): tolerance with its unit (ppm, mDa, Da) and the least share of the base peak.
// Editing one writes `tol` and `min` back into the search text, which the engine reads; the note says where the tolerance comes from.

const RICCAMPI = (() => {
  const T = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);
  const $ = (/** @type {HTMLElement} */ r, /** @type {string} */ id) => /** @type {HTMLInputElement} */ (r.querySelector(id));

  /** The tolerance in the unit the fields show: a small absolute window reads in mDa. @param {{value: number, unit: string}} t */
  function shown(t) {
    if (/ppm/i.test(t.unit)) return { v: t.value, u: "ppm" };
    return t.value < 1 ? { v: +(t.value * 1000).toPrecision(6), u: "mda" } : { v: t.value, u: "da" };
  }

  /** The tolerance of the fields as the word the engine reads (`5ppm`, `0.005da`), or null out of range. @param {number} v @param {string} u */
  function word(v, u) {
    if (!Number.isFinite(v)) return null;
    if (u === "ppm") return v >= 1e-3 && v <= 1e4 ? `${v}ppm` : null;
    const da = u === "mda" ? v / 1000 : v;
    return da >= 1e-6 && da <= 5 ? `${+da.toPrecision(6)}da` : null;
  }

  /** @param {string} tag @param {Record<string, string>} at @param {string} [text] */
  function el(tag, at, text) {
    const e = document.createElement(tag);
    for (const k in at) e.setAttribute(k, at[k]);
    if (text) e.textContent = text;
    return e;
  }

  /** @param {HTMLInputElement} inp */
  function build(inp) {
    const box = el("div", { id: "pal-f", class: "pal-f" });
    const tol = el("input", { type: "number", id: "pal-f-tol", min: "0", step: "any", inputmode: "decimal" });
    const unit = el("select", { id: "pal-f-unit", "aria-label": T("pal.frag.f.unit") });
    for (const [v, t] of [["ppm", "ppm"], ["mda", "mDa"], ["da", "Da"]]) unit.appendChild(el("option", { value: v }, t));
    const min = el("input", { type: "number", id: "pal-f-min", min: "0", max: "100", step: "any", inputmode: "decimal" });
    const l1 = el("label", {}, T("pal.frag.f.tol") + " "), l2 = el("label", {}, T("pal.frag.f.min") + " ");
    l1.appendChild(tol); l2.appendChild(min); l2.appendChild(document.createTextNode(" %"));
    box.append(l1, unit, l2, el("p", { id: "pal-f-note", class: "pal-f-n" }));
    inp.insertAdjacentElement("afterend", box);
    box.addEventListener("change", () => {
      const tw = word(parseFloat($(box, "#pal-f-tol").value), $(box, "#pal-f-unit").value), mn = parseFloat($(box, "#pal-f-min").value), ok = mn >= 0 && mn <= 100;
      $(box, "#pal-f-tol").setAttribute("aria-invalid", String(!tw)); $(box, "#pal-f-min").setAttribute("aria-invalid", String(!ok));
      // an out-of-range value changes nothing: the refusal stays on screen (and the value stays in the field) until the next valid value or the next typing in the search box
      if (!tw || !ok) { box.dataset.bad = "1"; /** @type {HTMLElement} */ (box.querySelector("#pal-f-note")).textContent = T("pal.frag.f.bad"); return; }
      delete box.dataset.bad;
      inp.value = `${box.dataset.base} tol ${tw} min ${mn}`; inp.dispatchEvent(new Event("input", { bubbles: true }));
    });
    // text that is not a fragment search hides the fields
    inp.addEventListener("input", () => { delete box.dataset.bad; if (!ASKED.test(inp.value)) box.hidden = true; });
    return box;
  }

  /** a text that is a fragment or neutral-loss search */ const ASKED = /^\s*(frag|fragments?|product|nl|loss(es)?)\b/i;

  /** Shows the fields with what the engine used; a field the student is typing in is never overwritten. @param {string} base the text without tol and min @param {{value: number, unit: string}} tolRaw @param {number} rel @param {string} src */
  function show(base, tolRaw, rel, src) {
    const inp = /** @type {HTMLInputElement | null} */ (document.querySelector("#pal-in"));
    // a late answer must not bring the fields back over another text
    if (!inp || !inp.parentElement || !ASKED.test(inp.value)) return;
    const box = /** @type {HTMLElement} */ (document.querySelector("#pal-f") || build(inp)), sh = shown(tolRaw);
    box.hidden = false; box.dataset.base = base;
    if (box.dataset.bad) return;      // a late answer of an earlier search must not wipe the refusal or the value being corrected
    if (!box.contains(document.activeElement)) {
      $(box, "#pal-f-tol").value = String(sh.v); $(box, "#pal-f-unit").value = sh.u; $(box, "#pal-f-min").value = String(rel);
      $(box, "#pal-f-tol").setAttribute("aria-invalid", "false"); $(box, "#pal-f-min").setAttribute("aria-invalid", "false");
    }
    /** @type {HTMLElement} */ (box.querySelector("#pal-f-note")).textContent = T("pal.frag.f.basis", { src: T(src === "user" ? "pal.frag.f.src.user" : "pal.frag.f.src.unit") });
  }

  return { show };
})();
window.RICCAMPI = RICCAMPI;
