// @ts-check
// The bar above the table of the results: the filters and the download. Which rows a filter keeps and the bytes of the CSV and of the workbook are the engine's
// (`flow-results/1`, the package module; `flow results` on the command line): here only the fields, the count and the saving.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button, save } = U, enc = new TextEncoder();
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.find.${key}`, params);

  /** @param {string} label @param {HTMLElement[]} fields */
  function set(label, ...fields) {
    const box = node("span"), name = node("span", label);
    box.className = "flow-field";
    box.append(name, ...fields);
    return box;
  }
  /** @param {string} label @param {string} [type] */
  function input(label, type = "number") {
    const el = document.createElement("input");
    el.type = type;
    if (type === "number") el.step = "any";
    el.setAttribute("aria-label", label);
    return el;
  }
  /** @param {string} label @param {[string, string][]} options value and words */
  function choice(label, options) {
    const el = document.createElement("select");
    el.setAttribute("aria-label", label);
    for (const [value, text] of options) el.append(Object.assign(node("option", text), { value }));
    return el;
  }

  /** The fields of the filters; `filter()` is what the engine reads, a field left empty is not in it. @param {() => void} changed */
  function form(changed) {
    const fields = node("form");
    fields.setAttribute("aria-label", t("title"));
    fields.onsubmit = e => e.preventDefault();
    const text = input(t("text"), "text"), mz = [input(t("mzFrom")), input(t("mzTo"))], rt = [input(t("rtFrom")), input(t("rtTo"))], area = input(t("area"));
    text.placeholder = t("text");
    text.enterKeyHint = "search";
    const ms2 = choice(t("ms2"), [["", t("any")], ["true", t("ms2With")], ["false", t("ms2Without")]]);
    const course = choice(t("course"), [["", t("any")], ["rises", t("courseRises")], ["rises then falls", t("courseBoth")], ["falls", t("courseFalls")], ["steady", t("courseSteady")]]);
    fields.append(text, set("m/z", mz[0], node("span", "–"), mz[1]), set(t("rt"), rt[0], node("span", "–"), rt[1]), set(t("area"), area), set(t("ms2"), ms2), set(t("course"), course));
    function filter() {
      const out = /** @type {Record<string, any>} */ ({});
      for (const [key, el] of /** @type {[string, HTMLInputElement][]} */ ([["mz_min", mz[0]], ["mz_max", mz[1]], ["rt_min", rt[0]], ["rt_max", rt[1]], ["area_min", area]])) if (Number.isFinite(el.valueAsNumber)) out[key] = el.valueAsNumber;
      if (text.value.trim()) out.text = text.value.trim();
      if (ms2.value) out.ms2 = ms2.value === "true";
      if (course.value) out.course = course.value;
      return out;
    }
    const clear = button(t("clear"), () => { fields.reset(); changed(); text.focus(); });
    return { fields, filter, clear };
  }

  /** The menu that saves the table. `write(format, shownOnly)` asks the engine and saves; `say(shown, total)` words the choice of rows.
   * @param {string} name @param {(format: string, shownOnly: boolean) => Promise<void>} write @param {HTMLElement} said where an error is said */
  function menu(name, write, said) {
    const box = node("details"), inside = node("div"), scope = node("fieldset"), one = document.createElement("input"), all = document.createElement("input"), oneText = node("span"), allText = node("span");
    box.className = "flow-download";
    box.append(node("summary", t("download")), inside);
    scope.append(node("legend", t("rows")));
    for (const [radio, words] of /** @type {[HTMLInputElement, HTMLElement][]} */ ([[one, oneText], [all, allText]])) {
      radio.type = "radio";
      radio.name = "flow-scope-" + name;
      const label = node("label");
      label.append(radio, words);
      scope.append(label);
    }
    one.checked = true;
    inside.append(scope);
    for (const [format, key] of [["csv", "csv"], ["xlsx", "excel"]]) {
      const press = button(t(key), async () => {
        press.disabled = true;
        said.textContent = "";
        try {
          await write(format, !scope.hidden && one.checked);
          box.open = false;
        } catch (error) { said.textContent = U.reason(error); }
        press.disabled = false;
      });
      inside.append(press);
    }
    const say = (/** @type {number} */ shown, /** @type {number} */ total) => {
      scope.hidden = shown === total;
      oneText.textContent = t("rowsShown", { n: shown });
      allText.textContent = t("rowsAll", { n: total });
    };
    return { box, say };
  }

  /** One job of the engine on the table and the files of the run. @param {any} group @param {any} source @param {any} request */
  async function ask(group, source, request) {
    await G.TPLAZY.load("flow-button-package.js");
    const files = (group?.files || []).filter((/** @type {any} */ f) => /\.json$/.test(f.name) && !["samples.json", "parent.json", "request.json"].includes(f.name));
    const members = [["table.mzfeat", (await source.table()).slice()], ["samples.json", enc.encode(source.samples || "")], ...(source.parent ? [["parent.json", enc.encode(source.parent)]] : []),
      ["request.json", enc.encode(JSON.stringify(request))], ...files.map((/** @type {any} */ f) => [f.name, enc.encode(f.text)])];
    return (await U.package.ask({ op: "results", body: U.package.pack(members) })).bytes;
  }

  /** The bar of one group; `source` gives the files of the run to the engine. Null for a result saved before the tables were kept: it has rows and
   * no table, so there is nothing to filter or download. @param {any} group
   * @param {{ table: () => Promise<Uint8Array>, samples: string, parent: string, prefix: () => string, leftOut: () => boolean }} source */
  function bar(group, source) {
    if (group?.attrib && !group.table) return null;
    const box = node("div"), count = node("span"), said = node("span");
    box.className = "flow-find";
    count.setAttribute("role", "status");
    said.setAttribute("role", "alert");

    /** @type {Set<number> | null} null: no filter */
    let kept = null;
    /** the rows of the tab and, of them, those on screen */
    let tab = /** @type {any[]} */ ([]), shown = /** @type {any[]} */ ([]), total = 0, generation = 0, timer = 0;
    let redraw = () => {};
    const { fields, filter, clear } = form(changed);
    const download = menu(group?.group, async (format, shownOnly) => {
      const rows = shownOnly ? { ids: shown.map(r => r.id) } : {};
      save(source.prefix() + "-results." + format, await ask(group, source, { format, left_out: source.leftOut(), ...rows }));
    }, said);
    box.append(fields, count, clear, download.box, said);

    function say() {
      count.textContent = kept ? t("count", { n: shown.length, all: tab.length }) : "";
      clear.hidden = !Object.keys(filter()).length;
      download.say(shown.length, total);
    }
    async function changed() {
      const run = ++generation, wanted = filter();
      said.textContent = "";
      clearTimeout(timer);
      if (!Object.keys(wanted).length) { kept = null; redraw(); return; }
      try {
        const answer = JSON.parse(new TextDecoder().decode(await ask(group, source, { format: "ids", left_out: true, filter: wanted })));
        if (run !== generation) return;
        kept = new Set(answer.ids);
        redraw();
      } catch (error) { if (run === generation) said.textContent = U.reason(error); }
    }
    fields.oninput = () => { clearTimeout(timer); timer = window.setTimeout(changed, 250); clear.hidden = !Object.keys(filter()).length; };

    return {
      box,
      /** The rows of a tab that pass the filters. @param {any[]} rows of the tab @param {number} every rows of the table
       * @param {() => void} again draws the tab after a filter changed @returns {any[]} */
      keep(rows, every, again) {
        redraw = again;
        tab = rows;
        total = every;
        shown = kept ? rows.filter(r => kept?.has(r.id)) : rows;
        say();
        return shown;
      },
    };
  }
  U.find = { bar };
})();
