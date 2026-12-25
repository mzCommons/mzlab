// @ts-check
// The parameters of a finished run as a table, and its methods as a workbook (`flow report --sheet`). The engine makes both from the record of the run (`methods-sheets/1`):
// the page only draws the first sheet and saves the file. Loaded with the first result; the engine starts when Export opens.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button, save } = U, enc = new TextEncoder();
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.methods.${key}`, params);
  /** the words of the engine for where a value comes from @type {Record<string, string>} */
  const SOURCES = { "changed by you": "you", "set by the plan": "plan", "estimated from the data": "estimated", default: "default", "not the default": "other", "no default": "none" };

  /** The table with the products of a run: the one its first `tp.link` left, in the saved result or in the folder of the run. @param {any} F @param {any} group @param {string} run its folder @returns {Promise<Uint8Array | null | undefined>} */
  async function products(F, group, run) {
    const linked = JSON.parse(group.record.run_report).steps.find((/** @type {any} */ s) => String(s.step).split("@")[0] === "tp.link");
    if (!linked) return null;
    const name = linked.instance + ".mzfeat";
    return group.bytes ? (await U.package.members(group.bytes)).files.get("tables/" + name)?.slice() : F.batch.read(run + "/" + name).catch(() => null);
  }

  /** The workbook (`sheet`) or its sheets on the methods (`tables`), from the engine: `{ bytes }` or `{ text }`.
   * @param {"sheet" | "tables"} op @param {any[]} steps the step/1 descriptors @param {any} group @param {Uint8Array | null} [table] with the products of the run @returns {Promise<any>} */
  async function ask(op, steps, group, table) {
    const run = enc.encode(group.record.run_report), samples = enc.encode(group.samples || "");
    const body = U.package.pack([["report.json", run], ...(samples.length ? [["samples.json", samples]] : []), ...(table ? [["table.mzfeat", table]] : [])]);
    return U.package.ask({ op, body, run, samples, table, registry: enc.encode(JSON.stringify(steps)) });
  }

  /** a value of the sheet in words: a range as two numbers, a list with commas, a proof by what it was measured on @param {any} v */
  function word(v) {
    if (typeof v === "number") return Number.isInteger(v) && Math.abs(v) >= 1e4 ? v.toLocaleString("en") : String(v);
    if (typeof v !== "string" || !/^[[{]/.test(v)) return v == null ? "—" : v === "" ? "“”" : String(v);
    try { const x = JSON.parse(v); return Array.isArray(x) ? x.length === 2 && x.every(n => typeof n === "number") ? x.join(" – ") : x.join(", ") : x.basis || v; } catch { return v; }
  }

  /** The first sheet as a table: a line for each step, then its parameters. @param {any} F @param {Map<string, any>} byId @param {any[][]} sheet with its header @param {string} label */
  function table(F, byId, sheet, label) {
    const [head, ...body] = sheet, at = (/** @type {string} */ name) => head.indexOf(name), [STEP, INSTANCE, ALGORITHM, NAME, FILE, VALUE, UNIT, DEFAULT, SOURCE, EVIDENCE] = ["step", "instance", "algorithm", "parameter", "file", "value", "unit", "default", "source", "evidence"].map(at);
    const box = node("div"), filters = node("div"), view = node("div");
    view.className = "flow-methods";
    view.tabIndex = 0;
    view.setAttribute("role", "region");
    view.setAttribute("aria-label", label);
    /** the parameter as its form calls it @param {any[]} r */
    const title = r => {
      const step = byId.get(r[STEP]), own = step?.params?.properties?.[r[NAME]] || step?.algorithms?.find((/** @type {any} */ a) => a.id === String(r[ALGORITHM]).split("@")[0])?.params?.properties?.[r[NAME]];
      return own?.["x-label"] || own?.title || r[NAME];
    };
    /** @param {any[][]} rows */
    const draw = rows => {
      const grid = document.createElement("table"), top = grid.createTHead().insertRow(), list = grid.createTBody(), names = ["parameter", "value", "standard", "source"];
      for (const name of names) {
        const th = node("th", t(name));
        th.scope = "col";
        top.append(th);
      }
      let last = "";
      for (const r of rows) {
        if (r[INSTANCE] !== last) {
          const th = node("th", F.nameOf(r[STEP])[0]);
          th.scope = "rowgroup";
          th.colSpan = names.length;
          list.insertRow().append(th);
          last = r[INSTANCE];
        }
        const tr = list.insertRow(), name = title(r), unit = r[UNIT] && !name.endsWith(`(${r[UNIT]})`) ? " " + r[UNIT] : "", source = SOURCES[r[SOURCE]], from = node("td", source ? t("from." + source) : r[SOURCE] || "—");
        tr.dataset.source = source || "";
        if (r[EVIDENCE]) from.append(node("small", word(r[EVIDENCE])));
        const first = node("td", name), shown = (/** @type {any} */ v) => node("td", F.wordOf(r[NAME], word(v)) + (v == null ? "" : unit));
        if (r[FILE]) first.append(node("small", r[FILE]));
        tr.append(first, shown(r[VALUE]), shown(r[DEFAULT]), from);
      }
      view.replaceChildren(grid);
    };
    for (const [key, rows] of /** @type {[string, any[][]][]} */ (["all", "you", "plan", "estimated"].map(k => [k, k === "all" ? body : body.filter(r => SOURCES[r[SOURCE]] === k)]))) {
      const b = button(t(key, { n: rows.length }), () => {
        for (const el of filters.children) el.setAttribute("aria-pressed", String(el === b));
        draw(rows);
      });
      b.disabled = !rows.length;
      b.setAttribute("aria-pressed", String(key === "all"));
      filters.append(b);
    }
    draw(body);
    box.append(filters, view);
    return box;
  }

  /** The parameters of one group in the Export panel, and its workbook in the list of the files. @param {HTMLElement} host @param {HTMLElement} list of the files to save @param {any} F @param {any} group @param {{ label: string, name: string, run: string }} o `label`: the name of the group when the run has more; `run`: its folder
   * @returns {() => Promise<void>} draws the table: called when the panel opens */
  function mount(host, list, F, group, o) {
    const box = node("section"), said = node("p"), press = node("span"), told = node("span"), title = t("title") + (o.label ? ": " + o.label : ""), has = !!group?.record?.run_report;
    for (const line of [said, told]) line.setAttribute("role", "status");
    /** @param {HTMLElement} said where it says how it goes @param {(steps: any[]) => Promise<void>} job */
    const work = async (said, job) => {
      said.textContent = t("working");
      try {
        await job(F.registry((await G.QTOOLS.flowBoot(G.QTOOLS.ctx)).lists).steps);
        said.textContent = "";
      } catch (error) { said.textContent = U.reason(error); }
    };
    const file = button(t("save"), async () => {
      file.disabled = true;
      await work(told, async steps => {
        await G.TPLAZY.load("flow-button-package.js");
        save(o.name, (await ask("sheet", steps, group, await products(F, group, o.run))).bytes);
      });
      file.disabled = false;
    });
    file.disabled = !has;
    if (!has) file.title = I18N.t("flow.methods.no.record");
    press.append(file, told);
    list.append(U.saves.line(press, I18N.t("flow.methods.save.tip")));
    const head = node("h3", title);
    head.setAttribute("aria-level", "2"); // The title of the page above it is level 1.
    box.append(head, said);
    host.append(box);
    return async () => {
      if (!has) return;
      await work(said, async steps => {
        await G.TPLAZY.load("flow-button-package.js");
        const { sheets } = JSON.parse((await ask("tables", steps, group)).text), [sheet] = sheets;
        box.append(sheet.rows.length > 1 ? table(F, new Map(steps.map(s => [s.id, s])), sheet.rows, title) : node("p", t("empty")));
      });
    };
  }
  U.methods = { mount };
})();
