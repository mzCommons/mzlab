// @ts-check
// Flow (administrator mode): the view of an ms2links/1 (features.ms2_link): the files, one line per link (row, file, precursor, CE, apex RT, scans, Δm/z, ΔRT, N-rule parity, auto or user)
// with a button that unlinks it, a form that links a file's MS2 to a row, the decisions with their outcome and the automatic choices. A click is one decision appended by `ms2_decide`
// (the `hr` .wasm on the site, the `ms2decide` op of the app: `decide_text`, the text of `mzlab-cli spectrum link`) to the decisions file of the step, a plan input held in S.samplesJson,
// then the plan changes and the live run reruns the step. Every text is a `flow.ms2links.*` key.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const { fixed: fx } = F;
  const MAX_ROWS = 500, BASE = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = G.I18N; return I ? I.t(k, p) : k; };
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  /** an error of a .wasm or of the app ({error_key, params} as text) as {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e && e.message || e)); } catch (_) { /* not JSON */ } return j && j.error_key ? { key: j.error_key, params: j.params || {} } : e && e.key ? e : { key: "err.flow.run", params: {} }; };

  /** the decisions file after one more decision: the app's native engine, else the `hr` .wasm of the page @param {string} before @param {string} decision */
  const decide = async (before, decision) => {
    if (G.MZLAB_DESKTOP) {
      const r = await fetch(BASE + "rpc", { method: "POST", body: JSON.stringify({ op: "ms2decide", before, decision }) }), text = await r.text();
      if (r.status !== 200) throw asError(text);
      return text;
    }
    const p = await F.runners.web.kit.getPool();
    try { return await p.ident("proofs", "ms2_decide", { before: enc(before), decision }); } catch (e) { throw asError(e); }
  };

  /** the plan, and the features.ms2_link step that wrote `label` (`<id>.json`, else the only such step of the plan) @param {string} label */
  const stepOf = label => {
    const S = /** @type {any} */ (document.querySelector(".flx-list"))?.__flow;
    if (!S || !S.plan) return null;
    const all = (S.plan.steps || []).filter((/** @type {any} */ i) => base(i) === "features.ms2_link"), id = String(label).replace(/^.*[\\/]/, "").replace(/\.json$/i, "");
    const inst = all.find((/** @type {any} */ i) => i.id === id) || (all.length === 1 ? all[0] : null);
    return inst ? { S, inst } : null;
  };

  /** the plan input on the `decisions` port of the step, wired to a new file input when the port is empty; null when a step feeds the port @param {any} S @param {any} inst */
  const wire = (S, inst) => {
    const ref = String(F.refs(inst, "decisions")[0] || "");
    if (ref && !ref.startsWith("file:")) return null;
    const name = ref ? ref.slice(5) : inst.id + "-decisions.json";
    let input = (S.plan.inputs || []).find((/** @type {any} */ i) => i.name === name);
    if (!input) { input = { name, sha256: "", type: "report" }; S.plan.inputs = [...(S.plan.inputs || []), input]; }
    if (!ref) inst.in = { ...(inst.in || {}), decisions: "file:" + name };
    return input;
  };

  /** a table with its caption; cells are text or elements @param {string} caption @param {string[]} head keys @param {(string | HTMLElement)[][]} rows @param {string} tag */
  const table = (caption, head, rows, tag) => {
    const { el } = F;
    return el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": caption, "data-ms2links": tag }, el("table", { class: "flx-table" }, el("caption", { text: caption }),
      el("thead", {}, el("tr", {}, ...head.map(k => el("th", { scope: "col", text: T(k) })))),
      el("tbody", {}, ...rows.map(r => el("tr", {}, ...r.map(c => (typeof c === "string" ? el("td", { text: c }) : el("td", {}, c))))))));
  };

  /** the view of an ms2links/1 document @param {HTMLElement} host @param {any} doc @param {string} label @param {string} text */
  const open = (host, doc, label, text) => {
    const { el } = F, files = /** @type {any[]} */ (doc.files || []), links = /** @type {any[]} */ (doc.links || []), decs = /** @type {any[]} */ (doc.decisions || []), p = doc.params || {};
    const at = stepOf(label), say = el("p", { class: "fl-note", role: "status", "data-ms2links": "status" });
    host.append(el("p", { class: "fl-note", "data-ms2links": "counts", text: T("flow.ms2links.counts", { links: links.length, user: links.filter(l => l.by === "user").length, files: files.length, decisions: decs.length }) }),
      el("p", { class: "fl-note", text: T("flow.ms2links.params", { tol_ppm: fx(p.tol_ppm, 1), tol_da: p.tol_da == null ? T("flow.ms2links.recipe") : fx(p.tol_da, 3), rt_window: fx(p.rt_window, 2) }) }),
      el("p", { class: "fl-note", text: T(at ? "flow.ms2links.how" : "flow.ms2links.readOnly") }), say);
    if (files.length) host.append(table(T("flow.ms2links.filesCaption", { n: files.length }), ["flow.ms2links.col.file", "flow.ms2links.col.kind", "flow.ms2links.col.ms2Scans", "flow.ms2links.col.linkedScans", "flow.ms2links.col.tol"],
      files.map(f => [String(f.file), String(f.kind), String(f.ms2_scans), String(f.linked_scans), `${f.tol} ${f.tol_unit}`]), "files"));

    /** one decision of the user: appended to the decisions file of the step, the plan changes and the live run reruns it @param {any} d @param {HTMLButtonElement} btn */
    const act = async (d, btn) => {
      if (!at) return;
      const input = wire(at.S, at.inst);
      if (!input) { say.textContent = T("flow.ms2links.portTaken"); return; }
      btn.disabled = true;
      const held = at.S.samplesJson && at.S.samplesJson[input.name];
      let out;
      try { out = await decide(typeof held === "string" ? held : text, JSON.stringify(d)); } catch (e) { const x = asError(e); say.textContent = T(x.key, x.params); btn.disabled = false; return; }
      at.S.samplesJson = at.S.samplesJson || {}; at.S.samplesJson[input.name] = out;
      input.sha256 = [...new Uint8Array(await crypto.subtle.digest("SHA-256", enc(out)))].map(b => b.toString(16).padStart(2, "0")).join("");
      say.textContent = T(d.op === "unlink" ? "flow.ms2links.unlinked" : "flow.ms2links.linked", { row: d.row, file: d.file, name: input.name });
      if (at.S.refresh) at.S.refresh(null);
      else { document.querySelector(".flx-list")?.dispatchEvent(new CustomEvent("flow:changed", { bubbles: true })); if (at.S.redraw) at.S.redraw(); }
    };

    const COLS = ["flow.ms2links.col.row", "flow.ms2links.col.mz", "flow.ms2links.col.rt", "flow.ms2links.col.file", "flow.ms2links.col.precursor", "flow.ms2links.col.ce", "flow.ms2links.col.apexRt", "flow.ms2links.col.scans", "flow.ms2links.col.dmz", "flow.ms2links.col.drt", "flow.ms2links.col.ion", "flow.ms2links.col.parity", "flow.ms2links.col.by", "flow.ms2links.col.action"];
    const cells = (/** @type {any} */ l) => [String(l.row), fx(l.mz, 4), fx(l.rt, 2), String(l.file), fx(l.precursor, 4), l.ce == null ? T("flow.ms2links.anyCe") : String(l.ce), fx(l.apex_rt, 2),
      T("flow.ms2links.scans", { n: l.n_scans, list: (l.scans || []).join(", ") }), fx(l.dmz, 4), fx(l.drt, 2), String(l.ion), T("flow.ms2links.parity", { mass: l.nominal_mass, parity: l.n_parity }), T(l.by === "user" ? "flow.ms2links.byUser" : "flow.ms2links.byAuto"),
      at ? /** @type {HTMLButtonElement} */ (el("button", { type: "button", class: "fl-b", "data-unlink": `${l.row}|${l.file}|${l.ce}`, "aria-label": F.ariaName(T("flow.ms2links.unlinkTip", { row: l.row, file: l.file, ce: l.ce == null ? T("flow.ms2links.anyCe") : l.ce }), T("flow.ms2links.unlink")),
        text: T("flow.ms2links.unlink"), onclick: (/** @type {any} */ e) => act({ op: "unlink", row: l.row, file: l.file, precursor: l.precursor, ce: l.ce, note: "" }, e.currentTarget) })) : ""];
    if (!links.length) host.append(el("p", { class: "fl-note", "data-ms2links": "none", text: T("flow.ms2links.none") }));
    else {
      const wrap = el("div"), more = el("p", { class: "fl-note" });
      const draw = (/** @type {boolean} */ all) => {
        const shown = all ? links : links.slice(0, MAX_ROWS);
        wrap.replaceChildren(table(T("flow.ms2links.linksCaption", { shown: shown.length, total: links.length }), COLS.slice(0, at ? COLS.length : -1), shown.map(l => cells(l).slice(0, at ? COLS.length : -1)), "links"));
        more.replaceChildren(...(shown.length < links.length ? [F.btn("table", T("flow.ms2links.showAll", { total: links.length }), () => draw(true), T("flow.ms2links.showAll", { total: links.length }))] : []));
      };
      host.append(wrap, more); draw(false);
    }

    if (at) {
      const num = (/** @type {string} */ k, /** @type {string} */ key, /** @type {string} */ step, /** @type {boolean} */ need) => el("label", { class: "fl-tol" }, el("span", { text: T(key) }), el("input", { type: "number", step, name: k, required: need, "data-link": k }));
      const pick = el("select", { name: "file", "data-link": "file" }, ...files.map(f => el("option", { value: String(f.file), text: String(f.file) })));
      const note = el("input", { type: "text", name: "note", maxlength: "200", "data-link": "note" });
      const go = /** @type {HTMLButtonElement} */ (el("button", { type: "submit", class: "fl-b", "data-link": "go", text: T("flow.ms2links.link") }));
      const form = el("form", { class: "fl-meta", "aria-label": T("flow.ms2links.formLabel"), "data-ms2links": "form", onsubmit: (/** @type {Event} */ e) => {
        e.preventDefault();
        const v = (/** @type {string} */ k) => { const i = /** @type {HTMLInputElement | null} */ (form.querySelector(`[data-link="${k}"]`)); return i ? i.value.trim() : ""; };
        const opt = (/** @type {string} */ k) => (v(k) === "" ? null : Number(v(k)));
        void act({ op: "link", row: Number(v("row")), file: v("file"), precursor: Number(v("precursor")), ce: opt("ce"), rt: opt("rt"), note: v("note") }, go).then(() => { go.disabled = false; });
      } }, num("row", "flow.ms2links.form.row", "1", true), el("label", { class: "fl-tol" }, el("span", { text: T("flow.ms2links.form.file") }), pick), num("precursor", "flow.ms2links.form.precursor", "any", true), num("ce", "flow.ms2links.form.ce", "any", false), num("rt", "flow.ms2links.form.rt", "any", false),
      el("label", { class: "fl-tol" }, el("span", { text: T("flow.ms2links.form.note") }), note), go);
      host.append(el("h4", { text: T("flow.ms2links.formLabel") }), form);
    }

    if (decs.length) host.append(table(T("flow.ms2links.decisionsCaption", { n: decs.length }), ["flow.ms2links.col.op", "flow.ms2links.col.row", "flow.ms2links.col.file", "flow.ms2links.col.precursor", "flow.ms2links.col.ce", "flow.ms2links.col.rt", "flow.ms2links.col.note", "flow.ms2links.col.outcome", "flow.ms2links.col.why"],
      decs.map(d => [T(d.op === "unlink" ? "flow.ms2links.opUnlink" : "flow.ms2links.opLink"), String(d.row), String(d.file), fx(d.precursor, 4), d.ce == null ? T("flow.ms2links.anyCe") : String(d.ce), d.rt == null ? T("flow.ms2links.rowRt") : fx(d.rt, 2),
        String(d.note || ""), d.applied === undefined ? "" : T(d.applied ? "flow.ms2links.applied" : "flow.ms2links.notApplied"), String(d.why || "")]), "decisions"));
    if ((doc.log || []).length) host.append(table(T("flow.ms2links.logCaption"), ["flow.ms2links.col.choice", "flow.ms2links.col.file", "flow.ms2links.col.value", "flow.ms2links.col.why"],
      doc.log.map((/** @type {any} */ g) => [String(g.choice), g.file == null ? T("flow.ms2links.allFiles") : String(g.file), g.value == null ? "" : `${g.value}${g.unit ? " " + g.unit : ""}`, String(g.why)]), "log"));
  };

  /** the run report view hands an ms2links/1 here @param {HTMLElement} host @param {any} doc @param {string} label @param {string} [text] */
  F.openMs2Links = (host, doc, label, text) => open(host, doc, label, text === undefined ? JSON.stringify(doc) : text);

  /** the text of a features.ms2_link step this browser ran (`mzlab/flow/<id>.json`, written by flow-web-ms2links.js) @param {string} id */
  const kept = async id => {
    try {
      let d = await navigator.storage.getDirectory();
      for (const s of ["mzlab", "flow"]) d = await d.getDirectoryHandle(s);
      const h = await d.getFileHandle(id + ".json");
      return { type: "report", label: id + ".json", text: async () => (await h.getFile()).text() };
    } catch (_) { return null; }
  };
  F.ms2LinksKept = kept;    // the kept text of a step, for the pages that look for it
  // the block of a «Link MS2 scans» node: the links of the last run in this browser, one button
  F.extraResults.push((/** @type {any} */ S, /** @type {any} */ node) => {
    const id = (node.ids || []).find((/** @type {string} */ i) => { const inst = F.instanceOf(S.plan, i); return inst && base(inst) === "features.ms2_link"; });
    if (!id || G.MZLAB_DESKTOP) return null;
    const { el } = F, slot = el("div", { class: "fl-results", "data-ms2links": "kept" });
    kept(id).then(item => { if (item && slot.isConnected !== false) slot.append(F.btn("file", T("flow.ms2links.open", { name: item.label }), () => { S.results = S.results || {}; S.results[id] = [...(S.results[id] || []).filter((/** @type {any} */ r) => r.label !== item.label), item]; F.openResult(item); }, item.label)); });
    return slot;
  });
})();
