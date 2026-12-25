// @ts-check
// How each signal of a run goes over time and what stands behind a product: the class of its course (kinetic-class/1) or, without one, its trend (trend/1), the evidence that supports the link to the
// molecule (pillars/1) and the values to check (plausible/1). Columns, tabs and words of the results; every verdict is the engine's (flow/auto_tp_judge.rs, flow/auto_rows.rs).
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.course.${key}`, params);

  /** @type {Record<string, string>} */
  const CLASS = { rising: "rises", bell: "both", decreasing: "falls" };
  /** @type {Record<string, string>} */
  const TREND = { rising: "rises", falling: "falls", flat: "steady" };
  /** Why a class is `background`, the first that fits. @type {[string, string][]} */
  const FLAT = [["blank_level", "blank"], ["dark_level", "dark"], ["below_pseudocount", "weak"], ["present_at_t0", "little"], ["flat", "little"]];
  /** The key of the word for the course of a row; "" when the run says nothing of it. @param {any} kin @param {any} trend @param {any} row */
  function wordOf(kin, trend, row) {
    if (!kin || kin.class === "unavailable") return TREND[trend?.direction] || "";
    if (CLASS[kin.class]) return CLASS[kin.class];
    if (row.tp === "parent") return "";      // the molecule was there at the start: that is no news
    const why = kin.by_condition.find((/** @type {any} */ c) => c.condition === kin.condition)?.reasons || [];
    return FLAT.find(([reason]) => why.includes(reason))?.[1] || "unclear";
  }

  /** What one piece of evidence says, in words. @type {Record<string, (x: any) => string>} */
  const WHY = {
    cosine: x => t("cosine", { v: x.cos_mod.toFixed(2) }), shared_peaks: x => t("shared", { n: x.equal + x.shifted + x.losses }), little_in_common: () => t("apart"),
    same_side: x => t(x.observed === "more_polar" ? "earlier" : "later"), other_side: x => t(x.observed === "more_polar" ? "earlierNot" : "laterNot"),
    rises_as_parent_decays: () => t("risesAs"), does_not_rise: () => t("risesNot"),
  };
  /** The evidence that says something of the link. @param {any} pillars a row of pillars/1 @returns {{ name: string, against: boolean, why: string }[]} */
  const linkOf = pillars => !pillars ? [] : ["ms2", "rt", "kinetics"].filter(k => pillars[k].sign !== "no_data")
    .map(k => ({ name: t(k), against: pillars[k].sign === "against", why: WHY[pillars[k].reason]?.(pillars[k]) || "" }));
  /** @param {{ name: string, against: boolean }} x */
  const said = x => x.against ? t("not", { name: x.name }) : x.name;

  /** The report of a step of the run. @param {any[]} files of the group @param {string} sign */
  const read = (files, sign) => JSON.parse(files.find(f => /\.json$/.test(f.name) && f.text.startsWith(`{"schema":"${sign}"`))?.text || "null");
  /** What the run says of each row. @param {any[]} files of the group @param {any[]} rows of the table, in its order
   * @returns {(row: any) => { course: string, half: number | null, link: { name: string, against: boolean, why: string }[], odd: string[] }} */
  function found(files, rows) {
    const kin = read(files, "kinetic-class/1")?.rows || [], trend = read(files, "trend/1")?.rows || [], links = new Map((read(files, "pillars/1")?.rows || []).map((/** @type {any} */ r) => [r.id, r])), odd = new Map();
    for (const c of read(files, "plausible/1")?.checks || []) for (const id of c.rows) odd.set(id, [...odd.get(id) || [], c.id]);
    // both files have a line for each row of the table they read, in its order; the m/z and the RT say whether it is this table
    const at = (/** @type {any[]} */ list, /** @type {any} */ row, /** @type {number} */ i) => { const r = list[i]; return r && U.rows.same({ mz: r.mz, rt: r.rt_min }, row) ? r : undefined; };
    const all = new Map(rows.map((row, i) => { const k = at(kin, row, i); return [row, { course: wordOf(k, at(trend, row, i), row), half: k?.t_half_min ?? null, link: linkOf(links.get(row.id)), odd: odd.get(row.id) || [] }]; }));
    return row => all.get(row) || { course: "", half: null, link: [], odd: [] };
  }

  /** The columns of the table that have something to say. @param {any[]} rows @param {(row: any) => any} of `found` @returns {{ head: HTMLElement, cell: (row: any) => HTMLElement }[]} */
  function columns(rows, of) {
    const head = (/** @type {string} */ key) => Object.assign(node("th", t(key)), { title: t(key + ".tip") }), all = [];
    if (rows.some(r => of(r).course)) all.push({ head: head("title"), cell: (/** @type {any} */ r) => node("td", of(r).course ? t(of(r).course) : "") });
    if (rows.some(r => of(r).link.length)) all.push({
      head: head("link"),
      cell: (/** @type {any} */ r) => Object.assign(node("td", of(r).link.map(said).join(", ")), { title: of(r).link.map((/** @type {any} */ x) => x.name + ": " + x.why).join("; ") }),
    });
    return all;
  }
  /** The values to check of a row, under its name. @param {any} x of `found` @returns {HTMLElement | null} */
  const line = x => x.odd.length ? node("small", x.odd.map((/** @type {string} */ id) => t("odd." + id)).join(", ")) : null;
  /** The evidence of the link with its reasons, for the page of a compound. @param {any} x of `found` */
  const words = x => x.link.map((/** @type {any} */ one) => said(one) + (one.why ? " (" + one.why + ")" : "")).join(", ");
  /** The tabs of the table: the word and the rows of each. @param {any[]} files of the group @returns {[string, (x: any) => boolean][]} */
  const tabs = files => [...["rises", "both", "falls"].map(k => /** @type {[string, (x: any) => boolean]} */ ([t("tab." + k), x => x.course === k])),
    [t(read(files, "plausible/1")?.checks.some((/** @type {any} */ c) => c.count > c.rows.length) ? "tab.first" : "tab.odd"), x => x.odd.length > 0]];      // a check names its first rows only
  U.course = { found, columns, line, words, tabs };
})();
