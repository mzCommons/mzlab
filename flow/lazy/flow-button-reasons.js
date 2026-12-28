// @ts-check
// Why a product has no structure read from its MS2, in the page of one compound (flow-button-compound.js): one line in the place of the structures, those that still fit the formula, and
// Try again when the calculation broke. `U.structures.answer` says which case it is.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, chem } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.tps.why.${key}`, params);
  /** Drawings shown before Show more. */
  const FIRST = 12;

  /** A refusal of the engine has a text of its own and comes back the same; anything else (a worker that stopped, a module that did not load) can go well the next time. @param {any} error */
  const refused = error => /^(\{"error_key"|err(or)?\.)/.test(String(error?.key || error?.message || error));

  /** @param {any} said of `answer`, without `said` @param {any} r */
  function reason(said, r) {
    const line = node("b");
    if (said.why === "failed" && refused(said.error)) { line.textContent = U.reason(said.error); return line; }
    chem(line, t(said.why, { ion: r.adduct || "" }), { ions: [r.adduct].filter(Boolean) });
    line.title = t(said.why + "Tip");
    return line;
  }

  /** The structures that fit the formula, all alike: nothing measured tells them apart, so none has a share. @param {any[]} all */
  function possible(all) {
    const list = node("ul"), more = U.button(I18N.t("flow.start.show.more"), () => { const from = list.children.length; page(all.length); more.remove(); /** @type {HTMLElement} */ (list.children[from]).focus(); });
    list.className = "tp-possible";
    /** @param {number} to */
    function page(to) {
      for (const s of all.slice(list.children.length, to)) {
        const li = node("li");
        li.tabIndex = -1;
        list.append(li);
        U.productPicture(s.smiles, s.change || []).then((/** @type {any} */ p) => {
          p.svg.setAttribute("role", "img");
          p.svg.setAttribute("aria-label", s.smiles);
          li.append(p.svg);
        }, () => { li.textContent = s.smiles; });
      }
    }
    page(FIRST);
    return all.length > FIRST ? [list, more] : [list];
  }

  /** The part of the page. @param {any} said of `answer`, without `said` @param {any} r @param {{ copy: any, again: () => Promise<void> }} o */
  function part(said, r, { copy, again }) {
    const whole = node("section"), head = node("div"), line = node("p"), all = said.structures || [];
    whole.className = "flow-tps";
    head.className = "flow-part";
    line.className = "tp-said";
    line.setAttribute("role", "status");
    line.append(reason(said, r));
    head.append(node("h3", I18N.t("flow.tps.title")), line);
    if (said.why === "failed" && !refused(said.error)) {
      const retry = U.button(I18N.t("draw.retry"), async () => {
        if (retry.getAttribute("aria-disabled")) return;
        retry.setAttribute("aria-disabled", "true");      // not `disabled`: the focus stays here until the answer
        line.textContent = t("busy");
        await again();
      });
      head.append(retry);
    }
    whole.append(head);
    if (all.length) {
      const count = node("span", t("possible", { n: all.length }));
      count.title = t("possibleTip") + ". " + I18N.t("flow.tps.scope");
      line.append(count);
      head.append(copy(I18N.t("flow.one.copy", { what: "SMILES" }), () => ({ "text/plain": all.map((/** @type {any} */ s) => s.smiles).join("\n") })));
      whole.append(...possible(all));
    }
    return whole;
  }

  U.reasons = { part };
})();
