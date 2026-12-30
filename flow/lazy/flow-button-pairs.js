// @ts-check
// Both polarities in the results: when the run paired the tables of its positive and its negative files (`pairs` of flowbatch/1, features.pair), a row says where the other polarity shows the same
// compound. The pairs are the engine's (pair/1); this file only finds the two rows of each.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button, save } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.both.${key}`, params);
  /** pair/1 has the neutral mass and the RT of a pair with fewer digits than a table */
  const near = (/** @type {any} */ a, /** @type {any} */ b) => Math.abs(a.mz - b.mz) < 1e-3 && Math.abs(a.rt - b.rt) < 5e-3;

  /** The two signals of each pair, with their ion and the m/z it gives. @param {any} doc pair/1 @returns {{ pos: any, neg: any }[]} */
  function signals(doc) {
    const ions = (/** @type {string} */ side) => new Map((doc.choices.find((/** @type {any} */ c) => c.what === "adducts" && c.side === side)?.list || []).map((/** @type {any} */ a) => [a.name, a]));
    const pos = ions("pos"), neg = ions("neg");
    return doc.pairs.flatMap((/** @type {any} */ p) => {
      const [up, down] = p.rule.split(" / "), a = pos.get(up), b = neg.get(down), at = (/** @type {any} */ i, /** @type {number} */ m) => (m * i.k + i.shift) / i.z;
      return a && b ? [{ pos: { id: p.pos, ion: up, rt: p.rt_pos, mz: at(a, p.neutral_mass - p.err_da / 2) }, neg: { id: p.neg, ion: down, rt: p.rt_neg, mz: at(b, p.neutral_mass + p.err_da / 2) } }] : [];
    });
  }

  /** What the run paired. @param {any} F @param {any} doc flowbatch/1 */
  async function read(F, doc) {
    /** @type {Map<string, { side: string, group: string, list: { own: any, other: any }[] }>} */ const of = new Map();
    const tables = new Map(), redraws = new Map(), files = [], failed = [];
    for (const p of doc.pairs || []) {
      if (p.error_key) failed.push(U.reason(p.error_key));
      if (!p.pair || !p.csv) continue;
      const [pair, csv] = await Promise.all([p.pair, p.csv].map(async path => new TextDecoder().decode(await F.batch.read(path)))), all = signals(JSON.parse(pair));
      of.set(p.positive, { side: "negative", group: p.negative, list: all.map(x => ({ own: x.pos, other: x.neg })) });
      of.set(p.negative, { side: "positive", group: p.positive, list: all.map(x => ({ own: x.neg, other: x.pos })) });
      files.push({ name: "flow-" + p.positive + "-" + p.negative + "-polarities.csv", text: csv });
    }
    return {
      files, failed,
      /** The table of a group, once it is shown: a partner is then its row there, and the tables that wait for it are drawn again. @param {string} group @param {any[]} rows @param {() => void} again */
      shown(group, rows, again) {
        tables.set(group, rows);
        for (const [other, draw] of redraws) if (of.get(other)?.group === group) draw();
        redraws.set(group, again);
      },
      /** The partners of a row of this group. @param {string} group @returns {(row: any) => any[]} */
      found(group) {
        const mine = of.get(group), seen = new Map(), ids = new Map();
        for (const x of mine?.list || []) ids.set(x.own.id, [...(ids.get(x.own.id) || []), x]);
        return row => {
          if (!mine) return [];
          if (!seen.has(row)) {
            const same = (/** @type {any[]} */ list) => list.filter(x => near(x.own, row)), byId = same(ids.get(String(row.id)) || []);
            seen.set(row, (byId.length ? byId : same(mine.list)).map(x => ({ ...x.other, side: mine.side, group: mine.group })));      // the search for products numbers the rows again
          }
          return seen.get(row);
        };
      },
      /** The row of a partner in the other table. @param {any} other */
      row(other) { const close = (tables.get(other.group) || []).filter((/** @type {any} */ r) => near(r, other)); return close.find((/** @type {any} */ r) => String(r.id) === other.id) || close[0]; },
    };
  }
  /** The line under the name of a row. @param {any[]} others */
  const line = others => node("small", t(others[0].side));
  /** One partner, in the page of the compound. @param {any} other @param {any} [row] in the other table @param {number} [digits] */
  function one(other, row, digits = 4) {
    const name = row && U.steps.named(row) ? row.name : "", text = [other.ion, "m/z " + (row || other).mz.toFixed(digits), "RT " + (row || other).rt.toFixed(2) + "\u00a0min", name];
    return U.chem(node("span"), text.filter(Boolean).join(", "), { ions: [other.ion] });
  }
  /** The files of the pairs, in Export. @param {any} both what `read` gave @param {string} prefix @returns {HTMLElement[]} */
  const lines = (both, prefix) => both.files.map((/** @type {any} */ f) => U.saves.line(button(t("save"), () => save(prefix + f.name, f.text)), t("saveWhy")));
  U.pairs = { read, line, one, lines };
})();
