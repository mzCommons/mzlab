// @ts-check
// The order of the products in the table of a run, and its Priority column: best score first, and a click on the head goes back to the order of the network. The score only orders the rows, it is not
// a probability. Every number is the engine's (`score` of a node of rete/1); without a score (no `tp.score`) the order stays the one of the network and the column is not drawn.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  /** the table opens by score; the head of the column turns it off */
  const state = { score: true };
  const scoreOf = (/** @type {any} */ r) => r.tp !== "parent" && Number.isFinite(r.proposal?.score) ? r.proposal.score : null;

  /** The products, the molecule first; then best score first (a row without one last) or, when the head was clicked, the order of the network. @param {any[]} rows */
  function ranked(rows) {
    const rank = (/** @type {any} */ r) => r.tp === "parent" ? Infinity : scoreOf(r) ?? -Infinity;
    return rows.map((r, i) => ({ r, i })).sort((a, b) => (rank(a.r) === rank(b.r) ? 0 : rank(b.r) > rank(a.r) ? 1 : -1) || a.i - b.i).map(x => x.r);
  }

  /** @param {any[]} rows */
  const sort = rows => state.score && rows.some(r => scoreOf(r) != null) ? ranked(rows) : rows;

  /** The Priority column of the product rows, or nothing without scores. @param {any[]} rows @param {() => void} again draws the table once more @returns {{ head: HTMLElement, cell: (row: any) => HTMLElement }[]} */
  function columns(rows, again) {
    const positions = new Map(ranked(rows).filter(r => scoreOf(r) != null).map((r, i) => [r, i + 1]));
    if (!positions.size) return [];
    const head = node("th"), press = node("button", I18N.t("flow.order.score"));
    press.type = "button";
    press.addEventListener("click", () => { state.score = !state.score; again(); });
    const mark = () => {
      press.title = I18N.t(state.score ? "flow.order.tip" : "flow.order.restore");
      // the table may move the button into a head of its own
      (press.closest("th") || head).setAttribute("aria-sort", state.score ? "ascending" : "none");
      press.textContent = I18N.t("flow.order.score") + (state.score ? " \u2191" : "");
    };
    head.append(press);
    mark();
    press.addEventListener("click", mark);
    return [{ head: Object.assign(head, { className: "num" }), cell: r => Object.assign(node("td", String(positions.get(r) ?? "—")), { className: "num" }) }];
  }
  U.order = { sort, columns };
})();
