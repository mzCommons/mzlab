// @ts-check
// Flow (administrator mode): what the card of `table.kinetic_class` says once it has run: the class counts (bell, rising, decreasing, background) as words and a bar, and the values used
// (ratio, drop, pseudocount with its origin, «default» when the program chose it). Every number is read from `counts`, `params` and `choices` of the kinetic-class/1 text the step wrote (the
// browser keeps it in the live session, the app in its run folder); nothing is computed here. A step that failed shows the text of its err.* key. Texts: lang/en/flow-card.js.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, I = /** @type {any} */ (globalThis).I18N, CLASSES = ["bell", "rising", "decreasing", "background"];
  const ids = (/** @type {Element} */ n) => String(/** @type {HTMLElement} */ (n).dataset.ids || "").split(" ").filter(Boolean);

  /** the kinetic-class/1 text of step `id`: from the app's run folder, or from the browser's session @param {string} id @returns {Promise<string>} */
  const textOf = async id => {
    const D = F.runners && F.runners.desktop;
    if (D && D.available() && F.desktopPost) return F.desktopPost("flow/read", { name: id + ".json" });
    const x = F.live && F.live.state && F.live.state(), f = x && x.files && x.files.get(id);
    return f ? String(f.text) : "";
  };

  /** the values used, as words: a default the program took says so, the pseudocount names where it comes from @param {any} doc */
  const params = doc => {
    const p = doc.params || {}, taken = new Set((doc.choices || []).filter((/** @type {any} */ c) => /^default/.test(String(c.reason))).map((/** @type {any} */ c) => c.key));
    const dflt = (/** @type {string} */ key, /** @type {string} */ what) => (taken.has(key) ? I.t("flow.card.kc.default", { what }) : what);
    const origin = { given: I.t("flow.card.kc.origin.given"), blanks: I.t("flow.card.kc.origin.blanks"), reference: I.t("flow.card.kc.origin.reference"), detected: I.t("flow.card.kc.origin.detected"), floor: I.t("flow.card.kc.origin.floor") };
    const how = /** @type {Record<string, string>} */ (origin)[p.pseudocount_origin] || String(p.pseudocount_origin);
    return [dflt("factor", I.t("flow.card.kc.factor", { value: p.factor })), dflt("drop", I.t("flow.card.kc.drop", { value: p.drop })),
      I.t("flow.card.kc.origin", { what: I.t("flow.card.kc.pseudocount", { value: I.sciE ? I.sciE(p.pseudocount) : p.pseudocount }), origin: how })];
  };

  /** the counts and the values of a result, as the elements of the card @param {any} doc */
  const view = doc => {
    const { el } = F, c = doc.counts || {}, name = (/** @type {string} */ k) => ({ bell: I.t("flow.card.kc.bell"), rising: I.t("flow.card.kc.rising"), decreasing: I.t("flow.card.kc.decreasing"), background: I.t("flow.card.kc.background") })[k];
    const parts = CLASSES.map(k => I.t("flow.card.kc.count", { name: name(k), n: c[k] })), rows = I.t("flow.card.kc.rows", { n: (doc.table || {}).rows });
    // the width of a segment is its count (flex-grow), so no share is computed
    const bar = el("span", { class: "fln-kcbar", role: "img", "aria-label": I.t("flow.card.kc.aria", { rows, parts: parts.join(", ") }) }, ...CLASSES.map(k => el("i", { "data-class": k, style: `flex-grow:${c[k]}` })));
    return [el("span", { class: "fln-kcn", text: parts.join(" · ") }), bar, el("span", { class: "fln-kcp", text: I.t("flow.card.kc.params", { list: params(doc).join(", ") }) })];
  };

  /** the extra line of the card of step `id` for its last event `e`: counts when done, the err.* text when it failed, nothing otherwise @param {string} id @param {any} e @returns {Promise<any[] | null>} */
  const lines = async (id, e) => {
    const { el } = F;
    if (e.state === "error" || e.state === "refused") return e.error && e.error.error_key ? [el("span", { class: "fln-kcn", "data-bad": "1", text: F.message({ key: e.error.error_key, params: e.error.params || {} }) })] : null;
    if (e.state !== "done" && e.state !== "reused") return null;
    try { return view(JSON.parse(await textOf(id))); } catch (_) { return [el("span", { class: "fln-kcn", "data-bad": "1", text: I.t("flow.card.kc.unread") })]; }
  };

  /** fills (or empties) the line `.fln-kc` of the card line `line` @param {HTMLElement} line */
  const paint = line => {
    const box = line.querySelector(".fln-kc");
    if (!(box instanceof HTMLElement)) return;
    const id = ids(line).find(i => F.live && F.live.stepOf && F.live.stepOf(i) === "table.kinetic_class"), e = id && F.liveView.node(id);
    if (!id || !e) { box.hidden = true; box.replaceChildren(); return; }
    const key = [id, e.seq, e.rev, e.state].join("|");
    if (box.dataset.key === key) return;
    box.dataset.key = key; box.hidden = true;
    lines(id, e).then(r => { if (box.dataset.key !== key) return; box.replaceChildren(...(r || [])); box.hidden = !r; });
  };

  F.kinClass = { paint, view, params };
})();
