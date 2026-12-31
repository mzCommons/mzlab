// @ts-check
// "Compare values" of the Flow page: the run is repeated for every value the user gives to a parameter, and one table says what each value changed.
// The trials, their steps and the comparison come from the engine, so the files are the bytes of `mzlab-cli flow sweep`. Docs: docs/agenti/flow-sweep.md
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button, save } = U;
  const ui = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.sweep.${key}`, params);
  /** the kept run of each trial, `compare-1` the first, and the file beside its tables that has the comparison */
  const RUN = "compare-", FILE = "comparison.json", ONE = /^compare-\d+$/;
  /** as `--max-trials` of the command */
  const MOST = 100;
  /** the steps that make the table, which the lists offer first */
  const FIRST = ["features.detect", "features.mrm", "features.align", "features.gapfill"];
  const enc = new TextEncoder(), dec = new TextDecoder();
  let ids = 0;

  /** the parameters of the plans that take a value, by step: [name of the step, [["det.min_height", "Min height", hint]]] @param {any} F @param {any[]} known the registry @param {any[]} plans */
  function choices(F, known, plans) {
    const seen = new Set(), out = /** @type {[string, string, [string, string, string][]][]} */ ([]);
    for (const { plan } of plans) for (const inst of plan.steps) {
      const id = inst.step.split("@")[0], step = known.find(s => s.id === id);
      if (!step || seen.has(inst.id)) continue;
      seen.add(inst.id);
      const list = /** @type {[string, string, string][]} */ ([]);
      const many = (step.algorithms || []).length > 1;
      for (const [name, p] of F.declared(step, F.effective(inst, step).algorithm)) {
        if (["array", "object"].includes(p.type)) continue;
        const shown = p["x-label"] || p.title || name, unit = p["x-unit"] ? ` (${p["x-unit"]})` : "", yes = p.type === "boolean" ? ["true", "false"] : p.enum;
        list.push([inst.id + "." + name, shown.endsWith(unit) ? shown : shown + unit, yes ? yes.join(", ") : ""]);
      }
      if (many) list.push([inst.id + ".algorithm", "Algorithm", step.algorithms.filter((/** @type {any} */ a) => a.status !== "planned").map((/** @type {any} */ a) => a.id).join(", ")]);
      // what makes a peak comes first: the noise and the height
      const early = ["floor", "min_height"], at = (/** @type {string} */ key) => (early.indexOf(key.split(".")[1]) + 3) % 3;
      list.sort((a, b) => at(a[0]) - at(b[0]));
      if (list.length) out.push([id, F.nameOf(id)[0], list]);
    }
    const place = (/** @type {string} */ id) => (FIRST.indexOf(id) + FIRST.length + 1) % (FIRST.length + 1);
    return out.sort((a, b) => place(a[0]) - place(b[0]));
  }

  /** the settings: one line for each parameter, and what the trials cost @param {() => void} changed */
  function setup(changed) {
    const box = node("div"), lines = node("div"), more = button(ui("add"), () => { add().focus(); changed(); }), said = node("p"), how = node("label", ui("how") + " "), mode = document.createElement("select");
    /** @type {{ line: HTMLElement, param: HTMLSelectElement, values: HTMLInputElement }[]} */ const rows = [];
    let groups = /** @type {ReturnType<typeof choices>} */ ([]), names = new Map();
    box.className = "flow-sweep";
    lines.className = "flow-sweep-lines";
    mode.add(new Option(ui("grid"), ""));
    mode.add(new Option(ui("alone"), "1"));
    how.append(mode);
    said.setAttribute("role", "status");
    said.id = "flow-sweep-said";
    box.append(lines, more, how, said);
    box.oninput = (/** @type {Event} */ e) => e.stopPropagation();      // a change asks for the plans, once the values are whole
    const look = () => { how.hidden = rows.length < 2; for (const r of rows) r.line.querySelector("button")?.toggleAttribute("hidden", rows.length < 2); };
    /** @param {typeof rows[0]} r */
    const fill = r => {
      const was = r.param.dataset.want || r.param.value;
      r.param.replaceChildren(...groups.map(([, name, list]) => {
        const g = document.createElement("optgroup");
        g.label = name;
        g.append(...list.map(([id, text]) => new Option(text, id)));
        return g;
      }));
      const free = [...r.param.options].find(o => !rows.some(x => x !== r && x.param.value === o.value));
      r.param.value = names.has(was) ? was : free?.value || "";
      if (names.size) delete r.param.dataset.want;
      hint(r);
    };
    /** @param {typeof rows[0]} r */
    const hint = r => { r.values.placeholder = names.get(r.param.value)?.[2] || "1000, 2000, 5000:20000:5000"; };
    /** @param {string} [want] @param {string} [text] */
    function add(want = "", text = "") {
      const line = node("div"), param = document.createElement("select"), values = document.createElement("input"), n = ++ids;
      const r = { line, param, values }, name = node("label", ui("param")), of = node("label", ui("values"));
      param.id = "flow-sweep-param-" + n; values.id = "flow-sweep-values-" + n;
      name.htmlFor = param.id; of.htmlFor = values.id;
      param.dataset.want = want;
      values.value = text;
      values.autocomplete = "off"; values.spellcheck = false;
      values.title = ui("values.tip");
      values.setAttribute("aria-describedby", said.id);
      param.onchange = () => { hint(r); changed(); };
      values.onchange = changed;
      const away = button(ui("remove"), () => { rows.splice(rows.indexOf(r), 1); line.remove(); look(); rows[0].values.focus(); changed(); });
      line.append(name, param, of, values, away);
      rows.push(r);
      lines.append(line);
      fill(r); look();
      return param;
    }
    mode.onchange = changed;
    const vary = () => rows.filter(r => r.param.value && r.values.value.trim()).map(r => r.param.value + "=" + r.values.value.trim());
    add();
    return {
      box, vary,
      one: () => !how.hidden && !!mode.value,
      /** @param {string} text @param {boolean} [bad] */
      say(text, bad = false) { said.textContent = text; for (const r of rows) r.values.setAttribute("aria-invalid", String(bad && !!r.values.value)); },
      /** @param {any} F @param {any[]} known @param {any[]} plans */
      show(F, known, plans) {
        groups = choices(F, known, plans);
        names = new Map(groups.flatMap(([, step, list]) => list.map(x => [x[0], [step, x[1], x[2]]])));
        rows.forEach(fill);
      },
      name: (/** @type {string} */ id) => names.get(id)?.[1] || id,
      keep: () => ({ rows: rows.filter(r => r.values.value).map(r => [r.param.value, r.values.value]), one: mode.value }),
      /** @param {any} was */
      restore(was) {
        for (const r of rows.splice(0)) r.line.remove();
        for (const [id, text] of was.rows) add(id, text);
        if (!rows.length) add();
        mode.value = was.one;
      },
      reset() { this.restore({ rows: [], one: "" }); },
    };
  }

  /** The plans of every trial, checked before the first one starts. @param {any} F @param {any} request @param {string} steps the registry @param {string[]} vary @param {boolean} one */
  async function planned(F, request, steps, vary, one) {
    const trials = await F.planWasm.trials(vary.join("\n"), one, MOST), out = [], all = [], units = /** @type {Record<string, boolean>} */ ({});
    for (const { id, sets } of trials) {
      const q = { ...request, sets: [...request.sets, ...sets] }, batch = await F.planWasm.batch(q.files, { ...q, steps }), plans = [];
      try {
        const doc = JSON.parse(batch.document(0, 0, "")), wrong = doc.groups.find((/** @type {any} */ g) => g.state === "invalid");
        if (wrong) throw Object.assign(Error(wrong.problem?.error_key || "err.flow.run"), { key: wrong.problem?.error_key, params: wrong.problem?.params });
        for (let k = 0; k < batch.groups(); k++) {
          const g = JSON.parse(batch.group(k));
          plans.push(g); all.push([g.id, g.plan]); units[g.id] = g.unit;
        }
        out.push({ id, sets, request: q, plans, doc });
      } finally { batch.free(); }
    }
    return { vary, one, trials: out, units, steps: await F.planWasm.work(all, steps) };
  }

  /** the block of the settings @param {any} F @param {any[]} known @param {() => void} changed */
  U.sweep = (F, known, changed) => {
    const form = setup(changed), steps = JSON.stringify(known);
    let own = false;
    return {
      box: form.box, keep: form.keep, restore: form.restore, reset: () => form.reset(),
      on: () => !own && form.vary().length > 0,
      /** What Start runs, null without values. It throws when a value cannot run. @param {any} request @param {any[]} plans @param {boolean} canvas a plan of the canvas is in use: its values are its own */
      async check(request, plans, canvas) {
        own = canvas;
        form.box.classList.toggle("off", canvas);
        for (const el of form.box.querySelectorAll("select,input,button")) el.disabled = canvas;
        form.show(F, known, plans);
        if (canvas) { form.say(ui("canvas")); return null; }
        const vary = form.vary();
        if (!vary.length) { form.say(""); return null; }
        try {
          const made = await planned(F, request, steps, vary, form.one()), [all, different] = made.steps;
          form.say(ui(made.trials.length === 1 ? "count.one" : "count", { n: made.trials.length, all, different }));
          return { ...made, name: form.name };
        } catch (error) { form.say(U.reason(error), true); throw error; }
      },
    };
  };

  /** the values of a trial in words @param {string[]} sets @param {(id: string) => string} name */
  const words = (sets, name) => sets.map(s => { const at = s.indexOf("="); return name(s.slice(0, at)) + " " + s.slice(at + 1); }).join(", ") || ui("base");

  /** The rows of each table of a trial, as the comparison reads them, or the key of the error in their place. @param {any} F @param {any} doc flowbatch/1 @param {any[]} plans */
  async function points(F, doc, plans) {
    const out = /** @type {Record<string, any>} */ ({}), text = (/** @type {string} */ path) => F.batch.read(path).then((/** @type {Uint8Array} */ b) => b, () => null);
    for (const g of doc.groups) {
      if (!g.table || !["complete", "partial"].includes(g.state)) continue;
      try {
        const members = /** @type {[string, Uint8Array][]} */ ([["table.mzfeat", (await F.batch.read(await U.tableOf(F, g, plans.find(p => p.id === g.group)))).slice()], ["request.json", enc.encode('{"format":"points"}')]]);
        for (const [name, path] of [["samples.json", g.group + "/samples.json"], ["parent.json", g.group + "/parent.json"]]) { const b = await text(path); if (b) members.push([name, b]); }
        const prov = await text(g.run + "/prov.json");
        const made = prov ? Object.values(JSON.parse(dec.decode(prov)).entity || {}).map((/** @type {any} */ e) => String(e.label || "")) : [];
        for (const name of new Set(made)) if (/^[^/]+\.json$/.test(name) && !["samples.json", "parent.json", "request.json"].includes(name)) { const b = await text(g.run + "/" + name); if (b) members.push([name, b]); }
        out[g.group] = JSON.parse(dec.decode((await U.package.ask({ op: "results", body: U.package.pack(members) })).bytes));
      } catch (error) { console.error("Flow comparison:", error); out[g.group] = String(/** @type {any} */ (error)?.key || "err.flow.run"); }
    }
    return out;
  }

  /** the comparison of before: a new one, or a plain run, takes its place @param {any} F */
  async function clear(F) { for (const { run } of await F.batch.runs()) if (ONE.test(run)) await F.batch.forget(run); }
  U.sweep.clear = clear;

  /** Runs the trials one after the other; a step two of them share is computed once. After Cancel the comparison has the trials that ended.
   * @param {any} guide @param {any} F @param {any} choice what the settings gave */
  U.sweep.run = async (guide, F, choice) => {
    await G.TPLAZY.load("flow-button-package.js");
    const { vary, one, trials, units, steps, name } = choice.sweep, done = [], labels = [];
    let stopped = false, wait = /** @type {any} */ (null);
    await clear(F);
    try {
      for (const [k, trial] of trials.entries()) {
        const label = words(trial.sets, name);
        labels.push(label);
        // a trial that was not reached has the state the command gives it
        if (stopped) { done.push({ doc: { ...trial.doc, code: 9, groups: trial.doc.groups.map((/** @type {any} */ g) => ({ ...g, state: "stopped" })) }, tables: {} }); continue; }
        const had = wait?.next();
        wait = U.wait.show(guide, F, { ...choice, request: trial.request, plans: trial.plans, label: ui("now", { k: k + 1, n: trials.length, values: label }), quiet: k && !had }, () => { stopped = true; F.batch.cancel(); });
        const { doc } = await F.batch.start(trial.request, { onEvent: wait.event, onStage: wait.stage, run: RUN + (k + 1), label });
        F.batch.use(RUN + (k + 1));
        done.push({ doc, tables: await points(F, doc, trial.plans) });
      }
      const body = { vary, one_at_a_time: one, max: MOST, steps, units, trials: done };
      const files = Object.fromEntries([...U.package.unpack((await U.package.ask({ op: "sweep", body: enc.encode(JSON.stringify(body)) })).bytes)].map(([path, b]) => [path, dec.decode(b)]));
      const made = { files, labels, names: Object.fromEntries(vary.map((/** @type {string} */ v) => { const id = v.slice(0, v.indexOf("=")); return [id, name(id)]; })) };
      F.batch.use(RUN + 1);
      await F.batch.keep(FILE, JSON.stringify(made));
      return { made, wait, stopped };
    } catch (error) { wait?.end(guide.host, ""); throw error; }
    finally { F.batch.use(""); }
  };

  /** The last comparison, null when there is none or it did not end. @param {any} F */
  U.sweep.last = async F => {
    try {
      F.batch.use(RUN + 1);
      return JSON.parse(dec.decode(await F.batch.read(FILE)));
    } catch (_) { return null; } finally { F.batch.use(""); }
  };

  /** @param {any} doc flowsweep/1 @param {any} group @param {any} made @param {(k: number, from: HTMLElement) => void} open */
  function table(doc, group, made, open) {
    const box = node("div"), all = node("table"), top = node("thead"), head = node("tr"), rows = node("tbody"), title = node("caption");
    const mine = doc.trials.map((/** @type {any} */ x) => x.groups.find((/** @type {any} */ g) => g.group === group.group) || {}), products = group.products.total > 0, noted = mine.some((/** @type {any} */ g) => g.error_key || g.same_as || g.state !== "complete");
    const { total, in_all, in_one } = group.features;
    title.textContent = ui("features", { total, all: in_all, one: in_one }) + (products ? " " + ui("products", { total: group.products.total, all: group.products.in_all, one: group.products.in_one }) : "");
    box.className = "flow-amounts flow-sweep-table";
    box.tabIndex = 0;
    box.setAttribute("role", "region");
    box.setAttribute("aria-label", ui("title"));
    const numbers = /** @type {[string, string][]} */ ([["features", "col.features"], ["only_here", "col.only"], ...(products ? [["products", "col.products"], ["products_only_here", "col.products.only"]] : []), ["named", "col.named"], ["ms2", "col.ms2"]]);
    for (const [text, tip, kind] of [...doc.vary.map((/** @type {any} */ v) => [made.names[v.param] || v.param, v.param]), [ui("open"), ""], ...numbers.map(([, key]) => [ui(key), ui(key + ".tip"), "num"]), ...(noted ? [[ui("col.note"), ""]] : [])]) {
      const th = node("th", text);
      th.scope = "col";
      if (tip) th.title = tip;
      if (kind) th.className = kind;
      head.append(th);
    }
    doc.trials.forEach((/** @type {any} */ trial, /** @type {number} */ k) => {
      const row = node("tr"), g = mine[k], twin = g.same_as && doc.trials.findIndex((/** @type {any} */ x) => x.trial === g.same_as);
      doc.vary.forEach((/** @type {any} */ v, /** @type {number} */ i) => {
        const cell = node(i ? "td" : "th", trial.values[v.param] ?? ui("auto"));
        if (!i) cell.scope = "row";
        row.append(cell);
      });
      const go = button(ui("open"), () => open(k, go)), last = node("td");
      go.setAttribute("aria-label", ui("open.one", { values: made.labels[k] }));
      go.disabled = g.features === undefined;
      last.append(go);
      row.append(last);
      for (const [key] of numbers) row.append(Object.assign(node("td", g[key] ?? ""), { className: "num" }));
      const why = g.error_key ? U.reason({ key: g.error_key }) : g.state === "complete" ? twin >= 0 && g.same_as ? ui("same", { values: Object.values(doc.trials[twin].values).join(", ") || made.labels[twin] }) : "" : U.words.state(g.state);
      if (noted) row.append(node("td", why));
      rows.append(row);
    });
    top.append(head);
    all.append(title, top, rows);
    box.append(all);
    return box;
  }

  /** The comparison, and the results of one trial in its place when the user opens it. @param {HTMLElement} host @param {any} made @param {any} F */
  U.sweep.results = async (host, made, F) => {
    await G.TPLAZY.load("flow-button-package.js");
    const doc = JSON.parse(made.files["sweep.json"]), box = node("section"), one = node("section"), saves = node("div");
    one.hidden = true;
    saves.className = "flow-actions";
    /** @param {number} k @param {HTMLElement} from */
    async function open(k, from) {
      const back = button(ui("back"), () => { F.batch.use(""); one.replaceChildren(); one.hidden = true; box.hidden = false; from.focus(); }), body = node("div", I18N.t("flow.package.opening"));
      one.replaceChildren(back, node("h3", made.labels[k]), body);
      box.hidden = true; one.hidden = false;
      back.focus();
      try {
        F.batch.use(RUN + (k + 1));
        const { result, plans } = await U.package.last(F);
        if (!body.isConnected) return;
        body.replaceChildren();
        await U.results(body, result, F, plans);
      } catch (error) { body.replaceChildren(node("p", U.reason(error))); }
    }
    for (const g of doc.groups) {
      if (doc.groups.length > 1) box.append(node("h3", I18N.t("flow.group", { n: g.group.replace(/^g(?=\d+$)/, "") })));
      box.append(table(doc, g, made, open));
    }
    for (const path of Object.keys(made.files).sort((a, b) => Number(a === "sweep.json") - Number(b === "sweep.json"))) {
      const flat = path.replace("/", "-");
      saves.append(button(ui("save", { name: flat }), () => save(flat, made.files[path])));
    }
    box.append(saves);
    host.append(box, one);
  };
})();
