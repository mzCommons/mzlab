// @ts-check
// Lipid amounts by class in the import window of the Flow page: the table of another program and a CSV of internal standards give `lipid-amounts/1`, computed by the
// engine (crates/mzlab-feat/src/import/lipid_amounts.rs), the same bytes as `mzlab-cli quant lipids`. Docs: docs/agenti/flow-package.md
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.lipids.${key}`, params);
  /** the member of the body that is the standards file, as `flow::route` names it */
  const STANDARDS = "lipids/standards.csv";
  const shown = (/** @type {number} */ v) => String(Number(v.toPrecision(4)));
  let made = 0;

  /** One line per class: what kind of result it is, its unit, the total of each sample. @param {any} doc a lipid-amounts/1 */
  function table(doc) {
    const box = node("div"), all = node("table"), head = node("tr"), rows = node("tbody"), top = node("thead"), caption = node("caption", t("totals"));
    caption.id = "flow-lipids-" + ++made;
    box.className = "flow-amounts";
    box.tabIndex = 0;
    box.setAttribute("role", "region");
    box.setAttribute("aria-labelledby", caption.id);
    for (const name of [t("class"), t("result"), t("unit"), ...doc.samples]) {
      const cell = node("th", name);
      cell.scope = "col";
      head.append(cell);
    }
    for (const c of doc.classes) {
      const row = node("tr"), name = node("th", c.class), kind = node("td", t(c.result));
      name.scope = "row";
      if (c.result === "relative") kind.append(node("small", t("why." + c.why)));
      row.append(name, kind, node("td", c.unit === "area" ? t("area") : c.unit === "ratio to the standard" ? t("ratio") : c.unit));
      for (const { value } of c.totals) row.append(node("td", value == null ? "–" : shown(value)));
      rows.append(row);
    }
    top.append(head);
    all.append(caption, top, rows);
    box.append(all);
    return box;
  }
  /** The signals with a lipid name that are in no sum. @param {any[]} left */
  function excluded(left) {
    const more = node("details"), all = node("ul");
    more.append(node("summary", t("excluded", { n: left.length })), all);
    all.append(...left.map(e => node("li", t("left", { id: e.id, name: e.name, reason: t("reason." + e.reason) }))));
    return more;
  }

  /** The section under the report. @param {[string, Uint8Array][]} files @param {() => string} polarity @param {string} stem the name of the saved CSV */
  function section(files, polarity, stem) {
    const box = node("section"), label = node("label", t("standards") + " "), input = document.createElement("input"), hint = node("p", t("columns")), said = node("p"), result = node("div");
    input.type = "file";
    input.accept = ".csv,.tsv,.txt";
    hint.id = "flow-lipids-" + ++made;
    input.setAttribute("aria-describedby", hint.id);
    said.setAttribute("role", "status");
    let asked = 0;
    input.onchange = async () => {
      const file = input.files?.[0], turn = ++asked;
      result.replaceChildren();
      if (!file) { said.textContent = ""; return; }
      said.textContent = t("going");
      try {
        const body = U.package.pack([...files, [STANDARDS, new Uint8Array(await file.arrayBuffer())]]), mode = polarity();
        const engine = async (/** @type {string} */ what) => (await U.package.ask({ op: "import", what, polarity: mode, body: body.slice() })).info;
        const doc = JSON.parse(await engine("lipids"));
        if (turn !== asked) return;
        said.textContent = t("tried");
        result.append(...doc.warnings.map((/** @type {string} */ key) => node("p", I18N.t(key))));
        if (!doc.classes.length) return;
        const save = button(t("save"), async () => {
          try { U.save(stem + ".lipid-amounts.csv", await engine("lipids.csv")); } catch (error) { said.textContent = U.reason(error); }
        });
        result.append(table(doc), save);
        if (doc.excluded.length) result.append(excluded(doc.excluded));
      } catch (error) { if (turn === asked) said.textContent = U.reason(error); }
    };
    label.append(input);
    box.append(node("h3", t("title")), label, hint, said, result);
    return box;
  }
  U.lipids = { section };
})();
