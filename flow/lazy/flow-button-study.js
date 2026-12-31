// @ts-check
// Several analyses of one study in one dialog of the Flow page: the tables of each analysis and a sample sheet give the joined values, what is missing and
// batch against group. The engine is `mzlab_feat::study`, the same bytes as `mzlab-cli study`. Docs: docs/agenti/study.md
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.study.${key}`, params);
  /** the member of the body that is the sample sheet, as `study::route` names it */
  const SHEET = "study/samples.csv";

  /** @param {string} text @param {string} type @param {string} accept */
  function picker(text, type, accept, many = false) {
    const label = node("label", text + " "), input = document.createElement("input");
    input.type = type;
    input.accept = accept;
    input.multiple = many;
    label.append(input);
    return { label, input };
  }

  /** @param {string[]} heads @param {string[][]} lines @param {string} title */
  function grid(title, heads, lines) {
    const box = node("div"), all = node("table"), top = node("thead"), head = node("tr"), rows = node("tbody");
    box.className = "flow-amounts";
    box.tabIndex = 0;
    box.setAttribute("role", "region");
    box.setAttribute("aria-label", title);
    for (const name of heads) { const th = node("th", name); th.scope = "col"; head.append(th); }
    for (const cells of lines) {
      const row = node("tr");
      cells.forEach((v, i) => { const cell = node(i ? "td" : "th", v); if (!i) cell.scope = "row"; row.append(cell); });
      rows.append(row);
    }
    top.append(head);
    all.append(node("caption", title), top, rows);
    box.append(all);
    return box;
  }

  /** What the join found: one line per table, then everything the user should look at. @param {any} doc a study/1 */
  function audit(doc) {
    const box = node("section"), warn = node("ul");
    box.append(grid(t("tables"), ["table", "features", "samples", "missing", "batch"].map(k => t("col." + k)), doc.tables.map((/** @type {any} */ x) => [x.name, String(x.features), String(x.samples), String(x.missing), t("confounding." + x.batch_group_confounding)])));
    const say = (/** @type {string} */ key, /** @type {any} */ params) => warn.append(node("li", t(key, params)));
    for (const x of doc.tables) {
      if (x.batch_group_confounding === "complete") say("warn.confounded", { table: x.name });
      if (x.columns_absent.length) say("warn.absent", { table: x.name, names: x.columns_absent.join(", ") });
      if (x.columns_not_used.length) say("warn.unused", { table: x.name, names: x.columns_not_used.join(", ") });
      if (x.mixed_units) say("warn.units", { table: x.name, n: x.mixed_units });
      if (x.unreadable) say("warn.unreadable", { table: x.name, n: x.unreadable });
    }
    for (const c of doc.conflicts) say("warn.conflict", { sample: c.sample_id, field: c.field });
    for (const ids of doc.near_ids) say("warn.near", { names: ids.join(", ") });
    if (doc.tables_absent.length) say("warn.tables", { names: doc.tables_absent.join(", ") });
    box.prepend(node("p", t("joined", { n: doc.samples, all: doc.samples_in_every_table })));
    if (warn.childElementCount) box.append(warn);
    return box;
  }

  U.study = () => {
    const d = document.createElement("dialog"), title = node("h2", t("title")), said = node("p"), result = node("div");
    d.id = "flow-study";
    d.setAttribute("aria-labelledby", "flow-study-title");
    title.id = "flow-study-title";
    said.setAttribute("role", "status");
    const tables = picker(t("files"), "file", ".csv,.tsv,.txt", true), sheet = picker(t("sheet"), "file", ".csv,.tsv,.txt");
    /** @type {[string, Uint8Array][]} */ let read = [];
    let asked = 0;
    const engine = async (/** @type {string} */ op, /** @type {[string, Uint8Array][]} */ files) =>
      (await U.package.ask({ op: "import", what: "study." + op, polarity: "", body: U.package.pack(files) })).info;
    const bytes = async (/** @type {File} */ f) => /** @type {[string, Uint8Array]} */ ([f.name, new Uint8Array(await f.arrayBuffer())]);
    const inputs = async () => /** @type {[string, Uint8Array][]} */ ([...read, [SHEET, (await bytes(/** @type {File} */ (sheet.input.files?.[0])))[1]]]);
    /** Run one job; only the answer to the last one asked is shown. @param {(turn: number) => Promise<void>} job */
    const work = async job => {
      const turn = ++asked;
      said.textContent = t("going");
      try { await job(turn); if (turn === asked) said.textContent = ""; }
      catch (error) { if (turn === asked) said.textContent = U.reason(error); }
    };
    const template = button(t("template"), () => work(async () => { U.save("samples.csv", await engine("sheet", read)); }));
    const run = button(t("run"), () => work(async turn => {
      const files = await inputs();
      const doc = JSON.parse(await engine("join", files));
      if (turn !== asked) return;
      const save = (/** @type {string} */ op, /** @type {string} */ name) => button(t("save." + op.replace(".", "_")), () => work(async () => { U.save(name, await engine(op, files)); }));
      const actions = node("div");
      actions.className = "flow-actions";
      actions.append(save("join.csv", "study-values.csv"), save("join", "study.json"));
      result.replaceChildren(audit(doc), actions);
    }));
    run.className = "primary";
    const ready = () => {
      asked++;
      said.textContent = "";
      result.replaceChildren();
      template.disabled = !read.length;
      run.disabled = !read.length || !sheet.input.files?.length;
    };
    // A new choice drops the old tables at once; only the read started last fills them, and a failed one leaves none.
    let choice = 0;
    tables.input.onchange = async () => {
      const mine = ++choice;
      read = [];
      ready();
      try { const got = await Promise.all([...tables.input.files || []].map(bytes)); if (mine === choice) { read = got; ready(); } }
      catch (error) { if (mine === choice) said.textContent = U.reason(error); }
    };
    sheet.input.onchange = ready;
    ready();
    const actions = node("div");
    actions.className = "flow-actions";
    actions.append(button(t("close"), () => d.close()), run);
    d.append(title, node("p", t("what")), tables.label, template, sheet.label, said, result, actions);
    d.addEventListener("close", () => d.remove());
    document.body.append(d);
    tables.input.autofocus = true;
    d.showModal();
  };
})();
