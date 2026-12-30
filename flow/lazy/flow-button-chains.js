// @ts-check
// The columns of a search from a polymer: chain length, end groups, lost molecule, reaction and series of each row, as `tp.chains` wrote them
// (tp-chains/1). The engine says which row of the table each product is (`feature`); here it is only shown.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.chain.${key}`, params);

  /** By row of the table, its product and the series it is in. A signal that several names explain keeps the first, the engine's simplest. @param {any[]} files of the group */
  function found(files) {
    const rows = new Map();
    for (const f of files) {
      if (!/^\s*\{\s*"format"\s*:\s*"tp-chains\/1"/.test(f.text)) continue;
      const doc = JSON.parse(f.text), series = new Map(doc.series.map((/** @type {any} */ s) => [s.series, s]));
      for (const r of doc.rows) if (r.feature != null && !rows.has(r.feature)) rows.set(r.feature, { ...r, group: series.get(r.series) });
    }
    return { of: (/** @type {any} */ r) => rows.get(String(r.id)) };
  }

  /** @param {any[]} rows of the table @param {ReturnType<typeof found>} chains */
  function columns(rows, chains) {
    if (!rows.some(r => chains.of(r))) return [];
    const column = (/** @type {string} */ key, /** @type {(x: any) => any} */ value, num = false) => ({
      key: "chain-" + key, head: t(key), num,
      value: (/** @type {any} */ r) => { const x = chains.of(r); return x && value(x); },
      cell: (/** @type {any} */ r) => { const x = chains.of(r), td = node("td", (x && value(x)) || ""); if (num) td.className = "num"; return td; },
    });
    const series = column("series", x => x.series, true);
    return [column("n", x => x.n, true), column("ends", x => x.ends), column("loss", x => x.loss), column("reaction", x => x.reaction), {
      ...series,
      cell: (/** @type {any} */ r) => {
        const td = series.cell(r), s = chains.of(r)?.group;
        if (s) td.title = t(s.rt === "rises" ? "rises" : "falls", { present: s.present, expected: s.expected });
        return td;
      },
    }];
  }

  U.chains = { found, columns, get TABS() { return [[I18N.t("flow.chain.tab"), (/** @type {any} */ x) => !!x]]; } };
})();
