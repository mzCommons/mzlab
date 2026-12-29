// @ts-strict
"use strict";
// The common repeating units of a homologous series (exact monoisotopic masses, C = 12 by definition; the list of crates/mzlab-core/src/kendrick/units.rs) and
// the field that chooses one: the list, or any formula. What a formula weighs, or that it is none, is said by the engine. Used by the Kendrick panel and by Flow.
(function (root) {
  const UNITS = [
    { id: "CF2", mass: 49.99680632546, nominal: 50 },
    { id: "CF2O", mass: 65.99172094503, nominal: 66 },
    { id: "C2F4", mass: 99.99361265092, nominal: 100 },
    { id: "CH2", mass: 14.01565006446, nominal: 14 },
    { id: "C2H4O", mass: 44.02621474849, nominal: 44 },
    { id: "C3H6O", mass: 58.04186481295, nominal: 58 },
    { id: "C3H4O2", mass: 72.02112936806, nominal: 72 },
    { id: "C10H8O4", mass: 192.04225873612, nominal: 192 },
    { id: "C3H4O3", mass: 88.01604398763, nominal: 88 },
    { id: "C2H6OSi", mass: 74.01879134760, nominal: 74 },
    { id: "C6H11NO", mass: 113.08406397853, nominal: 113 }
  ];

  /** @param {string} value a unit, or one of the words @param {[string, string][]} words the values that are no formula and their text @param {{ unit: string, formula: string, other: string }} text
   * @param {() => void} [changed] a whole value was chosen or typed */
  function field(value, words, text, changed) {
    const make = (/** @type {string} */ tag, /** @type {Record<string, string>} */ at) => { const e = document.createElement(tag); for (const k in at) e.setAttribute(k, at[k]); return e; };
    const box = make("span", { class: "unit-field" }), select = /** @type {HTMLSelectElement} */ (make("select", { "aria-label": text.unit }));
    const input = /** @type {HTMLInputElement} */ (make("input", { type: "text", size: "9", "aria-label": text.formula, placeholder: "C2H4O", autocomplete: "off", autocorrect: "off", autocapitalize: "off", spellcheck: "false" }));
    /** @type {[string, string][]} */ const list = [...words, .../** @type {[string, string][]} */ (UNITS.map(u => [u.id, `${u.id} (${u.mass.toFixed(4)})`])), ["", text.other]];
    select.append(...list.map(([v, label]) => new Option(label, v)));
    const get = () => select.value || input.value.trim();
    const set = (/** @type {string} */ v) => { const known = !!v && list.some(x => x[0] === v); select.value = known ? v : ""; input.value = known ? "" : v; input.hidden = known; };
    const said = () => { input.removeAttribute("aria-invalid"); if (get() && changed) changed(); };
    select.onchange = () => { input.hidden = !!select.value; if (!select.value) input.focus(); said(); };
    input.onchange = said;
    box.append(select, input); set(value);
    return { box, select, input, get, set };
  }

  const api = { UNITS, field };
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  else root.KMDCALC = api;
})(typeof window !== "undefined" ? window : globalThis);
