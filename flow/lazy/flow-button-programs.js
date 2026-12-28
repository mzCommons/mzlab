// @ts-check
// SIRIUS and GNPS2 in the Identify step of the results: the files for them, and their results back on the rows by row ID (`table_attrib` op `return`, a `candidates/1`).
// What they say stands beside the row. It changes no name, level or decision of the table.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button, save } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.programs.${key}`, params);
  /** @type {Record<string, string>} */
  const PROGRAMS = { sirius: "SIRIUS", gnps2: "GNPS2" };
  /** @type {Record<string, string>} */
  const KINDS = { csi_fingerid: "flow.programs.predicted", sirius_formula: "flow.programs.formula", sirius_similarity: "flow.programs.library", cosine: "flow.programs.library", modified_cosine: "flow.programs.analogue" };
  /** @param {any} hit */
  const nameOf = hit => hit.name || hit.formula || hit.inchikey || "—";

  /** The hits and the compound classes of each row. @param {string} text a candidates/1 @returns {Map<string, { hits: any[], classes: any[] }>} */
  function index(text) {
    const doc = JSON.parse(text), rows = new Map();
    const at = (/** @type {string} */ id) => rows.get(id) || rows.set(id, { hits: [], classes: [] }).get(id);
    for (const hit of doc.hits) at(hit.query).hits.push(hit);
    for (const c of doc.classes) at(c.query).classes.push(...c.classes.filter((/** @type {any} */ v) => v.name));
    return rows;
  }
  /** One line under the signal: the first name of each program, a library spectrum before a prediction. @param {{ hits: any[] }} row */
  function line(row) {
    const said = Object.entries(PROGRAMS).map(([id, title]) => {
      const mine = row.hits.filter(h => h.program === id), best = mine.find(h => h.source !== "insilico") || mine[0];
      return best && title + ": " + nameOf(best);
    }).filter(Boolean);
    return said.length ? node("small", said.join(", ")) : null;
  }
  /** @param {HTMLElement} cell @param {{ hits: any[], classes: any[] }} row */
  function detail(cell, row) {
    cell.append(node("div", t("title")));
    const list = node("ul");
    for (const h of row.hits) {
      const item = node("li"), kind = KINDS[h.algorithm] && I18N.t(KINDS[h.algorithm], { d: Number(h.precursor_delta).toFixed(4) });
      const facts = [PROGRAMS[h.program], kind, I18N.t("flow.start.score") + (h.score ?? "—"), h.shared != null && t("shared", { n: h.shared }), h.name && h.formula];
      item.append(node("strong", nameOf(h)), document.createTextNode(": " + facts.filter(Boolean).join(", ")));
      list.append(item);
    }
    if (row.classes.length) list.append(node("li", t("classes") + row.classes.map(c => c.name + (c.probability == null ? "" : " (" + c.probability.toFixed(2) + ")")).join(" › ")));
    cell.append(list);
  }

  /** The indexes of the files of the table, in its order, and the names of those that are not open. @param {any} F @param {string[]} files */
  async function indexes(F, files) {
    const { files: all } = await F.batch.tables(), paths = [], away = [], stem = (/** @type {string} */ n) => n.replace(/\.[^.]+$/, "");
    for (const name of files) {
      const own = F.inData(name), idx = all.find((/** @type {any} */ f) => f.name === own + ".mzidx") || all.find((/** @type {any} */ f) => f.name === stem(name) + ".mzidx");
      if (idx) paths.push(idx.path); else away.push(name);
    }
    return { paths, away };
  }
  /** What waits for a file to open in Data, by the element it will change. @type {Map<Element, () => void>} */ const waiting = new Map();
  let settle = 0;
  addEventListener("mzlab-index", () => {
    if (!waiting.size) return;
    clearTimeout(settle);
    settle = window.setTimeout(() => {
      const all = [...waiting];
      waiting.clear();
      for (const [place, again] of all) if (place.isConnected) again();
    }, 300);
  });
  /** Once, when the files that are opening have settled and `place` is still on the page. @param {Element} place @param {() => void} again */
  const whenOpened = (place, again) => { waiting.set(place, again); };
  const hex = async (/** @type {Uint8Array} */ b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", /** @type {any} */ (b)))].map(x => x.toString(16).padStart(2, "0")).join("");

  /** What a file made from the scans needs: the indexes of the table's files and their polarity. A raw file that is not open stops the work, by its name. @param {any} F @param {string[]} files
   * @param {number} [used] the polarity of the plan, for files that declare none */
  async function raw(F, files, used) {
    const { paths, away } = await indexes(F, files), [facts] = (await F.batch.fromData(files)).files;      // the files of a group have one polarity
    if (!facts) away.push(...files);
    if (away.length) throw new Error(t("away", { files: [...new Set(away)].join(", ") }));
    return { paths, pol: facts.polarity[0] ?? used ?? 1 };
  }
  /** @param {string | Blob} file */
  const words = async file => (typeof file === "string" ? file : file.text());
  /** Buttons that work one at a time in `box`, and the line that says how it went. @param {HTMLElement} box */
  function bench(box) {
    const said = node("p");
    said.setAttribute("role", "status");
    /** @param {() => Promise<string | void>} run */
    const work = async run => {
      const all = /** @type {NodeListOf<HTMLButtonElement>} */ (box.querySelectorAll("button:enabled,input"));
      for (const el of all) el.disabled = true;
      said.textContent = t("working");
      try { said.textContent = await run() || ""; } catch (error) { said.textContent = U.reason(error); }
      for (const el of all) el.disabled = false;
    };
    return { said, work };
  }
  /** The table of one group as mzTab-M, the file of the step `export.mztab`. @param {HTMLElement} host @param {any} F @param {{ name: string, label: string, files: string[], samples: string, prefix: string, table: () => Promise<Uint8Array> }} o `label`: the name of the group, where the run has more than one */
  function mztab(host, F, o) {
    const box = node("div"), { said, work } = bench(box);
    box.append(button(o.label ? t("mztab", { name: o.label }) : I18N.t("flow.outputs.table", { name: "mzTab-M" }), () => work(async () => {
      const { paths, pol } = await raw(F, o.files, o.pol), table = await o.table(), { pool } = await F.batch.tables();
      save(o.prefix + o.name + ".mzTab", await words(await pool.tableFile({ table, samples: o.samples, sha: await hex(table), pol, kind: "mztab", paths })));
    })), said);
    host.append(box);
  }

  /** The block of one group. `o.table()` gives the bytes of its feature table, `o.engine(request)` asks the table engine, `o.keep(text)` stores and shows a candidates/1 (null: takes it away).
   * @param {HTMLElement} host @param {any} F @param {{ name: string, files: string[], samples: string, prefix: string, hits: string | null, table: () => Promise<Uint8Array>, engine: (request: any) => Promise<string>, keep: (text: string | null) => Promise<void> }} o */
  function mount(host, F, o) {
    const box = node("section"), { said, work } = bench(box), report = node("div"), label = node("label", t("add") + " "), input = document.createElement("input");
    input.type = "file"; input.multiple = true; input.accept = ".tsv,.csv,.txt";
    label.append(input);
    /** The MS2 spectra of the rows, in the format of one program. @param {string} kind */
    const ms2 = async kind => {
      const { paths, pol } = await raw(F, o.files, o.pol), table = await o.table(), { pool } = await F.batch.tables();
      return words(await pool.ms2File({ table, samples: o.samples, spec: "", sha: await hex(table), pol, kind, paths }));
    };
    /** Their file. @param {string} kind @param {string} suffix @param {string} mark a word that every spectrum has */
    const spectra = (kind, suffix, mark) => button(t(kind), () => work(async () => {
      const text = await ms2(kind);
      if (!text.includes(mark)) return t("none");
      save(o.prefix + o.name + suffix, text);
    }));
    // SIRIUS takes spectra from a program of this computer, never from a web page
    const send = button(I18N.t("fair.si.send"), () => work(async () => {
      const text = await ms2("sirius");
      if (!text.includes(">compound")) return t("none");
      await G.loadScript("m:fair.js");
      const sent = await G.FAIR.toSirius(text);
      return t("sent", { n: sent.features.length, project: sent.project }) + (sent.skipped.length ? " " + t("skipped", { n: sent.skipped.length }) : "");
    }));
    send.disabled = !G.MZLAB_DESKTOP;
    send.title = G.MZLAB_DESKTOP ? t("sendtip") : I18N.t("fair.si.sendApp");
    const areas = button(t("areas"), () => work(async () => {
      const table = await o.table(), { pool } = await F.batch.tables(), { paths } = await indexes(F, o.files);
      save(o.prefix + o.name + "-quant.csv", await words(await pool.tableFile({ table, samples: o.samples, sha: await hex(table), kind: "quant", paths })));
    }));
    const remove = button(t("remove"), () => work(async () => { await o.keep(null); show(null); input.focus(); }));
    /** Puts the texts of result tables on the rows. @param {string[]} files */
    const add = async files => {
      const text = await o.engine({ op: "return", files }) + "\n";      // the bytes `table attrib --return --out` writes
      await o.keep(text);
      show(text);
    };
    input.onchange = () => work(async () => {
      const files = await Promise.all([...input.files || []].map(f => f.text()));
      input.value = "";                                      // the same file can be chosen again
      if (files.length) await add(files);
    });
    const ask = button(t("fetch"), () => work(async () => {
      await G.loadScript("m:fair.js");
      await add((await G.FAIR.fromSirius()).files);
    }));
    ask.disabled = !G.MZLAB_DESKTOP;
    ask.title = t(G.MZLAB_DESKTOP ? "fetchtip" : "fetchApp");
    /** What was read, and what was not put on a row and why. @param {string | null} text */
    function show(text) {
      report.replaceChildren();
      remove.hidden = !text;
      for (const r of text ? JSON.parse(text).report : []) {
        report.append(node("p", t("read", { file: r.file, n: r.matched, all: r.rows })));
        for (const [n, ids, key] of [[r.unknown, r.unknown_ids, "unknown"], [r.mismatch, r.mismatch_ids, "mismatch"]]) {
          if (!n) continue;
          const why = node("p", t(key, { n, ids: ids.join(", ") + (n > ids.length ? ", …" : "") }));
          why.className = "flow-problem";
          report.append(why);
        }
      }
    }
    box.append(node("h3", t("title")), node("p", t("how")), spectra("sirius", ".ms", ">compound"), document.createTextNode(" "), send, document.createTextNode(" "), spectra("mgf", ".mgf", "BEGIN IONS"), document.createTextNode(" "), areas, node("p", t("again")), ask, document.createTextNode(" "), label, document.createTextNode(" "), remove, said, report);
    show(o.hits);
    host.append(box);
  }
  U.programs = { whenOpened, index, line, detail, indexes, mount, mztab };
})();
