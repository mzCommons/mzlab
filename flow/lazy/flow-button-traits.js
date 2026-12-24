// @ts-check
// What else a run says of a signal: a known contaminant (bkg.json, background/1), a chlorine or bromine pattern and a CH2 or CF2 series (hal.json, halogen/1). A word under the name, a tab
// of the table, a line in the page of the compound. They never name a signal.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.traits.${key}`, params);

  /** What the run says of a row, found by m/z and RT as its formulas are. @param {any[]} files of the group @returns {(row: any) => { background?: any, halogen?: any, series: any[] }} */
  function traits(files) {
    const read = (/** @type {string} */ name) => { const f = files.find(x => x.name === name); return f ? JSON.parse(f.text) : {}; };
    const listed = read("bkg.json").rows || [], { groups = [], series = [] } = read("hal.json"), seen = new Map();
    return row => {
      const is = (/** @type {any} */ x) => U.rows.same(x, row);
      if (!seen.has(row)) seen.set(row, { background: listed.find(is), halogen: groups.find(is), series: series.filter((/** @type {any} */ s) => s.members.some(is)) });
      return seen.get(row);
    };
  }
  /** a mass alone says possible; the blank or a series of the same family says more @param {any} b */
  const sure = b => /[+]/.test(b.bg_level);
  /** "PEG n=6" of "PEG n=6 [M+Na]+" @param {any} b */
  const nameOf = b => b.bg_ion.replace(/ \[[^\]]*\]\d*[+-]$/, "");
  /** The line under the name of a row, with the short name of the contaminant. @param {any} x of `traits` @returns {HTMLElement | null} */
  function line(x) {
    const said = [x.background && t(sure(x.background) ? "is" : "maybe", { name: nameOf(x.background).replace(/ \([^)]*\)/, "") }), x.halogen && x.halogen.call, ...x.series.map((/** @type {any} */ s) => t("unit", { unit: s.unit }))].filter(Boolean);
    return said.length ? U.chem(node("small"), said.join(", "), { formulas: [x.halogen?.call, ...x.series.map((/** @type {any} */ s) => s.unit)].filter(Boolean) }) : null;
  }
  /** The tabs of the table: the word and the rows of each. */
  const TABS = [
    [I18N.t("flow.traits.tab.background"), (/** @type {any} */ x) => !!x.background], [I18N.t("flow.traits.tab.halogen"), (/** @type {any} */ x) => !!x.halogen], [I18N.t("flow.traits.tab.series"), (/** @type {any} */ x) => x.series.length > 0],
  ];
  U.traits = { found: traits, line, sure, nameOf, TABS };
})();
