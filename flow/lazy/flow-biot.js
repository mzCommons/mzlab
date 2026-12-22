// @ts-check
// Flow (administrator mode): BioTransformer by file exchange (docs/agenti/biotransformer.md). The parent card downloads the input of the tool (the SMILES on one line, the bytes of
// `mzlab-cli mol biot`: `tp_biot` of the hr .wasm on the site, `feat/grafo` kind `biot` in the app); the form of tp.generate takes its output files on the optional `imported`
// input (inputs of type structure whose text the run reads, checked by the engine when picked); the view of the registry lists what the lists gave and the rows left out.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const T = (/** @type {string} */ k, /** @type {any} */ p = {}) => G.I18N.t(k, p), el = (/** @type {any[]} */ ...a) => F.el(...a);
  /** the app module `name` (loaded once, the same instance as the app's) @param {string} name */
  const app = name => import(/* webpackIgnore: true */ new URL(name, G.QTOOLS && G.QTOOLS.ctx ? G.QTOOLS.ctx.base : document.baseURI).href);
  /** the engine's answer to a `mol biot` request (site: hr .wasm, app: feat/grafo) @param {any} request */
  const ask = async request => (await app("disegno-verifica.js")).ask(JSON.stringify(request), "biot");
  /** the text of an engine error (the wasm throws `{"error_key", "params"}`, the app its error text) @param {any} e */
  const reason = e => { try { const j = JSON.parse(String(e)); return j.error_key ? G.I18N.err({ error_key: j.error_key, params: j.params || {} }).message : String(e); } catch (_) { return String(e && e.message || e); } };
  const hex = async (/** @type {Uint8Array} */ b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", /** @type {BufferSource} */ (b)))].map(x => x.toString(16).padStart(2, "0")).join("");
  const WHY = /** @type {Record<string, () => string>} */ ({ query: () => T("flow.card.biot.why.query"), formula: () => T("flow.card.biot.why.formula"), no_formula_or_mass: () => T("flow.card.biot.why.none") });

  F.biotTitle = () => T("flow.card.biot.node");
  /** what the engine said of the last files picked, by tp.generate instance: the panel is drawn again after each change, the note stays */
  const said = /** @type {Map<string, string>} */ (new Map());

  /** the row of the parent card: the button that writes the BioTransformer input file of the card shown @param {any} card parent/1 */
  F.biotRow = card => {
    const note = el("span", { class: "fl-note", role: "status" });
    const b = F.btn("export", T("flow.card.biot.inputTip"), async () => {
      note.textContent = "";
      try {
        const text = await ask({ parent: JSON.stringify(card) }), a = el("a", { href: URL.createObjectURL(new Blob([text], { type: "text/plain" })), download: "biotransformer-input.txt" });
        a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000);
      } catch (e) { note.textContent = T("flow.card.biot.fail", { message: reason(e) }); }
    }, T("flow.card.biot.input"));
    b.dataset.biot = "input";
    return el("div", { class: "flx-pcard-row" }, el("span", { class: "flx-pcard-k" }, T("flow.card.biot.label")), el("span", {}, b, " ", note));
  };

  /** takes `name` off the `imported` port of `inst`; the input goes when no step reads it @param {any} S @param {any} inst @param {any} port @param {string} name */
  const unwire = (S, inst, port, name) => {
    F.setPort(inst, port, F.refs(inst, "imported").filter((/** @type {string} */ r) => r !== "file:" + name));
    if (!F.importedList(S.plan, name)) { F.removeInput(S.plan, name); if (S.samplesJson) delete S.samplesJson[name]; }
  };

  /** the imported lists of a tp.generate: the files wired to `imported`, a chooser for more (an output CSV of BioTransformer or an imported/1 list)
   * @param {any} S @param {any} inst @param {any} step @param {() => void} done */
  F.biotLists = (S, inst, step, done) => {
    const port = F.ports(step.in).find((/** @type {any} */ p) => p.name === "imported");
    if (!port) return el("span");
    const note = el("p", { class: "fl-note", role: "status", "data-biot": "note", text: said.get(inst.id) || "" });
    /** checks the file with the engine (the reader of `mol biot`), then keeps it as an input of the plan wired to `imported` @param {File} f */
    const add = async f => {
      const bytes = new Uint8Array(await f.arrayBuffer()), text = new TextDecoder().decode(bytes);
      const list = JSON.parse(/^\s*\{/.test(text) ? text : await ask({ read: text }));
      // the same file again keeps its input; another file of the same name gets a new one
      const sha = await hex(bytes);
      let name = f.name;
      for (let n = 2; S.plan.inputs.some((/** @type {any} */ x) => x.name === name && x.sha256 !== sha) || F.instanceOf(S.plan, name); n++) name = f.name.replace(/(\.[^.]*)?$/, `-${n}$1`);
      if (!S.plan.inputs.some((/** @type {any} */ x) => x.name === name)) S.plan.inputs.push({ name, sha256: sha, type: port.type });
      S.samplesJson = S.samplesJson || {}; S.samplesJson[name] = text;
      const refs = F.refs(inst, "imported").filter((/** @type {string} */ r) => r !== "file:" + name);
      F.setPort(inst, port, [...refs, "file:" + name]);
      return T("flow.card.biot.read", { name, rows: list.rows ?? (list.compounds || []).length, kept: (list.compounds || []).length, skipped: (list.skipped || []).length });
    };
    const pick = /** @type {HTMLInputElement} */ (el("input", { type: "file", multiple: true, hidden: true, accept: ".csv,.tsv,.txt,.json", "aria-label": T("flow.card.biot.pick"), "data-biot": "pick", onchange: async () => {
      const out = [];
      for (const f of Array.from(pick.files || [])) { try { out.push(await add(f)); } catch (e) { out.push(T("flow.card.biot.refused", { name: f.name, message: reason(e) })); } }
      pick.value = ""; said.set(inst.id, out.join(" ")); note.textContent = out.join(" "); done();
    } }));
    const rows = F.refs(inst, "imported").map((/** @type {string} */ r) => {
      const name = r.replace(/^file:/, "");
      return el("li", {}, el("span", { text: name }), " ", F.btn("x", T("flow.card.biot.remove", { name }), () => { unwire(S, inst, port, name); done(); }, T("flow.card.biot.removeShort")));
    });
    return el("div", { class: "fl-results", "data-biot": "lists" }, el("h4", { text: T("flow.card.biot.title") }),
      rows.length ? el("ul", {}, ...rows) : el("p", { class: "fl-note", text: T("flow.card.biot.none") }), pick, F.btn("import", T("flow.card.biot.pick"), () => pick.click(), T("flow.card.biot.pickShort")), note);
  };

  /** the panel of an input that is an imported list: its name and SHA-256 (no parent box) @param {any} S @param {any} file */
  F.biotListBox = (S, file) => el("p", { class: "fl-note", text: T("flow.card.biot.nodeNote", { name: file.name, sha: String(file.sha256 || "").slice(0, 12) }) });

  /** the instance of tp.generate a registry item comes from: `of` of a run of this page, or the file `<id>.json` of the app's run @param {any} item */
  const instOf = item => {
    const S = F.current, gens = S ? S.plan.steps.filter((/** @type {any} */ s) => /^tp\.generate@/.test(s.step)) : [];
    return gens.find((/** @type {any} */ s) => s.id === item.of || item.label === s.id + ".json" || item.label === s.id + ".ipotesi.json") || null;
  };
  /** the registry hypotheses/3 of tp.generate: what it tried and found, and the `imported` block (lists, rows read, kept, the rows left out with their line and reason) */
  const view = { id: "hypotheses", get title() { return T("flow.card.biot.view"); }, types: ["transform"], accepts: (/** @type {any} */ item) => item.hypotheses === true || !!instOf(item), open: async (/** @type {HTMLElement} */ host, /** @type {any} */ item) => {
    let j = null;
    try { j = JSON.parse(await item.text()); } catch (_) { /* said below */ }
    if (!j || j.format !== "hypotheses/3") { host.append(el("p", { class: "fl-note", role: "status", text: T("flow.card.biot.notRegistry", { name: item.label }) })); return; }
    host.append(el("p", { class: "fl-note", text: T("flow.card.biot.found", { tried: j.tried, found: j.found }) }));
    const im = j.imported;
    if (!im) { host.append(el("p", { class: "fl-note", "data-biot": "imported", text: T("flow.card.biot.noLists") })); return; }
    const inst = instOf(item), names = inst ? F.refs(inst, "imported").map((/** @type {string} */ r) => r.replace(/^file:/, "")) : [];
    host.append(el("p", { class: "fl-note", "data-biot": "imported", text: T("flow.card.biot.summary", { lists: im.lists, rows: im.rows, kept: im.kept, skipped: im.skipped.length }) }));
    if (im.skipped.length) F.drawTable(host, { caption: T("flow.card.biot.skipped"), label: T("flow.card.biot.skipped"), head: [T("flow.card.biot.h.list"), T("flow.card.biot.h.line"), T("flow.card.biot.h.reason")],
      rows: im.skipped.map((/** @type {any} */ s) => [names[s.list] || String(s.list + 1), String(s.line), (WHY[s.reason] || (() => s.reason))()]) });
  } };
  // first, so it wins over the network and decisions views, which take any JSON of the same type
  F.VIEWS.unshift(view);
})();
