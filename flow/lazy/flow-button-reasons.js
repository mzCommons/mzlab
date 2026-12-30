// @ts-check
// Why a product has no structure read from its MS2, in the page of one compound (flow-button-compound.js): one line in the place of the structures, and Try again when the calculation broke. `U.structures.answer` says which case it is.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, chem } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.tps.why.${key}`, params);

  /** A refusal of the engine has a text of its own and comes back the same; anything else (a worker that stopped, a module that did not load) can go well the next time. @param {any} error */
  const refused = error => /^(\{"error_key"|err(or)?\.)/.test(String(error?.key || error?.message || error));

  /** @param {any} said of `answer`, without `said` @param {any} r */
  function reason(said, r) {
    const line = node("b");
    if (said.why === "failed" && refused(said.error)) { line.textContent = U.reason(said.error); return line; }
    chem(line, t(said.why, { ion: r.adduct || "" }), { ions: [r.adduct].filter(Boolean) });
    if (said.why !== "failed") line.title = t(said.why + "Tip");
    return line;
  }

  /** The part of the page. @param {any} said of `answer`, without `said` @param {any} r @param {() => Promise<void>} again */
  function part(said, r, again) {
    const whole = node("section"), head = node("div"), line = node("p");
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
    return whole;
  }

  U.reasons = { part };
})();
