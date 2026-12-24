// @ts-check
// The follow-up report of Flow: the recommended injections, the ones left out with their reason, and the inclusion list of a reviewed MS2 action.
// The plan and the list are the engine's (flow_reports/follow_up.rs, follow_list.rs): nothing is computed here and nothing is sent to an instrument.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided, { node, button, save } = U, { table, signal, why } = U.reportKit;
  const t = (/** @type {string} */ key) => I18N.t(`flow.report.${key}`);
  const kind = (/** @type {string} */ id) => t("kind." + id);

  /** the CSV of one action, written by the engine: in the app over the route `flow/report-inclusion`, so the package carries no report module (#7518) @param {any} payload @param {string} id @returns {Promise<string>} */
  const native = async (payload, id) => new TextDecoder().decode(await G.FLOW.desktopRaw(
    "flow/report-inclusion?id=" + encodeURIComponent(id), new TextEncoder().encode(JSON.stringify(payload))));
  /** the same CSV, written by the engine in the worker of the reports @param {any} payload @param {string} id @returns {Promise<string>} */
  const inWorker = (payload, id) => new Promise((done, fail) => {
    const w = new Worker(new URL("mzfinder/lazy/worker-flow-reports.js", G.QTOOLS.ctx.base), { type: "module" });
    const end = (/** @type {unknown} */ csv) => { w.terminate(); if (typeof csv === "string") done(csv); else fail(new Error("no list")); };
    w.onerror = () => end(null);
    w.onmessage = e => end(e.data.csv);
    w.postMessage({ inclusion: { payload, id } });
  });
  const list = (/** @type {any} */ payload, /** @type {string} */ id) => G.MZLAB_DESKTOP ? native(payload, id) : inWorker(payload, id);

  /** the targets of one MS2 action: read them, tick the box, save the list @param {HTMLElement} host @param {any} payload @param {any} action @param {any} c */
  function review(host, payload, action, c) {
    const box = node("section"), status = node("p"), check = document.createElement("input"), label = node("label");
    const lines = action.targets.map((/** @type {any} */ x) => ({ row: x.row_uid, cells: [signal(c, x.row_uid), x.mz, x.charge, x.start_min, x.end_min,
      action.new_questions.filter((/** @type {any} */ q) => q.row_uid === x.row_uid).map((/** @type {any} */ q) => q.question).join(", ")] }));
    const write = button(t("inclusion"), async () => {
      write.disabled = true;
      try { save(`inclusion-${action.id.replace(/[^\w.-]+/g, "-")}.csv`, await list(payload, action.id)); status.textContent = t("saved"); }
      catch (_) { status.textContent = t("failed"); }
      ready();
    });
    const ready = () => { write.disabled = !check.checked; write.title = check.checked ? "" : t("reviewFirst"); };
    status.setAttribute("role", "status");
    label.className = "flow-check";
    check.type = "checkbox";
    check.onchange = () => { status.textContent = ""; ready(); };
    label.append(check, node("span", t("reviewed")));
    box.append(node("h5", `${kind(action.action)} · ${action.id}`));
    table(box, { id: "targets", c, lines, head: ["signalName", "mz", "charge", "start", "end", "question"] });
    const targets = box.querySelector("details");
    if (targets) targets.open = true;
    box.append(label, write, status);
    ready();
    host.append(box);
  }

  U.reportViews.follow_up = (/** @type {HTMLElement} */ host, /** @type {any} */ payload, /** @type {any} */ c) => {
    const asked = (/** @type {any[]} */ qs) => qs.map(q => `${signal(c, q.row_uid)}: ${q.question}`).join("; ");
    const ms2 = payload.ranked.filter((/** @type {any} */ a) => a.targets);
    host.append(node("p", t("followNote")));
    table(host, { id: "ranked", c, lines: payload.ranked.map((/** @type {any} */ a) => ({ row: a.id, cells: [a.id, kind(a.action), a.stock, a.cost, asked(a.new_questions), a.remaining] })),
      head: ["action", "kind", "stock", "cost", "questions", "remaining"] });
    if (payload.rejected.length) table(host, { id: "notRanked", c, lines: payload.rejected.map((/** @type {any} */ r) => ({ row: r.id, cells: [r.id, why(r.reason)] })), head: ["action", "reasons"] });
    if (payload.uncovered.length) table(host, { id: "uncovered", c, lines: payload.uncovered.map((/** @type {any} */ q) => ({ row: q.row_uid, cells: [signal(c, q.row_uid), q.question] })), head: ["signalName", "question"] });
    if (ms2.length) host.append(node("p", t("oneList")));
    for (const a of ms2) review(host, payload, a, c);
  };
})();
